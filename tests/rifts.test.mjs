import { test } from 'node:test';
import assert from 'node:assert/strict';
import { RiftOverlay, RIFT_OPEN, RIFT_TOUCH, RIFT_STAR, RIFT_BURST, RIFT_GOLD } from '../web/src/rifts.ts';

function harness() {
  const markers = [];
  const guide = { classList: { toggle() {} } };
  const progress = { append: marker => markers.push(marker) };
  globalThis.document = {
    createElement: () => ({ className: '' }),
    getElementById: id => id === 'rift-guide' ? guide : progress,
  };
  const overlay = new RiftOverlay();
  const game = {
    wave: () => 0, timer: () => 3, rift_radius: () => 30, rift_time_left: () => 6,
    shake_x: () => 0, shake_y: () => 0, rift_x: i => 60 + i * 90, rift_y: () => 180,
    hp: () => 97.6, max_hp: () => 100, rush_links: () => 0, rush_gold_links: () => 0,
    rift_gold_bonus: () => 250, rift_gold_left: () => 2.5, helios_left: () => 0,
    rift_charged: () => false, rift_step: () => 2,
  };
  const labels = [];
  const ctx = new Proxy({ fillText: text => labels.push(text) }, {
    get: (o, key) => o[key] ?? (() => {}),
  });
  const frame = bits => {
    overlay.update(game, bits, false, false);
    labels.length = 0;
    overlay.draw(ctx, 520, 400);
    return labels;
  };
  return { game, markers, guide, frame, overlay };
}

test('the fork shows missing hull, hides repair when full and falls back after expiry', () => {
  const { game, frame, guide } = harness();
  assert.ok(frame(RIFT_TOUCH).includes('+2 HP'));
  assert.match(guide.textContent, /Helios/);
  game.hp = () => 100;
  assert.ok(!frame(0).some(label => label.endsWith('HP')));
  game.rift_gold_left = () => 0;
  assert.ok(!frame(0).includes('+250'));
  assert.match(guide.textContent, /Shockwave/);
});

test('gold finish reports the earned bonus even after the next prize increases', () => {
  const { game, frame, guide, markers, overlay } = harness();
  frame(RIFT_OPEN);
  game.rift_charged = () => true;
  frame(RIFT_STAR);
  assert.match(guide.textContent, /Gate 3 for Helios/);
  game.rift_step = () => -1;
  game.rift_gold_bonus = () => 300;
  game.rush_gold_links = () => 1;
  game.helios_left = () => 6;
  frame(RIFT_BURST | RIFT_GOLD);
  assert.match(guide.textContent, /\+750/);
  assert.equal(markers[0].className, 'gold');
  overlay.reset();
  assert.equal(markers[0].className, '');
});
