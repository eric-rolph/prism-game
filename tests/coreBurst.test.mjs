import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createBurstHud, PARRY, burstStats } from '../web/src/coreBurst.ts';
import { finishMedals, paintMedals } from '../web/src/medals.ts';

test('medals use per-core single-run bests, persist beyond the leaderboard and only unlock once', () => {
  const storage = new Map();
  Object.defineProperty(globalThis, 'localStorage', { configurable: true, value: {
    getItem: key => storage.get(key), setItem: (key, value) => storage.set(key, value),
  } });
  const grid = { children: Array.from({length:4}, () => ({dataset:{},setAttribute(){}})) };
  const panel = {};
  function refresh() { paintMedals(grid, ['A','B','C','D'], panel); }
  assert.match(finishMedals(0, 4, 2, false), /Next medal/);
  finishMedals(0, 1, 1, false);
  finishMedals(0, 0, 0, true);
  refresh();
  assert.match(panel.innerHTML, /0\/12/);
  assert.equal(finishMedals(0, 5, 3, false), '◆ 5 casts · 3 parries');
  assert.equal(finishMedals(0, 9, 7, false), 'Next medal · Win with a parry');
  assert.equal(finishMedals(0, 1, 1, true), '◆ Win with a parry');
  finishMedals(3, 1, 3, false);
  refresh();
  assert.match(panel.innerHTML, /4\/12/);
  assert.deepEqual(grid.children.map(b => b.dataset.medals), ['◆◆◆','','','◆']);
  assert.match(panel.innerHTML, / 9<\/td>/);
  for (const bad of ['{', '[{"casts":"<script>","parries":-3,"counterWin":1}]']) {
    storage.set('prism.coreMedals.v1', bad);
    refresh();
    assert.match(panel.innerHTML, /0\/12/);
    assert.doesNotMatch(panel.innerHTML, /script/);
  }
  globalThis.localStorage.setItem = () => { throw Error('blocked'); };
  assert.match(finishMedals(1, 1, 0, false), /unavailable/);
  delete globalThis.localStorage;
});

test('burst meter handles last tenth, pad, touch, parry cues, and restart', () => {
  const parts = { strong:{}, span:{}, kbd:{}, i:{style:{}} };
  const classes = {};
  const meter = { style:{setProperty(){}}, querySelector: tag => parts[tag],
    classList:{toggle: (key, enabled) => classes[key] = enabled} };
  const cue = {};
  globalThis.document = {getElementById: id => id === 'core-power' ? meter : cue};
  let time = 0, cd = 0, active = 0;
  const game = { timer: () => time, burst_active: () => active, burst_cooldown: () => cd,
    burst_casts: () => 1, parries: () => 1 };
  const hud = createBurstHud();
  hud.reset(2, 'red');
  assert.equal(hud.update(game, 0, false, false), 1);
  assert.equal(parts.kbd.textContent, 'E');
  assert.equal(parts.strong.textContent, 'Starburst');
  active = .02; cd = 9;
  assert.equal(hud.update(game, 0, false, true), .25);
  assert.equal(parts.kbd.textContent, 'Y');
  assert.equal(parts.span.textContent, '0.1s');
  assert.deepEqual(classes, {active:true, ready:false});
  active = 0; cd = 3;
  assert.equal(hud.update(game, PARRY, true, false), .75);
  assert.equal(parts.kbd.textContent, '');
  assert.equal(cue.hidden, false);
  time = 1;
  hud.update(game, 0, true, false);
  assert.equal(cue.hidden, true);
  cd = 0;
  hud.update(game, PARRY, false, false);
  assert.match(cue.textContent, /ready/);
  hud.reset(0, 'blue');
  assert.equal(cue.hidden, true);
  assert.equal(burstStats(game), '1 cast · 1 parry');
  delete globalThis.document;
});
