// The same instanced strip serves ordinary quads (xy) and large rings (zw).
// Repeating the last corner degenerates the extra triangles on other shapes.
// This preserves the order of translucent primitives in one draw.
export const RING_VERTICES = 18;

export function circleStrip(): Float32Array {
  const vertices = new Float32Array(RING_VERTICES * 4);
  for (let i = 0; i < RING_VERTICES; i++) {
    const corner = Math.min(i, 3);
    const angle = ((i >> 1) % 8) * Math.PI / 4;
    // Above the shader thresholds, the visible rim spans at most 0.695
    // to 1.225 radii. The outer octagon's closest point is 1.34*cos(π/8).
    const radius = i % 2 ? 1.34 : .68;
    vertices[4*i] = corner & 1 ? 1 : -1;
    vertices[4*i+1] = corner & 2 ? 1 : -1;
    vertices[4*i+2] = Math.cos(angle) * radius;
    vertices[4*i+3] = Math.sin(angle) * radius;
  }
  return vertices;
}
