// Lightweight 2D Canvas Tactical, Ghost-Sniper & Dead-Eye Overlay layered over WebGL2:
//   - Pink/Magenta Ghost Player Sniper Callsigns, real-player tags & imminent LOCK! warnings
//   - Boss Weakpoint, Prism Lattice Relay & Lunar Curtain click-to-detonate reticles
//   - Evolving Superposition Optical Crosshair (1×→5×) + outer Dead-Eye Overdrive charge ring
//   - Dead-Eye slow-motion golden vignette + lock counter
//   - Off-screen Boss chevron & Golden Prism Obelisk directional beacon + capture ring gauge
//   - Coalesced floating damage / crit / heal / shatter numbers & milestone callouts

import type { GhostSniperProfile } from './ghosts.js';

const POPUP_STRIDE_FLOATS = 4;
const AIM_TARGET_STRIDE_FLOATS = 10;
const MAX_ACTIVE_POPUPS = 68;
const DISPLAY_FACE = '"Space Grotesk", "Segoe UI", sans-serif';
const BURST_COUNT = new Intl.NumberFormat('en-US');
const BURST_TIERS = [
  { kills: 5, word: 'MULTIKILL', color: '#6deaff' },
  { kills: 12, word: 'SHATTERED', color: '#80ffd2' },
  { kills: 25, word: 'VAPORIZED', color: '#ff97ed' },
  { kills: 50, word: 'ANNIHILATED', color: '#ff935f' },
  { kills: 100, word: 'OBLITERATED', color: '#ffe270' },
  { kills: 1000, word: 'SUPERNOVA', color: '#ff93da' },
  { kills: 10000, word: 'EXTINCTION', color: '#7efaff' },
  { kills: 100000, word: 'SINGULARITY', color: '#ffe69d' },
];

// The last result lingers while the next burst builds toward its first threshold.
const emptyBurst = () => ({
  total: 0, count: 0, elapsed: 0, idle: 0,
  tier: 0, target: 0, displayed: 0, age: 0, pulse: 0, reduced: false,
});

class FloatingNumber {
  wx = 0;
  wy = 0;
  value = 0;
  text = '';
  kind = 0; // 0 = normal, 1 = crit/boss/heavy, 2 = heal, 3 = break
  age = 0;
  maxAge = 0;
  driftX = 0;
}

const POPUP_FACE = '"Cascadia Mono", Consolas, ui-monospace, monospace';
const POPUP_STYLES = [
  { font: `500 11px ${POPUP_FACE}`, fill: '#dcf8ff', glow: 'rgba(120, 224, 255, 0.55)', blur: 5 },
  { font: `700 14px ${POPUP_FACE}`, fill: '#ffe26a', glow: 'rgba(255, 210, 64, 0.85)', blur: 10 },
  { font: `600 12px ${POPUP_FACE}`, fill: '#72ffbe', glow: 'rgba(102, 255, 168, 0.75)', blur: 10 },
  { font: `700 15px ${POPUP_FACE}`, fill: '#fff2c2', glow: 'rgba(255, 200, 72, 0.92)', blur: 10 },
];

function popupText(value: number, kind: number): string {
  if (kind === 3) return value >= 1000 ? `${(value / 1000).toFixed(1)}K!` : 'BREAK!';
  const rounded = Math.round(value);
  if (kind === 2) return `+${rounded}`;
  return rounded >= 1000 ? `${(rounded / 1000).toFixed(1)}K` : String(rounded);
}

interface FloatingBanner {
  text: string;
  subtext: string;
  color: string;
  age: number;
  maxAge: number;
}

export interface AimOverlayState {
  touch?: boolean;
  rifts?: import('./rifts.js').RiftOverlay;
  active: boolean;
  offsetX: number;
  offsetY: number;
  hovering: boolean;
  tracking: boolean;
  trackProgress: number;
  hasPrevLink: boolean;
  lastHitX: number;
  lastHitY: number;
  targetsView: Float32Array;
  targetsLen: number;
  focusMult: number;
  overdriveCharge: number;
  deadeyeActive: boolean;
  deadeyeTimerPct: number;
  deadeyeLocks: number;
  obeliskActive: boolean;
  obeliskX: number;
  obeliskY: number;
  obeliskProgress: number;
  surgeTier: number;
  surgeEnergyPct: number;
  lookupGhost: (id: number) => GhostSniperProfile | null;
}

export class OverlayRenderer {
  private readonly canvas: HTMLCanvasElement;
  private readonly ctx: CanvasRenderingContext2D;
  private popups: FloatingNumber[] = [];
  private readonly freePopups: FloatingNumber[] = [];
  private readonly popupPoint: [number, number] = [0, 0];
  private banners: FloatingBanner[] = [];
  private viewW = 1;
  private viewH = 1;
  private compact = false;
  private dpr = 1;
  private enabled = true;
  private hitMarkerTimer = 0;
  private missMarkerTimer = 0;
  private burst = emptyBurst();
  private readonly reduceMotion = window.matchMedia('(prefers-reduced-motion: reduce)');

  constructor(canvas: HTMLCanvasElement) {
    this.canvas = canvas;
    const ctx = canvas.getContext('2d');
    if (!ctx) throw new Error('2D context unavailable for #overlay-canvas');
    this.ctx = ctx;
  }

  public resize(viewW: number, viewH: number, dpr: number): void {
    this.viewW = Math.max(1, viewW);
    this.viewH = Math.max(1, viewH);
    this.compact = viewW < 860 || viewH < 560 || window.matchMedia('(pointer: coarse)').matches;
    if (this.compact && this.banners.length > 1) this.banners = this.banners.slice(-1);
    this.dpr = dpr;
    this.canvas.width = Math.max(1, Math.floor(this.viewW * dpr));
    this.canvas.height = Math.max(1, Math.floor(this.viewH * dpr));
    this.canvas.style.width = this.viewW + 'px';
    this.canvas.style.height = this.viewH + 'px';
  }

  public setEnabled(enabled: boolean): void {
    this.enabled = enabled;
    if (!enabled) this.popups.length = 0;
  }

  public pulseHitMarker(): void {
    this.hitMarkerTimer = 0.16;
  }

  public pulseMissMarker(): void {
    this.missMarkerTimer = 0.14;
  }

  public clear(): void {
    this.popups.length = 0;
    this.banners.length = 0;
    this.burst = emptyBurst();
    this.hitMarkerTimer = 0;
    this.missMarkerTimer = 0;
    this.ctx.setTransform(this.dpr, 0, 0, this.dpr, 0, 0);
    this.ctx.clearRect(0, 0, this.viewW, this.viewH);
  }

  public announce(text: string, color = '#a8f4ff', subtext = ''): void {
    this.banners.push({
      text,
      subtext,
      color,
      age: 0,
      maxAge: 2.25,
    });
    if (this.banners.length > (this.compact ? 1 : 2)) this.banners.shift();
  }

  /** Return the highest newly crossed tier once, even for a one-frame cascade. */
  public tallyKills(total: number, dt: number, reduced: boolean): number {
    if (total < this.burst.total) this.burst = emptyBurst();
    const b = this.burst;
    const kills = total - b.total;
    b.total = total;
    b.idle += dt;
    b.elapsed += dt;
    b.age += dt;
    b.pulse += dt;
    b.reduced = reduced || this.reduceMotion.matches;
    let cue = 0;
    if (kills > 0) {
      // A short volley is different from the long-lived streak on the HUD.
      if (b.idle > .45 || b.elapsed >= 1.6) b.count = 0;
      if (b.count === 0) b.elapsed = 0;
      b.idle = 0;
      b.count += kills;
      if (b.count >= BURST_TIERS[0].kills) {
        const fresh = b.count - kills < BURST_TIERS[0].kills;
        let tier = 1;
        while (tier < BURST_TIERS.length && b.count >= BURST_TIERS[tier].kills) tier++;
        if (fresh || tier > b.tier) {
          cue = tier;
          b.pulse = 0;
          if (fresh) b.displayed = BURST_TIERS[0].kills;
        }
        b.age = 0;
        b.target = b.count;
        b.tier = tier;
      }
    }
    if (b.tier) {
      b.displayed += (b.target - b.displayed) * (1 - Math.exp(-dt * 25));
      if (b.age > .21 || b.reduced) b.displayed = b.target;
      if (b.age >= .95) b.tier = 0;
    }
    return cue;
  }

  private drawBurst(aim: AimOverlayState): void {
    const b = this.burst;
    const ctx = this.ctx;
    const tier = BURST_TIERS[b.tier - 1];
    const small = this.compact;
    // Keep the counter above both rows of touch controls. Short phones
    // have more space to their left than above them.
    const narrow = aim.touch && this.viewW < 590;
    const beside = narrow && this.viewH < 700;
    const x = (this.viewW - (beside ? 152 : 0)) / 2;
    const y = this.viewH - (beside ? 104 : narrow ? 222 : this.viewH < 510 ? 66 : small ? 157 : 141);
    const motion = b.reduced ? 0 : Math.max(0, 1 - b.pulse / .3);
    const fade = Math.min(1, (.95 - b.age) / .31);
    const underAim = aim.active && Math.abs(aim.offsetX + this.viewW * .5 - x) < 112 &&
      Math.abs(aim.offsetY + this.viewH * .5 - y) < 48;
    const scale = (beside ? Math.min(.64, x / 190) : small ? .7 : 1) * (1 + motion ** 3 * .23);

    ctx.save();
    ctx.globalAlpha = fade * (underAim ? .28 : 1);
    ctx.translate(x, y);
    ctx.scale(scale, scale);
    ctx.transform(1, -.032, -.15, 1, 0, 0);
    const count = BURST_COUNT.format(Math.round(b.displayed));
    const face = `700 43px ${DISPLAY_FACE}`;
    ctx.font = face;
    const numberWidth = ctx.measureText(count).width;
    ctx.font = `700 14px ${DISPLAY_FACE}`;
    const width = ctx.measureText(tier.word).width;
    const start = (numberWidth - width) / 2 + 6;

    // A split-color edge snaps back into focus on each promotion.
    ctx.textBaseline = 'middle';
    ctx.textAlign = 'right';
    ctx.font = face;
    ctx.lineJoin = 'round';
    ctx.lineWidth = 5;
    ctx.strokeStyle = '#030918';
    ctx.strokeText(count, start - 11, 0);
    if (motion > 0) {
      ctx.fillStyle = '#fb518e';
      ctx.fillText(count, start - 11 + 4 * motion, 0);
      ctx.fillStyle = '#38dcff';
      ctx.fillText(count, start - 11 - 4 * motion, 0);
    }
    const ink = ctx.createLinearGradient(0, -5, 0, 14);
    ink.addColorStop(0, '#fff');
    ink.addColorStop(1, tier.color);
    ctx.fillStyle = ink;
    ctx.fillText(count, start - 11, 0);
    ctx.font = `700 14px ${DISPLAY_FACE}`;
    ctx.textAlign = 'left';
    ctx.lineWidth = 4;
    ctx.strokeText(tier.word, start, -4);
    ctx.fillStyle = tier.color;
    ctx.fillText(tier.word, start, -4);

    // Facets indicate the tier, independent of the color treatment.
    const step = width / BURST_TIERS.length;
    for (let i = 0; i < BURST_TIERS.length; i++) {
      ctx.fillStyle = i < b.tier ? BURST_TIERS[i].color : '#3d4a65';
      ctx.fillRect(start + i * step, 8, step - 2, 3);
    }
    if (motion > 0) {
      ctx.globalAlpha *= motion;
      for (const dir of [-1, 1]) {
        const edge = dir * ((width + numberWidth) * .5 + 12 + 24 * (1 - motion));
        for (let i = -1; i <= 1; i++) {
          ctx.fillStyle = i ? tier.color : '#fff';
          ctx.fillRect(edge, i * 7, dir * (i ? 12 : 24) * motion, 2);
        }
      }
    }
    ctx.restore();
  }

  public ingestPopups(view: Float32Array, count: number): void {
    if (!this.enabled || count <= 0) return;

    for (let i = 0; i < count; i++) {
      const base = i * POPUP_STRIDE_FLOATS;
      const wx = view[base]!;
      const wy = view[base + 1]!;
      const val = view[base + 2]!;
      const kind = Math.round(view[base + 3]!);

      let merged = false;
      if (kind !== 3) {
        for (let j = this.popups.length - 1; j >= Math.max(0, this.popups.length - 18); j--) {
          const p = this.popups[j]!;
          if (p.kind === kind && p.age < 0.14) {
            const dx = p.wx - wx;
            const dy = p.wy - wy;
            if (dx * dx + dy * dy < 32 * 32) {
              p.value += val;
              p.text = '';
              p.age = Math.min(p.age, 0.04);
              merged = true;
              break;
            }
          }
        }
      }

      if (!merged) {
        // Reuse the oldest slot at saturation, preserving the same FIFO
        // eviction and merge order even with 48 incoming hits every frame.
        const p = this.popups.length >= MAX_ACTIVE_POPUPS
          ? this.popups.shift()!
          : this.freePopups.pop() ?? new FloatingNumber();
        p.wx = wx;
        p.wy = wy;
        p.value = val;
        p.text = '';
        p.kind = kind;
        p.age = 0;
        p.maxAge = kind === 3 ? 1.15 : kind === 1 ? 0.78 : 0.62;
        p.driftX = ((i * 37) % 19 - 9) * 1.4;
        this.popups.push(p);
      }
    }
  }

  private projectToScreen(
    wx: number,
    wy: number,
    camX: number,
    camY: number,
    shakeX: number,
    shakeY: number,
    arenaRadius: number,
    out?: [number, number],
  ): [number, number] | null {
    const rx = wx - camX;
    const ry = wy - camY;
    const dist = Math.hypot(rx, ry);
    const horizon = arenaRadius * 1.5707963;
    if (dist > horizon) return null;
    const theta = dist / Math.max(arenaRadius, 1);
    const scale = theta < 0.0001 ? 1 : Math.sin(theta) / theta;
    const point = out ?? [0, 0];
    point[0] = rx * scale + shakeX + this.viewW * 0.5;
    point[1] = ry * scale + shakeY + this.viewH * 0.5;
    return point;
  }

  private drawPopups(
    dt: number, camX: number, camY: number, shakeX: number, shakeY: number, arenaRadius: number,
  ): void {
    const ctx = this.ctx;
    // Include drift, the maximum 1.14x pop, and two blur radii. Offscreen
    // labels stay in the ordered list so they can merge or drift back in.
    const pad = 1.14 * (16 + 20 / this.dpr);
    let writeIdx = 0;
    let prevKind = -1;
    ctx.save();
    ctx.textAlign = 'center';
    ctx.textBaseline = 'middle';
    for (let i = 0; i < this.popups.length; i++) {
      const p = this.popups[i];
      p.age += dt;
      if (p.age >= p.maxAge) {
        this.freePopups.push(p);
        continue;
      }
      this.popups[writeIdx++] = p;

      const screen = this.projectToScreen(p.wx, p.wy, camX, camY, shakeX, shakeY, arenaRadius, this.popupPoint);
      if (!screen) continue;
      const t = p.age / p.maxAge;
      const easeOut = 1 - (1 - t) * (1 - t);
      const sy = screen[1] - 12 - easeOut * (p.kind === 3 ? 44 : 28);
      if (sy < -pad || sy > this.viewH + pad) continue;
      const sx = screen[0] + p.driftX * easeOut;
      const text = p.text ||= popupText(p.value, p.kind);
      const halfWidth = text.length * 8 + pad;
      if (sx < -halfWidth || sx > this.viewW + halfWidth) continue;

      // Match Canvas's original translate/scale precision on fractional
      // DPR displays while applying both in a single transform.
      const popScale = t < 0.14 ? 0.72 + (t / 0.14) * 0.42 : 1.14 - t * 0.18;
      const scale = this.dpr * Math.fround(popScale);
      ctx.setTransform(scale, 0, 0, scale, Math.fround(sx) * this.dpr, Math.fround(sy) * this.dpr);
      ctx.globalAlpha = t < 0.15 ? t / 0.15 : 1 - (t - 0.15) / 0.85;
      if (p.kind !== prevKind) {
        const style = POPUP_STYLES[p.kind];
        ctx.font = style.font;
        ctx.fillStyle = style.fill;
        ctx.shadowColor = style.glow;
        ctx.shadowBlur = style.blur;
        prevKind = p.kind;
      }
      ctx.fillText(text, 0, 0);
    }
    ctx.restore();
    this.popups.length = writeIdx;
  }

  private get noticeY(): number {
    const min = this.viewW < 600 && this.viewH >= 510 ? 185 : this.compact ? 136 : 156;
    return Math.min(this.viewH * 0.4, Math.max(min, this.viewH * 0.17));
  }

  /** Keep centered text inside the viewport, including near the globe's edges. */
  private label(text: string, x: number, y: number, maxWidth = this.viewW - 20): void {
    const ctx = this.ctx;
    const limit = Math.max(1, maxWidth);
    const margin = Math.min(limit, ctx.measureText(text).width) / 2 + 10;
    const cx = Math.min(this.viewW - margin, Math.max(margin, x));
    ctx.textAlign = 'center';
    ctx.textBaseline = 'middle';
    ctx.strokeStyle = 'rgba(2, 6, 21, .9)';
    ctx.lineJoin = 'round';
    ctx.lineWidth = 3;
    ctx.strokeText(text, cx, y, limit);
    ctx.fillText(text, cx, y, limit);
  }

  private targetLabel(
    x: number, top: number, bottom: number,
    text: string, color: string, action = '', accent = '#fff',
  ): void {
    const ctx = this.ctx;
    const height = action ? 26 : 12;
    // Flip the label below a high target, leaving the timer and notices clear.
    const header = this.banners.length ? this.noticeY + (this.compact ? 24 : 48) : this.noticeY - 16;
    const above = top - height - 8 > header || bottom + height + 8 > this.viewH - 80;
    const y = Math.max(10, Math.min(this.viewH - height, above ? top - height : bottom + 13));
    ctx.save();
    ctx.setLineDash([]);
    ctx.shadowBlur = 0;
    ctx.font = `700 ${this.compact ? 10 : 11}px ${DISPLAY_FACE}`;
    ctx.fillStyle = color;
    this.label(text, x, y);
    if (action) {
      ctx.fillStyle = accent;
      this.label(action, x, y + 13);
    }
    ctx.restore();
  }

  private drawEdgeBeacon(
    rx: number,
    ry: number,
    dist: number,
    label: string,
    color: string,
    glow: string,
  ): void {
    const ctx = this.ctx;
    const ang = Math.atan2(ry, rx);
    const cx = this.viewW * 0.5;
    const cy = this.viewH * 0.5;
    const hw = cx - 30;
    const cos = Math.cos(ang);
    const sin = Math.sin(ang);
    const hh = Math.max(18, cy - (sin < 0 ? this.noticeY : 110));
    const tx = Math.abs(cos) > 1e-4 ? hw / Math.abs(cos) : 1e9;
    const ty = Math.abs(sin) > 1e-4 ? hh / Math.abs(sin) : 1e9;
    const edgeDist = Math.min(tx, ty);
    const ex = cx + cos * edgeDist;
    const ey = cy + sin * edgeDist;

    const pulse = 0.72 + 0.28 * Math.sin(performance.now() * 0.008);
    ctx.save();
    ctx.translate(ex, ey);
    ctx.rotate(ang);
    ctx.globalAlpha = pulse;
    ctx.fillStyle = color;
    ctx.shadowColor = glow;
    ctx.shadowBlur = 14;
    ctx.beginPath();
    ctx.moveTo(14, 0);
    ctx.lineTo(-8, -9);
    ctx.lineTo(-3, 0);
    ctx.lineTo(-8, 9);
    ctx.closePath();
    ctx.fill();
    ctx.restore();

    ctx.save();
    ctx.globalAlpha = pulse;
    ctx.font = `700 10px ${DISPLAY_FACE}`;
    ctx.fillStyle = color;
    this.label(`${label} · ${Math.round(dist)}m`, ex, ey + (sin > 0 ? -19 : 19));
    ctx.restore();
  }

  public render(
    dt: number,
    camX: number,
    camY: number,
    shakeX: number,
    shakeY: number,
    arenaRadius: number,
    bossActive: boolean,
    bossX: number,
    bossY: number,
    bossLabel: string,
    aim: AimOverlayState,
  ): void {
    const ctx = this.ctx;
    ctx.setTransform(this.dpr, 0, 0, this.dpr, 0, 0);
    ctx.clearRect(0, 0, this.viewW, this.viewH);

    aim.rifts?.draw(ctx, this.viewW, this.viewH);
    this.hitMarkerTimer = Math.max(0, this.hitMarkerTimer - dt);
    this.missMarkerTimer = Math.max(0, this.missMarkerTimer - dt);

    // 0. Dead-Eye Overdrive cinematic golden slow-motion frame!
    if (aim.deadeyeActive) {
      const grad = ctx.createRadialGradient(
        this.viewW * 0.5, this.viewH * 0.5, Math.min(this.viewW, this.viewH) * 0.24,
        this.viewW * 0.5, this.viewH * 0.5, Math.max(this.viewW, this.viewH) * 0.72,
      );
      grad.addColorStop(0, 'rgba(255, 217, 94, 0.0)');
      grad.addColorStop(1, 'rgba(255, 168, 42, 0.22)');
      ctx.fillStyle = grad;
      ctx.fillRect(0, 0, this.viewW, this.viewH);

      ctx.save();
      ctx.font = `700 ${this.compact ? 12 : 14}px ${DISPLAY_FACE}`;
      ctx.fillStyle = '#ffe580';
      this.label(
        `Dead-eye   ·   Sweep to lock   ${aim.deadeyeLocks}/6   ·   ${(aim.deadeyeTimerPct * 3.2).toFixed(1)}s`,
        this.viewW * 0.5, this.noticeY,
      );
      ctx.restore();
    }

    // 1. Pink Ghost Sniper Phantom Callsigns, Lock Gauges & Boss Weakpoint Reticles.
    if (aim.targetsLen > 0) {
      const microPts: [number, number][] = [];
      let microHeader = 'TRI-CLONE';

      for (let i = 0; i < aim.targetsLen; i++) {
        const base = i * AIM_TARGET_STRIDE_FLOATS;
        const wx = aim.targetsView[base]!;
        const wy = aim.targetsView[base + 1]!;
        const radius = aim.targetsView[base + 2]!;
        const kind = Math.round(aim.targetsView[base + 3]!);
        const progress = aim.targetsView[base + 4]!;
        const lifeFrac = aim.targetsView[base + 5]!;
        const step = Math.round(aim.targetsView[base + 6]!);
        const total = Math.round(aim.targetsView[base + 7]!);
        const ghostId = Math.round(aim.targetsView[base + 8]!);
        const flags = Math.round(aim.targetsView[base + 9]!);
        const isGolden = (flags & 1) !== 0;
        const lockImminent = (flags & 4) !== 0;

        const ghost = ghostId >= 0 ? aim.lookupGhost(ghostId) : null;
        const tagPrefix = isGolden ? '★ Ace' : ghost?.isHuman ? 'Pilot' : 'Ghost';
        const ghostTag = ghost
          ? `${tagPrefix} ${ghost.callsign}${this.compact ? '' : ` · Rank ${ghost.peakRank}`}`
          : `${tagPrefix} sniper`;

        const screen = this.projectToScreen(wx, wy, camX, camY, shakeX, shakeY, arenaRadius);
        const onScreen =
          screen !== null &&
          screen[0] >= 26 &&
          screen[0] <= this.viewW - 26 &&
          screen[1] >= 26 &&
          screen[1] <= this.viewH - 26;
        if (!onScreen || !screen) {
          if (kind !== 3) {
            const rx = wx - camX;
            const ry = wy - camY;
            const dist = Math.hypot(rx, ry);
            if (dist > 10) {
              this.drawEdgeBeacon(
                rx,
                ry,
                dist,
                ghost ? `⌖ ${ghost.callsign}` : '⌖ GHOST SNIPER',
                isGolden ? '#ffe066' : '#ff66c4',
                isGolden ? 'rgba(255, 224, 102, 0.9)' : 'rgba(255, 72, 188, 0.9)',
              );
            }
          }
          continue;
        }
        const [sx, sy] = screen;

        if (kind === 3) {
          // Boss Weakpoint / Prism Lattice Relay / Mirror Sovereign Counter / Lunar Prism!
          ctx.save();
          ctx.strokeStyle = lockImminent ? '#ff4da6' : '#ffe26a';
          ctx.shadowColor = lockImminent ? '#ff4da6' : '#ffe26a';
          ctx.shadowBlur = 10;
          ctx.lineWidth = 2;
          ctx.beginPath();
          ctx.arc(sx, sy, radius + 3, 0, Math.PI * 2);
          ctx.stroke();

          if (lockImminent || !this.compact || total === 1) {
            this.targetLabel(sx, sy - radius - 3, sy + radius + 3,
              lockImminent ? 'Snipe to stagger' : 'Weak point', '#fff3b8');
          }
          ctx.restore();
          continue;
        }

        if (kind === 0) {
          // FLICK DUELIST GHOST SNIPER: guiding tether + countdown lock ring + callsign!
          if (aim.hasPrevLink) {
            const prev = this.projectToScreen(
              aim.lastHitX, aim.lastHitY, camX, camY, shakeX, shakeY, arenaRadius,
            );
            if (prev) {
              ctx.save();
              ctx.strokeStyle = isGolden ? 'rgba(255, 224, 102, 0.45)' : 'rgba(255, 96, 198, 0.42)';
              ctx.lineWidth = 1.6;
              ctx.setLineDash([5, 6]);
              ctx.beginPath();
              ctx.moveTo(prev[0], prev[1]);
              ctx.lineTo(sx, sy);
              ctx.stroke();
              ctx.restore();
            }
          }

          ctx.save();
          ctx.strokeStyle = lockImminent ? '#ff2e6e' : isGolden ? '#ffe066' : '#ff66c4';
          ctx.lineWidth = lockImminent ? 2.8 : 2.1;
          ctx.beginPath();
          ctx.arc(sx, sy, radius + 7, -Math.PI * 0.5, -Math.PI * 0.5 + Math.PI * 2 * lifeFrac);
          ctx.stroke();

          this.targetLabel(
            sx, sy - radius - 7, sy + radius + 7, ghostTag, isGolden ? '#fff2b0' : '#ffc2ee',
            `${lockImminent ? 'Snipe now!' : 'Counter-snipe'}  ${step}/${total}`,
            lockImminent ? '#ff789a' : '#fff',
          );
          ctx.restore();
        } else if (kind === 1) {
          // TRACK HUNTER GHOST SNIPER: orbital strafer + hold-track break bar!
          ctx.save();
          ctx.strokeStyle = lockImminent ? 'rgba(255, 46, 110, 0.72)' : 'rgba(255, 110, 210, 0.36)';
          ctx.lineWidth = 1.8;
          ctx.beginPath();
          ctx.arc(sx, sy, radius + 11, -Math.PI * 0.5, -Math.PI * 0.5 + Math.PI * 2 * lifeFrac);
          ctx.stroke();

          ctx.strokeStyle = aim.tracking ? '#7effd4' : isGolden ? '#ffe066' : '#ff77d4';
          ctx.shadowColor = aim.tracking ? '#7effd4' : '#ff66c4';
          ctx.shadowBlur = aim.tracking ? 14 : 6;
          ctx.lineWidth = 3.6;
          ctx.beginPath();
          ctx.arc(sx, sy, radius + 4, -Math.PI * 0.5, -Math.PI * 0.5 + Math.PI * 2 * progress);
          ctx.stroke();

          this.targetLabel(
            sx, sy - radius - 11, sy + radius + 11, ghostTag, isGolden ? '#fff2b0' : '#ffc2ee',
            aim.tracking ? `Breaking lock  ${Math.round(progress * 100)}%` : 'Hold and follow',
            aim.tracking ? '#a8ffdf' : lockImminent ? '#ff789a' : '#fff',
          );
          ctx.restore();
        } else {
          // TRI-CLONE GHOST AMBUSH: 3 tight hot-pink sniper clones!
          microPts.push([sx, sy]);
          microHeader = ghostTag;
          ctx.save();
          ctx.strokeStyle = lockImminent ? '#ff2e6e' : isGolden ? '#ffe066' : '#ff5cb8';
          ctx.lineWidth = lockImminent ? 2.5 : 1.9;
          ctx.beginPath();
          ctx.arc(sx, sy, radius + 5, -Math.PI * 0.5, -Math.PI * 0.5 + Math.PI * 2 * lifeFrac);
          ctx.stroke();
          ctx.restore();
        }
      }

      if (microPts.length >= 2) {
        ctx.save();
        ctx.strokeStyle = 'rgba(255, 102, 196, 0.42)';
        ctx.lineWidth = 1.3;
        ctx.setLineDash([3, 5]);
        ctx.beginPath();
        for (let i = 0; i < microPts.length; i++) {
          const a = microPts[i]!;
          const b = microPts[(i + 1) % microPts.length]!;
          ctx.moveTo(a[0], a[1]);
          ctx.lineTo(b[0], b[1]);
        }
        ctx.stroke();
        ctx.restore();
      }
      if (microPts.length) {
        const x = microPts.reduce((acc, point) => acc + point[0], 0) / microPts.length;
        const ys = microPts.map(point => point[1]);
        const count = microPts.length;
        this.targetLabel(x, Math.min(...ys) - 25, Math.max(...ys) + 25, microHeader, '#ffc2dd',
          count === 1 ? 'Snipe the last clone' : `Snipe ${count} clones`);
      }
    }

    // 1b. Prism Obelisk on-screen capture label OR off-screen golden directional beacon!
    if (aim.obeliskActive) {
      const rx = aim.obeliskX - camX;
      const ry = aim.obeliskY - camY;
      const dist = Math.hypot(rx, ry);
      const screen = this.projectToScreen(aim.obeliskX, aim.obeliskY, camX, camY, shakeX, shakeY, arenaRadius);
      const margin = 52;
      const onScreen =
        screen !== null &&
        screen[0] >= margin &&
        screen[0] <= this.viewW - margin &&
        screen[1] >= margin &&
        screen[1] <= this.viewH - margin;

      if (onScreen && screen) {
        const pct = Math.round(aim.obeliskProgress * 100);
        this.targetLabel(
          screen[0], screen[1] - 26, screen[1] + 26,
          pct > 0 ? `Capturing obelisk  ${pct}%` : 'Stand inside for a relic',
          pct > 0 ? '#7effd4' : '#ffe26a',
        );
      } else if (dist > 10) {
        this.drawEdgeBeacon(rx, ry, dist, '◈ PRISM OBELISK', '#ffe26a', 'rgba(255, 217, 94, 0.9)');
      }
    }

    // 2. Floating damage / heal / shatter numbers.
    if (this.enabled && this.popups.length > 0) {
      this.drawPopups(dt, camX, camY, shakeX, shakeY, arenaRadius);
    }

    if (this.burst.tier) this.drawBurst(aim);

    // 3. Off-screen directional boss chevron indicator.
    if (bossActive) {
      const rx = bossX - camX;
      const ry = bossY - camY;
      const dist = Math.hypot(rx, ry);
      const screen = this.projectToScreen(bossX, bossY, camX, camY, shakeX, shakeY, arenaRadius);
      const margin = 44;
      const onScreen =
        screen !== null &&
        screen[0] >= margin &&
        screen[0] <= this.viewW - margin &&
        screen[1] >= margin &&
        screen[1] <= this.viewH - margin;

      if (!onScreen && dist > 10) {
        this.drawEdgeBeacon(rx, ry, dist, bossLabel, '#ff9c59', 'rgba(255, 110, 80, 0.9)');
      }
    }

    // 4. Evolving Superposition Optical Crosshair + Dead-Eye Overdrive Charge Ring!
    if (aim.active) {
      const cx = this.viewW * 0.5 + aim.offsetX;
      const cy = this.viewH * 0.5 + aim.offsetY;
      const readyDeadeye = aim.overdriveCharge >= 0.999;
      const gap = aim.hovering ? 5 : 9;
      const arm = aim.hovering ? 10 : 7 + Math.min(4, (aim.focusMult - 1) * 1.1);
      const color = aim.deadeyeActive
        ? '#ffe566'
        : this.missMarkerTimer > 0
          ? '#ff6b7f'
          : aim.tracking
            ? '#7effd4'
            : aim.hovering
              ? '#ff70cc'
              : readyDeadeye
                ? '#ffe26a'
                : '#b8f6ff';

      ctx.save();
      // Faint optical sightline from prism center to reticle.
      ctx.strokeStyle = aim.deadeyeActive
        ? 'rgba(255, 224, 102, 0.36)'
        : aim.tracking
          ? 'rgba(126, 255, 212, 0.28)'
          : 'rgba(168, 244, 255, 0.08)';
      ctx.lineWidth = 1;
      ctx.beginPath();
      ctx.moveTo(this.viewW * 0.5 + shakeX, this.viewH * 0.5 + shakeY);
      ctx.lineTo(cx, cy);
      ctx.stroke();

      // Inner Resonance Surge Power-Up ring right around the crosshair!
      if (aim.surgeTier >= 1) {
        const surgeColors = ['', '#5ef6ff', '#c68aff', '#ffe169', '#ff70dc'];
        const sc = surgeColors[Math.min(4, aim.surgeTier)]!;
        ctx.strokeStyle = sc;
        ctx.shadowColor = sc;
        ctx.shadowBlur = 10;
        ctx.lineWidth = 1.6 + aim.surgeTier * 0.25;
        ctx.beginPath();
        ctx.arc(cx, cy, 14.5, -Math.PI * 0.5, -Math.PI * 0.5 + Math.PI * 2 * aim.surgeEnergyPct);
        ctx.stroke();
      }

      // Circular outer Dead-Eye Overdrive charge arc around reticle!
      if (aim.overdriveCharge > 0.01 || aim.deadeyeActive) {
        const arcPct = aim.deadeyeActive ? aim.deadeyeTimerPct : aim.overdriveCharge;
        ctx.strokeStyle = readyDeadeye || aim.deadeyeActive ? '#ffe26a' : 'rgba(255, 120, 210, 0.52)';
        ctx.lineWidth = readyDeadeye || aim.deadeyeActive ? 2.2 : 1.3;
        ctx.beginPath();
        ctx.arc(cx, cy, 19.5, -Math.PI * 0.5, -Math.PI * 0.5 + Math.PI * 2 * arcPct);
        ctx.stroke();
      }

      // Dynamic 4-tick precision reticle.
      ctx.strokeStyle = color;
      ctx.shadowColor = color;
      ctx.shadowBlur = aim.hovering || aim.tracking || readyDeadeye ? 12 : 6;
      ctx.lineWidth = aim.hovering ? 2.1 : 1.5;

      ctx.beginPath();
      ctx.moveTo(cx - gap - arm, cy);
      ctx.lineTo(cx - gap, cy);
      ctx.moveTo(cx + gap, cy);
      ctx.lineTo(cx + gap + arm, cy);
      ctx.moveTo(cx, cy - gap - arm);
      ctx.lineTo(cx, cy - gap);
      ctx.moveTo(cx, cy + gap);
      ctx.lineTo(cx, cy + gap + arm);
      ctx.stroke();

      // Superposition Focus diagonal halo ticks at 2×+ streak!
      if (aim.focusMult >= 2.0) {
        const d = 13;
        ctx.lineWidth = 1.2;
        ctx.beginPath();
        ctx.moveTo(cx - d, cy - d); ctx.lineTo(cx - d + 4, cy - d + 4);
        ctx.moveTo(cx + d, cy - d); ctx.lineTo(cx + d - 4, cy - d + 4);
        ctx.moveTo(cx - d, cy + d); ctx.lineTo(cx - d + 4, cy + d - 4);
        ctx.moveTo(cx + d, cy + d); ctx.lineTo(cx + d - 4, cy + d - 4);
        ctx.stroke();
      }

      // Crisp center dot.
      ctx.fillStyle = '#ffffff';
      ctx.beginPath();
      ctx.arc(cx, cy, aim.hovering ? 2.3 : 1.6, 0, Math.PI * 2);
      ctx.fill();

      if (readyDeadeye && !aim.deadeyeActive && !this.compact) {
        ctx.font = `700 10px ${DISPLAY_FACE}`;
        ctx.fillStyle = '#ffe580';
        ctx.shadowBlur = 0;
        this.label('Dead-eye ready', cx, cy > this.viewH - 45 ? cy - 32 : cy + 32);
      }

      // Crisp X hit-marker flash on precision snap!
      if (this.hitMarkerTimer > 0) {
        const hm = this.hitMarkerTimer / 0.16;
        const d1 = 6 + (1 - hm) * 4;
        const d2 = d1 + 7;
        ctx.strokeStyle = '#ffe878';
        ctx.lineWidth = 2.2;
        ctx.globalAlpha = hm;
        ctx.beginPath();
        ctx.moveTo(cx - d2, cy - d2); ctx.lineTo(cx - d1, cy - d1);
        ctx.moveTo(cx + d2, cy - d2); ctx.lineTo(cx + d1, cy - d1);
        ctx.moveTo(cx - d2, cy + d2); ctx.lineTo(cx - d1, cy + d1);
        ctx.moveTo(cx + d2, cy + d2); ctx.lineTo(cx + d1, cy + d1);
        ctx.stroke();
      }
      ctx.restore();
    }

    // 5. Milestone / Synergy / Evolution / Ghost Duel callout banners.
    if (this.banners.length > 0) {
      let writeIdx = 0;
      for (let i = 0; i < this.banners.length; i++) {
        const b = this.banners[i]!;
        b.age += dt;
        if (b.age >= b.maxAge) continue;
        this.banners[writeIdx++] = b;

        // Dead-eye's live remaining time takes precedence over transient text.
        if (aim.deadeyeActive) continue;
        const newest = i === this.banners.length - 1;
        const t = b.age / b.maxAge;
        const fadeIn = Math.min(1, t / 0.08);
        const fadeOut = t > 0.72 ? 1 - (t - 0.72) / 0.28 : 1;
        const alpha = fadeIn * fadeOut * (newest ? 1 : 0.72);
        const y = this.noticeY + (newest ? 0 : 37) - (1 - fadeIn) * 5;
        const width = this.viewW - (this.compact ? 28 : 430);

        ctx.save();
        ctx.globalAlpha = Math.max(0, alpha);
        ctx.font = `700 ${!newest ? 12 : this.compact ? 13 : 16}px ${DISPLAY_FACE}`;
        ctx.fillStyle = b.color;
        this.label(b.text, this.viewW * 0.5, y, width);

        if (newest && b.subtext && this.viewH >= 440) {
          ctx.font = `600 ${this.compact ? 10 : 11}px ${DISPLAY_FACE}`;
          ctx.fillStyle = '#e2faff';
          this.label(b.subtext, this.viewW * 0.5, y + 16, width);
        }
        ctx.restore();
      }
      this.banners.length = writeIdx;
    }
  }
}
