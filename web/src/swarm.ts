/// <reference types="@webgpu/types" />
/// <reference types="vite/client" />
import type { Game } from '../wasm/prism.js';
import type { VisualQuality } from './renderer.js';
import { MAX_SWARM, SwarmBudget, deferSwarmFrame, poolSize } from './swarmBudget.js';
import code from './swarm.wgsl?raw';

const BODY_BYTES = 12;
const FULL_BINDING = MAX_SWARM * BODY_BYTES;
const CONTACT_BYTES = 8;
const REPORT_BYTES = 12;
// The feedback packet is followed by drawIndirect's four u32 arguments
// and a list of visible fighter IDs. Only the first 12 bytes return to Rust.
const DRAW_ARGS = new Uint32Array([4, 0, 0, 0]);
const TILES = 60 * 60;
const MAX_ATTACKS = 4096;
const PASSES = ['histogram', 'prescan', 'scanBlocks', 'scatter', 'maskAttacks', 'advance'] as const;
const U32 = Uint32Array.BYTES_PER_ELEMENT;
const format = new Intl.NumberFormat('en-US');

interface Resources {
  live: GPUBuffer;
  sorted: GPUBuffer;
  report: GPUBuffer;
  simulation: GPUBindGroup;
  fighters: GPUBindGroup;
  capacity: number;
}

async function initialize(device: GPUDevice, canvas: HTMLCanvasElement) {
  const context = canvas.getContext('webgpu');
  if (!context) throw new Error('WebGPU canvas unavailable');
  const format = navigator.gpu.getPreferredCanvasFormat();
  context.configure({ device, format, alphaMode: 'premultiplied' });
  const module = device.createShaderModule({ code, label: 'Prism swarm' });
  const bindings = device.createBindGroupLayout({
    entries: Array.from({ length: 9 }, (_, binding) => ({
      binding, visibility: GPUShaderStage.COMPUTE,
      buffer: { type: binding === 0 ? 'uniform' : binding === 6 ? 'read-only-storage' : 'storage' },
    })),
  });
  const layout = device.createPipelineLayout({ bindGroupLayouts: [bindings] });
  const compute = Promise.all(PASSES.map(entryPoint => device.createComputePipelineAsync({
    label: entryPoint, layout, compute: { module, entryPoint },
  })));
  const blend: GPUBlendComponent = { srcFactor: 'one', dstFactor: 'one-minus-src-alpha' };
  const render = (vertex: string, fragment: string) => device.createRenderPipelineAsync({
    layout: 'auto', label: vertex,
    primitive: { topology: 'triangle-strip' },
    vertex: { module, entryPoint: vertex },
    fragment: { module, entryPoint: fragment, targets: [{ format, blend: { color: blend, alpha: blend } }] },
  });
  const [passes, fighter, burst] = await Promise.all([compute, render('fighter', 'hull'), render('burst', 'flare')]);
  const [histogram, prescan, scanBlocks, scatter, maskAttacks, advance] = passes;
  const flags = GPUBufferUsage;
  const storage = flags.STORAGE | flags.COPY_DST;
  const alloc = (size: number, usage = storage) => device.createBuffer({ size, usage });
  const frame = alloc(80, flags.UNIFORM | flags.COPY_DST);
  const bins = alloc(512 * 512 * U32);
  const sums = alloc(1024 * U32);
  const readback = alloc(REPORT_BYTES, flags.MAP_READ | flags.COPY_DST);
  const attacks = alloc(MAX_ATTACKS * 32);
  // One summary per tile, followed by a bit for each local attack.
  const masks = alloc(TILES * (1 + MAX_ATTACKS / 32) * U32);
  const sparks = alloc(8 * TILES * U32);
  const entry = (binding: number, buffer: GPUBuffer) => ({ binding, resource: { buffer } });
  const flashes = device.createBindGroup({
    layout: burst.getBindGroupLayout(0), entries: [entry(0, frame), entry(10, sparks)],
  });

  // Only reserve a few thousand bodies at startup. Grow geometrically, keeping
  // persistent identities and health on the device throughout the copy.
  function allocate(encoder: GPUCommandEncoder, count: number, previous: number, old?: Resources) {
    const capacity = poolSize(count);
    const live = alloc(capacity * BODY_BYTES, storage | flags.COPY_SRC);
    const sorted = alloc(capacity * CONTACT_BYTES);
    const report = alloc(REPORT_BYTES + DRAW_ARGS.byteLength + capacity * U32,
      storage | flags.COPY_SRC | flags.INDIRECT);
    device.queue.writeBuffer(report, REPORT_BYTES, DRAW_ARGS);
    if (old && previous) {
      encoder.copyBufferToBuffer(old.live, 0, live, 0, Math.min(count, previous) * BODY_BYTES);
      encoder.copyBufferToBuffer(old.report, 0, report, 0, REPORT_BYTES);
    }
    const simulation = device.createBindGroup({
      layout: bindings,
      entries: [frame, live, sorted, bins, sums, report, attacks, masks, sparks].map((b, i) => entry(i, b)),
    });
    const fighters = device.createBindGroup({
      layout: fighter.getBindGroupLayout(0), entries: [entry(0, frame), entry(9, live), entry(11, report)],
    });
    return { capacity, live, sorted, report, simulation, fighters };
  }
  // A standard 128 MiB binding still supports the original 10M curve.
  const budget = new SwarmBudget(device.limits.maxStorageBufferBindingSize >= FULL_BINDING
    ? MAX_SWARM : 10_000_000);
  return {
    device, context, allocate, budget, frame, attacks, readback, sparks, bins, fighter, burst, flashes,
    histogram, prescan, scanBlocks, scatter, maskAttacks, advance,
  };
}

type GPUState = Awaited<ReturnType<typeof initialize>>;

// WebGL2 owns the game and stays playable when WebGPU isn't available.
// Only attack records and a 12-byte asynchronous feedback packet cross the bus.
export class Swarm {
  private gpu?: GPUState;
  private pools?: Resources;
  private practice = false;
  private inputs = new ArrayBuffer(80);
  private floats = new Float32Array(this.inputs);
  private words = new Uint32Array(this.inputs);
  private epoch = 0;
  private tick = 0;
  private backlog = 0;
  private underused = 0;
  private pending = false;
  private nextRead = 0;
  private nextDisplay = 0;
  private feedback?: { kills: number; contacts: number; target: number; count: number };
  private failed = false;
  private enabled = false;
  private count = 0;
  get active() { return this.gpu ? this.count : 0; }
  shouldDefer(elapsed: number) {
    return deferSwarmFrame(this.active, this.backlog, elapsed);
  }
  peak = 0;

  constructor(private canvas: HTMLCanvasElement, private counter: HTMLElement) {
    if (navigator.gpu) void this.boot();
  }

  private async boot() {
    let device: GPUDevice | undefined;
    try {
      const adapter = await navigator.gpu.requestAdapter();
      if (!adapter || adapter.info?.isFallbackAdapter) return;
      // Request only the limit needed by the largest binding. Storage
      // itself grows on demand, so launch and smaller runs stay cheap.
      const extended = adapter.limits.maxStorageBufferBindingSize >= FULL_BINDING &&
        adapter.limits.maxBufferSize >= FULL_BINDING;
      device = await adapter.requestDevice(extended ? {
        requiredLimits: { maxStorageBufferBindingSize: FULL_BINDING },
      } : {});
      device.addEventListener('uncapturederror', event => this.disable(event.error));
      void device.lost.then(info => this.disable(info.message));
      const gpu = await initialize(device, this.canvas);
      gpu.budget.reset(this.practice);
      if (!this.failed) this.gpu = gpu;
      else device.destroy();
    } catch (error) {
      this.disable(error);
      device?.destroy();
    }
  }

  private disable(error: unknown) {
    if (this.failed) return;
    this.failed = true;
    console.warn('Swarm offline. Continuing with the tactical fleet.', error);
    this.gpu?.device.destroy();
    this.gpu = undefined;
    this.pools = undefined;
    this.canvas.hidden = this.counter.hidden = true;
    this.counter.dataset.active = '0';
    this.feedback = undefined;
  }

  reset(practice = false) {
    ++this.epoch;
    this.pools?.live.destroy();
    this.pools?.sorted.destroy();
    this.pools?.report.destroy();
    this.pools = undefined;
    this.practice = practice;
    this.gpu?.budget.reset(practice);
    this.underused = 0;
    this.feedback = undefined;
    this.count = this.tick = this.peak = this.nextRead = this.nextDisplay = 0;
    this.enabled = false;
    this.canvas.hidden = this.counter.hidden = true;
    this.counter.dataset.active = '0';
  }

  beforeUpdate(game: Game) {
    // Blitz uses only the boss and its own reinforcements. reset() retires
    // the previous run's pools and discards late feedback.
    if (game.is_blitz()) return;
    if (this.enabled !== !!this.gpu) {
      this.enabled = !!this.gpu;
      game.set_swarm_active(this.enabled);
    }
    const packet = this.feedback;
    if (!packet || !this.enabled) return;
    this.feedback = undefined;
    game.swarm_feedback(packet.kills, packet.contacts, packet.count);
    if (packet.target) {
      game.swarm_target((packet.target & 2047) - 1024, ((packet.target >>> 11) & 2047) - 1024);
    }
  }

  private async collect(gpu: GPUState, count: number) {
    const epoch = this.epoch;
    this.pending = true;
    try {
      await gpu.readback.mapAsync(GPUMapMode.READ);
      const [kills, contacts, target] = new Uint32Array(gpu.readback.getMappedRange());
      gpu.readback.unmap();
      if (epoch === this.epoch && this.gpu === gpu) this.feedback = { kills, contacts, target, count };
    } catch (error) {
      this.disable(error);
    } finally {
      this.pending = false;
    }
  }

  step(game: Game, memory: WebAssembly.Memory, dt: number, wall: number,
       width: number, height: number, quality: VisualQuality) {
    if (!this.gpu || !this.enabled || game.is_dead() || dt <= 0) return;
    try {
      this.draw(this.gpu, game, memory, dt, wall, width, height, quality);
    } catch (error) {
      this.disable(error);
    }
  }

  private draw(g: GPUState, game: Game, memory: WebAssembly.Memory, dt: number, wall: number,
               width: number, height: number, quality: VisualQuality) {
    const time = game.timer();
    const count = g.budget.sample(wall, time, game.is_rush(), quality, this.backlog);
    const radius = game.arena_radius();
    const halfDiagonal = Math.hypot(width, height) * .5;
    const extent = radius * Math.asin(Math.min(.98, halfDiagonal / radius)) + 85;
    const field = Math.min(1770, Math.max(555, extent, Math.sqrt(count) * 1.12));
    const n = Math.min(MAX_ATTACKS, game.swarm_attacks_len());
    const reduced = quality === 'reduced';
    if (this.canvas.width !== width || this.canvas.height !== height) {
      this.canvas.width = Math.max(1, width);
      this.canvas.height = Math.max(1, height);
    }
    this.canvas.hidden = false;
    this.words.set([count, this.count, this.tick, n]);
    this.floats.set([
      Math.min(1/30, dt), time, radius, field,
      game.swarm_shift_x(), game.swarm_shift_y(), width, height,
      game.shake_x(), game.shake_y(), Math.min(2, game.pressure() + Math.max(0, time - 900) / 300),
      Math.max(.2, .8 / Math.sqrt(1 + count / 140_000)),
    ], 4);
    const read = !this.pending && time >= this.nextRead;
    this.words.set([game.seed(), game.inventory_level(8), game.active_synergy_bits() & 1, +read], 16);
    const { queue } = g.device;
    queue.writeBuffer(g.frame, 0, this.inputs);
    if (n) queue.writeBuffer(g.attacks, 0, memory.buffer, game.swarm_attacks_ptr(), n * 32);
    const encoder = g.device.createCommandEncoder();
    const old = this.pools;
    // Release oversized buffers after sustained pressure or a manual
    // quality change. Keep slack for a rebound without another copy.
    this.underused = old && old.capacity >= 500_000 && count < old.capacity / 4
      ? this.underused + Math.min(wall, .1) : 0;
    if (!old || old.capacity < count || this.underused >= 5) {
      this.pools = g.allocate(encoder, this.underused >= 5 ? count * 2 : count, this.count, old);
      this.underused = 0;
    }
    const pool = this.pools!;
    if (!this.tick) {
      encoder.clearBuffer(pool.report, 0, REPORT_BYTES);
      encoder.clearBuffer(g.sparks);
    } else {
      encoder.clearBuffer(g.sparks, (this.tick % 8) * TILES * U32, TILES * U32);
    }
    encoder.clearBuffer(pool.report, REPORT_BYTES + U32, U32);
    encoder.clearBuffer(g.bins);
    // Keep each axis within WebGPU's standard 65,535-workgroup limit.
    // All three per-fighter passes flatten this same grid in fighterIndex.
    const rows = Math.ceil(count / (65_535 * 128));
    const columns = Math.ceil(count / (rows * 128));
    const sim = encoder.beginComputePass();
    sim.setBindGroup(0, pool.simulation);
    sim.setPipeline(g.histogram); sim.dispatchWorkgroups(columns, rows);
    sim.setPipeline(g.prescan); sim.dispatchWorkgroups(1024);
    sim.setPipeline(g.scanBlocks); sim.dispatchWorkgroups(1);
    sim.setPipeline(g.scatter); sim.dispatchWorkgroups(columns, rows);
    if (n) { sim.setPipeline(g.maskAttacks); sim.dispatchWorkgroups(TILES); }
    sim.setPipeline(g.advance); sim.dispatchWorkgroups(columns, rows);
    sim.end();

    const pass = encoder.beginRenderPass({ colorAttachments: [{
      view: g.context.getCurrentTexture().createView(), loadOp: 'clear', storeOp: 'store',
      clearValue: [0, 0, 0, 0],
    }] });
    pass.setPipeline(g.fighter);
    pass.setBindGroup(0, pool.fighters);
    pass.drawIndirect(pool.report, REPORT_BYTES);
    if (!reduced) {
      pass.setPipeline(g.burst);
      pass.setBindGroup(0, g.flashes);
      pass.draw(4, 8 * TILES);
    }
    pass.end();

    // Never block the game on mapAsync. Pause, draft and death screens
    // leave the counters intact until the next unpaused simulation step.
    if (read) {
      encoder.copyBufferToBuffer(pool.report, 0, g.readback, 0, REPORT_BYTES);
      encoder.clearBuffer(pool.report, 0, REPORT_BYTES);
      this.nextRead = time + .056;
    }
    queue.submit([encoder.finish()]);
    if (old && old !== pool) {
      old.live.destroy();
      old.sorted.destroy();
      old.report.destroy();
    }
    this.backlog++;
    void queue.onSubmittedWorkDone().then(() => --this.backlog, err => this.disable(err));
    if (read) void this.collect(g, count);
    this.tick++;
    this.count = count;
    this.peak = Math.max(this.peak, count);
    if (time >= this.nextDisplay) {
      this.nextDisplay = time + .18;
      this.counter.dataset.active = String(count);
      this.counter.textContent = format.format(count) + ' SWARM';
      this.counter.hidden = false;
    }
  }
}
