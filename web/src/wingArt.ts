import type { Game } from '../wasm/prism.js';

// One half of each swept wing, with a separate upper facet. Nose points right.
const hull = new Path2D('M16 0 L4 -5 L-10 -4 L-7 0 L-10 4 L4 5 Z');
const lens = new Path2D('M9 0 L1 -3 L-4 0 L1 3 Z');
const plates = [
  new Path2D('M11 -2 L-7 -15 L-13 -14 L-8 -9 L-12 -6 L-6 -2 Z'),
  new Path2D('M13 -2 L12 -10 L5 -15 L-8 -12 L-13 -6 L-4 -3 Z'),
  new Path2D('M15 -14 L3 -12 L-11 -7 L-13 -1 L1 -3 L6 -7 L10 -6 Z'),
];
const facets = [
  new Path2D('M8 -3 L-7 -13 L-11 -13 L-4 -6 Z'),
  new Path2D('M10 -5 L10 -9 L5 -13 L-6 -11 L3 -7 Z'),
  new Path2D('M12 -12 L3 -10 L-8 -6 L1 -5 Z'),
];
const tau = Math.PI * 2;

export function drawWing(canvas: HTMLCanvasElement, game: Game, width: number, height: number,
  shakeX: number, shakeY: number, reduced: boolean, colors: readonly string[], flash: number, block: number) {
  const ctx = canvas.getContext('2d');
  if (!ctx) return;
  const role = game.wing_role();
  const triad = game.wing_triad() > 0;
  const t = game.timer();
  const theta = game.wing_angle();
  const worldRadius = game.wing_radius();
  const arena = game.arena_radius();
  const r = arena * Math.sin(worldRadius / arena);
  const level = game.wing_level();
  ctx.save();
  ctx.setTransform(canvas.width / width, 0, 0, canvas.height / height, 0, 0);
  ctx.translate(width * .5 + shakeX, height * .5 + shakeY);
  ctx.lineCap = 'round';
  // A ready shield has three short arcs. Leave space for the red parry clock.
  if (((triad || role === 1) && game.wing_shield_cd() <= 0) || block > 0) {
    ctx.strokeStyle = '#70eaff';
    ctx.globalAlpha = block > 0 ? block : .68;
    ctx.lineWidth = 1.6 + block * 2;
    for (let i = 0; i < 3; ++i) {
      const a = t * .84 + i * tau / 3;
      ctx.beginPath();
      ctx.arc(0, 0, block > 0 ? 25 + 60 * (1 - block) : 25, a, a + 1.25 + block * .65);
      ctx.stroke();
    }
  }
  const vacuum = game.wing_vacuum() > 0;
  if ((triad || role === 2 || vacuum) && !reduced) {
    ctx.strokeStyle = '#7cffc7';
    ctx.lineWidth = 1.35;
    for (let i = 0; i < (vacuum ? 14 : 5); i++) {
      const p = (i * .618 + t * (vacuum ? 1.75 : .8)) % 1;
      const d = 24 + (1 - p) * (vacuum ? 180 : r - 20);
      const a = t + i * 2.4;
      ctx.globalAlpha = Math.sin(p * Math.PI) * .77;
      ctx.beginPath();
      ctx.moveTo(Math.cos(a) * d, Math.sin(a) * d);
      ctx.lineTo(Math.cos(a - .07) * (d + 8), Math.sin(a - .07) * (d + 8));
      ctx.stroke();
    }
  }
  if (triad) {
    ctx.save();
    ctx.rotate(theta);
    ctx.globalAlpha = .33;
    ctx.lineWidth = 1;
    ctx.setLineDash([3, 6]);
    ctx.lineDashOffset = -t * 23;
    ctx.strokeStyle = '#d8f2ff';
    ctx.beginPath();
    ctx.moveTo(r, 0);
    ctx.lineTo(-r*.5, r*.866);
    ctx.lineTo(-r*.5, -r*.866);
    ctx.closePath();
    ctx.stroke();
    ctx.restore();
  }
  const scale = (width < 560 ? .78 : .95) + .1 * (level - 1);
  for (let i = 0; i < (triad ? 3 : 1); ++i) {
    const ship = triad ? i : role;
    drawShip(ctx, ship, colors[ship]!, theta + i * tau / 3, r, scale, t, level, reduced, flash);
  }
  ctx.restore();
}

function drawShip(ctx: CanvasRenderingContext2D, role: number, color: string, theta: number,
  r: number, scale: number, t:number, level:number, reduced: boolean, flash:number) {
  ctx.save();
  ctx.rotate(theta);
  ctx.strokeStyle = color;
  for (let i = 0; i < (reduced ? 1 : 7); ++i) {
    ctx.globalAlpha = .74 - i * .1;
    ctx.lineWidth = 2.5 - i * .33;
    ctx.beginPath();
    ctx.arc(0, 0, r, -.27 - i * .095, -.17 - i * .095);
    ctx.stroke();
  }
  ctx.translate(r, 0);
  ctx.rotate(Math.PI / 2);
  if (flash > 0) {
    ctx.globalAlpha = flash;
    ctx.beginPath();
    ctx.arc(0, 0, 16 + 23 * (1 - flash), 0, tau);
    ctx.stroke();
  }
  ctx.globalAlpha = 1;
  ctx.scale(scale, scale);
  if (!reduced) {
    ctx.shadowColor = color;
    ctx.shadowBlur = 9;
  }
  ctx.lineWidth = 1.2;
  for (const side of [1,-1]) {
    ctx.save();
    ctx.scale(1, side);
    ctx.fillStyle = '#07162f';
    ctx.fill(plates[role]!);
    ctx.stroke(plates[role]!);
    ctx.fillStyle = color;
    ctx.fill(facets[role]!);
    ctx.fillRect(-10, -8, -3 - level - 1.5 * Math.sin(t * 21), 2);
    ctx.restore();
  }
  ctx.shadowBlur = 0;
  ctx.fillStyle = '#183350';
  ctx.fill(hull);
  ctx.strokeStyle = '#edffff';
  ctx.stroke(hull);
  ctx.fillStyle = '#fff';
  ctx.fill(lens);
  ctx.fillStyle = color;
  ctx.fillRect(-9, -1.6, -5 - flash * 7, 3.2);
  ctx.restore();
}
