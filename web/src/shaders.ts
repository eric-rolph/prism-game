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
flat out float v_shape;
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
  float pad = int(a_shape) == 4 ? 1.35 : 2.0;
  if ((a_shape >= 8.0 && a_shape < 12.0) || a_shape >= 22.0) pad = 1.16;
  if (a_shape == 0.0 && a_radius > 6.0) pad = 1.41;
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
  if ((a_shape < 8.0 || (a_shape >= 12.0 && a_shape < 22.0)) && fract(a_shape) > 0.0) {
    float a = (fract(a_shape) - 0.5) * 6.411414;
    v_forward = vec2(cos(a), sin(a));
  }
  v_radius = a_radius;
}
`;

export const CIRCLE_FRAG = `#version 300 es
precision highp float;

in vec2  v_uv;
in vec4  v_color;
in float v_glow;
flat in float v_shape;
in vec2  v_forward;
in float v_radius;

uniform float u_time;
uniform int u_core;
uniform sampler2D u_nebula;
uniform float u_particle_gain;
uniform float u_detail;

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

// Reuse the nebula's periodic turbulence at explicit mip levels. The combat
// shader runs in divergent branches, where implicit derivatives are unsafe.
vec3 field(vec2 p) {
  return textureLod(u_nebula, p, 0.0).rgb;
}

// A narrow luminous edge with a hot filament and a wider colored penumbra.
float filament(float x, float width) {
  float f = abs(x) / width;
  return exp(-f) + 0.095 * exp(-0.16 * f);
}

// The low bits of each fusion's shape carry simulation progress. Geometry,
// charge and detonation all follow the same clock as their damage volumes.
vec4 fusion(int id, vec2 p, float d, float t, float px) {
  if (d > 1.16) discard;
  vec3 color = vec3(0);
  float mask = 0.0;
  float a = atan(p.y, p.x + 1e-8);
  float envelope = 1.0 - smoothstep(0.98, 1.16, d);
  float energy = (0.56 + 0.22 * min(v_glow, 4.0)) * mix(0.46, 1.0, u_detail);

  if (id == 22) {
    // Ball Lightning. Three turbulent plasma arcs enclosing a molten core.
    vec2 spin = rot2(u_time * 1.35) * p;
    vec3 gas = field(spin * 0.45 + vec2(0.57, 0.34));
    float r = d + (gas.y - 0.5) * 0.13 + (gas.b - 0.5) * 0.052;
    float cage = filament(r - 0.73, px) + 0.42 * filament(r - 0.79, px);
    float path = a * 3.0 - u_time * 3.3 + d * 3.6 + gas.g * 4.2 + gas.b;
    float bolt = filament(sin(path) * d, px * 2.4) * (1.0 - smoothstep(0.67, 0.84, d));
    float core = exp(-d * d * 21.0);
    float glass = exp(-abs(r - 0.66) * 6.0);
    color = vec3(0.05,0.25,1.0) * (glass * (0.22 + gas.b) + core);
    color += vec3(0.12,1.0,1.4) * (cage + bolt + filament(r - 0.27, px));
    color += vec3(1.3,1.9,2.1) * (core + 0.65 * bolt * bolt);
    mask = 0.34 * (1.0 - smoothstep(0.58,0.76,d));
  } else if (id == 23) {
    // Storm Grid. Six crystalline electrodes growing from one discharge.
    float front = 1.0 - 0.78 * pow(1.0 - t, 3.0);
    vec2 q = rot2(0.5 * t) * p;
    float volt = (field(q * 0.42 + 0.17 * t).g - 0.5) * 0.27;
    float facet = abs(sdHexagon(q, front * 0.78));
    float edge = filament(facet, px) * (0.32 + 0.68 * abs(cos(a * 3.0 - 1.5 * t)));
    float axis = abs(sin(a * 3.0 - 1.5 * t)) * d;
    float spine = filament(axis + volt, 2.1 * px);
    float fork = filament(axis - abs(d - 0.55) * 0.76 - volt, 1.6 * px);
    float gate = 1.0 - smoothstep(front * 0.79, front, d);
    color = vec3(0.1,0.44,1.0) * gate * (spine + fork + exp(-d * 5.0));
    color += vec3(0.32,1.0,1.3) * (edge + gate * (spine + 0.35 * fork));
    color += vec3(1.2,1.7,1.7) * (exp(-d * d * 34.0) + spine * edge);
    envelope *= 1.0 - smoothstep(0.28,1.0,t);
  } else if (id == 24) {
    // Saturn. Gilded hooked teeth chase a hexagonal amethyst bearing.
    float u = fract(0.795775 * a + t * 3.0);
    float tip = 0.49 + 0.49 * u;
    float tooth = d - tip;
    float blade = 1.0 - smoothstep(0.0,px,abs(tooth) - 0.24 * (1.0 - u));
    float lip = filament(tooth - 0.24 * (1.0 - u),px);
    float hex = sdHexagon(rot2(6.283185 * t) * p, 0.32);
    color = vec3(0.46,0.10,1.0) * (blade * (0.3 + u) + 0.7 * filament(d - 0.89,px));
    color += vec3(1.0,0.46,0.11) * (filament(hex,px) + 1.25 * u * lip);
    color += vec3(1.2,0.94,1.5) * (u * u * lip + exp(-d*d*72.0));
    mask = 0.6 * blade;
  } else if (id == 25) {
    // Star Sling. Opposite crescent cutters surrounding a four-point star.
    vec2 q = rot2(12.56637 * t) * p;
    vec2 k = abs(q);
    float star = max(k.x,k.y) + 2.2 * min(k.x,k.y) - 0.71;
    float slash = abs(q.y - 0.46 * q.x) - 0.72 + 0.75 * d * d;
    float cut = max(abs(slash) - 0.075, d - 1.0);
    float steel = 1.0 - smoothstep(0.0,px,min(cut,star));
    float glint = filament(star,2.2 * px);
    color = vec3(0.60,0.07,1.0) * (steel + 0.8 * filament(d-0.77,px));
    color += vec3(1.0,0.18,0.62) * (filament(cut,px) + 0.7 * glint);
    color += vec3(1.3,1.1,1.6) * (0.72 * glint + exp(-d*d*28.0));
    mask = 0.7 * steel;
  } else if (id == 26) {
    // Solar Lance ignition lens. Interleaved triangle apertures.
    vec2 q = rot2(6.283185 * t) * p;
    float frame = min(abs(sdTriangle(q,0.75)),abs(sdTriangle(-q,0.75)));
    float plasma = filament(frame,px) + filament(d - 0.86,px);
    float star = exp(-d * d * 5.0);
    color = vec3(1.4,0.26,0.02) * (plasma + star);
    color += vec3(1.3,0.9,0.26) * (star * star + plasma * plasma * 0.52);
  } else if (id == 29) {
    // White Hole. Thin spectral pressure fronts with an empty center.
    // The three expanding discs overlap, so reject inactive pixels early.
    float front = 1.0 - 0.90 * pow(1.0 - t, 3.0);
    float edge = d - front;
    if (edge < -0.21 || edge > 0.10) discard;
    vec3 ripple = field(p * 0.42 + 0.5 * t);
    float wake = exp(-abs(edge + 0.042) * 21.0) * ripple.z;
    envelope *= smoothstep(-0.21,-0.12,edge) * (1.0 - smoothstep(0.03,0.1,edge));
    float lead = filament(edge,0.004);
    float echo = filament(edge + 0.058 + ripple.g * 0.04,0.0035);
    float diffraction = pow(max(0.0,cos(a * 44.0 - 12.0 * t)),6.0);
    color = vec3(0.95,0.07,0.72) * (wake + lead);
    color += vec3(0.22,0.50,1.25) * (echo + wake * diffraction);
    color += vec3(1.4,1.2,1.4) * lead * (0.4 + diffraction);
    envelope *= 1.0 - smoothstep(0.32,1.0,t);
  } else if (id == 8) {
    // Thunderhead. Distort an angular array of leaders, then fork each
    // channel after the initial strike and spread ice over the impact rim.
    vec3 ice = field(0.25 + p * 0.39 + 0.07 * t);
    float front = 0.18 + 0.80 * (1.0 - (1.0 - t) * (1.0 - t));
    float gate = 1.0 - smoothstep(front, front + 0.1, d);
    float path = a * 4.0 + 4.9 * ice.g + 0.82 * ice.b + d * 2.0;
    float arc = abs(sin(path)) * max(d, 0.16);
    float fork = abs(sin(path + ice.r * 3.0 * smoothstep(0.25, 0.65, d))) * max(d, 0.16);
    float sparks = filament(arc, 2.35 * px) + 0.47 * filament(fork, 1.50 * px);
    float frost = filament(d - front + 0.092 * (ice.r - 0.5), 1.3 * px);
    float veins = 0.31 * ice.b * ice.b * (0.30 + ice.g) * gate;
    float flash = 1.2 * exp(-d * d * (17.0 + 49.0 * t));
    color = vec3(0.025, 0.30, 1.0) * (veins + 0.26 * gate * exp(-4.0 * d));
    color += vec3(0.15, 0.89, 1.0) * (sparks * gate + frost * 0.92);
    color += vec3(0.72, 0.96, 1.0) * (sparks * sparks * gate + flash);
    envelope *= 1.0 - smoothstep(0.55, 1.0, t);
  } else if (id == 9) {
    // Razor Orbit. A complete turn every cycle keeps the three sickle edges
    // and their graduated trails continuous across a progress wrap.
    float turn = fract(a * 0.477465 - 3.0 * t);
    float blade = d - (0.50 + 0.49 * turn);
    float width = 0.13 * (1.0 - turn);
    float steel = 1.0 - smoothstep(width, width + px, abs(blade));
    float cut = filament(blade - width, 0.95 * px);
    float glint = pow(turn, 4.0);
    float trail = exp(-abs(blade - width) * 7.0) * glint;
    float hub = filament(d - 0.33, 1.15 * px);
    color = vec3(0.53, 0.14, 1.0) * (steel * (0.20 + 0.78 * turn) + trail * 0.56);
    color += vec3(0.65, 0.49, 1.0) * (cut * (0.29 + glint) + hub);
    color += vec3(1.2, 1.0, 1.26) * (cut * glint + exp(-56.0 * d * d));
    color += vec3(0.39, 0.12, 0.72) * filament(d - 0.83, px) * (0.24 + 0.37 * turn);
    color += vec3(0.65, 0.36, 1.0) * filament(blade + width, px) * (1.0 - turn);
    mask = 0.43 * steel;
  } else if (id == 10 || id == 27) {
    // Sunfall. The shock front outruns a billowing, differentially rotating
    // shell. Its hot edge cools to ember-red as the star collapses.
    float front = 0.18 + 0.82 * (1.0 - pow(1.0 - t, 3.0));
    float t2 = t * t;
    vec2 swirl = rot2(t * 1.4 - d * 0.80) * p;
    vec3 gas = field(0.52 + swirl * (0.70 - 0.43 * t));
    float flare = (gas.y - 0.5) * 0.26 + gas.z * 0.058;
    float shell = abs(d - front * (0.79 + flare));
    float convection = exp(-shell * 10.5) * (gas.z + gas.x * gas.x * 1.8);
    float shock = filament(d - front - 0.022 * gas.y, max(px, 0.0065));
    float rays = 0.5 + 0.5 * cos(a * 28.0 + gas.y * 2.0 + sin(13.0 * a));
    float corona = exp(-d * d * (6.5 + 24.0 * t2)) * (1.0 + pow(rays, 5.0));
    float core = exp(-d * d * (32.0 + t * 62.0));
    color = vec3(1.0, 0.065, 0.005) * (convection * 1.22 + corona * 0.64);
    color += vec3(1.0, 0.46, 0.045) * (convection * convection + shock + corona);
    color += vec3(1.20, 0.93, 0.46) * (1.7 * core + 0.62 * shock * shock);
    if (id == 27) {
      // Meteor Choir: angular shrapnel races the shockwave.
      float arc = fract(1.432394 * a + 0.37 * t);
      float shard = abs(arc - 0.5) * 0.37 + abs(d - front * 0.91) * 0.31;
      float trail = exp(-shard * 34.0);
      color *= vec3(0.82,0.48,0.39);
      color += vec3(1.6,0.85,0.20) * (trail * 2.5 + 0.55 * shock);
    }
    envelope *= 1.0 - smoothstep(0.31, 1.0, t);
  } else {
    // Eventide. A tilted accretion disk curves over the far side of the
    // shadow. The photon ring contracts just before the outward blast.
    float implosion = smoothstep(0.53, 0.70, t);
    float r = 0.115 + 0.058 * smoothstep(0.0, 0.52, t) - implosion * 0.123;
    float burst = clamp((t - 0.70) / 0.30, 0.0, 1.0);
    vec2 plane = rot2(-0.37 + 0.22 * t) * p;
    float warp = 0.87 * r * exp(-plane.x * plane.x / (r * r * 2.0));
    float bend = plane.y + warp * (1.0 - 1.38 * smoothstep(-0.13, 0.04, plane.y));
    float radius = length(vec2(plane.x, 4.8 * bend));
    float spiral = a + log(d + 0.026) * 3.8 + 6.28 * t;
    vec3 disk = field(rot2(spiral - a) * p * 0.55 + 0.4);
    float particles = disk.x * disk.x + disk.z * 0.42;
    float inflow = pow(0.5 + 0.5 * cos(spiral * 4.0), 5.0) * particles;
    float orbit = filament(d - r, 1.28 * px);
    float band = filament(bend, 0.012 + px) * (1.0 - smoothstep(0.10, 0.80, radius));
    float silhouette = 1.0 - smoothstep(r - 2.0 * px, r, d);
    float shadow = max(1.0 - silhouette, smoothstep(0.0, 0.045, plane.y));
    float falloff = 1.0 - smoothstep(0.0, 0.94, d);
    float diskLight = particles * falloff * exp(-abs(bend) * 11.0);
    color = vec3(0.28, 0.035, 0.92) * falloff * (inflow * 0.86 + 0.28 * particles) * (1.0 - silhouette);
    color += vec3(0.82, 0.08, 1.0) * (diskLight + band) * shadow;
    color += vec3(1.4, 0.54, 1.10) * (orbit + band * band * shadow);
    mask = 0.98 * silhouette + 0.26 * falloff * (1.0 - silhouette);
    if (id == 28) {
      // Twin Horizons: violet photon shell and cyan precession ring.
      float tilt = length((rot2(t * 2.1 + 0.55) * p) * vec2(1.0,3.1));
      float satellite = filament(tilt - r * 3.4,px * 1.68);
      color.b *= 1.4;
      color += vec3(0.18,0.86,1.2) * satellite * (1.0 - silhouette);
    }
    float release = smoothstep(0.0, 0.13, burst);
    mask *= 1.0 - release;
    color *= 1.0 - release;
    if (t >= 0.70) {
      float front = 0.056 + 0.94 * sqrt(burst);
      float wave = filament(d - front + 0.038 * (disk.y - 0.5), 0.012 + px);
      float rays = pow(0.5 + 0.5 * sin(36.0 * a + 3.0 * disk.z), 6.0);
      float jet = exp(-abs(plane.y) * 108.0) * (1.0 - burst);
      float ejecta = exp(-abs(d - front) * 5.0) * (rays * 0.65 + particles * 0.33);
      color += vec3(0.95, 0.025, 0.84) * (ejecta + wave);
      color += vec3(1.6, 0.76, 1.30) * (wave * wave + jet + exp(-d * d * 48.0) * (1.0 - burst));
      envelope *= 1.0 - smoothstep(0.47, 1.0, burst);
    }
  }
  color *= mix(vec3(1.0), v_color.rgb, 0.36);
  return vec4(color * energy, mask) * envelope * v_color.a;
}

// Local +Y is the flight direction. The silhouettes below stay distinct
// at their native diameters (14–32px), even when all colors flash white.
float enemyHull(int id, vec2 p, float d) {
  vec2 q = vec2(abs(p.x), p.y);
  if (id == 12) {
    // Dasher: swept delta wings flanking a long spear.
    float wing = max(abs(q.x + 0.48 * q.y - 0.49) * 0.9 - 0.136, abs(q.y) - 0.78);
    return min(wing, sdDiamond(p * vec2(2.92, 0.86), 1.0));
  }
  if (id == 13) {
    // Splitter: three plates waiting to separate.
    vec2 plate = rot2(u_time * 0.52) * p;
    float a = atan(plate.y, plate.x + 1e-8);
    float sector = floor(a * 0.477465 + 0.5);
    plate = rot2(sector * 2.094395) * plate;
    return sdHexagon(plate - vec2(0.53, 0.0), 0.393);
  }
  if (id == 14) {
    // Orbiter: a fast, asymmetric pair of moons.
    vec2 spin = rot2(u_time * 2.12) * p;
    float crescent = max(abs(d - 0.81) - 0.114, 0.35 - abs(spin.x));
    float orb = length(abs(spin) - vec2(0.57, 0.57)) - 0.20;
    return min(min(orb, crescent), d - 0.39);
  }
  if (id == 15) {
    // Emitter: a fork enclosing a gap where projectiles leave the barrel.
    float arm = sdDiamond(vec2((q.x - 0.51) * 1.8, q.y - 0.19), 0.76);
    float body = sdHexagon(p + vec2(0.0, 0.25), 0.57);
    return min(arm, body);
  }
  if (id == 16) {
    // Umbra: smooth, crescent-shaped wings.
    return max(length(p) - 0.97, 0.91 - length(p + vec2(0.0, 0.61)));
  }
  if (id == 17) {
    // Weaver: opposing pincers channel a tether through the waist.
    vec2 jaw = rot2(0.14 * sin(u_time * 5.0)) * p;
    return max(sdHexagon(jaw, 0.79), 0.78 * abs(jaw.y) - abs(jaw.x) - 0.21);
  }
  if (id == 18) {
    // Reflector: the point of the shield is opposite its rear weak spot.
    float crest = max(abs(p.x) - 0.85, abs(p.y) - 0.72);
    return max(crest, -0.83 - q.y + q.x * 0.83);
  }
  if (id == 19) {
    // Anchor: a thick disk with three radial locking tabs.
    float sector = floor(atan(p.y, p.x + 1e-8) * 0.477465 + 0.5);
    vec2 local = rot2(2.094395 * sector) * p;
    float tab = max(abs(local.x - 0.78) - 0.22, abs(local.y) - 0.20);
    return min(tab, abs(d - 0.52) - 0.167);
  }
  if (id == 20) {
    // Stalker: forward-facing talons.
    float arm = max(abs(q.x - 0.58 + 0.30 * q.y) - 0.17, abs(q.y) - 0.82);
    return min(arm, sdDiamond(p + vec2(0.0, 0.22), 0.66));
  }
  // Carrier: two swept gold wing cases.
  vec2 shell = rot2(-0.33) * (q - vec2(0.42, 0.06));
  return min(sdHexagon(shell * vec2(1.57, 0.94), 0.64), sdDiamond(p, 0.81));
}

// Velocity-independent orientation comes from the camera-relative bearing.
// Hashed world coordinates would jitter every frame as enemies move.
void main() {
  int shape = int(v_shape);
  float d = length(v_uv);
  float aa = max(0.012, length(vec2(dFdx(v_uv.x), dFdy(v_uv.y))) * 0.51);
  vec3 tint = v_color.rgb * v_color.rgb;
  float glow = min(v_glow, 4.0);
  float mask = 0.0;
  vec3 emission = vec3(0.0);

  if ((shape >= 8 && shape < 12) || shape >= 22) {
    fragColor = fusion(shape, v_uv, d, fract(v_shape), aa * 1.38);
    return;
  }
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
      if (glow > 0.75 && v_radius < 6.0 && u_detail > 0.5) {
        vec2 shard = abs(rot2(v_radius * 1.17) * v_uv);
        float tail = exp(-1.35 * shard.x - 5.7 * shard.y) * (1.0 - smoothstep(1.5, 1.95, d));
        emission += ((tint + 0.18) * tail + vec3(0.48) * dotMask) * glow;
        emission *= u_particle_gain;
      }
    }
  } else if (shape == 4) {
    // Measure rings in screen pixels so giant threat waves stay thin and clear.
    float width = clamp(1.05 + v_radius * 0.006, 1.0, 2.8);
    float offset = (d - 0.96) / max(aa * 1.38, width / max(v_radius, 1.0));
    if (abs(offset) > 16.0) discard;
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
      if (fract(v_shape) > 0.0) {
        // Paired hot engines identify a squadron before it breaks formation.
        vec2 jets = vec2((abs(p.x) - 0.47) * 5.2, (p.y + 0.56) * 1.8);
        emission = (tint + vec3(0.52, 0.25, 0.08)) * exp(-dot(jets, jets));
      }
    } else if (shape >= 12) {
      vec2 p = vec2(dot(v_uv, vec2(-v_forward.y, v_forward.x)), dot(v_uv, v_forward));
      sd = enemyHull(shape, p, d);
      float bevel = smoothstep(-0.22, -0.08, sd);
      float shine = 0.5 + 0.5 * dot(normalize(v_uv + vec2(0.0001)), vec2(-0.6, -0.8));
      body = tint * (0.085 + bevel * (0.22 + 0.58 * shine));
      body += tint * (0.21 + 0.06 * sin(u_time * 6.0)) * step(0.0, p.x * p.y);
      edge = mix(tint, vec3(1.0), 0.04 + 0.42 * shine * shine);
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
    emission += body * mask + edge * bevel * (0.93 + glow * 0.28);
    emission += tint * halo * (0.12 + glow * 0.086);
    // A slim dark keyline keeps incoming hulls visible over a hot Sunfall.
    if (shape == 3 || shape >= 12) {
      mask = 1.0 - smoothstep(0.2 * aa, 2.9 * aa, sd);
    }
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
flat out vec3 v_spectrum;
uniform float u_time;
uniform float u_detail;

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

  // Most physical rays carry a second thin filament. Keep those quads
  // tight, particularly when several thousand segments overlap.
  float pad = a_thickness * 2.75 + 9.0;
  if (a_thickness <= 1.01 && a_glow < 0.60) pad = 4.6;
  if (u_detail < 0.5) pad *= 0.75;
  if (a_glow < 0.0) pad = a_thickness * 0.64;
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
  // Direction-dependent interference lets dense overlapping RGB rays retain
  // distinct spectral bands. Keep the color phase coherent over the salvo.
  float wave = atan(dir.y, dir.x) * 3.0 - u_time * 1.38;
  v_spectrum = 0.76 + 0.54 * cos(wave + vec3(0.0, 2.094395, 4.18879));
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
flat in vec3 v_spectrum;

uniform float u_time;
uniform float u_detail;
uniform float u_beam_density; // auto-attenuates per-beam energy when 100s of beams overlap

out vec4 fragColor;

// Always cover the physical segment, including the first frame of warning
// sights. A moving pulse conveys direction without hiding part of the beam.
void main() {
  vec2 q = v_uv - vec2(clamp(v_uv.x, 0.0, v_len), 0.0);
  float dist = length(q);
  if (dist >= v_pad) discard;
  float r = max(v_thickness * 0.5, 0.52);
  if (v_glow < 0.0) {
    // Sustained fusion beams are tagged by the simulation and use their
    // physical damage width. Keep the player and the tips visible.
    float along = clamp(v_uv.x / max(1.0,v_len),0.0,1.0);
    float gate = smoothstep(0.0,0.08,min(along,1.0-along));
    float phase = v_uv.x * 0.038 - u_time * 11.0;
    float y = v_uv.y / r;
    gate *= 1.0 - smoothstep(0.97,1.27,abs(y));
    vec3 light;
    if (v_glow > -1.5) {
      float twist = sin(phase + 0.22 * sin(phase * 1.8)) * 0.64;
      float inner = exp(-abs(y) * 4.6);
      float pulse = 0.5 + 0.5 * sin(phase * 1.9);
      float rope = exp(-abs(abs(y) - abs(twist)) * 17.0);
      float arc = sin(v_uv.x * 0.084 - u_time * 19.0 + sin(phase));
      float braid = exp(-abs(y - 0.78 * arc) * 36.0);
      float ripple = exp(-abs(abs(y) - 0.90 - 0.05 * sin(phase * 3.0)) * 26.0);
      light = vec3(1.1,0.08,0.003) * (0.45 * exp(-abs(y)*1.7) + ripple * pulse);
      light += vec3(1.1,0.48,0.01) * (inner + rope * (0.33 + 0.67 * pulse));
      light += vec3(0.95,0.72,0.13) * braid * pulse;
      light += vec3(1.3,1.0,0.55) * inner * inner * (0.75 + pulse);
    } else {
      float wave = abs(2.0 * along - 1.0) * 9.0 + u_time * 8.0;
      float voids = smoothstep(0.06,0.26,abs(along - 0.5));
      float braid = exp(-abs(abs(y) - abs(0.66 * sin(wave))) * 14.0);
      float pulse = exp(-abs(y) * 11.0);
      light = vec3(0.41,0.10,0.99) * (0.56 * braid + exp(-abs(y) * 3.0) * 0.66);
      light += vec3(1.1,0.16,0.84) * (pulse + braid * (0.55 + 0.43 * cos(wave)));
      light += vec3(1.2,0.91,1.1) * pulse * pulse;
      light *= 0.24 + 0.76 * voids;
    }
    fragColor = vec4(light * gate * v_color.a * mix(0.44,0.86,u_detail),0.0);
    return;
  }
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
  // Two thin, counter-winding strands mark the fast-moving light packet.
  // Keep the physical ray continuous; reserve the extra detail for primary
  // volleys before dense multishot would obscure individual filaments.
  if (v_thickness > 1.21 && u_beam_density > 0.33 && u_detail > 0.5) {
    float phase = dot(tint, vec3(2.7, 3.1, 4.5));
    float angle = v_uv.x * 0.058 - u_time * 21.0 + phase;
    float spiral = sin(angle) * (1.54 * r + 1.42);
    float wrap = exp(-abs(v_uv.y - spiral) * 1.86);
    float counter = exp(-abs(v_uv.y + spiral) * 1.86);
    float packet = pow(max(0.0, cos(angle * 0.56)), 6.0);
    float ends = smoothstep(0.0, 9.0, min(v_uv.x, v_len - v_uv.x));
    vec3 braid = mix(tint, vec3(0.66, 0.21, 1.0), 0.55) * wrap;
    braid += mix(tint, vec3(0.15, 0.81, 1.0), 0.51) * counter;
    vec2 star = abs(tip);
    float glint = exp(-0.28 * star.y - 1.45 * star.x) + exp(-0.19 * star.x - 1.5 * star.y);
    float detail = smoothstep(0.33, 0.86, u_beam_density) * strength;
    light += detail * (braid * (0.13 + packet * 0.46) * ends + glint * (0.39 + tint));
  }
  // Only attenuate the wider light spill twice. Dense builds retain their
  // fine filaments while the dark spaces between beams remain open.
  float density = mix(u_beam_density, 1.0, center);
  light *= mix(v_spectrum, vec3(1.0), smoothstep(0.16, 0.46, u_beam_density));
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
uniform float u_detail;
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

// Spherical gas giant with a tilted particulate ring. The same plane is used
// both for the visible ellipse and for projecting its shadow onto the planet.
float iceRings(float radial) {
  float fine = 0.59 + 0.25 * sin(81.0 * radial + sin(radial * 34.0)) + 0.16 * cos(114.0 * radial);
  float dust = smoothstep(1.14, 1.28, radial) * (1.0 - smoothstep(1.42, 1.57, radial));
  float belt = smoothstep(1.586, 1.61, radial) * (1.0 - smoothstep(1.67, 1.78, radial));
  return (dust + 0.65 * belt) * fine + 0.42 * exp(-abs(radial - 1.825) * 180.0);
}

vec3 giant(vec3 bg, vec2 screen, vec3 ocean, vec3 dawn) {
  float radius = min(u_resolution.y * 0.267, u_resolution.x * 0.26);
  // Rays through the ring are evaluated in a basis aligned with the equator.
  float orbit = u_time * 0.018;
  vec2 center = u_resolution * vec2(0.348, -0.245);
  center += vec2(0.56 * sin(orbit), 0.27 * sin(orbit * 1.57)) * radius;
  center -= sin(u_drift / 1360.0) * radius * 0.24;
  vec2 raw = (screen - center) / radius;
  float r2 = dot(raw, raw);
  if (r2 > 6.25) return bg;
  float tilt = 0.39 + 0.14 * sin(orbit);
  vec2 p = mat2(cos(tilt), sin(tilt), -sin(tilt), cos(tilt)) * raw;
  float k = 0.273 + 0.073 * sin(orbit * 1.23);
  vec3 axis = vec3(0.0, -sqrt(1.0 - k * k), k);
  vec3 sun = normalize(vec3(-0.85, -0.39, -0.68 + 0.26 * sin(orbit)));
  float d = sqrt(r2);
  float limb = d - 1.0;
  float incidence = max(0.0, dot(normalize(sun.xy), p / max(0.001, d)));
  vec3 air = mix(ocean, dawn, incidence * incidence);
  vec3 col = bg;
  if (d <= 1.01) {
    vec3 n = vec3(p, sqrt(max(0.0, 1.0 - r2)));
    float y = dot(n, axis);
    float x = atan(n.x, dot(n, vec3(0.0, k, -axis.y)) + 1e-8);
    vec2 uv = vec2(x * 0.159155 + 0.35 + u_time * 0.00165, y);
    vec4 flow = textureLod(u_nebula, uv * vec2(1.0, 0.53), 0.28);
    float jet = y + 0.13 * (flow.g - 0.5) + 0.034 * flow.r;
    vec4 cloud = textureLod(u_nebula, vec2(uv.x * 2.0 - u_time * 0.0011, jet * 2.42), 0.0);
    float storms = 0.57 * cloud.b + 0.85 * flow.r + 0.35 * cloud.a;
    float stripe = 0.5 + 0.5 * sin(jet * 41.0 + 0.85 * sin(y * 24.0) + cloud.r);
    float weather = (0.23 + 0.76 * stripe) * storms * storms;
    float diffuse = max(0.0, dot(n, sun));
    float shadowT = -y / dot(axis, sun);
    if (shadowT > 0.0) diffuse *= 1.0 - 0.70 * iceRings(length(n + sun * shadowT));
    vec3 rock = mix(vec3(0.002, 0.004, 0.012), ocean * 0.042, weather);
    rock += ocean * (0.054 + 0.28 * weather) * diffuse;
    rock += mix(ocean, dawn, 0.34) * diffuse * diffuse * (0.23 + cloud.g * 0.44);
    float haze = pow(max(0.0, 1.0 - n.z), 3.8);
    rock += air * haze * (0.062 + 0.56 * incidence);
    col = mix(rock, bg, smoothstep(-0.005, 0.005, limb));
  }

  // The planet eclipses the far side of its rings, and casts a long shadow
  // over the near side. Ring scattering brightens toward the light source.
  float radial = length(vec2(p.x, p.y / k));
  if (radial > 1.02 && radial < 1.92 && (p.y > 0.0 || d > 1.0)) {
    vec3 particle = vec3(p, -p.y * axis.y / k);
    float shadow = length(particle + max(-dot(particle, sun), 0.0) * sun);
    float backlit = 0.31 + 0.56 * incidence;
    float rings = iceRings(radial) * backlit * (0.07 + 0.93 * smoothstep(0.95, 1.16, shadow));
    col += mix(ocean, dawn, 0.48) * rings * 0.23;
  }
  float corona = exp(-abs(limb) * 18.0) + 0.22 * exp(-abs(limb) * 4.2);
  float edge = exp(-abs(limb) * 175.0);
  col += air * (0.13 * corona + edge * 0.71) * (0.11 + incidence * incidence);
  vec2 source = mat2(cos(tilt), -sin(tilt), sin(tilt), cos(tilt)) * normalize(sun.xy);
  vec2 flare = raw - source;
  float shaft = exp(-abs(flare.y) * 127.0 - abs(flare.x) * 4.2);
  float diff = exp(-abs(flare.x * 0.74 - flare.y * 0.68) * 154.0 - length(flare) * 14.0);
  col += dawn * (0.64 * exp(-length(flare) * 10.2) + shaft * 0.48);
  col += vec3(1.14, 1.05, 0.93) * (diff * 0.55 + exp(-dot(flare, flare) * 950.0));
  return mix(bg, col, 1.0 - smoothstep(2.0, 2.50, d));
}

vec3 satellite(vec3 bg, vec2 screen, vec3 dawn) {
  float radius = min(u_resolution.x, u_resolution.y) * 0.084;
  vec2 center = u_resolution * vec2(-0.323, 0.229);
  center += vec2(0.81 * sin(u_time * 0.035), 0.66 * sin(u_time * 0.056)) * radius;
  vec2 q = (screen - center) / radius + 0.75 * sin(u_drift / 1160.0);
  float d = length(q);
  if (d > 1.82) return bg;
  vec3 n = vec3(q, sqrt(max(0.0, 1.0 - d * d)));
  vec3 sun = normalize(vec3(0.82, -0.50, -0.67));
  vec4 surface = textureLod(u_nebula, n.xy * 0.29 + n.z * 0.135 + 0.62, 0.0);
  float diffuse = max(0.0, dot(n, sun));
  float stone = surface.x * surface.y + surface.z * 0.27 + 0.18 * surface.w + 0.10;
  vec3 moon = vec3(0.002, 0.002, 0.007) + dawn * 0.72 * stone * stone * diffuse;
  moon += vec3(0.006, 0.008, 0.018) * stone;
  float limb = abs(d - 1.0);
  float light = exp(-limb * 33.0) + 0.17 * exp(-limb * 5.0);
  return mix(moon, bg, smoothstep(0.984, 1.014, d)) + dawn * (0.015 + 0.24 * diffuse) * light;
}

vec3 starfield(vec2 screen) {
  // The light source cools and heats over the course of a run.
  float heat = clamp(0.22 * (1.0 - cos(u_time * 0.071)) + u_intensity * 0.31 + u_boss_mood * 0.78, 0.0, 1.0);
  vec3 ocean = mix(vec3(0.058, 0.41, 1.0), vec3(0.57, 0.068, 0.96), heat);
  vec3 dawn = mix(vec3(0.51, 0.79, 1.0), vec3(1.0, 0.34, 0.13), heat);
  vec3 fire = mix(vec3(0.69, 0.075, 0.66), vec3(1.0, 0.07, 0.135), heat);
  float aurora = smoothstep(0.1, 0.98, sin(u_time * 0.054 - 0.54)) * (1.0 - 0.75 * u_boss_mood);
  ocean = mix(ocean, vec3(0.036, 0.80, 0.65), aurora);
  dawn = mix(dawn, vec3(1.0, 0.64, 0.27), aurora);
  fire = mix(fire, vec3(0.58, 0.18, 0.88), aurora);

  // Curl dusty sheets around a bright, fragmented spine. Background stars
  // disappear into the thickest dust. Foreground motes drift faster.
  float h = min(u_resolution.x * 1.48, u_resolution.y);
  vec2 p = screen / h;
  vec2 uv = 0.5 + p * 0.53 + u_drift * 0.000047 + vec2(u_time * 0.00055, 0.0);
  vec4 nebula = texture(u_nebula, uv);
  vec4 veil = texture(u_nebula, uv.yx * 1.93 + u_drift * 0.000078 + 0.36);
  vec4 dust = texture(u_nebula, uv * 3.14 + nebula.gr * 0.085 + 0.14);
  float diagonal = p.y + 0.57 * p.x + 0.22 + 0.54 * (nebula.y - 0.48);
  float seam = diagonal + 0.093 * (veil.x - 0.46) + 0.036 * (dust.x - 0.45);
  float ridge = exp(-abs(seam) * 22.0);
  float lane = exp(-abs(diagonal) * 5.3) + 0.35 * exp(-abs(diagonal - 0.65) * 4.6);
  float shell = smoothstep(0.015, 0.28, dot(p, p));
  float gas = (0.53 * nebula.r + 0.38 * veil.g + 0.33 * veil.b);
  float wisps = (0.16 + 0.67 * nebula.z + 0.28 * dust.z) * gas * gas;
  float grit = 0.48 + nebula.a * 0.73 + 0.29 * dust.g;
  float glow = (0.18 + lane + ridge * 0.75) * (0.11 + shell * 0.89) * wisps * grit;
  float hue = smoothstep(0.21, 0.67, nebula.y + 0.67 * p.x + 0.22 * (veil.g - 0.5));
  vec3 pigment = mix(ocean, fire, hue);
  vec3 space = vec3(0.0018, 0.0028, 0.011) + pigment * glow * (0.24 + 0.050 * u_intensity);
  float cracks = (0.14 + dust.b * dust.b + 0.4 * veil.b) * ridge * shell * grit;
  space += dawn * cracks * 0.106;
  space += pigment * (0.002 + 0.025 * lane * gas);
  space += stars(screen + u_drift * 0.063, 12.0, 0.053 + glow * 0.81);
  space += stars(screen + u_drift * 0.135, 39.0, 0.22 + glow * 0.36);
  if (u_detail > 0.5) {
    space = giant(space, screen, ocean, dawn);
    space = satellite(space, screen, dawn);
    space += stars(screen + u_drift * 0.30, 86.0, 0.44);
  }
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
