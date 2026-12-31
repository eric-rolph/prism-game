import { branchName } from './treasures.js';
import type { Game } from '../wasm/prism.js';

const ROMAN = ['', 'I', 'II', 'III'];

// The simulation owns recipes, tier thresholds, eligibility and relic previews.
const WEAPONS = [
  {
    name: 'Thunderhead', color: '#5aebff',
    art: '<path d="M22 2 6 21h10l-3 13 17-21H20Z" fill="currentColor"/><path d="m11 5-8 10m22 15 8-10"/>',
    effects: ['Chain frost lightning through 3 foes', 'Chill up to 5 targets', 'Nine lightning strikes per volley'],
  },
  {
    name: 'Razor Orbit', color: '#c69cff',
    art: [0,120,240].map(a => `<path transform="rotate(${a} 18 18)" d="M18 15Q27 6 14 2 2 4 2 20 6 9 18 15" fill="currentColor"/>`).join('') + '<circle cx="18" cy="18" r="3"/>',
    effects: ['Dash to fling twin orbiting blades', 'Four blades sweep a wider orbit', 'Six blades shred the swarm'],
  },
  {
    name: 'Sunfall', color: '#ffba56',
    art: '<circle cx="18" cy="18" r="8" fill="currentColor"/>' +
      Array.from({length:12}, (_,i) => `<path transform="rotate(${i*30} 18 18)" d="M18 6V${i%2 ? 3 : 1}"/>`).join(''),
    effects: ['Bombard the densest pack with a sun', 'Rain two suns on the swarm', 'Four suns strike in rapid succession'],
  },
  {
    name: 'Eventide', color: '#ff82dd',
    art: '<g transform="rotate(-32 18 18)"><circle cx="18" cy="18" r="10"/><ellipse cx="18" cy="18" rx="19" ry="4"/><circle cx="18" cy="18" r="5" fill="currentColor"/></g>',
    effects: ['Pull foes into a collapsing star', 'Stronger pull and a wider blast', 'Crush a crowd every three seconds'],
  },
];

function icon(id: number): string {
  return `<svg aria-hidden="true" viewBox="0 0 36 36" stroke="currentColor" fill="none" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">${WEAPONS[id]!.art}</svg>`;
}

function linkText(id: number): string {
  return id < 2 ? 'Dash fires lightning. Blades hit slowed foes for 2× damage.' :
    'Every gravity well explodes into a ring of suns.';
}

// Keep the cast order in sync with Combo in fusion/convergence.rs.
const COMBOS: [string, number[]][] = [
  ['Arc Saw', [0, 1]], ['Solar Tempest', [0, 2]], ['Ion Vortex', [0, 3]],
  ['Helix Flare', [1, 2]], ['Tidal Shear', [1, 3]], ['Total Eclipse', [2, 3]],
  ['Prism Collapse', [0, 1, 2, 3]],
];

export function createConvergence(fire: (pair: number[]) => void) {
  const meter = document.getElementById('convergence')!;
  const icons = meter.querySelector('span')!;
  const name = meter.querySelector('b')!;
  const bar = meter.querySelector('i')!;
  let last = -1, casts = 0, charge = -1;
  return {
    reset() {
      last = charge = -1;
      casts = 0;
      meter.hidden = true;
      meter.classList.remove('firing');
    },
    update(game: Game) {
      const id = game.convergence_id();
      const combo = COMBOS[id];
      if (!combo) { meter.hidden = true; return; }
      const [title, pair] = combo;
      if (last !== id) {
        last = id;
        meter.hidden = false;
        name.textContent = title;
        const colors = pair.map(i => WEAPONS[i]!.color);
        icons.innerHTML = pair.map((i,j) => `<em style="color:${colors[j]}">${icon(i)}</em>`).join('');
        bar.style.background = `linear-gradient(90deg,${colors.join(',')})`;
        meter.classList.toggle('collapse', pair.length === 4);
      }
      const progress = game.convergence_charge();
      if (charge !== progress) {
        bar.style.transform = `scaleX(${progress})`;
        if ((progress === 1) !== (charge === 1)) meter.classList.toggle('firing', progress === 1);
        charge = progress;
      }
      if (casts !== game.convergence_casts()) {
        casts = game.convergence_casts();
        fire(pair);
      }
    },
  };
}

export function fusionSummary(game: Game, paused = false): string {
  const weapons = WEAPONS.map(({name,color}, id) => {
    const tier = game.fusion_tier(id);
    return tier ? `<span style="color:${color}">${icon(id)} ${branchName(game,id) || name} ${ROMAN[tier]}</span>` : '';
  }).join('');
  const finale = game.timer() >= 1500 && game.is_endless()
    ? `<div><b>Gauntlet · ${game.finale_kills()}/5 defeated · ${game.convergence_casts()} combos</b></div>` : '';
  const hint = paused && game.is_endless()
    ? '<div>At 25:00, tier II pairs combine automatically. Dash to add 20% charge or reflect a barrage at impact. Reach tier III on all four by 29:00 for Prism Collapse.</div>' : '';
  if (!weapons && !finale && !hint) return '';
  const links = [0,2].filter(id => game.fusion_tier(id) && game.fusion_tier(id+1))
    .map(id => `<div>${linkText(id)}</div>`).join('');
  return `<div class="fusion-summary">${weapons}${links}${finale}${hint}</div>`;
}

export function fusionReward(game: Game, slot: number): string {
  return WEAPONS.map(({name, color, effects}, id) => {
    const tier = game.fusion_preview(id,slot);
    if (tier <= game.fusion_tier(id)) {
      if (tier !== 2 || game.level_choice_type(slot) !== 0) return '';
      const recipe = [0,1,2].map(s => game.fusion_ingredient(id,s));
      const kind = game.level_choice(slot);
      if (!recipe.includes(kind)) return '';
      const gain = Math.min(6 - game.inventory_level(kind), game.shard_gain());
      const branch = branchName(game,id);
      const sum = recipe.reduce((n,k) => n+game.inventory_level(k),gain);
      return `<div class="fusion-reward" style="--fc:${color}"><b>${icon(id)} ${branch || name} III · ${sum}/8</b>${branch ? "Upgrade the ascended weapon" : effects[2]}</div>`;
    }
    const branch = branchName(game,id);
    if (branch) return `<div class="fusion-reward" style="--fc:${color}"><b>${icon(id)} ${branch} III</b>Maximum power</div>`;
    const link = tier === 1 && game.fusion_tier(id ^ 1);
    return `<div class="fusion-reward" style="--fc:${color}">
      <b>${icon(id)} ${name} ${ROMAN[tier]}</b>
      ${tier >= 2 && game.fusion_tier(id) < 2 ? "Choose a permanent evolution or artifact" : effects[tier-1]}${link ? `<em>${linkText(id)}</em>` : ''}
    </div>`;
  }).join('');
}

// This choice belongs to the launch screen. In-run edits to a pin should
// never silently change a restart or a retry from Records.
export function createOpeningFusion(onPick: () => void) {
  const row = document.getElementById('opening-fusion')!;
  const label = row.querySelector('strong')!;
  const hint = row.querySelector('small')!;
  let selected = -1;
  let blitz = false, defaultId = -1;
  const buttons = WEAPONS.map(({ name, color, effects }, id) => {
    const button = document.createElement('button');
    button.type = 'button';
    button.style.setProperty('--fc', color);
    button.innerHTML = icon(id);
    button.title = `${name} · ${effects[0]}`;
    button.setAttribute('aria-label', `Pin ${name} for the first draft. ${effects[0]}`);
    button.onclick = () => { onPick(); choose(selected === id ? -1 : id); };
    row.append(button);
    return button;
  });

  function choose(id: number) {
    selected = id;
    const weapon = WEAPONS[blitz && id < 0 ? defaultId : id];
    label.textContent = blitz ? `${id < 0 ? 'Auto' : 'Equip'} · ${weapon!.name}`
      : weapon ? `Pinned · ${weapon.name}` : 'Pin a fusion';
    label.style.color = weapon?.color ?? '';
    hint.textContent = weapon ? weapon.effects[0]! : 'Guide your first shard offer';
    buttons.forEach((button, i) => button.setAttribute('aria-pressed', String(id === i)));
  }

  choose(-1);
  return {
    choose,
    setBlitz(on: boolean, coreDefault: number) {
      defaultId = coreDefault;
      blitz = on;
      row.setAttribute('aria-label', on ? 'Choose a starting weapon' : 'Pin a fusion for your first draft');
      buttons.forEach((button,i) => {
        const weapon = WEAPONS[i]!;
        button.setAttribute('aria-label', `${on ? 'Equip' : 'Pin'} ${weapon.name}. ${weapon.effects[0]}`);
      });
      choose(selected);
    },
    get selected() { return selected; },
    cycle() { onPick(); choose(selected + 1 === buttons.length ? -1 : selected + 1); },
  };
}

export function createFusions(current: () => Game, shards: {name:string}[], select: () => void) {
  const list = document.getElementById('fusion-list')!;
  const tip = document.getElementById('fusion-tip')!;
  const keys = document.querySelector<HTMLElement>('.fusion-guide kbd')!;
  const ingredients = (id: number) => [0,1,2].map(s => current().fusion_ingredient(id,s));
  const buttons = WEAPONS.map(({name, color},id) => {
    const btn = document.createElement('button');
    btn.type = 'button';
    btn.style.setProperty('--fc',color);
    btn.innerHTML = `${icon(id)}<strong>${name}</strong><b></b><small></small>`;
    btn.addEventListener('click', () => pin(id));
    btn.addEventListener('mouseenter', () => describe(id));
    btn.addEventListener('focus', () => describe(id));
    btn.addEventListener('blur', () => describe(current().fusion_focus()));
    list.appendChild(btn);
    return btn;
  });

  function describe(id: number) {
    if (id < 0) {
      tip.innerHTML = '<b>2 different shards</b> unlock a weapon <i>·</i> <b>3 shards</b> reach tier II <i>·</i> <b>8 total levels</b> reach tier III';
      return;
    }
    const g = current();
    const {effects, color} = WEAPONS[id]!;
    const tier = g.fusion_tier(id);
    const state = tier === 3 ? 'Max' : !g.can_focus_fusion(id) ? 'Banished' : g.fusion_focus() === id ? 'Pinned' : 'Next';
    const pair = WEAPONS[id^1]!.name;
    const branch = branchName(g,id);
    const preview = branch || (tier === 1 ? 'Ascend or take an artifact' : effects[Math.min(2,tier)]);
    tip.innerHTML = `<b style="color:${color}">${state} · ${preview}</b>
      <span> + ${pair} <i>·</i> ${linkText(id)}</span>`;
  }

  function refresh(touch?: boolean, pad?: boolean) {
    const game = current();
    const pin = game.fusion_focus();
    if (touch !== undefined) keys.textContent = pad ? 'X' : touch ? 'Tap to pin' : 'F';
    buttons.forEach((btn,id) => {
      const tier = game.fusion_tier(id);
      const parts = ingredients(id);
      const sum = parts.reduce((n,k) => n+game.inventory_level(k),0);
      const branch = branchName(game,id);
      btn.querySelector('strong')!.textContent = branch || WEAPONS[id]!.name;
      const traded = !!(game.traded_weapons() & (1<<id));
      btn.title = traded ? 'Kept the base weapon in exchange for an artifact.' : branch ? WEAPONS[id]!.name + ' ascension' : '';
      btn.setAttribute('aria-pressed', String(pin === id));
      btn.setAttribute('aria-disabled',String(!game.can_focus_fusion(id)));
      const names = parts.map(k => `${shards[k]!.name} level ${game.inventory_level(k)}`).join(', ');
      btn.setAttribute('aria-label', `${WEAPONS[id]!.name}, tier ${tier}. ${names}`);
      btn.classList.toggle('online',tier > 0);
      btn.querySelector('b')!.textContent = [pin === id ? 'PIN' : '',tier ? ROMAN[tier] : ''].filter(Boolean).join(' · ');
      btn.querySelector('small')!.innerHTML = parts.map(k => {
        const lvl = game.inventory_level(k);
        const name = shards[k]!.name.toLowerCase();
        return lvl ? `<u>${name}</u>` : name;
      }).join(' · ') + (tier === 2 ? ` <b>${sum}/8</b>` : '');
    });
    describe(pin);
  }

  function pin(id: number) {
    const g = current();
    if (id >= 0 && !g.can_focus_fusion(id)) { describe(id); return; }
    select();
    g.focus_fusion(g.fusion_focus() === id ? -1 : id);
    refresh();
  }

  list.addEventListener('mouseleave', () => describe(current().fusion_focus()));

  function cycle() {
    const g = current();
    pin(buttons.findIndex((_,id) => id > g.fusion_focus() && g.can_focus_fusion(id)));
  }

  function announce(onUnlock: (id:number,tier:number,name:string,color:string,hint:string) => void) {
    const g = current();
    WEAPONS.forEach(({name,color,effects},id) => {
      const tier = g.fusion_tier(id);
      if (tier <= announced[id]!) return;
      announced[id] = tier;
      const link = tier === 1 && g.fusion_tier(id^1);
      const branch = branchName(g,id);
      if (branch && tier === 2) return;
      onUnlock(id,tier,`${(branch || name).toUpperCase()} ${ROMAN[tier]}`,color,branch ? 'Maximum power' : link ? linkText(id) : effects[tier-1]!);
    });
  }

  const announced = new Uint8Array(WEAPONS.length);
  return {refresh, cycle, announce, reset: () => {
    WEAPONS.forEach((_, i) => { announced[i] = current().fusion_tier(i); });
  }};
}
