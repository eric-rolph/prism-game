import type { Game } from '../wasm/prism.js';

// Encounter order differs from the engine's BossKind indices.
const DUELS = [
  ['Prism Lattice', '#77f4ff', 'M10 1 18 6v8l-8 5-8-5V6Z M2 6l16 8M18 6 2 14M10 1v18'],
  ['Sentinel', '#ffb45b', 'M10 1 18 5l-1 9-7 5-7-5-1-9Z M6 7h8l-4 7Z'],
  ['Mirror Sovereign', '#f990e9', 'M2 15 1 5l5 5 4-8 4 8 5-5-1 10ZM4 18h12'],
  ['Chromatic Hydra', '#78ffc0', 'M10 17 3 10m7 7 7-7M10 17V8M10 2l3 3-3 3-3-3ZM3 4l3 3-3 3-2-3ZM17 4l2 3-2 3-3-3Z'],
  ['Chrono Eclipse', '#b8a1ff', 'M14 2A9 9 0 1 0 18 14 8 8 0 0 1 14 2ZM12 8h7m-3-4v8'],
  ['Void Prism', '#ff776b', 'M10 2 19 17H1ZM1 17l9-5 9 5M10 2v10'],
] as const;

const TACTICS = [
  'Shoot the relays to stop the beams',
  'Break through the rotating shields',
  'Shoot the mirror before it fires',
  'Circle wide to dodge the volleys',
  'Shoot the moons to stop the freeze',
  'Dash through the shockwaves',
];

export type BlitzResult = { splits: number[]; left: number; refunds: number; trades: number; timeout: boolean };

export function blitzResult(game: Game): BlitzResult {
  return {
    splits: DUELS.slice(0, game.boss_kills_count()).map((_, i) => game.blitz_split(i)),
    left: game.blitz_left(), refunds: game.blitz_refunds(), trades: game.blitz_trades(),
    timeout: !game.is_victory() && game.blitz_left() <= 0 && game.hp() > 0,
  };
}

export function validBlitz(data: unknown, kills: number): data is BlitzResult {
  if (!data || typeof data !== 'object') return false;
  const b = data as BlitzResult;
  return Array.isArray(b.splits) && b.splits.length <= DUELS.length && b.splits.length === kills &&
    b.splits.every(n => Number.isFinite(n) && n >= 0 && n <= 123) &&
    Number.isFinite(b.left) && b.left >= 0 && b.left <= 123 &&
    Number.isInteger(b.trades) && b.trades >= 0 && b.trades <= Math.min(5, kills) &&
    Number.isInteger(b.refunds) && b.refunds >= 0 && b.refunds <= 18 && typeof b.timeout === 'boolean';
}

function badge(i: number) {
  const [name, color, path] = DUELS[i]!;
  return `<svg viewBox="0 0 20 20" style="--ink:${color}" aria-label="${name}"><path d="${path}"/></svg>`;
}

export function splitTable(b: BlitzResult, previous?: BlitzResult) {
  const rows = DUELS.map(([name], i) => {
    const time = b.splits[i], best = previous?.splits[i];
    const delta = time !== undefined && best !== undefined ? time - best : null;
    const diff = delta === null ? '' : `<em class="${delta <= 0 ? 'faster' : 'slower'}">${delta > 0 ? '+' : ''}${delta.toFixed(2)}</em>`;
    return `<div>${badge(i)}${name}<b>${time === undefined ? '—' : time.toFixed(2) + 's'}</b>${diff}</div>`;
  }).join('');
  return `<div class="blitz-splits"><strong>${b.splits.length}/6 defeated · ${b.left.toFixed(2)}s left · +${b.refunds}s parries${b.trades ? ` · +${3*b.trades}s trades` : ''}</strong>${rows}` +
    (previous?.splits.length ? '<small>Each split compared with your previous top run</small>' : '') + '</div>';
}

export function createBlitzHud() {
  const track = document.getElementById('blitz-track')!;
  const pace = document.getElementById('blitz-pace')!;
  const note = document.getElementById('blitz-note')!;
  const hud = document.getElementById('hud')!;
  track.innerHTML = DUELS.map((_, i) => badge(i)).join('');
  let targets: number[] = [];
  let current = -1, refunds = 0, trades = 0, until = 0;
  return {
    reset(enabled: boolean, previous?: BlitzResult) {
      targets = previous?.splits ?? [];
      pace.textContent = '';
      current = -1;
      refunds = trades = until = 0;
      hud.classList.toggle('blitz', enabled);
      hud.classList.remove('blitz-low');
      note.hidden = true;
    },
    update(game: Game) {
      const done = game.boss_kills_count();
      const now = game.timer();
      let message = '';
      if (done !== current) {
        current = done;
        Array.from(track.children).forEach((node,i) => {
          node.classList.toggle('cleared', i < done);
          node.classList.toggle('current', i === done);
        });
        hud.style.setProperty('--duel', DUELS[Math.min(done,5)]![1]);
        if (done && done < 6) {
          const time = game.blitz_split(done - 1);
          const target = targets[done - 1];
          const delta = target === undefined ? '' : ` (${time > target ? '+' : ''}${(time - target).toFixed(2)}s)`;
          message = `${DUELS[done-1]![0]} · ${time.toFixed(2)}s${delta} · +12s`;
        }
        if (!done) message = 'Break seals · Dash at impact for +1s';
      }
      const target = targets[done];
      const elapsed = game.blitz_elapsed();
      const line = target !== undefined && elapsed > 0
        ? `${elapsed.toFixed(1)}s  /  Best run ${target.toFixed(2)}s`
        : TACTICS[done] ?? '';
      if (pace.textContent !== line) pace.textContent = line;
      pace.classList.toggle('behind', target !== undefined && elapsed > target);
      if (refunds !== game.blitz_refunds()) {
        refunds = game.blitz_refunds();
        if (!message) message = 'Parry · +1s';
      }
      if (trades !== game.blitz_trades()) {
        trades = game.blitz_trades();
        message = 'Relic traded · +3s';
      }
      if (message) {
        note.textContent = message;
        until = now + (message.startsWith('Parry') ? .85 : 1.9);
        note.hidden = false;
      } else if (!note.hidden && now >= until) note.hidden = true;
      const left = game.blitz_left();
      hud.classList.toggle('blitz-low', left <= 7);
      return (Math.ceil(left * 10) / 10).toFixed(1);
    },
  };
}
