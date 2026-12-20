// GLSL 300 ES shaders for Prism's optical WebGL2 pipeline:
//   1. Cached nebula noise + parallax starfield + anti-aliased spherical grid
//   2. Instanced faceted geometric SDF shapes (orbs, diamonds, crystal hexes, chevrons, hollow wave rings, spinning prism, stars)
//   3. Instanced optical plasma beams with spectral fringe, traveling pulses, and impact flares
//   4. 4-level Dual Kawase HDR bloom pyramid (soft-knee prefilter + 5-tap down + 8-tap tent up)
//   5. Optical tone mapping + temporal persistence + dynamic combat flashes & low-HP vignette

// ─── 1. SDF Faceted Geometry (Circles, Crystals, Rings, Prisms, Stars) ───

export const CIRCLE_VERT = `#version 300 es
precision highp float;

layout(location = 0) in vec2  a_quad;
layout(location = 1) in vec2  a_center;
layout(location = 2) in float a_radius;
layout(location = 3) in vec4  a_color;
layout(location = 4) in float a_glow;
layout(location = 5) in float a_shape;

uniform vec2  u_resolution;
uniform vec2  u_camera;
uniform vec2  u_shake;
uniform float u_arena_radius;

out vec2  v_uv;
out vec4  v_color;
out float v_glow;
out float v_shape;
out vec2  v_forward;
out float v_radius;

vec2 projectGlobe(vec2 rel) {
  float d = length(rel);
  float theta = d / max(u_arena_radius, 1.0);
  if (theta < 0.0001) return rel;
  return rel * (sin(theta) / theta);
}

void main() {
  vec2 rel = a_center - u_camera;
  float dist = length(rel);
  float horizon = u_arena_radius * 1.5707963;
  if (dist > horizon) {
    gl_Position = vec4(2.0, 2.0, 0.0, 1.0);
    return;
  }

  vec2 proj = projectGlobe(rel);
  float theta = dist / max(u_arena_radius, 1.0);
  float foreshorten = max(cos(theta), 0.14);

  // Rings need minimal extra padding; soft/glowing shapes get wider halo headroom.
  float pad = (a_shape > 3.5 && a_shape < 4.5) ? 1.35 : 2.0;
  float scaledR = a_radius * pad * sqrt(foreshorten);

  vec2 world = proj + a_quad * scaledR;
  vec2 ndc = (world + u_shake) / (u_resolution * 0.5);
  ndc.y = -ndc.y;
  gl_Position = vec4(ndc, 0.0, 1.0);

  v_uv     = a_quad * pad;
  v_color  = a_color;
  v_glow   = a_glow;
  v_shape  = a_shape;
  v_forward = dist > 0.0001 ? -rel / dist : vec2(0.0, -1.0);
  v_radius = a_radius;
}
`;

export const CIRCLE_FRAG = `#version 300 es
precision highp float;

in vec2  v_uv;
in vec4  v_color;
in float v_glow;
in float v_shape;
in vec2  v_forward;
in float v_radius;

uniform float u_time;
uniform int u_core;

out vec4 fragColor;

mat2 rot2(float a) {
  float s = sin(a), c = cos(a);
  return mat2(c, -s, s, c);
}

// Inigo Quilez exact 2D SDFs.
float sdHexagon(vec2 p, float r) {
  const vec3 k = vec3(-0.866025404, 0.5, 0.577350269);
  p = abs(p);
  p -= 2.0 * min(dot(k.xy, p), 0.0) * k.xy;
  p -= vec2(clamp(p.x, -k.z * r, k.z * r), r);
  return length(p) * sign(p.y);
}

float sdDiamond(vec2 p, float r) {
  vec2 q = abs(p);
  return (q.x * 1.18 + q.y * 0.88 - r) * 0.72;
}

float sdTriangle(vec2 p, float r) {
  const float k = 1.732050808;
  p.x = abs(p.x) - r;
  p.y = p.y + r / k;
  if (p.x + k * p.y > 0.0) p = vec2(p.x - k * p.y, -k * p.x - p.y) * 0.5;
  p.x -= clamp(p.x, -2.0 * r, 0.0);
  return -length(p) * sign(p.y);
}

vec3 spectrum(float t) {
  return 0.52 + 0.48 * cos(6.2831853 * (t + vec3(0.0, 0.33, 0.67)));
}

// Small, stationary cuts in the player lens echo the loadout selector.
// Core indices follow PrismCore in src/entities.rs.
float coreCut(vec2 p) {
  vec2 q = abs(p);
  if (u_core == 0) {
    float scope = abs(length(p) - 0.49) - 0.044;
    float axis = min(q.x, q.y);
    float tick = max(axis - 0.041, abs(max(q.x, q.y) - 0.53) - 0.144);
    return min(sdDiamond(p, 0.30), min(tick, max(scope, 0.108 - axis)));
  }
  if (u_core == 1) {
    vec2 blade = rot2(-0.785398) * p;
    float point = abs(blade.x + 0.21) * 0.25 + abs(blade.y) - 0.22;
    float shard = abs(blade.x + 0.22) * 0.26 + abs(abs(blade.y) - 0.40) - 0.072;
    return min(max(point, -0.39 - blade.x), min(shard, sdDiamond(blade + vec2(0.57, 0.0), 0.13)));
  }
  if (u_core == 2) {
    float star = (max(q.x, q.y) + 2.40 * min(q.x, q.y) - 0.64) * 0.4;
    return min(star, sdDiamond(q - 0.35, 0.084));
  }
  vec2 node = vec2(q.x, p.y);
  float relay = min(length(p + vec2(0.0, 0.61)), length(node - vec2(0.53, 0.31))) - 0.14;
  float links = abs(sdTriangle(vec2(p.x, -p.y), 0.53)) - 0.042;
  return min(relay, min(links, sdDiamond(p, 0.165)));
}

vec3 coreColor() {
  if (u_core == 0) return vec3(0.19, 0.86, 1.0);
  if (u_core == 1) return vec3(0.55, 0.31, 1.0);
  if (u_core == 2) return vec3(1.0, 0.48, 0.11);
  return vec3(1.0, 0.19, 0.45);
}

// Velocity-independent orientation comes from the camera-relative bearing.
// Hashed world coordinates would jitter every frame as enemies move.
void main() {
  int shape = int(v_shape + 0.5);
  float d = length(v_uv);
  float aa = max(0.012, length(vec2(dFdx(v_uv.x), dFdy(v_uv.y))) * 0.51);
  vec3 tint = v_color.rgb * v_color.rgb;
  float glow = min(v_glow, 4.0);
  float mask = 0.0;
  vec3 emission = vec3(0.0);

  if (shape == 0) {
    // Particles and soft ambient light don't occlude the playfield.
    float dotMask = (1.0 - smoothstep(0.42 - aa, 0.56 + aa, d)) * smoothstep(0.42, 0.8, v_color.a);
    float aura = exp(-d * d * 3.6) * (0.38 + glow * 0.25);
    if (v_glow == 0.0) {
      // The jump shadow has zero glow, so let it darken the surface.
      mask = min(1.0, aura + dotMask);
      emission = tint * mask;
    } else {
      emission = tint * (dotMask + aura) + dotMask * 0.24;
    }
  } else if (shape == 4) {
    // Measure rings in screen pixels so giant threat waves stay thin and clear.
    float width = clamp(1.05 + v_radius * 0.006, 1.0, 2.8);
    float offset = (d - 0.96) / max(aa * 1.38, width / max(v_radius, 1.0));
    float rim = exp(-offset * offset);
    float refraction = exp(-abs(offset + 1.45) * 1.65);
    float halo = exp(-abs(offset) * 0.41) * (1.0 - smoothstep(1.15, 1.34, d));
    float glint = 0.5 + 0.5 * sin(atan(v_uv.y, v_uv.x + 1e-8) * 3.0 + u_time * 1.65);
    emission = tint * (rim * (0.78 + 0.37 * glow) + halo * 0.125);
    emission += vec3(0.18, 0.22, 0.26) * rim * glint;
    emission += mix(tint, tint.brg, 0.35) * refraction * glint * 0.24;
  } else {
    // Premultiplied faceted solids mask the light behind them. A laser passing
    // behind a drone never erases it, even in a screenful of overlapping beams.
    float sd;
    vec3 body;
    vec3 edge = tint;
    if (shape == 1) {
      // Keep emerald pickups almost upright, with four asymmetric cut faces.
      vec2 p = rot2(0.17 * sin(u_time * 2.5)) * v_uv;
      sd = sdDiamond(p, 0.99);
      float shine = 0.5 + 0.5 * sin(u_time * 3.8 + p.y * 3.5);
      float face = mix(0.09, 0.82, step(0.0, p.x * p.y));
      body = tint * (face + 0.19 * shine + 0.2 * step(p.x, 0.0));
      body += vec3(0.33) * step(abs(p.x) + abs(p.y + 0.68), 0.22);
      edge = mix(tint, vec3(1.0), 0.14 + 0.23 * shine);
    } else if (shape == 2) {
      // Hexagonal cut with steep outer bevel and recessed inset.
      vec2 p = rot2(u_time * 0.47) * v_uv;
      sd = sdHexagon(p, 0.83);
      float angle = atan(p.y, p.x + 1e-8);
      float sector = floor(angle * 0.95493);
      float facet = 0.5 + 0.5 * cos(sector * 1.0472 + u_time * 0.82);
      float cut = smoothstep(-0.23 - aa, -0.23 + aa, sd);
      float seam = exp(-abs(sd + 0.26) * 44.0);
      float accent = step(0.0, sin(angle * 6.0));
      body = tint * (mix(0.065 + 0.10 * accent, 0.20 + facet * 0.72, cut) + seam * 0.61);
      body += vec3(0.17, 0.18, 0.23) * cut * facet * facet * facet;
      body += mix(tint, vec3(1.0), 0.45) * exp(-d * d * 115.0) * step(3.0, glow);
      edge = mix(tint, vec3(1.0), 0.07 + 0.49 * facet);
    } else if (shape == 3) {
      // The notch and bright nose identify which way each attacker is facing.
      vec2 p = vec2(dot(v_uv, vec2(-v_forward.y, v_forward.x)), dot(v_uv, v_forward));
      sd = max(sdTriangle(p, 0.95), -p.y - 0.24 - abs(p.x) * 0.52);
      float ridge = exp(-abs(p.x) * 22.0);
      float face = mix(0.21, 0.9, step(0.0, p.x));
      body = tint * tint * (face + ridge * 0.65) + tint * 0.16;
      edge = mix(tint, vec3(1.0), 0.05 + smoothstep(0.32, 1.0, p.y) * 0.64);
    } else if (shape == 7) {
      // A six-facet rotating iris around a bright core-specific insignia.
      vec2 p = rot2(u_time * 0.64) * v_uv;
      sd = sdHexagon(p, 0.98);
      float angle = atan(p.y, p.x + 1e-8);
      float sector = floor(angle * 0.95493);
      float halfFace = step(0.0, sin(angle * 6.0));
      float shine = 0.5 + 0.5 * cos(u_time * 1.7 + sector * 1.0472);
      tint = coreColor();
      vec3 spectral = spectrum(sector / 6.0 - u_time * 0.11);
      vec3 glass = mix(tint, spectral * spectral, 0.45) * (0.4 + 0.66 * halfFace);
      body = glass * (0.45 + shine);
      body += vec3(0.46) * shine * shine * halfFace;
      float lens = 1.0 - smoothstep(0.76 - aa, 0.76 + aa, d);
      float cut = coreCut(v_uv);
      float hot = 1.0 - smoothstep(-aa, aa, cut);
      vec3 face = tint * (0.036 + 0.09 * exp(-abs(cut) * 8.0));
      body = mix(body, face, lens) + hot * mix(tint, vec3(1.0), 0.82) * 2.20;
      edge = mix(tint, vec3(1.0), 0.23 + shine * 0.69);
      glow += 1.1;
    } else if (shape == 5) {
      // Triangular lens nested in a hexagonal crystal. Rotate the external
      // facets against a stable central silhouette so it stays easy to track.
      vec2 p = rot2(u_time * 0.64) * v_uv;
      sd = sdHexagon(p, 0.89);
      float angle = atan(p.y, p.x + 1e-8);
      float sector = floor(angle * 0.95493);
      float halfFace = step(0.0, sin(angle * 6.0));
      float shine = 0.5 + 0.5 * cos(u_time * 1.7 + sector * 1.0472);
      float prism = sdTriangle(vec2(v_uv.x, -v_uv.y), 0.56);
      float lens = 1.0 - smoothstep(-aa, aa, prism);
      float trim = exp(-abs(prism) / max(0.018, aa * 0.75));
      body = tint * (0.10 + 0.48 * halfFace) * (0.64 + shine);
      body += vec3(0.18, 0.40, 0.78) * shine * shine * halfFace;
      body = mix(body, tint * (0.14 + 0.45 * step(0.0, v_uv.x)), lens);
      body += (tint + vec3(0.83)) * trim * 1.35;
      body += vec3(1.25) * exp(-d * d * 58.0);
      edge = mix(tint, vec3(1.0), 0.34 + shine * 0.58);
    } else {
      // Eight distinct points cut from alternating long and short blades.
      vec2 p = rot2(u_time * 0.94) * v_uv;
      float a = atan(p.y, p.x + 1e-8);
      float sector = floor(a * 1.27324 + 0.5);
      vec2 blade = rot2(sector * 0.785398) * p;
      float tip = 0.94 + 0.12 * cos(sector * 3.14159);
      // Both blade lengths meet at the same valley, without a radial seam.
      float slope = (tip - 0.454) / 0.188;
      sd = (blade.x + slope * abs(blade.y) - tip) * inversesqrt(1.0 + slope * slope);
      float glint = 0.5 + 0.5 * sin(sector * 0.785398 + u_time * 1.5);
      body = tint * (0.20 + step(0.0, blade.y) * 0.67 + glint * 0.12);
      body = mix(tint * 0.09, body, smoothstep(0.29, 0.33, d));
      body += tint * exp(-abs(d - 0.32) * 34.0);
      body += vec3(0.96, 0.84, 0.58) * exp(-d * d * 112.0);
      edge = mix(tint, vec3(1.0), 0.07 + glint * 0.42);
    }
    mask = 1.0 - smoothstep(-aa, aa, sd);
    float bevel = exp(-abs(sd) / max(aa * 0.85, 0.019));
    float halo = exp(-max(sd, 0.0) * 5.2) * (1.0 - mask) * (1.0 - smoothstep(1.36, 1.98, d));
    emission = body * mask + edge * bevel * (0.93 + glow * 0.28);
    emission += tint * halo * (0.12 + glow * 0.086);
  }

  fragColor = vec4(emission, mask) * v_color.a;
}
`;

// ─── 2. Optical Plasma Beams (SDF Capsules with Spectral Fringe & Tip Flares) ───

export const BEAM_VERT = `#version 300 es
precision highp float;

layout(location = 0) in vec2  a_quad;
layout(location = 1) in vec2  a_p0;
layout(location = 2) in vec2  a_p1;
layout(location = 3) in float a_thickness;
layout(location = 4) in vec4  a_color;
layout(location = 5) in float a_glow;

uniform vec2  u_resolution;
uniform vec2  u_camera;
uniform vec2  u_shake;
uniform float u_arena_radius;

out vec2  v_uv;
out float v_len;
out float v_thickness;
out vec4  v_color;
out float v_glow;
out float v_pad;

vec2 projectGlobe(vec2 rel) {
  float d = length(rel);
  float theta = d / max(u_arena_radius, 1.0);
  if (theta < 0.0001) return rel;
  return rel * (sin(theta) / theta);
}

void main() {
  vec2 r0 = a_p0 - u_camera;
  vec2 r1 = a_p1 - u_camera;
  float horizon = u_arena_radius * 1.5707963;
  if (length(r0) > horizon && length(r1) > horizon) {
    gl_Position = vec4(2.0, 2.0, 0.0, 1.0);
    return;
  }

  vec2 p0 = projectGlobe(r0);
  vec2 p1 = projectGlobe(r1);
  vec2 delta = p1 - p0;
  float len = length(delta);
  vec2 dir = len > 0.0001 ? delta / len : vec2(1.0, 0.0);
  vec2 perp = vec2(-dir.y, dir.x);

  float pad = a_thickness * 2.75 + 9.0;
  float along = (a_quad.x * 0.5 + 0.5) * len + a_quad.x * pad;
  float side  = a_quad.y * pad;

  vec2 world = p0 + dir * along + perp * side;
  vec2 ndc = (world + u_shake) / (u_resolution * 0.5);
  ndc.y = -ndc.y;
  gl_Position = vec4(ndc, 0.0, 1.0);

  v_uv            = vec2(along, side);
  v_len           = len;
  v_thickness     = a_thickness;
  v_color         = a_color;
  v_glow          = a_glow;
  v_pad           = pad;
}
`;

export const BEAM_FRAG = `#version 300 es
precision highp float;

in vec2  v_uv;
in float v_len;
in float v_thickness;
in vec4  v_color;
in float v_glow;
in float v_pad;

uniform float u_time;
uniform float u_beam_density; // auto-attenuates per-beam energy when 100s of beams overlap

out vec4 fragColor;

// Always cover the physical segment, including the first frame of warning
// sights. A moving pulse conveys direction without hiding part of the beam.
void main() {
  vec2 q = v_uv - vec2(clamp(v_uv.x, 0.0, v_len), 0.0);
  float dist = length(q);
  if (dist >= v_pad) discard;
  float r = max(v_thickness * 0.5, 0.52);
  float feather = 1.0 - smoothstep(v_pad * 0.61, v_pad, dist);
  float center = 1.0 - smoothstep(0.0, max(1.08, 0.52 * r + 0.42), dist);
  float strength = min(v_glow * 0.38, 1.0);
  float rim = exp(-abs(dist - r * 0.72) / (0.31 + 0.13 * r));
  float haze = exp(-dist / (1.10 + 0.82 * r));
  vec2 tip = v_uv - vec2(v_len, 0.0);
  float flare = exp(-dot(tip, tip) / (2.0 + r * r * 1.4));
  float pulse = max(0.0, cos(v_uv.x * 0.043 - u_time * 19.0));
  pulse *= pulse;
  pulse *= pulse;

  vec3 tint = v_color.rgb * v_color.rgb;
  vec3 fringe = v_uv.y > 0.0 ? vec3(0.85, 0.13, 0.68) : vec3(0.12, 0.35, 1.0);
  vec3 outline = mix(tint, fringe, 0.31 * strength);
  vec3 light = mix(tint, vec3(1.0), 0.25 * strength) * center * (0.98 + 0.35 * pulse);
  light += outline * rim * (0.21 + 0.22 * strength);
  light += tint * tint * (0.35 + 0.12 * pulse) * haze * strength;
  light += mix(tint, vec3(1.0), 0.33) * flare * strength;
  // Only attenuate the wider light spill twice. Dense builds retain their
  // fine filaments while the dark spaces between beams remain open.
  float density = mix(u_beam_density, 1.0, center);
  fragColor = vec4(light * (density * u_beam_density * v_color.a * feather), 0.0);
}
`;

// ─── 3. Nebula atlas & spherical playfield ───────────────────────────

// Bake the expensive parts of the sky once. All noise is periodic so the
// camera can move continuously through the field, including over the poles.
export const NEBULA_FRAG = `#version 300 es
precision highp float;

in vec2 v_uv;
out vec4 fragColor;

float hash21(vec2 p) {
  vec3 h = fract(p.xyx * vec3(0.1031, 0.1030, 0.0973));
  h += dot(h, h.yzx + 33.33);
  return fract((h.x + h.y) * h.z);
}

float noise(vec2 uv, float scale) {
  vec2 p = uv * scale;
  vec2 i = floor(p);
  vec2 f = fract(p);
  f = f * f * (3.0 - 2.0 * f);
  vec2 a = mod(i, scale);
  vec2 b = mod(i + 1.0, scale);
  return mix(mix(hash21(a), hash21(vec2(b.x, a.y)), f.x),
             mix(hash21(vec2(a.x, b.y)), hash21(b), f.x), f.y);
}

float fbm(vec2 p, float scale) {
  float f = 0.0;
  float weight = 0.426;
  for (int i = 0; i < 6; i++) {
    f += weight * noise(p, scale);
    p = vec2(p.y, -p.x) + vec2(0.23, 0.81);
    scale *= 2.0;
    weight *= 0.59;
  }
  return f;
}

void main() {
  vec2 p = v_uv;
  vec2 curl = vec2(fbm(p, 4.0), fbm(p + 0.35, 5.0)) - 0.5;
  p += 0.23 * curl;
  float dust = fbm(p, 13.0);
  float smoke = fbm(p + dust * vec2(-0.08, 0.04), 7.0);
  float filament = abs(smoke - 0.48);
  float spark = hash21(gl_FragCoord.xy);
  fragColor = vec4(dust, smoke, exp(-filament * 21.0), spark);
}
`;

export const GRID_FRAG = `#version 300 es
precision highp float;

in vec2 v_uv;

uniform vec2 u_resolution;
uniform sampler2D u_nebula;
uniform float u_dither;
uniform vec2 u_drift;
uniform vec3 u_cam_normal;
uniform vec3 u_cam_east;
uniform vec3 u_cam_north;
uniform vec2 u_shake;
uniform float u_arena_radius;
uniform float u_time;
uniform float u_intensity;
uniform float u_boss_mood;

out vec4 fragColor;

// One jittered star per cell. Rare bright ones have a small diffraction cross.
vec3 stars(vec2 p, float period, float brightness) {
  vec2 cell = p / period;
  vec3 h = fract(floor(cell).xyx * vec3(0.1031, 0.1030, 0.0973));
  h += dot(h, h.yxz + 33.33);
  vec3 star = fract((h.xxy + h.yxx) * h.zyx);
  vec2 q = (fract(cell) - star.xy * 0.80 - 0.1) * period;
  float radius = 0.19 + 0.56 * star.z;
  float d2 = dot(q, q);
  float light = exp(-d2 / (radius * radius));
  if (star.z > 0.965) {
    float rays = exp(-min(abs(q.x), abs(q.y)) * 4.0 - d2 * 0.059);
    light += 0.24 * rays + 0.11 * exp(-d2 * 0.22);
    light *= 1.0 + 0.32 * sin(u_time * 1.6 + 44.0 * star.x);
  }
  vec3 tint = mix(vec3(0.14, 0.41, 1.0), vec3(1.0, 0.69, 0.86), star.x);
  return tint * (brightness * light * star.z * star.z);
}

vec3 starfield(vec2 screen) {
  // Two separately drifting layers. Shape the dust into a broken arc around
  // the player, leaving the central region darker for dodging and targeting.
  vec2 p = screen / max(800.0, min(u_resolution.x, u_resolution.y) * 1.18);
  vec2 uv = 0.5 + p * 0.60 + u_drift * 0.000047 + vec2(u_time * 0.00055, 0.0);
  vec4 nebula = texture(u_nebula, uv);
  vec4 veil = texture(u_nebula, uv.yx * 1.93 + u_drift * 0.000078 + 0.36);
  float fold = p.y + 0.52 * p.x + nebula.x * 0.43 - 0.21;
  float lane = abs(fold) - 0.33 + 0.33 * (nebula.y - 0.5);
  float arc = exp(-lane * lane * 26.0);
  float shell = smoothstep(0.02, 0.29, dot(p, p));
  float mist = smoothstep(0.29, 0.73, nebula.x) * (0.45 + 0.8 * veil.r);
  float wisps = (0.17 + 0.70 * nebula.z + 0.21 * veil.b) * mist;
  float grit = 0.74 + nebula.a * 0.52;
  float glow = (0.12 + arc * 0.88) * (0.16 + shell * 0.84) * wisps * grit;
  float hue = smoothstep(0.23, 0.70, nebula.y + 0.35 * p.x + 0.15 * (veil.g - 0.5));
  vec3 pigment = mix(vec3(0.004, 0.071, 0.198), vec3(0.095, 0.014, 0.208), hue);
  pigment = mix(pigment, vec3(0.164, 0.009, 0.098), u_boss_mood * 0.62);
  vec3 space = vec3(0.002, 0.0032, 0.011) + pigment * glow * (0.95 + 0.30 * u_intensity);
  space += vec3(0.001, 0.002, 0.009) * (mist + shell);
  space += stars(screen + u_drift * 0.088, 15.0, 0.029 + glow * 0.46);
  space += stars(screen + u_drift * 0.225, 39.0, 0.198);
  return space;
}

void main() {
  vec2 screen = (v_uv - 0.5) * u_resolution * vec2(1.0, -1.0);
  vec3 space = starfield(screen);
  float R = max(u_arena_radius, 1.0);
  vec2 q = (screen - u_shake) / R;
  float r = length(q);
  float z = sqrt(max(0.0, 1.0 - dot(q, q)));
  vec3 world = u_cam_east * q.x + u_cam_north * q.y + u_cam_normal * z;
  float lat = asin(clamp(world.y, -1.0, 1.0));
  float lon = atan(world.x, world.z + 1e-8);

  // Take the derivative before folding the grid into periodic lines. cos(lat)
  // keeps meridians from bunching up around either pole.
  vec2 grid = vec2(lon, lat) * (36.0 / 3.14159265);
  vec2 pixel = max(fwidth(grid), vec2(0.0001));
  vec2 minor = abs(fract(grid + 0.5) - 0.5) / pixel;
  vec2 major = abs(fract(grid / 3.0 + 0.5) - 0.5) * 3.0 / pixel;
  float polarFade = smoothstep(0.07, 0.35, cos(lat));
  vec2 weight = vec2(polarFade, 1.0) * smoothstep(0.06, 0.38, z);
  vec2 lines = 1.0 - smoothstep(vec2(0.0), vec2(0.98), minor);
  vec2 axes = 1.0 - smoothstep(vec2(0.0), vec2(1.20), major);
  float nodes = exp(-dot(minor, minor) * 0.49) * weight.x;
  float marks = dot(lines * 0.006 + axes * 0.010, weight) + 0.055 * nodes;
  vec3 ice = mix(vec3(0.14, 0.49, 1.0), vec3(0.63, 0.23, 1.0), u_boss_mood);
  space += ice * marks;

  // A thin atmosphere at ultrawide aspect ratios and ripples in polar zones.
  float polar = smoothstep(1.00, 1.44, abs(lat)) * weight.y;
  float rings = 0.5 + 0.5 * sin(abs(lat) * 56.0 - u_time * 2.3);
  float limb = abs(r - 1.0);
  float rim = 0.44 * exp(-limb * 330.0) + 0.068 * exp(-limb * 18.0);
  space += ice * (rim + polar * (0.008 + 0.022 * rings * rings));
  // Decorrelate quantization on the RGBA8 fallback. Keep the pattern fixed in
  // screen space to avoid crawling noise when the player is stationary.
  float dither = fract(52.982 * fract(dot(gl_FragCoord.xy, vec2(0.06711, 0.005837))));
  fragColor = vec4(space + (dither - 0.5) * u_dither, 1.0);
}
`;

// ─── 4. Dual Kawase Bloom Pyramid (Prefilter + 5-Tap Down + 8-Tap Up) ───

export const FULLSCREEN_VERT = `#version 300 es
precision highp float;

layout(location = 0) in vec2 a_pos;
out vec2 v_uv;

void main() {
  gl_Position = vec4(a_pos, 0.0, 1.0);
  v_uv = a_pos * 0.5 + 0.5;
}
`;

// Soft-knee luminance threshold prefilter + initial 4-tap box downsample.
export const BLOOM_PREFILTER_FRAG = `#version 300 es
precision highp float;

in vec2 v_uv;
uniform sampler2D u_tex;
uniform vec2 u_texel;

out vec4 fragColor;

vec3 prefilter(vec3 c) {
  float br = max(c.r, max(c.g, c.b));
  const float threshold = 0.74;
  const float knee = 0.30;
  float soft = clamp(br - threshold + knee, 0.0, 2.0 * knee);
  soft = (soft * soft) / (4.0 * knee + 0.00001);
  float contrib = max(soft, br - threshold) / max(br, 0.0001);
  return c * max(contrib, 0.0);
}

void main() {
  vec2 h = u_texel * 0.5;
  vec3 c = (
    prefilter(texture(u_tex, v_uv + vec2(-h.x, -h.y)).rgb) +
    prefilter(texture(u_tex, v_uv + vec2( h.x, -h.y)).rgb) +
    prefilter(texture(u_tex, v_uv + vec2(-h.x,  h.y)).rgb) +
    prefilter(texture(u_tex, v_uv + vec2( h.x,  h.y)).rgb)
  ) * 0.25;
  fragColor = vec4(c, 1.0);
}
`;

// Dual Kawase 5-tap downsample (center*4 + 4 half-pixel diagonals).
export const KAWASE_DOWN_FRAG = `#version 300 es
precision highp float;

in vec2 v_uv;
uniform sampler2D u_tex;
uniform vec2 u_texel;

out vec4 fragColor;

void main() {
  vec2 o = u_texel * 1.0;
  vec3 sum = texture(u_tex, v_uv).rgb * 4.0;
  sum += texture(u_tex, v_uv - o).rgb;
  sum += texture(u_tex, v_uv + o).rgb;
  sum += texture(u_tex, v_uv + vec2(o.x, -o.y)).rgb;
  sum += texture(u_tex, v_uv - vec2(o.x, -o.y)).rgb;
  fragColor = vec4(sum * 0.125, 1.0);
}
`;

// Dual Kawase 8-tap tent upsample (weights: 4 cardinals * 1 + 4 diagonals * 2, / 12).
export const KAWASE_UP_FRAG = `#version 300 es
precision highp float;

in vec2 v_uv;
uniform sampler2D u_tex;
uniform vec2 u_texel;
uniform float u_weight;

out vec4 fragColor;

void main() {
  vec2 o = u_texel * 1.0;
  vec3 sum = vec3(0.0);
  sum += texture(u_tex, v_uv + vec2(-o.x * 2.0, 0.0)).rgb;
  sum += texture(u_tex, v_uv + vec2(-o.x,  o.y)).rgb * 2.0;
  sum += texture(u_tex, v_uv + vec2(0.0,   o.y * 2.0)).rgb;
  sum += texture(u_tex, v_uv + vec2( o.x,  o.y)).rgb * 2.0;
  sum += texture(u_tex, v_uv + vec2( o.x * 2.0, 0.0)).rgb;
  sum += texture(u_tex, v_uv + vec2( o.x, -o.y)).rgb * 2.0;
  sum += texture(u_tex, v_uv + vec2(0.0,  -o.y * 2.0)).rgb;
  sum += texture(u_tex, v_uv + vec2(-o.x, -o.y)).rgb * 2.0;
  fragColor = vec4((sum / 12.0) * u_weight, 1.0);
}
`;

// ─── 5. Final Composite (Optical + Persistence + Combat Flashes) ───

export const COMPOSITE_FRAG = `#version 300 es
precision highp float;

in vec2 v_uv;

uniform sampler2D u_scene;
uniform sampler2D u_bloom;
uniform sampler2D u_prev;
uniform float u_time;
uniform float u_intensity;
uniform float u_bloom_scale;
uniform float u_screen_flash;
uniform float u_damage_flash;
uniform float u_low_hp;

out vec4 fragColor;

// Spectral thin-film interference color curve (oil-on-water / laser interferometry palette).
vec3 thinFilmSpectrum(float phase) {
  return 0.52 + 0.48 * cos(6.2831853 * (phase + vec3(0.00, 0.31, 0.64)));
}

// Compress HDR light while preserving the colors of overlapping beams.
vec3 opticalPrismTonemap(vec3 hdr, vec2 uv, float t) {
  float peak = max(hdr.r, max(hdr.g, hdr.b));
  if (peak < 0.0001) return vec3(0.0);

  // Normalize hue and saturation before compressing luminance.
  vec3 chroma = hdr / peak;
  // Saturate the highlights without losing detail in dark nebulae.
  float luma = dot(chroma, vec3(0.2126, 0.7152, 0.0722));
  vec3 richChroma = clamp(mix(vec3(luma), chroma, 1.02 + 0.17 * smoothstep(0.02, 0.7, peak)), 0.0, 1.0);

  // Keep sharp highlights with a soft knee above white.
  float compressed = peak / (1.0 + peak * 0.62);
  float softKnee = 1.0 - exp(-peak * 1.15);
  float finalLuma = mix(compressed, softKnee, 0.45);

  vec3 baseMapped = richChroma * finalLuma;

  // Refract dense beam intersections into animated thin-film fringes.
  float excess = max(0.0, peak - 2.2);
  if (excess > 0.001) {
    float density = log(1.0 + excess);
    float ripple = sin(uv.x * 16.0 - uv.y * 12.0 + t * 2.4 + density * 2.8) * 0.14;
    vec3 film = thinFilmSpectrum(density * 0.58 + ripple + dot(chroma, vec3(0.3, 0.5, 0.7)));
    float blend = clamp(density * 0.36, 0.0, 0.68);
    vec3 interferometric = mix(baseMapped, film * (0.76 + 0.24 * clamp(density * 0.3, 0.0, 1.0)), blend);
    return mix(interferometric, vec3(1.0, 0.99, 1.0), smoothstep(4.5, 22.0, excess) * 0.22);
  }
  return baseMapped;
}

void main() {
  vec2 centered = v_uv - 0.5;
  float r2 = dot(centered, centered);

  // Radial spectral chromatic aberration — subtle during calm, kicks on intense builds / hits.
  float caAmt = (0.00024 + u_intensity * 0.00065 + u_damage_flash * 0.0035) * u_bloom_scale;
  vec2 caDir = centered * caAmt * (0.4 + r2 * 2.4);

  vec3 scene = texture(u_scene, v_uv).rgb;
  if (u_bloom_scale > 0.5) {
    scene.r = texture(u_scene, v_uv + caDir).r;
    scene.b = texture(u_scene, v_uv - caDir).b;
  }

  // Bound the glow from dense light sources before blending.
  vec3 rawBloom = texture(u_bloom, v_uv).rgb;
  float bloomPeak = max(rawBloom.r, max(rawBloom.g, rawBloom.b));
  vec3 bloom = rawBloom / (1.0 + bloomPeak * 0.55);
  float bloomGain = (0.29 + 0.08 * log(1.0 + u_intensity * 1.8)) * u_bloom_scale;

  vec3 hdr = scene + bloom * bloomGain;
  // Reduced effects skip the previous-frame sample and chromatic aberration.
  if (u_bloom_scale > 0.5) {
    vec3 prev = texture(u_prev, v_uv).rgb;
    float prevPeak = max(prev.r, max(prev.g, prev.b));
    vec3 prevSafe = prev / (1.0 + prevPeak * 0.85);
    hdr += prevSafe * (0.065 + u_intensity * 0.02) * u_bloom_scale;
  }

  // Prismatic milestone / level-up / shield-break flash.
  if (u_screen_flash > 0.001) {
    float radialFlash = 1.0 - smoothstep(0.05, 0.95, sqrt(r2));
    hdr += vec3(0.32, 0.82, 1.0) * u_screen_flash * (0.042 + 0.055 * radialFlash);
  }

  // Damage flash & low-HP heartbeat crimson vignette.
  float edge = smoothstep(0.18, 0.72, sqrt(r2));
  if (u_damage_flash > 0.001) {
    hdr += vec3(1.15, 0.14, 0.18) * u_damage_flash * edge * 0.55;
  }
  if (u_low_hp > 0.001) {
    float heartbeat = 0.55 + 0.45 * pow(0.5 + 0.5 * sin(u_time * 5.2), 2.0);
    hdr += vec3(0.95, 0.08, 0.14) * u_low_hp * heartbeat * edge * 0.42;
  }

  // Subtle theatrical vignette framing the spherical arena.
  float vig = 1.0 - r2 * 0.88;
  hdr *= clamp(vig, 0.48, 1.0);

  // Tone-map and encode in sRGB.
  vec3 mapped = opticalPrismTonemap(hdr * 1.05, v_uv, u_time);
  // Preserve fine gradients in the dark sky and avoid elevating the black floor.
  vec3 linear = clamp(mapped, 0.0, 1.0);
  vec3 srgb = mix(12.92 * linear, 1.055 * pow(linear, vec3(1.0 / 2.4)) - 0.055,
                  step(vec3(0.0031308), linear));

  fragColor = vec4(srgb, 1.0);
}
`;
