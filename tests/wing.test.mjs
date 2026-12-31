import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createWingHud, wingHelp, wingStats } from '../web/src/wing.ts';

function harness() {
  const style = { setProperty() {} };
  const voice = { style };
  const parts = { kbd:{}, strong:{}, span:{}, i:{style:{}}, path:{setAttribute(){}} };
  const marks = Array.from({length:3}, () => ({classList:{toggle(_, on){this.on = on;}}}));
  const button = { querySelectorAll:()=>marks, style, setAttribute(){}, blur(){}, querySelector:key=>parts[key] };
  globalThis.document = { getElementById:id=>id === 'wing' ? button : voice };
  const state = {marks:0,triad:0,triads:0,role:0, level:1, charge:0, shots:0, shield_cd:0, blocked:0, repaired:0, gathered:0, vacuum:0};
  let time = 0, casts = 0;
  const g = {timer:()=>time, burst_casts:()=>casts};
  for (const key in state) g['wing_' + key] = () => state[key];
  const hud = createWingHud(() => { state.role = (state.role + 1) % 3; });
  hud.reset();
  const frame = (dt = 0, burst = false, touch = false, pad = false) => {
    time += dt;
    if (burst) casts++;
    return hud.update(g, touch, pad);
  };
  return { state, g, marks, hud, frame, voice, button, ...parts };
}

test('Kite shows the active role, recharge, block and real amount repaired', () => {
  const { state, g, frame, button, kbd, strong, span, voice, hud } = harness();
  frame();
  assert.equal(kbd.textContent, 'C');
  assert.equal(strong.textContent, 'Strike I');
  assert.equal(span.textContent, '0/24');
  button.onclick();
  frame(.1, false, false, true);
  assert.equal(kbd.textContent, 'X');
  assert.equal(span.textContent, 'Ready');
  assert.match(voice.textContent, /GUARD/);
  state.blocked = 9;
  state.shield_cd = 5.1;
  frame(.1);
  assert.equal(span.textContent, '6s');
  assert.equal(voice.textContent, 'BLOCKED · 9');
  assert.ok(hud.block > .95);
  state.repaired = 4;
  frame(.1, true);
  assert.equal(voice.textContent, '+4 HULL');
  frame(2);
  assert.ok(voice.hidden);
  assert.match(wingHelp(g, false, true), /Press X/);
  assert.match(wingStats(g), /9 blocked · 4 repaired/);
});

test('Triad lights one diamond per role and cues the formation only once', () => {
  const { state, frame, marks, voice, span, g } = harness();
  frame();
  state.marks = 1;
  frame(.1,true);
  state.role = 2;
  state.marks = 5;
  frame(12,true);
  assert.deepEqual(marks.map(m => m.classList.on), [true,false,true]);
  assert.match(wingHelp(g, true, false), /Cast in Guard to activate/);
  state.role = 1;
  state.marks = 0;
  state.triad = 8;
  assert.equal(frame(12,true),true);
  assert.equal(voice.textContent,'TRIAD · ALL WINGS');
  assert.equal(span.textContent,'3× 8s');
  assert.deepEqual(marks.map(m => m.classList.on), [false,false,false]);
  assert.equal(frame(.1),false);
});

test('charge rolls over at each tier and switching does not hide an active vacuum', () => {
  const { state, frame, button, kbd, i, strong, span, voice, hud } = harness();
  frame();
  button.onclick();
  button.onclick();
  state.charge = 24;
  state.level = 2;
  frame(.2, false, true);
  assert.equal(kbd.textContent, '');
  assert.equal(i.style.transform, 'scaleX(0)');
  assert.equal(strong.textContent, 'Gather II');
  state.vacuum = 2;
  frame(.1, true, true);
  assert.equal(voice.textContent, 'GEM VACUUM');
  button.onclick();
  frame(.1);
  assert.equal(span.textContent, 'Pull 2s');
  state.vacuum = 0;
  state.charge = 120;
  state.level = 3;
  frame(3);
  assert.equal(span.textContent, 'Max');
  assert.equal(i.style.transform, 'scaleX(1)');
  hud.reset();
  assert.ok(voice.hidden);
});
