import type { Game } from '../wasm/prism.js';

const TAU = Math.PI * 2;
const MINT = '#70ffcb';
const DANGER = '#ff805b';
const PANEL = '#041326';
const NAMES = ['Twin guard', 'Serpent coil', 'Void tide', 'Lattice', 'Reflection', 'Moonfall'];

function arc(ctx: CanvasRenderingContext2D, r: number, width: number, color: string, amount = 1): void {
  ctx.beginPath();
  ctx.arc(0, 0, r, -Math.PI / 2, TAU * amount - Math.PI / 2);
  ctx.strokeStyle = color;
  ctx.lineWidth = width;
  ctx.stroke();
}

// All hit geometry comes directly from the simulation. In particular the
// annulus has a hazardous center and the rotating formations stop before impact.
function sanctuary(
  ctx: CanvasRenderingContext2D, x: number, y: number, r: number, hole: number,
  progress: number, occupied: boolean, reduced: boolean,
): void {
  ctx.save();
  ctx.translate(x, y);
  ctx.beginPath();
  ctx.arc(0, 0, r, 0, TAU);
  if (hole) {
    ctx.moveTo(hole, 0);
    ctx.arc(0, 0, hole, 0, TAU);
  }
  ctx.fillStyle = occupied ? 'rgba(44,255,178,.27)' : 'rgba(5,198,151,.19)';
  ctx.fill('evenodd');
  const edge = (radius: number): void => {
    arc(ctx, radius, 6, 'rgba(0,29,37,.89)');
    arc(ctx, radius, 2.5, occupied ? '#e2fff4' : MINT);
  };
  edge(r);
  if (hole) edge(hole);

  // Four inward-facing facets read as a target even without the color cue.
  if (!reduced) {
    ctx.setLineDash([2, 7]);
    ctx.lineDashOffset = progress * 40;
    arc(ctx, r - 6, 1.5, '#93ffe4');
    ctx.setLineDash([]);
  }
  ctx.fillStyle = MINT;
  ctx.strokeStyle = PANEL;
  ctx.lineWidth = 1.5;
  for (let i = 0; i < 4; i++) {
    ctx.rotate(Math.PI / 2);
    ctx.beginPath();
    ctx.moveTo(r + 5, -6);
    ctx.lineTo(r - 6, 0);
    ctx.lineTo(r + 5, 6);
    ctx.closePath();
    ctx.stroke();
    ctx.fill();
  }
  ctx.restore();
}

export function drawBossChallenge(
  canvas: HTMLCanvasElement, game: Game, width: number, height: number,
  shakeX: number, shakeY: number, reduced: boolean,
): void {
  const phase = game.boss_trial_phase();
  if (!phase) return;
  const ctx = canvas.getContext('2d');
  if (!ctx || width <= 0 || height <= 0) return;

  const casting = phase === 1;
  const reforming = phase === 4;
  const safe = casting ? game.boss_trial_safe() : phase === 2 || reforming;
  const tint = safe ? MINT : DANGER;
  const compact = width < 640 || height < 510;
  const progress = game.boss_trial_progress();
  const left = game.boss_trial_left();
  const cx = width / 2 + shakeX;
  const cy = height / 2 + shakeY;
  ctx.save();
  ctx.setTransform(canvas.width / width, 0, 0, canvas.height / height, 0, 0);
  ctx.lineJoin = 'round';
  ctx.lineCap = 'round';
  if (casting) {
    ctx.fillStyle = safe ? 'rgba(1,15,35,.10)' : 'rgba(33,2,21,.20)';
    ctx.fillRect(0, 0, width, height);
    let distance = Infinity;
    let direction = 0;
    for (let i = 0; i < 4; i++) {
      const radius = game.boss_zone_radius(i);
      if (!radius) break;
      const x = game.boss_zone_x(i);
      const y = game.boss_zone_y(i);
      const hole = game.boss_zone_inner(i);
      const d = Math.hypot(x, y);
      const inside = d >= hole && d <= radius;
      sanctuary(ctx, cx + x, cy + y, radius, hole, progress, inside, reduced);
      // This chevron remains visible when the nearest zone leaves the screen.
      // Inside the void's cutout it points *away* from the center.
      const gap = Math.max(d - radius, hole - d);
      if (gap < distance) {
        direction = Math.atan2(y, x) + (d < hole ? Math.PI : 0);
        distance = gap;
      }
    }

    ctx.save();
    ctx.translate(cx, cy);
    const r = compact ? 27 : 34;
    arc(ctx, r, 7, 'rgba(1,8,21,.85)');
    arc(ctx, r, 4, tint, 1 - progress);
    if (!safe) {
      ctx.rotate(direction);
      ctx.beginPath();
      ctx.moveTo(r + 8, -7);
      ctx.lineTo(r + 18, 0);
      ctx.lineTo(r + 8, 7);
      ctx.lineWidth = 7;
      ctx.strokeStyle = PANEL;
      ctx.stroke();
      ctx.lineWidth = 3;
      ctx.strokeStyle = MINT;
      ctx.stroke();
    }
    ctx.restore();
  }

  const dashReady = game.dash_cooldown_pct() === 0;
  const title = NAMES[game.boss_kind_index()] ?? 'Seal';
  const counter = (game.boss_trial_round() + (reforming ? 1 : 0)) + '/' + game.boss_trial_rounds();
  const header = title.toUpperCase() + '   ' + counter + (casting ? '   ·   ' + left.toFixed(1) + 's' : '');
  const instruction = !casting
    ? (reforming ? 'Next seal' : safe ? 'Seal broken  ·  Strike now' : 'Core hit  ·  Seal resetting')
    : safe
      ? (game.player_altitude() > 0.14 ? 'Airborne' : 'Hold inside the ring')
      : !dashReady ? 'Move into a mint ring'
        : left <= 0.48 ? 'Dash now!' : 'Enter a mint ring or dash at impact';

  const panelW = Math.min(width - 20, compact ? 242 : 292);
  ctx.translate(width / 2, height / 2 + Math.min(height * 0.32, 255));
  ctx.fillStyle = 'rgba(3,12,28,.94)';
  ctx.strokeStyle = tint;
  ctx.lineWidth = 1;
  ctx.beginPath();
  ctx.roundRect(-panelW / 2, -24, panelW, 48, 9);
  ctx.fill();
  ctx.stroke();
  ctx.textAlign = 'center';
  ctx.textBaseline = 'middle';
  ctx.fillStyle = tint;
  ctx.font = 'bold 11px ui-monospace, monospace';
  ctx.fillText(header, 0, -8, panelW - 16);
  ctx.fillStyle = '#f6fdff';
  ctx.font = 'bold ' + (compact ? 12 : 14) + 'px "Space Grotesk", "Segoe UI", sans-serif';
  ctx.fillText(instruction, 0, 9, panelW - 15);
  ctx.restore();
}
