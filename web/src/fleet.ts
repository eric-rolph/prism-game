// Each hull is a single 32-byte record in WASM. A static point pattern and
// instance divisors expand it into an entire flight in one draw call.
export const SQUAD_STRIDE = 8;
export const MAX_WING = 160;
export const MAX_SPRITES = 320_000;

export interface Flights {
  data: Float32Array;
  count: number;
  width: number;
}

export function flightVao(gl: WebGL2RenderingContext, stream: WebGLBuffer) {
  const vao = gl.createVertexArray()!;
  gl.bindVertexArray(vao);
  // Low discrepancy prefixes cover both wings even at the smallest LOD.
  // The first point is the readable leader, retained at every detail level.
  const pattern = new Float32Array(MAX_WING * 4);
  for (let i = 1; i < MAX_WING; ++i) {
    const a = i * 2.39996323;
    const d = Math.sqrt((i * .754877666) % 1);
    pattern.set([Math.cos(a) * d, Math.sin(a) * d, (i * .56984029) % 1, a], 4*i);
  }
  gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer()!);
  gl.bufferData(gl.ARRAY_BUFFER, pattern, gl.STATIC_DRAW);
  gl.enableVertexAttribArray(0);
  gl.vertexAttribPointer(0, 4, gl.FLOAT, false, 16, 0);
  gl.bindBuffer(gl.ARRAY_BUFFER, stream);
  for (let i = 1; i <= 2; ++i) {
    gl.enableVertexAttribArray(i);
    gl.vertexAttribPointer(i, 4, gl.FLOAT, false, SQUAD_STRIDE * 4, (i-1) * 16);
    gl.vertexAttribDivisor(i, 1);
  }
  gl.bindVertexArray(null);
  return vao;
}

// Scale only wing density, never simulation or threat visibility. Hysteresis
// prevents large detail changes after a single hitch or a menu transition.
export class FlightBudget {
  private scale = 1;
  private seconds = 0;
  private frames = 0;
  reset() { this.scale = 1; this.seconds = 0; this.frames = 0; }
  sample(dt: number) {
    if (dt <= 0 || dt > .15) return;
    this.frames++;
    this.seconds += dt;
    if (this.seconds < .6) return;
    const fps = this.frames / this.seconds;
    if (fps < 47) this.scale = Math.max(.125, this.scale * .75);
    else if (fps > 56) this.scale = Math.min(1, this.scale + .0625);
    this.frames = 0;
    this.seconds = 0;
  }
  width(count: number, requested: number, quality: number) {
    const cap = Math.floor(MAX_SPRITES / Math.max(1, count));
    return Math.max(1, Math.min(MAX_WING, cap, Math.ceil(requested * quality * this.scale)));
  }
}

export const FLIGHT_VERT = `#version 300 es
precision highp float;
layout(location=0) in vec4 a_slot;
layout(location=1) in vec4 a_body;   // projected center, radius, hull or -debris age
layout(location=2) in vec4 a_motion; // unit heading, status, flight time
uniform vec4 u_view; // inverse half size and shake
uniform vec2 u_lod;  // target pixels per CSS pixel, ships per squad
flat out vec4 v_tint;
flat out vec2 v_dir;
flat out float v_lead;

void main() {
  float r = a_body.z;
  float hp = a_body.w;
  float status = a_motion.z;
  vec2 dir = a_motion.xy;
  vec2 pos = a_body.xy;
  float age = a_motion.w;
  vec3 tint = vec3(1.,.105,.135);
  if (status == 1.) tint = vec3(1.,.082,.34);
  if (status == 2.) tint = vec3(1.,.205,.05);
  if (status == 3.) tint = vec3(1.,.52,.055);
  if (status == 4.) tint = vec3(.16,.72,1.);
  if (status == 5.) tint = vec3(1.,.89,.74);
  if (status == 6.) tint = vec3(1.,.14,.78);
  float roll = a_slot.z;
  float span = smoothstep(1.,65.,u_lod.y);
  float opacity = 1.;
  float size;
  v_dir = dir;
  v_lead = 0.;
  if (hp < 0.) {
    float life = 1. + hp;
    pos += a_slot.xy * r * (1. + (1. - life * life) * 3.);
    size = max(1., (2. + 2.7 * roll) * life);
    tint = mix(tint,vec3(1.,.85,.32),life * .57);
    opacity = (.78 - .43 * span) * life * life;
  } else if (gl_VertexID == 0) {
    v_lead = 1.;
    size = r * mix(2.6,1.65,span);
    tint *= 1.3 + .42 * hp;
  } else {
    // Banked, swept-back wings pulse in a travelling wave around the core.
    vec2 q = a_slot.xy;
    float flutter = sin(age * 5. + a_slot.w);
    q.x = q.x * .80 - abs(q.y) * .53;
    q.y *= 1. + .065 * flutter;
    pos += mat2(dir,vec2(-dir.y,dir.x)) * q * r;
    size = mix(3.65,1.85,span) * (.89 + .5 * roll);
    tint *= .73 + .72 * roll + .19 * flutter;
    opacity = (.97 - span * .31) * (.63 + .37 * hp);
  }
  gl_PointSize = max(1.,size * u_lod.x);
  gl_Position = vec4((pos + u_view.zw) * u_view.xy,0.,1.);
  v_tint = vec4(tint,opacity);
}`;

export const FLIGHT_FRAG = `#version 300 es
precision mediump float;
flat in vec4 v_tint;
flat in vec2 v_dir;
flat in float v_lead;
out vec4 fragColor;
void main() {
  vec2 q = gl_PointCoord * 2. - 1.;
  float r2 = dot(q,q);
  float weight = max(0.,1. - r2);
  vec3 rgb = v_tint.rgb;
  if (v_lead > .5) {
    float f = dot(q,v_dir);
    float w = abs(dot(q,vec2(-v_dir.y,v_dir.x)));
    float ridge = abs(f + w * 1.17 - .33);
    float chevron = 1. - smoothstep(.16,.36,ridge);
    float edge = 1. - smoothstep(.57,.76,w);
    float body = chevron * edge;
    float glow = weight * weight;
    rgb = rgb * (.52 + body * .77) + vec3(.86,.49,.43) * (1. - smoothstep(0.,.22,r2));
    weight = min(1., .51 * glow + body);
  }
  float a = v_tint.a * weight;
  fragColor = vec4(rgb * a, a);
}`;
