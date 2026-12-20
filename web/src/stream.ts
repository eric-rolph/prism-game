// Rust Vec lengths change with every blast. Retain a view with some slack
// until the Vec moves or WASM grows. Callers read only the active prefix.
export function streamView(view: Float32Array, memory: WebAssembly.Memory, ptr: number, floats: number) {
  const buffer = memory.buffer;
  if (view.buffer === buffer && view.byteOffset === ptr && view.length >= floats) return view;
  const remaining = (buffer.byteLength - ptr) / Float32Array.BYTES_PER_ELEMENT;
  const capacity = Math.max(floats, Math.min(remaining, Math.max(floats * 2, 128)));
  return new Float32Array(buffer, ptr, capacity);
}
