// PRISM 2.0 Cloudflare Worker + SQLite Durable Object Ghost Sniper Network.
// Real players' runs asynchronously invade other players' arenas as Pink Spectral Snipers!
//
// Endpoints:
//   GET  /api/ghosts?limit=24  → active ghost sniper roster + network stats
//   POST /api/ghosts           → upload a completed run profile as a new Ghost Sniper
//   POST /api/ghosts/duel      → record a Ghost Duel kill (increments global counter)
//   *                          → static SPA assets via env.ASSETS

const SEEDED_ACES = [
  { id: 'ace-0', callsign: 'VALKYRIE', core: 0, style: 0, peakRank: 34, aimTier: 4, aimCombo: 14, score: 18400, wave: 18, hue: 0.91, topShard: 'LENS 6', isSeeded: 1 },
  { id: 'ace-1', callsign: 'KINETIC',  core: 1, style: 1, peakRank: 41, aimTier: 6, aimCombo: 22, score: 26200, wave: 22, hue: 0.86, topShard: 'PHASE STEP 6', isSeeded: 1 },
  { id: 'ace-2', callsign: 'SPECTRA',  core: 3, style: 2, peakRank: 38, aimTier: 5, aimCombo: 18, score: 22900, wave: 20, hue: 0.95, topShard: 'CASCADE 6', isSeeded: 1 },
  { id: 'ace-3', callsign: 'SOLARIS',  core: 2, style: 0, peakRank: 47, aimTier: 7, aimCombo: 28, score: 34500, wave: 25, hue: 0.89, topShard: 'MIRROR 6', isSeeded: 1 },
  { id: 'ace-4', callsign: 'PRISM-09', core: 0, style: 1, peakRank: 29, aimTier: 3, aimCombo: 11, score: 14100, wave: 15, hue: 0.93, topShard: 'REFRACT 5', isSeeded: 1 },
  { id: 'ace-5', callsign: 'ZENITH',   core: 3, style: 2, peakRank: 52, aimTier: 8, aimCombo: 35, score: 42800, wave: 28, hue: 0.84, topShard: 'ARC 6', isSeeded: 1 },
  { id: 'ace-6', callsign: 'NOVA-X',   core: 1, style: 0, peakRank: 44, aimTier: 6, aimCombo: 24, score: 30100, wave: 24, hue: 0.96, topShard: 'SPLIT 6', isSeeded: 1 },
  { id: 'ace-7', callsign: 'PHANTOM',  core: 2, style: 1, peakRank: 60, aimTier: 9, aimCombo: 44, score: 54900, wave: 30, hue: 0.88, topShard: 'LANCE 6', isSeeded: 1 },
];

const JSON_HEADERS = {
  'content-type': 'application/json; charset=utf-8',
  'cache-control': 'no-store',
  'access-control-allow-origin': '*',
  'access-control-allow-methods': 'GET, POST, OPTIONS',
  'access-control-allow-headers': 'content-type',
};

const MAX_BODY_BYTES = 8192;
const MAX_HUMAN_GHOSTS = 72;
const HALL_OF_FAME_SLOTS = 24;
const RECENT_GHOST_SLOTS = MAX_HUMAN_GHOSTS - HALL_OF_FAME_SLOTS;
const MAX_GHOSTS_PER_IP = 6;
const RATE_LIMIT_WINDOW_MS = 60_000;
const RATE_LIMITS = {
  getGhosts: 60,
  postGhost: 6,
  postDuel: 20,
};

function sanitizeCallsign(raw) {
  const cleaned = String(raw ?? '')
    .toUpperCase()
    .replace(/[^A-Z0-9\-_ ]/g, '')
    .trim()
    .slice(0, 14);
  return cleaned.length >= 2 ? cleaned : '';
}

function clampInt(v, min, max, fallback) {
  const n = Number(v);
  if (!Number.isFinite(n)) return fallback;
  return Math.max(min, Math.min(max, Math.round(n)));
}

function requireIntInRange(value, min, max, field) {
  if (typeof value !== 'number' || !Number.isInteger(value) || value < min || value > max) {
    return { ok: false, error: `invalid ${field}: must be an integer between ${min} and ${max}` };
  }
  return { ok: true, value };
}

function getClientIp(request) {
  const cfIp = request.headers.get('cf-connecting-ip');
  if (cfIp && cfIp.trim()) return cfIp.trim();
  const xff = request.headers.get('x-forwarded-for');
  if (xff) {
    const first = xff.split(',')[0]?.trim();
    if (first) return first;
  }
  return 'unknown';
}

async function readJsonBody(request) {
  const contentLen = Number(request.headers.get('content-length'));
  if (Number.isFinite(contentLen) && contentLen > MAX_BODY_BYTES) {
    return { ok: false, status: 413, error: 'payload too large' };
  }
  let text;
  try {
    text = await request.text();
  } catch {
    return { ok: false, status: 400, error: 'invalid body' };
  }
  if (text.length > MAX_BODY_BYTES) {
    return { ok: false, status: 413, error: 'payload too large' };
  }
  let body;
  try {
    body = JSON.parse(text);
  } catch {
    return { ok: false, status: 400, error: 'invalid json' };
  }
  if (!body || typeof body !== 'object' || Array.isArray(body)) {
    return { ok: false, status: 400, error: 'json body must be an object' };
  }
  return { ok: true, body };
}

function validateGhostPayload(body) {
  if (typeof body.callsign !== 'string') {
    return { ok: false, error: 'invalid callsign: must be a string' };
  }
  const callsign = sanitizeCallsign(body.callsign);
  if (callsign.length < 2) {
    return { ok: false, error: 'invalid callsign: must contain at least 2 alphanumeric characters' };
  }

  const core = requireIntInRange(body.core, 0, 3, 'core');
  if (!core.ok) return core;
  const style = requireIntInRange(body.style, 0, 2, 'style');
  if (!style.ok) return style;
  const peakRank = requireIntInRange(body.peakRank, 1, 999, 'peakRank');
  if (!peakRank.ok) return peakRank;
  const aimTier = requireIntInRange(body.aimTier, 1, 10, 'aimTier');
  if (!aimTier.ok) return aimTier;
  const aimCombo = requireIntInRange(body.aimCombo, 0, 999, 'aimCombo');
  if (!aimCombo.ok) return aimCombo;
  const score = requireIntInRange(body.score, 0, 99_999_999, 'score');
  if (!score.ok) return score;
  const wave = requireIntInRange(body.wave, 0, 999, 'wave');
  if (!wave.ok) return wave;

  let hue = 0.91;
  if (body.hue !== undefined) {
    if (typeof body.hue !== 'number' || !Number.isFinite(body.hue)) {
      return { ok: false, error: 'invalid hue: must be a finite number' };
    }
    hue = ((body.hue % 1) + 1) % 1;
  }

  let topShard = 'PRISM CORE';
  if (body.topShard !== undefined) {
    if (typeof body.topShard !== 'string') {
      return { ok: false, error: 'invalid topShard: must be a string' };
    }
    topShard = body.topShard
      .toUpperCase()
      .replace(/[^A-Z0-9 \-]/g, '')
      .trim()
      .slice(0, 18) || 'PRISM CORE';
  }

  return {
    ok: true,
    value: {
      callsign,
      core: core.value,
      style: style.value,
      peakRank: peakRank.value,
      aimTier: aimTier.value,
      aimCombo: aimCombo.value,
      score: score.value,
      wave: wave.value,
      hue,
      topShard,
    },
  };
}

export class GhostRoster {
  constructor(ctx, env) {
    this.ctx = ctx;
    this.env = env;
    this.sql = ctx.storage.sql;
    this.initialized = false;
    this.rateBuckets = new Map();
  }

  checkRateLimit(bucket, ip, limit, windowMs = RATE_LIMIT_WINDOW_MS, now = Date.now()) {
    if (this.rateBuckets.size > 2000) {
      for (const [k, entry] of this.rateBuckets) {
        if (entry.resetAt <= now) this.rateBuckets.delete(k);
      }
    }
    const key = `${bucket}:${ip}`;
    let entry = this.rateBuckets.get(key);
    if (!entry || entry.resetAt <= now) {
      entry = { count: 0, resetAt: now + windowMs };
      this.rateBuckets.set(key, entry);
    }
    entry.count += 1;
    if (entry.count > limit) {
      const retryAfter = Math.max(1, Math.ceil((entry.resetAt - now) / 1000));
      return { allowed: false, retryAfter };
    }
    return { allowed: true, retryAfter: 0 };
  }

  ensureSchema() {
    if (this.initialized) return;
    this.sql.exec(`
      CREATE TABLE IF NOT EXISTS ghosts (
        id TEXT PRIMARY KEY,
        callsign TEXT NOT NULL,
        core INTEGER NOT NULL,
        style INTEGER NOT NULL,
        peak_rank INTEGER NOT NULL,
        aim_tier INTEGER NOT NULL,
        aim_combo INTEGER NOT NULL,
        score INTEGER NOT NULL,
        wave INTEGER NOT NULL,
        hue REAL NOT NULL,
        top_shard TEXT NOT NULL,
        is_seeded INTEGER NOT NULL DEFAULT 0,
        client_ip TEXT NOT NULL DEFAULT '',
        created_at INTEGER NOT NULL
      );
      CREATE TABLE IF NOT EXISTS stats (
        key TEXT PRIMARY KEY,
        val INTEGER NOT NULL
      );
    `);
    try {
      this.sql.exec(`ALTER TABLE ghosts ADD COLUMN client_ip TEXT NOT NULL DEFAULT ''`);
    } catch {}

    const countRow = this.sql.exec('SELECT COUNT(*) AS c FROM ghosts').one();
    if (!countRow || Number(countRow.c) === 0) {
      const now = Date.now();
      for (let i = 0; i < SEEDED_ACES.length; i++) {
        const g = SEEDED_ACES[i];
        this.sql.exec(
          `INSERT OR IGNORE INTO ghosts (id, callsign, core, style, peak_rank, aim_tier, aim_combo, score, wave, hue, top_shard, is_seeded, client_ip, created_at)
           VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, '', ?)`,
          g.id, g.callsign, g.core, g.style, g.peakRank, g.aimTier, g.aimCombo,
          g.score, g.wave, g.hue, g.topShard, g.isSeeded, now - (i + 1) * 60000,
        );
      }
    }
    this.sql.exec(`INSERT OR IGNORE INTO stats (key, val) VALUES ('duels_won', 0)`);
    this.initialized = true;
  }

  async fetch(request) {
    this.ensureSchema();
    const url = new URL(request.url);
    const ip = getClientIp(request);

    if (request.method === 'OPTIONS') {
      return new Response(null, { status: 204, headers: JSON_HEADERS });
    }

    if (url.pathname === '/api/ghosts') {
      if (request.method === 'GET') {
        const rl = this.checkRateLimit('getGhosts', ip, RATE_LIMITS.getGhosts);
        if (!rl.allowed) {
          return new Response(JSON.stringify({ error: 'rate limited' }), {
            status: 429,
            headers: { ...JSON_HEADERS, 'retry-after': String(rl.retryAfter) },
          });
        }

        const limit = clampInt(url.searchParams.get('limit') ?? 24, 4, 48, 24);
        // Prioritize real player ghosts first, then top aces so players fight live human profiles!
        const rows = this.sql.exec(
          `SELECT id, callsign, core, style, peak_rank, aim_tier, aim_combo, score, wave, hue, top_shard, is_seeded, created_at
           FROM ghosts
           ORDER BY is_seeded ASC, created_at DESC
           LIMIT ?`,
          limit,
        ).toArray();

        const totalPlayersRow = this.sql.exec('SELECT COUNT(*) AS c FROM ghosts WHERE is_seeded = 0').toArray()[0];
        const duelsRow = this.sql.exec(`SELECT val FROM stats WHERE key = 'duels_won'`).toArray()[0];

        const ghosts = rows.map((r) => ({
          id: String(r.id),
          callsign: String(r.callsign),
          core: Number(r.core),
          style: Number(r.style),
          peakRank: Number(r.peak_rank),
          aimTier: Number(r.aim_tier),
          aimCombo: Number(r.aim_combo),
          score: Number(r.score),
          wave: Number(r.wave),
          hue: Number(r.hue),
          topShard: String(r.top_shard),
          isHuman: Number(r.is_seeded) === 0,
          createdAt: Number(r.created_at),
        }));

        return new Response(
          JSON.stringify({
            ghosts,
            humanCount: Number(totalPlayersRow?.c ?? 0),
            totalDuels: Number(duelsRow?.val ?? 0),
          }),
          { status: 200, headers: JSON_HEADERS },
        );
      }

      if (request.method === 'POST') {
        const rl = this.checkRateLimit('postGhost', ip, RATE_LIMITS.postGhost);
        if (!rl.allowed) {
          return new Response(JSON.stringify({ error: 'rate limited' }), {
            status: 429,
            headers: { ...JSON_HEADERS, 'retry-after': String(rl.retryAfter) },
          });
        }

        const parsed = await readJsonBody(request);
        if (!parsed.ok) {
          return new Response(JSON.stringify({ error: parsed.error }), {
            status: parsed.status,
            headers: JSON_HEADERS,
          });
        }

        const validated = validateGhostPayload(parsed.body);
        if (!validated.ok) {
          return new Response(JSON.stringify({ error: validated.error }), {
            status: 400,
            headers: JSON_HEADERS,
          });
        }

        const g = validated.value;
        const id = `plr-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 7)}`;
        const now = Date.now();
        this.sql.exec(
          `INSERT INTO ghosts (id, callsign, core, style, peak_rank, aim_tier, aim_combo, score, wave, hue, top_shard, is_seeded, client_ip, created_at)
           VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 0, ?, ?)`,
          id, g.callsign, g.core, g.style, g.peakRank, g.aimTier, g.aimCombo, g.score, g.wave, g.hue, g.topShard, ip, now,
        );

        // Cap ghosts per known IP so a single caller cannot flood the global roster.
        if (ip !== 'unknown') {
          this.sql.exec(
            `DELETE FROM ghosts
             WHERE is_seeded = 0 AND client_ip = ?
               AND id NOT IN (
                 SELECT id FROM ghosts
                 WHERE is_seeded = 0 AND client_ip = ?
                 ORDER BY score DESC, created_at DESC
                 LIMIT ?
               )`,
            ip, ip, MAX_GHOSTS_PER_IP,
          );
        }

        // Retain top Hall-of-Fame scores plus newest remaining runs (total <= 72 human ghosts)
        // so low-score bursts cannot evict established human runs. Seeded aces stay intact.
        this.sql.exec(
          `DELETE FROM ghosts
           WHERE is_seeded = 0
             AND id NOT IN (
               SELECT id FROM (
                 SELECT id FROM ghosts
                 WHERE is_seeded = 0
                 ORDER BY score DESC, peak_rank DESC, created_at DESC, id DESC
                 LIMIT ?
               )
               UNION ALL
               SELECT id FROM (
                 SELECT id FROM ghosts
                 WHERE is_seeded = 0
                   AND id NOT IN (
                     SELECT id FROM ghosts
                     WHERE is_seeded = 0
                     ORDER BY score DESC, peak_rank DESC, created_at DESC, id DESC
                     LIMIT ?
                   )
                 ORDER BY created_at DESC, id DESC
                 LIMIT ?
               )
             )`,
          HALL_OF_FAME_SLOTS, HALL_OF_FAME_SLOTS, RECENT_GHOST_SLOTS,
        );

        const totalPlayersRow = this.sql.exec('SELECT COUNT(*) AS c FROM ghosts WHERE is_seeded = 0').one();
        return new Response(
          JSON.stringify({
            ok: true,
            id,
            callsign: g.callsign,
            humanCount: Number(totalPlayersRow?.c ?? 0),
          }),
          { status: 201, headers: JSON_HEADERS },
        );
      }

      return new Response(JSON.stringify({ error: 'method not allowed' }), {
        status: 405,
        headers: { ...JSON_HEADERS, allow: 'GET, POST, OPTIONS' },
      });
    }

    if (url.pathname === '/api/ghosts/duel') {
      if (request.method !== 'POST') {
        return new Response(JSON.stringify({ error: 'method not allowed' }), {
          status: 405,
          headers: { ...JSON_HEADERS, allow: 'POST, OPTIONS' },
        });
      }

      const rl = this.checkRateLimit('postDuel', ip, RATE_LIMITS.postDuel);
      if (!rl.allowed) {
        return new Response(JSON.stringify({ error: 'rate limited' }), {
          status: 429,
          headers: { ...JSON_HEADERS, 'retry-after': String(rl.retryAfter) },
        });
      }

      const parsed = await readJsonBody(request);
      if (!parsed.ok) {
        return new Response(JSON.stringify({ error: parsed.error }), {
          status: parsed.status,
          headers: JSON_HEADERS,
        });
      }

      const rawWins = parsed.body.wins === undefined ? 1 : parsed.body.wins;
      if (typeof rawWins !== 'number' || !Number.isInteger(rawWins) || rawWins !== 1) {
        return new Response(JSON.stringify({ error: 'invalid wins: single-match delta must be 1' }), {
          status: 400,
          headers: JSON_HEADERS,
        });
      }

      this.sql.exec(
        `INSERT INTO stats (key, val) VALUES ('duels_won', 1)
         ON CONFLICT(key) DO UPDATE SET val = val + 1`,
      );
      const row = this.sql.exec(`SELECT val FROM stats WHERE key = 'duels_won'`).toArray()[0];
      return new Response(
        JSON.stringify({ ok: true, totalDuels: Number(row?.val ?? 0) }),
        { status: 200, headers: JSON_HEADERS },
      );
    }

    return new Response(JSON.stringify({ error: 'not found' }), { status: 404, headers: JSON_HEADERS });
  }
}

export default {
  async fetch(request, env) {
    const url = new URL(request.url);
    if (url.pathname.startsWith('/api/ghosts')) {
      if (env.GHOST_ROSTER) {
        const id = env.GHOST_ROSTER.idFromName('global-prism-roster-v1');
        const stub = env.GHOST_ROSTER.get(id);
        return stub.fetch(request);
      }
      return new Response(
        JSON.stringify({ ghosts: SEEDED_ACES.map((g) => ({ ...g, isHuman: false })), humanCount: 0, totalDuels: 0 }),
        { status: 200, headers: JSON_HEADERS },
      );
    }
    if (env.ASSETS) {
      return env.ASSETS.fetch(request);
    }
    return new Response('PRISM Worker active', { status: 200 });
  },
};
