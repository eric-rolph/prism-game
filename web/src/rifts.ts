import type { Game } from '../wasm/prism.js';

// Mirrors src/game/constants.rs. Gameplay and projection stay in the simulation.
export const RIFT_OPEN = 1 << 19;
export const RIFT_TOUCH = 1 << 20;
export const RIFT_BURST = 1 << 21;
export const RIFT_EXPIRE = 1 << 22;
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
    for (const marker of this.markers) marker.className = '';
  }

  public recap(): string {
    return `<div class="routes summary">${this.progress.innerHTML}</div>`;
  }

  private readonly guide = document.getElementById('rift-guide')!;
  private readonly points = Array.from({ length: 3 }, () => ({ x: 0, y: 0 }));
  private messageUntil = 0;
  private status = '';
  private time = 0;
  private step = -1;
  private remaining = 0;
  private radius = 0;

  public update(game: Game, bits: number, touch: boolean, pad: boolean): void {
    this.time = game.timer();
    this.step = game.rift_step();
    const links = game.rush_links();
    const marker = this.markers[game.wave()];
    if (marker) {
      if (bits & RIFT_OPEN) marker.className = 'active';
      if (bits & RIFT_BURST) marker.className = 'linked';
      if (bits & RIFT_EXPIRE) marker.className = 'missed';
    }
    if (this.time < 2) {
      this.messageUntil = 0;
      this.status = `${touch ? 'Drag' : pad ? 'Left stick' : 'WASD'} to move · Fly through gates 1 → 2 → 3`;
    } else if (bits & RIFT_BURST) {
      this.status = `Shockwave +500 · ${links} / 15 linked`;
      this.messageUntil = this.time + 2.4;
    } else if (bits & RIFT_EXPIRE) {
      this.status = 'Time up · Next gates in 4 seconds';
      this.messageUntil = this.time + 1.5;
    } else if (this.step >= 0) {
      this.remaining = game.rift_time_left();
      this.radius = game.rift_radius();
      for (let i = 0; i < 3; i++) {
        this.points[i]!.x = game.rift_x(i) + game.shake_x();
        this.points[i]!.y = game.rift_y(i) + game.shake_y();
      }
      const hint = this.step > 0
        ? `Dash ready · Head to gate ${this.step + 1}`
        : links ? 'Link gates 1 → 2 → 3' : 'Move through gates 1 → 2 → 3';
      this.status = `${hint}   ·   ${this.remaining.toFixed(1)}s`;
    } else if (this.time >= this.messageUntil) {
      this.status = `${links} / 15 linked  ·  ${this.time < 178 ? 'Collect diamonds to level up' : 'Hold on!'}`;
    }
    this.guide.classList.toggle('urgent', this.step >= 0 && this.remaining < 2);
    if (this.guide.textContent !== this.status) this.guide.textContent = this.status;
  }

  public draw(ctx: CanvasRenderingContext2D, w: number, h: number): void {
    if (this.step < 0) return;
    const r = this.radius;
    const color = this.remaining < 2 ? '#ffb96d' : mint;
    ctx.save();
    // Light the path one leg at a time, leaving the current gate open at the center.
    for (let i = 0; i < 2; i++) {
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
        ctx.arc(0, 0, size + 5, -TAU / 4, TAU * (this.remaining / 8 - .25));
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
      ctx.fillText(passed ? '✓' : String(i + 1), 0, 1);
      ctx.restore();
    }
    const target = this.points[this.step]!;
    const dx = target.x - w / 2, dy = target.y - h / 2;
    const scale = Math.min((w / 2 - 30) / Math.abs(dx), (h / 2 - Math.min(h*.28, 104)) / Math.abs(dy));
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
      ctx.fillText(String(this.step + 1), 0, 1);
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
