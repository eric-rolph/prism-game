import { describe, it } from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { DatabaseSync } from 'node:sqlite';
import { GhostRoster } from '../worker/index.js';
import { GhostNetwork } from '../web/src/ghosts.ts';

function createSqliteStorage() {
  const db = new DatabaseSync(':memory:');
  return {
    sql: {
      exec(sql, ...params) {
        const trimmed = sql.trim();
        // Multi-statement DDL (ensureSchema initial CREATE TABLE block)
        if (!params.length && trimmed.includes(';') && trimmed.toUpperCase().startsWith('CREATE')) {
          db.exec(trimmed);
          return { toArray: () => [], one: () => null };
        }
        const stmt = db.prepare(trimmed);
        if (/^(SELECT|PRAGMA|WITH)\b/i.test(trimmed)) {
          const rows = stmt.all(...params);
          return {
            toArray: () => rows,
            one: () => rows[0] ?? null,
          };
        }
        stmt.run(...params);
        return { toArray: () => [], one: () => null };
      },
    },
  };
}

function makeGhostPayload(overrides = {}) {
  return {
    callsign: 'ACE-ONE',
    core: 0,
    style: 1,
    peakRank: 12,
    aimTier: 4,
    aimCombo: 9,
    score: 4200,
    wave: 6,
    hue: 0.91,
    topShard: 'LENS 4',
    ...overrides,
  };
}

function jsonReq(pathname, method, body, ip = '203.0.113.10') {
  return new Request(`https://prism.example${pathname}`, {
    method,
    headers: {
      'content-type': 'application/json',
      'cf-connecting-ip': ip,
    },
    body: body === undefined ? undefined : (typeof body === 'string' ? body : JSON.stringify(body)),
  });
}

describe('GhostRoster Worker DO', () => {
  it('seeds baseline aces and enforces strict ghost payload validation', async () => {
    const roster = new GhostRoster({ storage: createSqliteStorage() }, {});

    const getRes = await roster.fetch(new Request('https://prism.example/api/ghosts'));
    assert.equal(getRes.status, 200);
    const initial = await getRes.json();
    assert.equal(initial.humanCount, 0);
    assert.equal(initial.ghosts.length, 8);

    const invalidPayloads = [
      'not-json{',
      '[]',
      makeGhostPayload({ callsign: '!' }),
      makeGhostPayload({ core: 9 }),
      makeGhostPayload({ style: -1 }),
      makeGhostPayload({ peakRank: 0 }),
      makeGhostPayload({ aimTier: 99 }),
      makeGhostPayload({ score: -5 }),
      makeGhostPayload({ score: 12.5 }),
      makeGhostPayload({ hue: 'nope' }),
    ];
    for (let i = 0; i < invalidPayloads.length; i++) {
      // Use distinct IPs so validation tests don't trip the rate limiter
      const res = await roster.fetch(jsonReq('/api/ghosts', 'POST', invalidPayloads[i], `198.51.100.${i + 1}`));
      assert.equal(res.status, 400, `expected 400 for invalid payload #${i}`);
    }

    // Valid post succeeds and returns plr-* ID
    const okRes = await roster.fetch(jsonReq('/api/ghosts', 'POST', makeGhostPayload(), '198.51.100.200'));
    assert.equal(okRes.status, 201);
    const okData = await okRes.json();
    assert.match(okData.id, /^plr-/);
    assert.equal(okData.humanCount, 1);
  });

  it('strictly validates POST /api/ghosts/duel single-match delta max 1', async () => {
    const roster = new GhostRoster({ storage: createSqliteStorage() }, {});

    const wrongMethod = await roster.fetch(new Request('https://prism.example/api/ghosts/duel', { method: 'GET' }));
    assert.equal(wrongMethod.status, 405);

    for (const bad of ['{bad', 'null', { wins: 50 }, { wins: 2 }, { wins: 0 }, { wins: -1 }, { wins: 1.5 }, { wins: '1' }]) {
      const res = await roster.fetch(jsonReq('/api/ghosts/duel', 'POST', bad, '192.0.2.50'));
      assert.equal(res.status, 400, `expected 400 for duel payload ${JSON.stringify(bad)}`);
    }

    const res1 = await roster.fetch(jsonReq('/api/ghosts/duel', 'POST', { wins: 1 }, '192.0.2.50'));
    assert.equal(res1.status, 200);
    assert.equal((await res1.json()).totalDuels, 1);

    const res2 = await roster.fetch(jsonReq('/api/ghosts/duel', 'POST', {}, '192.0.2.51'));
    assert.equal(res2.status, 200);
    assert.equal((await res2.json()).totalDuels, 2);
  });

  it('rate-limits bursts per IP with 429', async () => {
    const roster = new GhostRoster({ storage: createSqliteStorage() }, {});

    for (let i = 0; i < 6; i++) {
      const res = await roster.fetch(jsonReq('/api/ghosts', 'POST', makeGhostPayload({ score: 1000 + i }), '203.0.113.77'));
      assert.equal(res.status, 201);
    }
    const throttled = await roster.fetch(jsonReq('/api/ghosts', 'POST', makeGhostPayload(), '203.0.113.77'));
    assert.equal(throttled.status, 429);
    assert.ok(Number(throttled.headers.get('retry-after')) >= 1);

    // Separate IP is unaffected
    const otherIp = await roster.fetch(jsonReq('/api/ghosts', 'POST', makeGhostPayload(), '203.0.113.78'));
    assert.equal(otherIp.status, 201);
  });

  it('bounds human ghosts at 72 while protecting top scores from low-score eviction bursts', async () => {
    const storage = createSqliteStorage();
    const roster = new GhostRoster({ storage }, {});

    // Seed 5 high-score veteran runs from distinct IPs
    const veteranIds = [];
    for (let i = 0; i < 5; i++) {
      const res = await roster.fetch(
        jsonReq('/api/ghosts', 'POST', makeGhostPayload({ callsign: `VET-${i}`, score: 900_000 + i }), `10.0.1.${i + 1}`),
      );
      assert.equal(res.status, 201);
      veteranIds.push((await res.json()).id);
    }

    // Simulate a distributed burst of 85 low-score runs across many IPs
    for (let i = 0; i < 85; i++) {
      const res = await roster.fetch(
        jsonReq('/api/ghosts', 'POST', makeGhostPayload({ callsign: `SPAM-${i}`, score: 100 }), `10.0.2.${i + 1}`),
      );
      assert.equal(res.status, 201);
    }

    const totalHuman = storage.sql.exec('SELECT COUNT(*) AS c FROM ghosts WHERE is_seeded = 0').one();
    assert.equal(Number(totalHuman.c), 72);

    const seeded = storage.sql.exec('SELECT COUNT(*) AS c FROM ghosts WHERE is_seeded = 1').one();
    assert.equal(Number(seeded.c), 8);

    // All 5 veteran high-score ghosts survived the 85-run burst!
    for (const vid of veteranIds) {
      const found = storage.sql.exec('SELECT id FROM ghosts WHERE id = ?', vid).one();
      assert.ok(found, `high-score human ghost ${vid} should be preserved`);
    }
  });
});

describe('Client GhostNetwork reconciliation & active_ghost_id preservation', () => {
  function setupBrowserMocks(initialLocal = []) {
    const storage = new Map();
    if (initialLocal.length) {
      storage.set('prism.localGhosts.v1', JSON.stringify(initialLocal));
    }
    globalThis.window = {
      localStorage: {
        getItem: (k) => storage.get(k) ?? null,
        setItem: (k, v) => storage.set(k, String(v)),
        removeItem: (k) => storage.delete(k),
      },
    };
    return storage;
  }

  it('reconciles local ID with server plr-* ID without leaving duplicate entries', async () => {
    const storage = setupBrowserMocks();
    const serverGhosts = [];
    const origFetch = globalThis.fetch;

    globalThis.fetch = async (url, opts) => {
      if (url === '/api/ghosts' && opts?.method === 'POST') {
        const body = JSON.parse(opts.body);
        const created = { ...body, id: 'plr-server-999' };
        serverGhosts.unshift(created);
        return new Response(JSON.stringify({ ok: true, id: 'plr-server-999', callsign: body.callsign, humanCount: 1 }), {
          status: 201,
          headers: { 'content-type': 'application/json' },
        });
      }
      if (String(url).startsWith('/api/ghosts?')) {
        return new Response(JSON.stringify({ ghosts: serverGhosts, humanCount: 1, totalDuels: 0 }), {
          status: 200,
          headers: { 'content-type': 'application/json' },
        });
      }
      throw new Error(`unexpected fetch: ${url}`);
    };

    try {
      const net = new GhostNetwork();
      const ok = await net.submitRunGhost({
        callsign: 'PHOENIX',
        core: 1,
        style: 2,
        peakRank: 15,
        aimTier: 5,
        aimCombo: 12,
        score: 8800,
        wave: 9,
        topShard: 'LANCE 5',
      });
      assert.equal(ok, true);

      const savedLocal = JSON.parse(storage.get('prism.localGhosts.v1'));
      assert.equal(savedLocal.length, 1);
      assert.equal(savedLocal[0].id, 'plr-server-999');

      // Subsequent fetchLiveRoster must not produce a second entry for PHOENIX
      await net.fetchLiveRoster();
      const phoenixEntries = net.getRoster().filter((g) => g.callsign === 'PHOENIX');
      assert.equal(phoenixEntries.length, 1);
      assert.equal(phoenixEntries[0].id, 'plr-server-999');
    } finally {
      globalThis.fetch = origFetch;
      delete globalThis.window;
    }
  });

  it('preserves active_ghost_id at its exact rosterIndex across roster refreshes', async () => {
    setupBrowserMocks();
    const origFetch = globalThis.fetch;

    globalThis.fetch = async () => new Response(
      JSON.stringify({
        ghosts: Array.from({ length: 12 }, (_, i) => ({
          id: `plr-new-${i}`,
          callsign: `PILOT-${i}`,
          core: i % 4,
          style: i % 3,
          peakRank: 20 + i,
          aimTier: 3,
          aimCombo: 10,
          score: 5000 + i * 100,
          wave: 8,
          hue: 0.9,
          topShard: 'LENS 4',
          isHuman: true,
        })),
        humanCount: 12,
        totalDuels: 4,
      }),
      { status: 200, headers: { 'content-type': 'application/json' } },
    );

    try {
      const net = new GhostNetwork();
      const activeIdx = 2; // 'ace-2' (SPECTRA) initially
      const before = net.getByIndex(activeIdx);
      assert.equal(before.id, 'ace-2');

      net.setActiveGhostProvider(() => activeIdx);
      await net.fetchLiveRoster();

      const after = net.getByIndex(activeIdx);
      assert.equal(after.id, 'ace-2');
      assert.equal(after.callsign, 'SPECTRA');
      assert.equal(after.rosterIndex, activeIdx);
      assert.equal(net.getRoster().filter((g) => g.id === 'ace-2').length, 1);
    } finally {
      globalThis.fetch = origFetch;
      delete globalThis.window;
    }
  });

  it('main.ts calls refreshBuffers() immediately after game.update(simDt) before reading aimTargetsView', () => {
    const mainPath = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..', 'web', 'src', 'main.ts');
    const src = fs.readFileSync(mainPath, 'utf8');
    const updateIdx = src.indexOf('game.update(simDt);');
    const refreshIdx = src.indexOf('refreshBuffers();', updateIdx);
    const readTargetsIdx = src.indexOf('aimTargetsLen', updateIdx);

    assert.ok(updateIdx > 0);
    assert.ok(refreshIdx > updateIdx, 'refreshBuffers() must run after game.update(simDt)');
    assert.ok(refreshIdx < readTargetsIdx, 'refreshBuffers() must run before reading aimTargetsLen/aimTargetsView');
  });
});
