import { it } from 'node:test';
import assert from 'node:assert/strict';
import { circleStrip, RING_VERTICES } from '../web/src/ring.ts';

it('retains the original quad and closes the octagon without a seam', () => {
  const strip = circleStrip();
  const xy = i => [...strip.subarray(4*i, 4*i+2)];
  assert.deepEqual([0,1,2,3].map(xy), [[-1,-1],[1,-1],[-1,1],[1,1]]);
  for (let i = 4; i < RING_VERTICES; i++) assert.deepEqual(xy(i), xy(3));
  assert.deepEqual(strip.slice(0,8).filter((_,i)=>i%4>1), strip.slice(-8).filter((_,i)=>i%4>1));
});

it('covers every visible ring fragment at the smallest supported projected radius', () => {
  const strip = circleStrip();
  // Match CIRCLE_FRAG's distance cutoff at radius 100 and 90 raster pixels.
  const aa = Math.max(.012, Math.SQRT2 * .51 / 90);
  const spread = 16 * Math.max(aa * 1.38, (1.05 + 100*.006) / 100);
  for (let i = 0; i < RING_VERTICES - 2; i += 2) {
    const [ix,iy,ox,oy] = [2,3,6,7].map(j => strip[4*i+j]);
    const nx = strip[4*i+14], ny = strip[4*i+15];
    assert.ok(Math.hypot(ix,iy) < .96 - spread);
    assert.ok(Math.hypot((ox+nx)/2,(oy+ny)/2) > .96 + spread);
    assert.ok(Math.hypot(ox,oy) < 1.35);
  }
});
