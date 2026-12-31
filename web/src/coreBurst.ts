import type { Game } from '../wasm/prism.js';

// In PrismCore order. Timing and rewards are owned by the simulation.
export const BURST = 1 << 29;
export const PARRY = 1 << 30;
export const POWERS = [
  { name: 'Railstorm', hint: 'Fire three piercing shots. Bosses take priority.' },
  { name: 'Blade Dance', hint: 'Chain fast dashes for 3s. Each one cuts an X.' },
  { name: 'Starburst', hint: 'Clear shots and push enemies back three times.' },
  { name: 'Storm Cell', hint: 'Plant a lightning field that slows foes for 4.5s.' },
];

export function burstStats(game: Game): string {
  const casts = game.burst_casts();
  const parries = game.parries();
  return `${casts} ${casts === 1 ? 'cast' : 'casts'} · ${parries} ${parries === 1 ? 'parry' : 'parries'}`;
}

export function createBurstHud() {
  const meter = document.getElementById('core-power')!;
  const name = meter.querySelector('strong')!;
  const status = meter.querySelector('span')!;
  const key = meter.querySelector('kbd')!;
  const fill = meter.querySelector('i')!;
  const callout = document.getElementById('parry-cue')!;
  let parryEnd = 0;
  let lastPct = -1;
  return {
    reset(core: number, color: string) {
      const power = POWERS[core]!;
      name.textContent = power.name;
      meter.style.setProperty('--power', color);
      meter.title = power.hint;
      parryEnd = 0;
      callout.hidden = true;
      lastPct = -1;
    },

    update(game: Game, bits: number, touch: boolean, pad: boolean): number {
      const time = game.timer();
      const active = game.burst_active();
      const cooldown = game.burst_cooldown();
      const label = touch ? '' : pad ? 'Y' : 'E';
      if (key.textContent !== label) key.textContent = label;
      const ready = cooldown <= 0;
      const pct = ready ? 100 : Math.min(99, Math.floor(100 * (1 - cooldown / 12)));
      if (lastPct !== pct) {
        meter.classList.toggle('ready', ready);
        fill.style.transform = 'scaleX(' + pct / 100 + ')';
        lastPct = pct;
      }
      const counter = ready ? 'Ready' : active > 0 ? (Math.ceil(active * 10) / 10).toFixed(1) + 's' : Math.ceil(cooldown) + 's';
      if (status.textContent !== counter) status.textContent = counter;
      meter.classList.toggle('active', active > 0);
      if (bits & PARRY) {
        parryEnd = time + 0.8;
        callout.textContent = ready ? 'Parry · Burst ready' : 'Parry · Surge';
        callout.hidden = false;
      }
      if (!callout.hidden && time >= parryEnd) callout.hidden = true;
      return pct / 100;
    },
  };
}
