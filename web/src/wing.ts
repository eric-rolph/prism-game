import type { Game } from '../wasm/prism.js';

const ROLES = [
  { name: 'Strike', color: '#ffc16e', icon: 'M1 1 10 5 19 1 14 10 10 13 6 10Z', hint: 'Piercing fire', bonus: 'Five-shot fan' },
  { name: 'Guard', color: '#78eaff', icon: 'M10 0 18 3 16 10 10 15 4 10 2 3Z', hint: 'Block hull damage', bonus: 'Hull repair' },
  { name: 'Gather', color: '#84ffd1', icon: 'M1 0 7 3 7 10 13 10 13 3 19 0 18 11 10 15 2 11Z', hint: 'Pull gems closer', bonus: 'Gem vacuum' },
];
export const WING_COLORS = ROLES.map(r => r.color);
const LEVELS = ['', 'I', 'II', 'III'];

export function wingStats(g: Game): string {
  return `${g.wing_shots()} shots · ${Math.round(g.wing_blocked())} blocked · ${Math.round(g.wing_repaired())} repaired · ${g.wing_gathered()} gems · ${g.wing_triads()} triads`;
}

export function wingHelp(g: Game, touch: boolean, pad: boolean): string {
  const mode = ROLES[g.wing_role()]!;
  const tier = g.wing_level();
  const next = tier === 3 ? 'Max level' : `${g.wing_charge()}/${tier === 1 ? 24 : 96} charge · 1 per gem, 5 per parry`;
  const missing = ROLES.filter((_, i) => !(g.wing_marks() & (1 << i))).map(r => r.name);
  return `<div style="color:${mode.color};margin-bottom:9px">KITE ${LEVELS[tier]} · ${mode.name} · ${next}<br>` +
    `${touch ? 'Tap Wing' : pad ? 'Press X' : 'Press C'} to switch. Burst uses the selected role’s bonus.<br>` +
    `Strike · Piercing fire + five-shot fan<br>Guard · Block up to ${8 + 6 * tier} every 6s + repair ${4 + 2 * tier} hull<br>` +
    `Gather · Pull gems from ${75 + tier * 50} m farther + 2s vacuum<br>` +
    `Triad · Cast in ${missing.join(' + ')} to activate all three ships for 8s.<br>${wingStats(g)}</div>`;
}

export function createWingHud(switchRole: () => void) {
  const button = document.getElementById('wing') as HTMLButtonElement;
  const voice = document.getElementById('wing-voice')!;
  const key = button.querySelector('kbd')!;
  const name = button.querySelector('strong')!;
  const number = button.querySelector('span')!;
  const bar = button.querySelector('i')!;
  const icon = button.querySelector('path')!;
  const marks = button.querySelectorAll('b');
  button.onclick = () => { button.blur(); switchRole(); };
  let role = -1, tier = 0, charge = -1, shots = 0, blocked = 0, repaired = 0, bursts = 0;
  let mask = -1;
  let until = 0, blockEnd = 0, flashEnd = 0;
  return {
    flash: 0,
    block: 0,
    reset() {
      role = charge = mask = -1;
      tier = shots = blocked = repaired = bursts = until = blockEnd = flashEnd = 0;
      voice.hidden = true;
    },
    update(g: Game, touch: boolean, pad: boolean) {
      const t = g.timer();
      const index = g.wing_role(), level = g.wing_level(), points = g.wing_charge();
      const next = ROLES[index]!;
      const keyName = touch ? '' : pad ? 'X' : 'C';
      if (key.textContent !== keyName) key.textContent = keyName;
      const cd = Math.ceil(g.wing_shield_cd());
      const vacuum = Math.ceil(g.wing_vacuum());
      const triad = Math.ceil(g.wing_triad());
      const freshTriad = triad > 0 && mask > 0 && g.wing_marks() === 0;
      if (mask !== g.wing_marks()) {
        mask = g.wing_marks();
        marks.forEach((pip, i) => pip.classList.toggle('earned', Boolean(mask & (1 << i))));
      }
      const status = triad ? `3× ${triad}s` : vacuum ? `Pull ${vacuum}s` : index === 1 ? (cd ? cd + 's' : 'Ready') :
        level === 3 ? 'Max' : points + '/' + (level === 1 ? 24 : 96);
      if (number.textContent !== status) number.textContent = status;
      let message = '';
      if (role !== index || level !== tier) {
        icon.setAttribute('d', next.icon);
        button.style.setProperty('--wing', next.color);
        name.textContent = next.name + ' ' + LEVELS[level];
        button.title = `Kite · ${next.hint} · Burst adds ${next.bonus.toLowerCase()} · Cast once in each role for Triad · Switch role`;
        button.setAttribute('aria-label', button.title);
        if (role !== -1) {
          message = level > tier ? 'KITE UPGRADED · ' + LEVELS[level] : next.name.toUpperCase() + ' · ' + next.hint;
          flashEnd = t + .42;
        }
        role = index;
        tier = level;
      }
      if (charge !== points) {
        charge = points;
        const progress = tier === 3 ? 1 : tier === 2 ? (points - 24) / 72 : points / 24;
        bar.style.transform = 'scaleX(' + progress + ')';
      }
      if (shots !== g.wing_shots()) {
        shots = g.wing_shots();
        flashEnd = t + .22;
      }
      if (bursts !== g.burst_casts()) {
        bursts = g.burst_casts();
        const hp = Math.round(g.wing_repaired() - repaired);
        message = freshTriad ? 'TRIAD · ALL WINGS' : index === 1 ? (hp ? '+' + hp + ' HULL' : 'HULL FULL') : next.bonus.toUpperCase();
        if (mask && !triad) message += ` · ${mask === 1 || mask === 2 || mask === 4 ? 1 : 2}/3 TRIAD`;
        repaired = g.wing_repaired();
        flashEnd = t + .42;
      }
      if (blocked !== g.wing_blocked()) {
        message = 'BLOCKED · ' + Math.round(g.wing_blocked() - blocked);
        blocked = g.wing_blocked();
        blockEnd = t + .34;
      }
      if (message) {
        voice.style.setProperty('--wing', next.color);
        voice.textContent = message;
        voice.hidden = false;
        until = t + 1.05;
      } else if (!voice.hidden && t >= until) voice.hidden = true;
      this.flash = Math.max(0, (flashEnd - t) / .42);
      this.block = Math.max(0, (blockEnd - t) / .34);
      return freshTriad;
    },
  };
}
