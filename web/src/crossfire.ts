import type { Game } from '../wasm/prism.js';

// Each warning is a band around a great circle. After rotating the canvas
// into the local shot frame, its projected edges follow x = sin(d/R)√(R²-y²).
// The same signed distance defines the collision test at screen center.
export function drawCrossfire(
  canvas: HTMLCanvasElement, game: Game, width: number, height: number,
  shakeX: number, shakeY: number, reduced: boolean,
) {
  const count = game.salvo_count();
  if (!count) return;
  const ctx = canvas.getContext('2d');
  if (!ctx) return;
  const p = game.salvo_progress();
  const flash = p >= 1;
  const radius = game.arena_radius();
  const reach = Math.min(Math.hypot(width,height) * .5 + 16, radius);
  const half = game.salvo_width();
  const canParry = game.dash_cooldown_pct() === 0 || game.finale_boss() > 0;
  const n = reduced ? 16 : count > 3 ? 24 : 36;

  ctx.save();
  ctx.setTransform(canvas.width / width, 0, 0, canvas.height / height, 0, 0);
  ctx.translate(width * .5 + shakeX, height * .5 + shakeY);
  for (let i = 0; i < count; ++i) {
    const offset = game.salvo_offset(i);
    const danger = Math.abs(offset) <= half;
    ctx.save();
    ctx.rotate(game.salvo_angle(i));
    const trace = (d: number, reverse = false) => {
      const k = Math.sin(d/radius);
      for (let j = 0; j <= n; ++j) {
        const y = (j*2/n - 1) * (reverse ? -reach : reach);
        const x = Math.sqrt(Math.max(0,radius*radius - y*y)) * k;
        if (!j && !reverse) ctx.moveTo(x,y);
        else ctx.lineTo(x,y);
      }
    };
    ctx.beginPath();
    trace(offset - half);
    trace(offset + half, true);
    ctx.closePath();
    // Keep the pilot visible where all five arms of Supernova intersect.
    if (count > 3) ctx.globalAlpha = .72;
    ctx.fillStyle = flash ? 'rgba(255,63,32,.47)' : danger ? 'rgba(202,9,39,.24)' : 'rgba(175,5,40,.13)';
    ctx.fill();
    ctx.globalAlpha = 1;
    ctx.strokeStyle = 'rgba(19,2,18,.76)';
    ctx.lineWidth = 4;
    ctx.stroke();
    ctx.strokeStyle = flash ? '#ffe294' : danger ? '#ff6368' : '#ff485b';
    ctx.lineWidth = 1.7;
    ctx.stroke();
    // Parallel dotted traces meet at the instant the salvo fires.
    ctx.strokeStyle = flash ? '#fff0cf' : 'rgba(255,190,147,.90)';
    ctx.lineWidth = flash ? 5 : 1.6;
    if (!flash) {
      ctx.setLineDash([6,10]);
      ctx.lineDashOffset = -p * 60;
    }
    ctx.beginPath();
    trace(offset - half * Math.max(0,1-p));
    if (!flash) trace(offset + half * (1-p));
    ctx.stroke();
    ctx.restore();
  }
  if (canParry && !flash) {
    // A fixed end stop and a closing arc give the parry a visible beat
    // even when the pilot is outside every band.
    const r = Math.min(width, height) < 500 ? 29 : 37;
    const top = -Math.PI / 2;
    ctx.beginPath();
    ctx.arc(0, 0, r, 0, Math.PI * 2);
    ctx.strokeStyle = '#16061e';
    ctx.lineWidth = 6;
    ctx.stroke();
    ctx.beginPath();
    ctx.arc(0, 0, r, top, top + (1 - p) * Math.PI * 2);
    ctx.strokeStyle = p > .88 ? '#ffefbc' : '#ff755e';
    ctx.lineWidth = 3;
    ctx.stroke();
    ctx.fillStyle = '#fff1d0';
    ctx.fillRect(-2, -r - 5, 4, 10);
  }
  ctx.restore();
}
