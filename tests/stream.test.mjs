import { it } from 'node:test';
import assert from 'node:assert/strict';
import { streamView } from '../web/src/stream.ts';

it('reuses stream views across count changes and rebinds after relocation or memory growth', () => {
  const memory = new WebAssembly.Memory({initial: 1});
  const first = streamView(new Float32Array(0), memory, 128, 210);
  assert.equal(streamView(first, memory, 128, 0), first);
  assert.equal(streamView(first, memory, 128, 310), first);
  const larger = streamView(first, memory, 128, 520);
  assert.ok(larger.length >= 520);
  const moved = streamView(larger, memory, 256, 512);
  assert.equal(moved.byteOffset, 256);
  moved[3] = 1234;
  memory.grow(1);
  const grown = streamView(moved, memory, 256, 512);
  assert.equal(grown.buffer, memory.buffer);
  assert.equal(grown[3], 1234);
});

it('limits unused capacity near the end of memory and rejects an invalid active length', () => {
  const memory = new WebAssembly.Memory({initial: 1});
  const offset = memory.buffer.byteLength - 16;
  const view = streamView(new Float32Array(0), memory, offset, 3);
  assert.equal(view.length, 4);
  assert.throws(() => streamView(view, memory, offset, 5), RangeError);
});
