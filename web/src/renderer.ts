// WebGL2 Optical Renderer for Prism:
//   Pass 1: Parallax starfield + spherical grid → HDR FBO
//   Pass 2: Additive beams followed by premultiplied faceted geometry → HDR FBO
//   Pass 3: 4-level Dual Kawase Bloom Pyramid (1/2 → 1/4 → 1/8 → 1/16 → 1/8 → 1/4 → 1/2)
//   Pass 4: Optical tone-mapped composite + temporal persistence + combat flashes → screen
//   Pass 5: Rotate scene and persistence buffers
//
// Includes full WebGL context-loss & automatic restoration recovery, plus
// configurable visual FX intensity ('high' | 'balanced' | 'reduced').

import { FlightBudget, Flights, flightVao, FLIGHT_VERT, FLIGHT_FRAG, SQUAD_STRIDE } from './fleet.js';
import { circleStrip, RING_VERTICES } from './ring.js';
import {
  BEAM_FRAG,
  BEAM_VERT,
  BLOOM_PREFILTER_FRAG,
  CIRCLE_FRAG,
  CIRCLE_VERT,
  COMPOSITE_FRAG,
  FULLSCREEN_VERT,
  GRID_FRAG,
  KAWASE_DOWN_FRAG,
  KAWASE_UP_FRAG,
  NEBULA_FRAG,
} from './shaders.js';

const CIRCLE_STRIDE_FLOATS = 9;
const BEAM_STRIDE_FLOATS = 10;
const CIRCLE_STRIDE = CIRCLE_STRIDE_FLOATS * 4;
const BEAM_STRIDE = BEAM_STRIDE_FLOATS * 4;

const BLOOM_LEVELS = 4;
// Upsample weights indexed by destination level, from finest to coarsest.
const BLOOM_UP_WEIGHTS = [0.65, 0.72, 0.78];

export type VisualQuality = 'high' | 'balanced' | 'reduced';

interface FBO {
  fb: WebGLFramebuffer;
  tex: WebGLTexture;
  w: number;
  h: number;
}

export interface RenderFxParams {
  intensity: number;
  screenFlash: number;
  damageFlash: number;
  lowHp: number;
  bossMood: number;
  duel: number;
  core: number;
  elapsed: number;
}

export class Renderer {
  private gl: WebGL2RenderingContext;
  private halfFloat = false;
  private contextLost = false;
  private quality: VisualQuality = 'high';

  private flightProg!: WebGLProgram;
  private flightStream!: WebGLBuffer;
  private flightVao!: WebGLVertexArrayObject;
  private flightView!: WebGLUniformLocation | null;
  private flightLod!: WebGLUniformLocation | null;
  private budget = new FlightBudget();
  public spriteCount = 0;
  public peakSprites = 0;

  private gridProg!: WebGLProgram;
  private circleProg!: WebGLProgram;
  private beamProg!: WebGLProgram;
  private prefilterProg!: WebGLProgram;
  private kawaseDownProg!: WebGLProgram;
  private kawaseUpProg!: WebGLProgram;
  private compositeProg!: WebGLProgram;
  private nebula!: WebGLTexture;
  private prevNormal: [number, number, number] | null = null;
  private driftX = 0;
  private driftY = 0;

  private circleVao!: WebGLVertexArrayObject;
  private beamVao!: WebGLVertexArrayObject;
  private fsVao!: WebGLVertexArrayObject;

  private circleInstanceBuf!: WebGLBuffer;
  private beamInstanceBuf!: WebGLBuffer;

  private sceneFbo: FBO | null = null;
  private persistFbo: FBO | null = null;
  private bloomFbos: FBO[] = [];
  private fboW = 0;
  private fboH = 0;

  // Cached uniform locations.
  private uGridRes!: WebGLUniformLocation | null;
  private uGridDetail!: WebGLUniformLocation | null;
  private uGridDrift!: WebGLUniformLocation | null;
  private uGridNebula!: WebGLUniformLocation | null;
  private uGridCamNormal!: WebGLUniformLocation | null;
  private uGridCamEast!: WebGLUniformLocation | null;
  private uGridCamNorth!: WebGLUniformLocation | null;
  private uGridShake!: WebGLUniformLocation | null;
  private uGridRadius!: WebGLUniformLocation | null;
  private uGridTime!: WebGLUniformLocation | null;
  private uGridIntensity!: WebGLUniformLocation | null;
  private uGridDuel!: WebGLUniformLocation | null;
  private uGridBossMood!: WebGLUniformLocation | null;

  private uCircleRes!: WebGLUniformLocation | null;
  private uCircleCam!: WebGLUniformLocation | null;
  private uCircleShake!: WebGLUniformLocation | null;
  private uCircleRadius!: WebGLUniformLocation | null;
  private uRingDensity!: WebGLUniformLocation | null;
  private uCircleCore!: WebGLUniformLocation | null;
  private uCircleDetail!: WebGLUniformLocation | null;
  private uCircleParticleGain!: WebGLUniformLocation | null;
  private uCircleTime!: WebGLUniformLocation | null;

  private uBeamRes!: WebGLUniformLocation | null;
  private uBeamCam!: WebGLUniformLocation | null;
  private uBeamShake!: WebGLUniformLocation | null;
  private uBeamRadius!: WebGLUniformLocation | null;
  private uBeamDetail!: WebGLUniformLocation | null;
  private uBeamTime!: WebGLUniformLocation | null;
  private uBeamDensity!: WebGLUniformLocation | null;

  private uPreTex!: WebGLUniformLocation | null;
  private uPreTexel!: WebGLUniformLocation | null;

  private uDownTex!: WebGLUniformLocation | null;
  private uDownTexel!: WebGLUniformLocation | null;

  private uUpTex!: WebGLUniformLocation | null;
  private uUpTexel!: WebGLUniformLocation | null;
  private uUpWeight!: WebGLUniformLocation | null;

  private uCompScene!: WebGLUniformLocation | null;
  private uCompBloom!: WebGLUniformLocation | null;
  private uCompPrev!: WebGLUniformLocation | null;
  private uCompTime!: WebGLUniformLocation | null;
  private uCompIntensity!: WebGLUniformLocation | null;
  private uCompBloomScale!: WebGLUniformLocation | null;
  private uCompScreenFlash!: WebGLUniformLocation | null;
  private uCompDamageFlash!: WebGLUniformLocation | null;
  private uCompLowHp!: WebGLUniformLocation | null;

  constructor(canvas: HTMLCanvasElement) {
    const gl = canvas.getContext('webgl2', {
      alpha: false,
      antialias: false,
      depth: false,
      stencil: false,
      powerPreference: 'high-performance',
    });
    if (!gl) {
      throw new Error('WebGL2 is required — please use a modern browser.');
    }
    this.gl = gl;

    // WebGL context loss / restore resilience.
    canvas.addEventListener('webglcontextlost', (e) => {
      e.preventDefault();
      this.contextLost = true;
    });
    canvas.addEventListener('webglcontextrestored', () => {
      this.fboW = 0;
      this.fboH = 0;
      this.sceneFbo = null;
      this.persistFbo = null;
      this.bloomFbos = [];
      this.initResources();
      this.contextLost = false;
    });

    this.initResources();
  }

  public setQuality(q: VisualQuality): void {
    this.quality = q;
    this.budget.reset();
  }

  public resetStats(): void {
    this.spriteCount = this.peakSprites = 0;
    this.budget.reset();
  }

  public sampleFrame(seconds: number): void {
    this.budget.sample(seconds);
  }

  public getQuality(): VisualQuality {
    return this.quality;
  }

  private bloomScale(): number {
    if (this.quality === 'reduced') return 0.42;
    if (this.quality === 'balanced') return 0.72;
    return 1.0;
  }

  private initResources(): void {
    const gl = this.gl;
    this.halfFloat = gl.getExtension('EXT_color_buffer_float') !== null;

    this.flightProg = this.buildProgram(FLIGHT_VERT, FLIGHT_FRAG);
    this.flightStream = gl.createBuffer()!;
    this.flightVao = flightVao(gl, this.flightStream);
    this.flightView = gl.getUniformLocation(this.flightProg, 'u_view');
    this.flightLod = gl.getUniformLocation(this.flightProg, 'u_lod');
    this.gridProg = this.buildProgram(FULLSCREEN_VERT, GRID_FRAG);
    this.circleProg = this.buildProgram(CIRCLE_VERT, CIRCLE_FRAG);
    this.beamProg = this.buildProgram(BEAM_VERT, BEAM_FRAG);
    this.prefilterProg = this.buildProgram(FULLSCREEN_VERT, BLOOM_PREFILTER_FRAG);
    this.kawaseDownProg = this.buildProgram(FULLSCREEN_VERT, KAWASE_DOWN_FRAG);
    this.kawaseUpProg = this.buildProgram(FULLSCREEN_VERT, KAWASE_UP_FRAG);
    this.compositeProg = this.buildProgram(FULLSCREEN_VERT, COMPOSITE_FRAG);

    // Uniform lookups.
    this.uGridRes = gl.getUniformLocation(this.gridProg, 'u_resolution');
    this.uGridDetail = gl.getUniformLocation(this.gridProg, 'u_detail');
    this.uGridDrift = gl.getUniformLocation(this.gridProg, 'u_drift');
    this.uGridNebula = gl.getUniformLocation(this.gridProg, 'u_nebula');
    gl.useProgram(this.gridProg);
    gl.uniform1f(gl.getUniformLocation(this.gridProg, 'u_dither'), this.halfFloat ? 0 : 1 / 255);
    this.uGridCamNormal = gl.getUniformLocation(this.gridProg, 'u_cam_normal');
    this.uGridCamEast = gl.getUniformLocation(this.gridProg, 'u_cam_east');
    this.uGridCamNorth = gl.getUniformLocation(this.gridProg, 'u_cam_north');
    this.uGridShake = gl.getUniformLocation(this.gridProg, 'u_shake');
    this.uGridRadius = gl.getUniformLocation(this.gridProg, 'u_arena_radius');
    this.uGridTime = gl.getUniformLocation(this.gridProg, 'u_time');
    this.uGridIntensity = gl.getUniformLocation(this.gridProg, 'u_intensity');
    this.uGridDuel = gl.getUniformLocation(this.gridProg, 'u_duel');
    this.uGridBossMood = gl.getUniformLocation(this.gridProg, 'u_boss_mood');

    // Texture unit 0 stays bound to the nebula atlas through both draw passes.
    gl.useProgram(this.circleProg);
    gl.uniform1i(gl.getUniformLocation(this.circleProg, 'u_nebula'), 0);
    this.uCircleRes = gl.getUniformLocation(this.circleProg, 'u_resolution');
    this.uCircleCam = gl.getUniformLocation(this.circleProg, 'u_camera');
    this.uCircleShake = gl.getUniformLocation(this.circleProg, 'u_shake');
    this.uCircleRadius = gl.getUniformLocation(this.circleProg, 'u_arena_radius');
    this.uRingDensity = gl.getUniformLocation(this.circleProg, 'u_ring_density');
    this.uCircleCore = gl.getUniformLocation(this.circleProg, 'u_core');
    this.uCircleDetail = gl.getUniformLocation(this.circleProg, 'u_detail');
    this.uCircleParticleGain = gl.getUniformLocation(this.circleProg, 'u_particle_gain');
    this.uCircleTime = gl.getUniformLocation(this.circleProg, 'u_time');

    this.uBeamRes = gl.getUniformLocation(this.beamProg, 'u_resolution');
    this.uBeamCam = gl.getUniformLocation(this.beamProg, 'u_camera');
    this.uBeamShake = gl.getUniformLocation(this.beamProg, 'u_shake');
    this.uBeamRadius = gl.getUniformLocation(this.beamProg, 'u_arena_radius');
    this.uBeamDetail = gl.getUniformLocation(this.beamProg, 'u_detail');
    this.uBeamTime = gl.getUniformLocation(this.beamProg, 'u_time');
    this.uBeamDensity = gl.getUniformLocation(this.beamProg, 'u_beam_density');

    this.uPreTex = gl.getUniformLocation(this.prefilterProg, 'u_tex');
    this.uPreTexel = gl.getUniformLocation(this.prefilterProg, 'u_texel');

    this.uDownTex = gl.getUniformLocation(this.kawaseDownProg, 'u_tex');
    this.uDownTexel = gl.getUniformLocation(this.kawaseDownProg, 'u_texel');

    this.uUpTex = gl.getUniformLocation(this.kawaseUpProg, 'u_tex');
    this.uUpTexel = gl.getUniformLocation(this.kawaseUpProg, 'u_texel');
    this.uUpWeight = gl.getUniformLocation(this.kawaseUpProg, 'u_weight');

    this.uCompScene = gl.getUniformLocation(this.compositeProg, 'u_scene');
    this.uCompBloom = gl.getUniformLocation(this.compositeProg, 'u_bloom');
    this.uCompPrev = gl.getUniformLocation(this.compositeProg, 'u_prev');
    this.uCompTime = gl.getUniformLocation(this.compositeProg, 'u_time');
    this.uCompIntensity = gl.getUniformLocation(this.compositeProg, 'u_intensity');
    this.uCompBloomScale = gl.getUniformLocation(this.compositeProg, 'u_bloom_scale');
    this.uCompScreenFlash = gl.getUniformLocation(this.compositeProg, 'u_screen_flash');
    this.uCompDamageFlash = gl.getUniformLocation(this.compositeProg, 'u_damage_flash');
    this.uCompLowHp = gl.getUniformLocation(this.compositeProg, 'u_low_hp');

    // Shared unit quad (-1..1).
    const quadVerts = new Float32Array([-1, -1, 1, -1, -1, 1, 1, 1]);
    const quadBuf = gl.createBuffer()!;
    gl.bindBuffer(gl.ARRAY_BUFFER, quadBuf);
    gl.bufferData(gl.ARRAY_BUFFER, quadVerts, gl.STATIC_DRAW);

    // Shared fullscreen VAO.
    this.fsVao = gl.createVertexArray()!;
    gl.bindVertexArray(this.fsVao);
    gl.bindBuffer(gl.ARRAY_BUFFER, quadBuf);
    gl.enableVertexAttribArray(0);
    gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0);

    this.nebula = this.bakeNebula();

    // Circle / SDF shape VAO (9 floats = 36 bytes per instance).
    this.circleInstanceBuf = gl.createBuffer()!;
    this.circleVao = gl.createVertexArray()!;
    gl.bindVertexArray(this.circleVao);
    gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer()!);
    gl.bufferData(gl.ARRAY_BUFFER, circleStrip(), gl.STATIC_DRAW);
    gl.enableVertexAttribArray(0);
    gl.vertexAttribPointer(0, 4, gl.FLOAT, false, 0, 0);

    gl.bindBuffer(gl.ARRAY_BUFFER, this.circleInstanceBuf);
    gl.enableVertexAttribArray(1);
    gl.vertexAttribPointer(1, 2, gl.FLOAT, false, CIRCLE_STRIDE, 0);
    gl.vertexAttribDivisor(1, 1);

    gl.enableVertexAttribArray(2);
    gl.vertexAttribPointer(2, 1, gl.FLOAT, false, CIRCLE_STRIDE, 8);
    gl.vertexAttribDivisor(2, 1);

    gl.enableVertexAttribArray(3);
    gl.vertexAttribPointer(3, 4, gl.FLOAT, false, CIRCLE_STRIDE, 12);
    gl.vertexAttribDivisor(3, 1);

    gl.enableVertexAttribArray(4);
    gl.vertexAttribPointer(4, 1, gl.FLOAT, false, CIRCLE_STRIDE, 28);
    gl.vertexAttribDivisor(4, 1);

    gl.enableVertexAttribArray(5);
    gl.vertexAttribPointer(5, 1, gl.FLOAT, false, CIRCLE_STRIDE, 32);
    gl.vertexAttribDivisor(5, 1);

    // Beam VAO (10 floats = 40 bytes per instance).
    this.beamInstanceBuf = gl.createBuffer()!;
    this.beamVao = gl.createVertexArray()!;
    gl.bindVertexArray(this.beamVao);
    gl.bindBuffer(gl.ARRAY_BUFFER, quadBuf);
    gl.enableVertexAttribArray(0);
    gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0);

    gl.bindBuffer(gl.ARRAY_BUFFER, this.beamInstanceBuf);
    gl.enableVertexAttribArray(1);
    gl.vertexAttribPointer(1, 2, gl.FLOAT, false, BEAM_STRIDE, 0);
    gl.vertexAttribDivisor(1, 1);

    gl.enableVertexAttribArray(2);
    gl.vertexAttribPointer(2, 2, gl.FLOAT, false, BEAM_STRIDE, 8);
    gl.vertexAttribDivisor(2, 1);

    gl.enableVertexAttribArray(3);
    gl.vertexAttribPointer(3, 1, gl.FLOAT, false, BEAM_STRIDE, 16);
    gl.vertexAttribDivisor(3, 1);

    gl.enableVertexAttribArray(4);
    gl.vertexAttribPointer(4, 4, gl.FLOAT, false, BEAM_STRIDE, 20);
    gl.vertexAttribDivisor(4, 1);

    gl.enableVertexAttribArray(5);
    gl.vertexAttribPointer(5, 1, gl.FLOAT, false, BEAM_STRIDE, 36);
    gl.vertexAttribDivisor(5, 1);

    gl.bindVertexArray(null);
  }

  private bakeNebula(): WebGLTexture {
    const gl = this.gl;
    const program = this.buildProgram(FULLSCREEN_VERT, NEBULA_FRAG);
    const size = 1024;
    const texture = gl.createTexture()!;
    gl.bindTexture(gl.TEXTURE_2D, texture);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, size, size, 0, gl.RGBA, gl.UNSIGNED_BYTE, null);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR);
    const fb = gl.createFramebuffer()!;
    gl.bindFramebuffer(gl.FRAMEBUFFER, fb);
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, texture, 0);
    gl.viewport(0, 0, size, size);
    gl.useProgram(program);
    gl.bindVertexArray(this.fsVao);
    gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    gl.generateMipmap(gl.TEXTURE_2D);
    gl.deleteFramebuffer(fb);
    gl.deleteProgram(program);
    return texture;
  }

  private compileShader(type: number, src: string): WebGLShader {
    const gl = this.gl;
    const shader = gl.createShader(type)!;
    gl.shaderSource(shader, src);
    gl.compileShader(shader);
    if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS)) {
      const log = gl.getShaderInfoLog(shader) ?? 'unknown shader error';
      gl.deleteShader(shader);
      throw new Error(`Shader compile failed: ${log}`);
    }
    return shader;
  }

  private buildProgram(vertSrc: string, fragSrc: string): WebGLProgram {
    const gl = this.gl;
    const vs = this.compileShader(gl.VERTEX_SHADER, vertSrc);
    const fs = this.compileShader(gl.FRAGMENT_SHADER, fragSrc);
    const prog = gl.createProgram()!;
    gl.attachShader(prog, vs);
    gl.attachShader(prog, fs);
    gl.linkProgram(prog);
    gl.deleteShader(vs);
    gl.deleteShader(fs);
    if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) {
      const log = gl.getProgramInfoLog(prog) ?? 'unknown link error';
      gl.deleteProgram(prog);
      throw new Error(`Program link failed: ${log}`);
    }
    return prog;
  }

  private makeFbo(w: number, h: number): FBO {
    const gl = this.gl;
    const tex = gl.createTexture()!;
    gl.bindTexture(gl.TEXTURE_2D, tex);
    const internalFormat = this.halfFloat ? gl.RGBA16F : gl.RGBA8;
    const type = this.halfFloat ? gl.HALF_FLOAT : gl.UNSIGNED_BYTE;
    gl.texImage2D(gl.TEXTURE_2D, 0, internalFormat, w, h, 0, gl.RGBA, type, null);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);

    const fb = gl.createFramebuffer()!;
    gl.bindFramebuffer(gl.FRAMEBUFFER, fb);
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, tex, 0);
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    return { fb, tex, w, h };
  }

  private destroyFbo(fbo: FBO | null): void {
    if (!fbo) return;
    this.gl.deleteFramebuffer(fbo.fb);
    this.gl.deleteTexture(fbo.tex);
  }

  private ensureFbos(w: number, h: number): void {
    const levels = this.quality === 'reduced' ? 1 : this.quality === 'balanced' ? 3 : BLOOM_LEVELS;
    if (w === this.fboW && h === this.fboH && this.bloomFbos.length === levels && this.sceneFbo) return;
    this.destroyFbo(this.sceneFbo);
    this.destroyFbo(this.persistFbo);
    for (const fbo of this.bloomFbos) this.destroyFbo(fbo);
    this.bloomFbos = [];

    this.sceneFbo = this.makeFbo(w, h);
    this.persistFbo = this.makeFbo(w, h);

    // Clear persistence buffer on resize.
    const gl = this.gl;
    gl.bindFramebuffer(gl.FRAMEBUFFER, this.persistFbo.fb);
    gl.viewport(0, 0, w, h);
    gl.clearColor(0, 0, 0, 1);
    gl.clear(gl.COLOR_BUFFER_BIT);

    // Build up to four Dual Kawase levels, from half to 1/16 resolution.
    let bw = w;
    let bh = h;
    for (let i = 0; i < levels; i++) {
      bw = Math.max(2, bw >> 1);
      bh = Math.max(2, bh >> 1);
      this.bloomFbos.push(this.makeFbo(bw, bh));
    }

    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    this.fboW = w;
    this.fboH = h;
  }

  public render(
    pixelW: number,
    pixelH: number,
    viewW: number,
    viewH: number,
    camera: [number, number],
    circleData: Float32Array,
    circleCount: number,
    beamData: Float32Array,
    beamCount: number,
    shake: [number, number],
    time: number,
    arenaRadius: number,
    fx: RenderFxParams,
    camBasis?: readonly [number, number, number, number, number, number, number, number, number],
    flights?: Flights,
  ): void {
    if (this.contextLost || pixelW < 2 || pixelH < 2) return;
    const gl = this.gl;
    // Keep the final canvas and overlay at native resolution. Reduced effects
    // render the offscreen scene once per CSS pixel, important on HiDPI phones.
    const density = this.quality === 'high' ? 2 : this.quality === 'balanced' ? 1.5 : 1;
    const sceneW = Math.min(pixelW, Math.ceil(viewW * density));
    const sceneH = Math.min(pixelH, Math.ceil(viewH * density));
    this.ensureFbos(sceneW, sceneH);

    const sceneFbo = this.sceneFbo!;
    const persistFbo = this.persistFbo!;

    let cnx: number, cny: number, cnz: number;
    let cex: number, cey: number, cez: number;
    let cux: number, cuy: number, cuz: number;
    if (camBasis) {
      [cnx, cny, cnz, cex, cey, cez, cux, cuy, cuz] = camBasis;
    } else {
      const rSafe = Math.max(arenaRadius, 1.0);
      const camLon = camera[0] / rSafe;
      const camLat = camera[1] / rSafe;
      const sLon = Math.sin(camLon);
      const cLon = Math.cos(camLon);
      const sLat = Math.sin(camLat);
      const cLat = Math.cos(camLat);
      cnx = sLon * cLat; cny = sLat; cnz = cLon * cLat;
      cex = cLon; cey = 0.0; cez = -sLon;
      cux = -sLon * sLat; cuy = cLat; cuz = -cLon * sLat;
    }

    // Integrate local travel instead of using longitude as a UV offset.
    // This keeps distant stars continuous across the seam and at the poles.
    if (this.prevNormal) {
      const x = cnx - this.prevNormal[0];
      const y = cny - this.prevNormal[1];
      const z = cnz - this.prevNormal[2];
      this.driftX += (x * cex + y * cey + z * cez) * arenaRadius;
      this.driftY += (x * cux + y * cuy + z * cuz) * arenaRadius;
      this.prevNormal[0] = cnx;
      this.prevNormal[1] = cny;
      this.prevNormal[2] = cnz;
    } else {
      this.prevNormal = [cnx, cny, cnz];
    }

    // ── Pass 1: Nebula, starfield and spherical grid → HDR sceneFbo ──
    gl.bindFramebuffer(gl.FRAMEBUFFER, sceneFbo.fb);
    gl.viewport(0, 0, sceneW, sceneH);
    gl.disable(gl.BLEND);
    gl.useProgram(this.gridProg);
    gl.uniform2f(this.uGridRes, viewW, viewH);
    gl.activeTexture(gl.TEXTURE0);
    gl.bindTexture(gl.TEXTURE_2D, this.nebula);
    gl.uniform1i(this.uGridNebula, 0);
    gl.uniform1f(this.uGridDetail, this.bloomScale());
    gl.uniform2f(this.uGridDrift, this.driftX, this.driftY);
    gl.uniform3f(this.uGridCamNormal, cnx, cny, cnz);
    gl.uniform3f(this.uGridCamEast, cex, cey, cez);
    gl.uniform3f(this.uGridCamNorth, cux, cuy, cuz);
    gl.uniform2f(this.uGridShake, shake[0], shake[1]);
    gl.uniform1f(this.uGridRadius, arenaRadius);
    gl.uniform1f(this.uGridTime, fx.elapsed);
    gl.uniform1f(this.uGridIntensity, fx.intensity);
    gl.uniform1f(this.uGridBossMood, fx.bossMood);
    gl.uniform1f(this.uGridDuel, fx.duel);
    gl.bindVertexArray(this.fsVao);
    gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);

    // ── Pass 2: Additive optical beams under faceted solids ──
    gl.enable(gl.BLEND);
    gl.blendFunc(gl.ONE, gl.ONE);

    if (beamCount > 0) {
      // Attenuate overlapping beams as the volley grows.
      const beamDensity = 1.0 / Math.sqrt(1.0 + Math.max(0, beamCount - 14) / 34.0);
      gl.useProgram(this.beamProg);
      gl.uniform2f(this.uBeamRes, viewW, viewH);
      gl.uniform2f(this.uBeamCam, camera[0], camera[1]);
      gl.uniform2f(this.uBeamShake, shake[0], shake[1]);
      gl.uniform1f(this.uBeamRadius, arenaRadius);
      gl.uniform1f(this.uBeamDetail, this.bloomScale());
      gl.uniform1f(this.uBeamTime, fx.elapsed);
      gl.uniform1f(this.uBeamDensity, beamDensity);
      gl.bindVertexArray(this.beamVao);
      gl.bindBuffer(gl.ARRAY_BUFFER, this.beamInstanceBuf);
      gl.bufferData(
        gl.ARRAY_BUFFER,
        beamData, gl.STREAM_DRAW, 0, beamCount * BEAM_STRIDE_FLOATS,
      );
      gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, 4, beamCount);
    }

    gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
    this.spriteCount = circleCount;
    if (flights && flights.count > 0) {
      const detail = this.quality === 'high' ? 1 : this.quality === 'balanced' ? .5 : .18;
      const width = this.budget.width(flights.count, flights.width, detail);
      gl.useProgram(this.flightProg);
      gl.uniform4f(this.flightView, 2/viewW, -2/viewH, shake[0], shake[1]);
      gl.uniform2f(this.flightLod, sceneW/viewW, width);
      gl.bindVertexArray(this.flightVao);
      gl.bindBuffer(gl.ARRAY_BUFFER, this.flightStream);
      gl.bufferData(gl.ARRAY_BUFFER, flights.data, gl.STREAM_DRAW, 0, flights.count * SQUAD_STRIDE);
      gl.drawArraysInstanced(gl.POINTS, 0, width, flights.count);
      this.spriteCount += width * flights.count;
    }
    this.peakSprites = Math.max(this.peakSprites, this.spriteCount);
    if (circleCount > 0) {
      gl.useProgram(this.circleProg);
      gl.uniform2f(this.uCircleRes, viewW, viewH);
      gl.uniform2f(this.uCircleCam, camera[0], camera[1]);
      gl.uniform2f(this.uCircleShake, shake[0], shake[1]);
      gl.uniform1f(this.uCircleRadius, arenaRadius);
      // Late minefields overlap dozens of large, almost empty discs.
      // Earlier waves use just the first four vertices of the same strip.
      const rings = fx.elapsed >= 900;
      gl.uniform1f(this.uRingDensity, rings ? Math.min(sceneW / viewW, sceneH / viewH) : 0);
      // Large volleys can shed thousands of tiny flecks at once.
      const gain = Math.max(0.36, 1 / (1 + Math.max(0, circleCount - 680) / 1650));
      gl.uniform1f(this.uCircleDetail, this.bloomScale());
      gl.uniform1f(this.uCircleParticleGain, gain);
      gl.uniform1f(this.uCircleTime, fx.elapsed);
      gl.uniform1i(this.uCircleCore, fx.core);
      gl.bindVertexArray(this.circleVao);
      gl.bindBuffer(gl.ARRAY_BUFFER, this.circleInstanceBuf);
      gl.bufferData(
        gl.ARRAY_BUFFER,
        circleData, gl.STREAM_DRAW, 0, circleCount * CIRCLE_STRIDE_FLOATS,
      );
      gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, rings ? RING_VERTICES : 4, circleCount);
    }

    // ── Pass 3: Dual Kawase Bloom Pyramid ──
    gl.disable(gl.BLEND);
    gl.bindVertexArray(this.fsVao);

    // 3a. Soft-knee bright-pass prefilter: scene → down[0] (1/2 res).
    const d0 = this.bloomFbos[0]!;
    gl.bindFramebuffer(gl.FRAMEBUFFER, d0.fb);
    gl.viewport(0, 0, d0.w, d0.h);
    gl.useProgram(this.prefilterProg);
    gl.activeTexture(gl.TEXTURE0);
    gl.bindTexture(gl.TEXTURE_2D, sceneFbo.tex);
    gl.uniform1i(this.uPreTex, 0);
    gl.uniform2f(this.uPreTexel, 1 / sceneW, 1 / sceneH);
    gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);

    // 3b. Downsample to the coarsest level.
    gl.useProgram(this.kawaseDownProg);
    gl.uniform1i(this.uDownTex, 0);
    for (let i = 1; i < this.bloomFbos.length; i++) {
      const src = this.bloomFbos[i - 1]!;
      const dst = this.bloomFbos[i]!;
      gl.bindFramebuffer(gl.FRAMEBUFFER, dst.fb);
      gl.viewport(0, 0, dst.w, dst.h);
      gl.bindTexture(gl.TEXTURE_2D, src.tex);
      gl.uniform2f(this.uDownTexel, 1 / src.w, 1 / src.h);
      gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
    }

    // 3c. Blend each coarser octave directly into its finer neighbour.
    // Source and destination are always different levels, so no copies needed.
    gl.enable(gl.BLEND);
    gl.blendFunc(gl.ONE, gl.ONE);
    gl.useProgram(this.kawaseUpProg);
    gl.uniform1i(this.uUpTex, 0);
    for (let i = this.bloomFbos.length - 2; i >= 0; i--) {
      const src = this.bloomFbos[i + 1]!;
      const dst = this.bloomFbos[i]!;
      gl.bindFramebuffer(gl.FRAMEBUFFER, dst.fb);
      gl.viewport(0, 0, dst.w, dst.h);
      gl.bindTexture(gl.TEXTURE_2D, src.tex);
      gl.uniform2f(this.uUpTexel, 1 / src.w, 1 / src.h);
      gl.uniform1f(this.uUpWeight, BLOOM_UP_WEIGHTS[i]);
      gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
    }

    // ── Pass 4: Final Optical Composite → Screen ──
    gl.disable(gl.BLEND);
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    gl.viewport(0, 0, pixelW, pixelH);
    gl.useProgram(this.compositeProg);

    gl.activeTexture(gl.TEXTURE0);
    gl.bindTexture(gl.TEXTURE_2D, sceneFbo.tex);
    gl.uniform1i(this.uCompScene, 0);

    gl.activeTexture(gl.TEXTURE1);
    gl.bindTexture(gl.TEXTURE_2D, d0.tex);
    gl.uniform1i(this.uCompBloom, 1);

    gl.activeTexture(gl.TEXTURE2);
    gl.bindTexture(gl.TEXTURE_2D, persistFbo.tex);
    gl.uniform1i(this.uCompPrev, 2);

    gl.uniform1f(this.uCompTime, time);
    gl.uniform1f(this.uCompIntensity, fx.intensity);
    gl.uniform1f(this.uCompBloomScale, this.bloomScale());
    const flashGain = this.quality === 'reduced' ? 0.34 : 1;
    gl.uniform1f(this.uCompScreenFlash, fx.screenFlash * flashGain);
    gl.uniform1f(this.uCompDamageFlash, fx.damageFlash * flashGain);
    gl.uniform1f(this.uCompLowHp, fx.lowHp);
    gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);

    // ── Pass 5: The current HDR scene is next frame's persistence texture. ──
    this.persistFbo = sceneFbo;
    this.sceneFbo = persistFbo;
    gl.bindVertexArray(null);
  }
}
