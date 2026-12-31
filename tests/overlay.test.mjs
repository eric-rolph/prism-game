import { describe, it } from 'node:test';
import assert from 'node:assert/strict';
import { OverlayRenderer } from '../web/src/overlay.ts';

// Record the actual Canvas calls without starting a renderer or GPU.
function harness() {
  const text = [];
  const ctx = {
    saves: 0, styles: 0,
    save() { this.saves++; }, restore() {}, clearRect() {}, setTransform() {},
    set font(value) { this.styles++; },
    fillText(label) { text.push([label, this.fillStyle, this.shadowBlur]); },
  };
  globalThis.window = { matchMedia: () => ({ matches: false }) };
  const overlay = new OverlayRenderer({ style: {}, getContext: () => ctx });
  overlay.resize(960, 600, 1);
  return {
    overlay, ctx, text,
    add(...entries) { overlay.ingestPopups(new Float32Array(entries.flat()), entries.length); },
    frame(dt = .016, x = 0, y = 0) {
      text.length = ctx.saves = ctx.styles = 0;
      overlay.render(dt, x, y, 0, 0, 5000, false, 0, 0, '', {});
      return text.map(([label]) => label);
    },
  };
}

describe('Floating combat labels', () => {
  it('keeps the original rounding, ordering and colors, invalidating merged totals', () => {
    const h = harness();
    h.add([0, 0, 999.4, 0], [0, 0, 999.6, 1], [0, 0, 12.5, 2], [0, 0, 999.9, 3], [0, 0, 4200, 3]);
    const labels = ['999', '1.0K', '+13', 'BREAK!', '4.2K!'];
    assert.deepEqual(h.frame(), labels);
    assert.deepEqual(h.text.map(row => row[1]), ['#dcf8ff', '#ffe26a', '#72ffbe', '#fff2c2', '#fff2c2']);
    assert.deepEqual(h.text.map(row => row[2]), [5, 10, 10, 10, 10]);
    h.add([1, 1, 201, 0]);
    assert.deepEqual(h.frame(), ['1.2K', ...labels.slice(1)]);
    assert.deepEqual(h.frame(.8), labels.slice(3));
    assert.deepEqual(h.frame(.4), []);
  });

  it('skips distant labels but preserves edge glows and re-entry until expiry', () => {
    const h = harness();
    h.add([488, 0, 1, 0], [890, 0, 2, 0], [0, -294, 3, 0], [0, -710, 4, 0]);
    assert.deepEqual(h.frame(), ['1', '3']);
    assert.deepEqual(h.frame(.016, 1100), ['2']);
    assert.deepEqual(h.frame(.016, 0, -720), ['4']);
    assert.deepEqual(h.frame(.7), []);
  });

  it('keeps the newest 68 hits in order with one canvas save and one style per run', () => {
    const h = harness();
    h.add(...Array.from({ length: 80 }, (_, i) => [0, 0, (i + 10) * 1000, 3]));
    const expected = Array.from({ length: 68 }, (_, i) => `${i + 22}.0K!`);
    assert.deepEqual(h.frame(), expected);
    assert.equal(h.ctx.saves, 1);
    assert.equal(h.ctx.styles, 1);
    h.overlay.resize(1200, 720, 2);
    assert.deepEqual(h.frame(), expected);
    assert.deepEqual(h.frame(1.2), []);
    h.add([0, 0, 3.1, 2]);
    assert.deepEqual(h.frame(), ['+3']);
  });

  it('recycles expired slots without clobbering longer-lived numbers', () => {
    const h = harness();
    h.add([0, 0, 44, 0], [0, 0, 90, 3], [0, 0, 999, 1]);
    assert.deepEqual(h.frame(.65), ['BREAK!', '999']);
    h.add([0, 0, 8, 2]);
    assert.deepEqual(h.frame(), ['BREAK!', '999', '+8']);
    h.overlay.setEnabled(false);
    h.overlay.setEnabled(true);
    assert.deepEqual(h.frame(), []);
  });
});

it('keeps the multikill counter clear of touch buttons on tall and short screens', () => {
  const centers = [];
  const ctx = new Proxy({
    translate(x, y) { centers.push([x,y]); },
    measureText: () => ({width: 95}),
    createLinearGradient: () => ({addColorStop(){}}),
  }, { get: (o,key) => o[key] ?? (()=>{}) });
  globalThis.window = { matchMedia: () => ({matches:false}) };
  const overlay = new OverlayRenderer({style:{},getContext:()=>ctx});
  overlay.tallyKills(55, .016, true);
  for (const [w,h] of [[320,568],[390,844],[844,390]]) {
    overlay.resize(w,h,1);
    overlay.drawBurst({touch:true});
    const [x,y] = centers.at(-1);
    assert.ok(x + 80 < w - 150 || y < h - 200, 'leave room for both rows of controls');
    assert.ok(y > h / 2 + 95, 'stay below the wingmate');
  }
});
