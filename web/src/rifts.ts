import type { Game } from '../wasm/prism.js';

// Mirrors src/game/constants.rs. Gameplay and projection stay in the simulation.
export const RIFT_OPEN = 1 << 19;
export const RIFT_TOUCH = 1 << 20;
export const RIFT_BURST = 1 << 21;
export const RIFT_EXPIRE = 1 << 22;
export const RIFT_STAR = 1 << 27;
export const RIFT_GOLD = 1 << 28;
const gold = '#ffcf66';
const TAU = 2 * Math.PI;
const mint = '#70ffdb';

export class RiftOverlay {
  private readonly progress = document.getElementById('route-progress')!;
  private readonly markers = Array.from({ length: 15 }, () => {
    const marker = document.createElement('i');
    this.progress.append(marker);
    return marker;
  });

  public reset(): void {
    this.goldLeft = this.helios = this.messageUntil = this.bonus = 0;
    this.charged = false;
    for (const marker of this.markers) marker.className = '';
  }

  public recap(game: Game): string {
    return `<div class="routes summary">${this.progress.innerHTML}</div>` +
      `<div class="gold-stats">★ ${game.rush_gold_links()} gold · Best chain ${game.rush_peak_chain()} · +${game.rush_bonus()} pts</div>`;
  }

  private readonly guide = document.getElementById('rift-guide')!;
  private readonly points = Array.from({ length: 4 }, () => ({ x: 0, y: 0 }));
  private messageUntil = 0;
  private status = '';
  private time = 0;
  private step = -1;
  private remaining = 0;
  private radius = 0;
  private goldLeft = 0;
  private charged = false;
  private helios = 0;
  private bonus = 0;
  private repair = 0;

  public update(game: Game, bits: number, touch: boolean, pad: boolean): void {
    this.time = game.timer();
    this.step = game.rift_step();
    const links = game.rush_links();
    this.goldLeft = game.rift_gold_left();
    this.charged = game.rift_charged();
    this.helios = game.helios_left();
    const marker = this.markers[game.wave()];
    if (marker) {
      if (bits & RIFT_OPEN) marker.className = 'active';
      if (bits & RIFT_BURST) marker.className = bits & RIFT_GOLD ? 'gold' : 'linked';
      if (bits & RIFT_EXPIRE) marker.className = 'missed';
    }
    if (this.time < 2) {
      this.messageUntil = 0;
      this.status = `${touch ? 'Drag' : pad ? 'Left stick' : 'WASD'} to move · Fly through gates 1 → 2 → 3`;
    } else if (bits & RIFT_BURST) {
      this.status = bits & RIFT_GOLD
        ? `★ +${500 + this.bonus} · Helios online · ${game.rush_gold_links()} gold`
        : `Shockwave +500 · ${links} / 15 linked`;
      this.messageUntil = this.time + 2.4;
    } else if (bits & RIFT_EXPIRE) {
      this.status = 'Time up · Next gates in 4 seconds';
      this.messageUntil = this.time + 1.5;
    } else if (this.step >= 0) {
      this.remaining = game.rift_time_left();
      this.radius = game.rift_radius();
      this.bonus = game.rift_gold_bonus();
      // Match the vitals display for fractional damage and healing.
      this.repair = Math.min(8, Math.round(game.max_hp()) - Math.ceil(game.hp()));
      const shakeX = game.shake_x(), shakeY = game.shake_y();
      for (let i = 0; i < (this.goldLeft > 0 ? 4 : 3); i++) {
        this.points[i]!.x = game.rift_x(i) + shakeX;
        this.points[i]!.y = game.rift_y(i) + shakeY;
      }
      const left = `${this.remaining.toFixed(1)}s`;
      if (this.goldLeft > 0) {
        const clock = `${(Math.ceil(this.goldLeft * 10) / 10).toFixed(1)}s`;
        this.status = this.charged
          ? `Gate 3 for Helios +${this.bonus} · ${clock}`
          : `3 for ${this.repair ? "repair" : "blast"}  ·  ★ → 3 for Helios · ${clock}`;
      } else if (this.step === 2) {
        this.status = `Gate 3 · ${this.repair ? "Repair hull" : "Shockwave"} · ${left}`;
      } else if (this.step === 1 && this.bonus) {
        this.status = `Gate 2 unlocks the gold detour · ${left}`;
      } else {
        this.status = `Link gates 1 → 2 → 3 · ${left}`;
      }
    } else if (this.helios > 0 && this.time >= this.messageUntil) {
      this.status = `Helios · Sweep through enemies · ${this.helios.toFixed(1)}s`;
    } else if (this.time >= this.messageUntil) {
      this.status = `${links} / 15 linked  ·  ${this.time < 178 ? 'Collect diamonds to level up' : 'Hold on!'}`;
    }
    this.guide.classList.toggle('gold', this.goldLeft > 0 || this.helios > 0);
    this.guide.classList.toggle('urgent', this.step >= 0 && this.remaining < 2);
    if (this.guide.textContent !== this.status) this.guide.textContent = this.status;
  }

  private drawDetour(ctx: CanvasRenderingContext2D): void {
    const star = this.points[3]!;
    const r = this.radius;
    ctx.save();
    ctx.translate(star.x, star.y);
    ctx.strokeStyle = gold;
    ctx.lineWidth = 2;
    // A moving dashed line leads into the star, then out toward the finish.
    for (const i of [1, 2]) {
      const dx = this.points[i]!.x - star.x, dy = this.points[i]!.y - star.y;
      const distance = Math.hypot(dx, dy);
      if (distance < 2 * r) continue;
      ctx.save();
      ctx.rotate(Math.atan2(dy, dx));
      ctx.globalAlpha = this.charged === (i === 2) ? .95 : .45;
      ctx.setLineDash([6, 7]);
      ctx.lineDashOffset = this.time * (i === 1 ? 54 : -54);
      ctx.beginPath();
      ctx.moveTo(this.charged ? r * .5 : r + 5, 0);
      ctx.lineTo(distance - (i === 1 ? r * .5 : r + 5), 0);
      ctx.stroke();
      ctx.restore();
    }
    if (this.charged) ctx.scale(.46, .46);
    ctx.fillStyle = '#281935cc';
    ctx.beginPath();
    ctx.arc(0, 0, r, 0, TAU);
    ctx.fill();
    ctx.stroke();
    ctx.shadowColor = '#ff962a';
    ctx.shadowBlur = 10;
    ctx.lineWidth = 3.5;
    ctx.beginPath();
    ctx.arc(0, 0, r + 5, -TAU / 4, TAU * (this.goldLeft / 2.5 - .25));
    ctx.stroke();
    // Four faceted points distinguish the pickup from a numbered gate or gem.
    ctx.save();
    ctx.translate(0, this.charged ? 0 : -r * .18);
    ctx.scale(r / 36, r / 36);
    for (let i = 0; i < 4; i++) {
      ctx.rotate(TAU / 4);
      ctx.beginPath();
      ctx.moveTo(0, -19);
      ctx.lineTo(6, -6);
      ctx.lineTo(0, 0);
      ctx.lineTo(-6, -6);
      ctx.closePath();
      ctx.fillStyle = '#fff6ce';
      ctx.fill();
      ctx.beginPath();
      ctx.moveTo(0, -19);
      ctx.lineTo(6, -6);
      ctx.lineTo(0, 0);
      ctx.fillStyle = '#ffa633';
      ctx.fill();
    }
    ctx.restore();
    if (!this.charged) {
      ctx.shadowBlur = 0;
      ctx.fillStyle = '#ffdf96';
      ctx.textAlign = 'center';
      ctx.font = `bold ${Math.round(r * .4)}px "Space Grotesk", sans-serif`;
      ctx.fillText(`+${this.bonus}`, 0, r * .64);
    }
    ctx.restore();
  }

  public draw(ctx: CanvasRenderingContext2D, w: number, h: number): void {
    if (this.step < 0) return;
    const r = this.radius;
    const color = this.charged ? gold : this.remaining < 2 ? '#ffb96d' : mint;
    if (this.goldLeft > 0) this.drawDetour(ctx);
    ctx.save();
    // Light the path one leg at a time, leaving the current gate open at the center.
    for (let i = 0; i < 2; i++) {
      if (this.charged && i === 1) continue;
      const a = this.points[i]!, b = this.points[i + 1]!;
      const angle = Math.atan2(b.y - a.y, b.x - a.x);
      const len = Math.hypot(b.x - a.x, b.y - a.y);
      if (len <= 2 * r) continue;
      ctx.save();
      ctx.translate(a.x, a.y);
      ctx.rotate(angle);
      ctx.lineWidth = 1.6;
      ctx.strokeStyle = i < this.step ? '#76ffdbc7' : '#a3deff7a';
      if (i >= this.step) {
        ctx.setLineDash([4, 7]);
        ctx.lineDashOffset = -this.time * 33;
      }
      ctx.beginPath();
      ctx.moveTo(r, 0);
      ctx.lineTo(len - r, 0);
      ctx.stroke();
      ctx.restore();
    }
    ctx.textAlign = 'center';
    ctx.textBaseline = 'middle';
    for (let i = 0; i < 3; i++) {
      const { x, y } = this.points[i]!;
      const active = i === this.step;
      const passed = i < this.step;
      const size = active ? r : r * (passed ? .43 : .69);
      const tone = active ? color : passed ? mint : '#c2d9ff';
      ctx.save();
      ctx.translate(x, y);
      ctx.strokeStyle = tone;
      ctx.fillStyle = active ? '#0643407a' : '#07143180';
      ctx.lineWidth = active ? 2 : 1.4;
      ctx.globalAlpha = active ? 1 : .78;
      ctx.beginPath();
      ctx.arc(0, 0, size, 0, TAU);
      ctx.fill();
      ctx.stroke();
      if (active) {
        ctx.shadowColor = tone;
        ctx.shadowBlur = 9;
        ctx.lineWidth = 3;
        ctx.beginPath();
        const fraction = this.charged ? this.goldLeft / 2.5 : this.remaining / 8;
        ctx.arc(0, 0, size + 5, -TAU / 4, TAU * (fraction - .25));
        ctx.stroke();
        ctx.fillStyle = tone;
        ctx.save();
        ctx.rotate(this.time * .9);
        for (let tip = 0; tip < 3; tip++) {
          ctx.rotate(TAU / 3);
          ctx.beginPath();
          ctx.moveTo(size + 9, 0);
          ctx.lineTo(size + 16, -5);
          ctx.lineTo(size + 16, 5);
          ctx.fill();
        }
        ctx.restore();
      }
      ctx.fillStyle = active ? '#effffc' : tone;
      ctx.shadowColor = '#071329';
      ctx.shadowBlur = 5;
      ctx.font = `700 ${active ? 24 : 16}px "Space Grotesk", sans-serif`;
      const repair = active && i === 2 && !this.charged && this.repair > 0;
      ctx.fillText(passed ? '✓' : String(i + 1), 0, repair ? -6 : 1);
      if (repair) {
        ctx.fillStyle = mint;
        ctx.font = 'bold 12px "Space Grotesk", sans-serif';
        ctx.fillText(`+${this.repair} HP`, 0, 13);
      }
      ctx.restore();
    }
    this.edgeMarker(ctx, w, h, this.step, color);
    if (this.goldLeft > 0 && !this.charged) this.edgeMarker(ctx, w, h, 3, gold);
    ctx.restore();
  }

  private edgeMarker(ctx: CanvasRenderingContext2D, w: number, h: number, index: number, color: string): void {
    const target = this.points[index]!;
    const dx = target.x - w / 2, dy = target.y - h / 2;
    const scale = Math.min((w / 2 - 30) / Math.abs(dx), (h / 2 - Math.min(h*.28, 104)) / Math.abs(dy));
    ctx.save();
    if (scale < 1) {
      ctx.translate(w / 2 + dx * scale, h / 2 + dy * scale);
      ctx.fillStyle = '#081a2e';
      ctx.strokeStyle = color;
      ctx.lineWidth = 2;
      ctx.beginPath();
      ctx.arc(0, 0, 13, 0, TAU);
      ctx.fill();
      ctx.stroke();
      ctx.fillStyle = color;
      ctx.font = 'bold 16px "Space Grotesk", sans-serif';
      ctx.fillText(index === 3 ? '★' : String(index + 1), 0, 1);
      ctx.rotate(Math.atan2(dy, dx));
      ctx.beginPath();
      ctx.moveTo(25, 0);
      ctx.lineTo(16, -7);
      ctx.lineTo(16, 7);
      ctx.fill();
    }
    ctx.restore();
  }
}
