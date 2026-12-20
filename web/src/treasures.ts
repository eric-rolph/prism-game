import type { Game } from '../wasm/prism.js';

export const ANOMALIES = [
  ['Slipstream', 'Dash to leave a burning trail that eats enemy shots.', '#ff8645'],
  ['Dead Calm', 'Stand still for 1.2 seconds to fire a piercing starburst.', '#a3c5ff'],
  ['Star Forge', 'Collect 8 gems to launch 3 homing comets.', '#ffe168'],
  ['Kinetic Return', 'Travel 500 m to sling a boomerang through the swarm.', '#6ff9dc'],
  ['Close Call', 'Skim past enemies to charge a shockwave that clears shots.', '#c58bff'],
  ['Echo Colony', 'Every 15 kills plant a turret at your position.', '#5ceaff'],
] as const;

export const FAMILIES = ['Thunderhead', 'Razor Orbit', 'Sunfall', 'Eventide'] as const;
const colors = ['#65f2ff','#d39aff','#ffb756','#ff85de'];
type Prize = { name:string; desc:string; trait:string; art:string; color?:string };

const repeat = (n:number, path:string) => Array.from({length:n},(_,i) =>
  `<g transform="rotate(${360*i/n})">${path}</g>`).join('');
const orbit = (r:number) => `<circle r="${r}"/>`;
const star = '<path d="M0 -27 6 -6 25 0 6 6 0 27 -6 6 -25 0 -6 -6Z" fill="currentColor"/>';
const bolt = '<path d="M7 -26 -16 4 -3 4 -9 26 16 -6 3 -6Z" fill="currentColor"/>';
const gem = '<path d="M0 -23 17 -7 10 11 0 23 -10 11 -17 -7Z M0 -23 -7 -6 0 23 7 -6Z M-17 -7H17"/>';
const planet = '<circle r="15" fill="currentColor" fill-opacity=".36"/><ellipse rx="30" ry="8" transform="rotate(-30)"/>';

const PATHS: Prize[] = [
  {name:'Ball Lightning', desc:'A wandering storm hunts packs, chilling enemies on contact and chaining bolts between them.', trait:'Homing · frost', art:orbit(22)+bolt+repeat(5,'<path d="M0 -22 5 -26 1 -28 7 -32"/>')},
  {name:'Storm Grid', desc:'Strike up to six directions at once. Each lightning link cuts through every enemy in its path.', trait:'Piercing · radial', art:repeat(6,'<path d="M0 -3 -6 -14 2 -15 0 -25 22 -12Z"/><circle cy="-25" r="3" fill="currentColor"/>')},
  {name:'Saturn', desc:'Spin two rings of blades in opposite directions. Dash to fling both rings outwards.', trait:'Double orbit · dash', art:planet+'<ellipse rx="29" ry="7" transform="rotate(35)"/>'},
  {name:'Star Sling', desc:'Throw a fan of piercing blades that slash again on their way home. Dash to launch them again.', trait:'Boomerang · dash', art:repeat(3,'<path d="M0 -4Q25 -18 7 -29L9 -21Q-14 -24 -3 -9Z" fill="currentColor"/>')},
  {name:'Solar Lance', desc:'Sweep a piercing beam of sunlight across the heart of a crowd.', trait:'Continuous · piercing', art:'<g transform="rotate(42)"><circle cy="-12" r="14"/><path d="M-6 -12H6L0 34Z" fill="currentColor"/><path d="M-11 6 -7 25M11 6 7 25"/></g>'},
  {name:'Meteor Choir', desc:'Call down a meteor. The impact sets off an expanding ring of smaller explosions.', trait:'Chain detonation', art:repeat(8,'<circle cy="-24" r="4"/><path d="M0 -18V-13"/>')+'<circle r="10" fill="currentColor"/>'},
  {name:'Twin Horizons', desc:'Orbit between two black holes. Their link shreds enemies before both wells collapse.', trait:'Gravity · crossfire', art:'<g transform="rotate(-25)"><g transform="translate(-18 0) scale(.53)">'+planet+'</g><g transform="translate(18 0) scale(.53)">'+planet+'</g><path d="M-10 0H10M-4 -4H4M-4 4H4"/></g>'},
  {name:'White Hole', desc:'Reverse gravity. Launch waves that blast the swarm away from your prism.', trait:'Repulsion · control', art:orbit(18)+orbit(25)+star},
];

// Artifact IDs follow the Rust Artifact enum. IDs 8–11 are mythic.
const ARTIFACTS: Prize[] = [
  {name:'Black Glass',desc:'Beams and fusions deal 2.6× damage. Lose half your maximum hull immediately.',trait:'Power at a price',color:'#ff779a',art:gem+'<path d="M-26 -17 -15 -12M26 -17 15 -12M-27 13 -15 9M27 13 15 9"/>'},
  {name:'Afterburner',desc:'25 kills reset your dash, then recharge for 1.6 s. Dash to detonate 3 mines, or 6 with Razor Orbit.',trait:'Links to Razor Orbit',color:'#b493ff',art:'<path d="M-26 0 21 -19 10 0 21 19Z" transform="rotate(150)" fill="currentColor"/><path d="M-26 10 -4 0M-18 21 0 12"/>'},
  {name:'Grave Bloom',desc:'Every 12th kill plants a delayed blast. Eventide widens the blast from 102 to 170 m.',trait:'Links to Eventide',color:'#77ffc8',art:repeat(6,'<ellipse cy="-14" rx="6" ry="12"/>')+orbit(6)},
  {name:'Ice Nine',desc:'Pulse frost every 2.8 seconds. Shatter chilled foes below 30% health, or 55% with Thunderhead. Elites resist.',trait:'Links to Thunderhead',color:'#7de6ff',art:repeat(6,'<path d="M0 0V-29M-7 -22 0 -15 7 -22M0 -9 8 -5"/>')},
  {name:'Rail Choir',desc:'Every fourth auto volley fires a fan of 3 piercing lances. Sunfall adds two more.',trait:'Links to Sunfall',color:'#ffac74',art:[-32,0,32].map(a=>`<path d="M0 23 -3 -12 0 -26 3 -12Z" fill="currentColor" transform="rotate(${a} 0 18)"/>`).join('')},
  {name:'Doppelganger',desc:'A second prism orbits you and fires copies of your primary salvo from a new angle.',trait:'Copies beam upgrades',color:'#60fff4',art:'<g transform="translate(-10 -6) scale(.8)">'+gem+'</g><g transform="translate(10 6) scale(.8)">'+gem+'</g>'},
  {name:'Harvest Moon',desc:'Every 20 gems restore 6 hull and pull in loose gems within 650 m. The haul can trigger another harvest.',trait:'Healing · vacuum',color:'#ffe180',art:'<path d="M13 -24C-26 -19 -11 22 20 14A26 26 0 1 1 13 -24Z" fill="currentColor"/><g transform="translate(10 -6) scale(.45)">'+gem+'</g>'},
  {name:'Stolen Hour',desc:'Fill Dead-Eye now. Each kill restores 1% charge. Fusions run at 1.25× speed and 2.5× during Dead-Eye.',trait:'Time dilation',color:'#9dacf9',art:'<path d="M-18 -23H18 M-16 -20Q-16 -6 0 0Q16 6 16 20H-16Q-16 6 0 0Q16 -6 16 -20Z M-18 23H18"/><path d="M-10 17 0 8 10 17Z" fill="currentColor"/>'},
  {name:'Phoenix',desc:'Cheat death once. Gain 50 maximum hull, heal fully, clear incoming fire and ignite a massive nova.',trait:'One resurrection',color:'#ff9763',art:'<path d="M0 25 -8 9 -24 -3 -30 -24 -9 -8 0 -19 9 -8 30 -24 24 -3 8 9Z M0 -18V14M-25 -9 -8 1M25 -9 8 1"/>'},
  {name:'Loaded Dice',desc:'Every future shard grants an extra level, even in relic chests. The level cap stays at six.',trait:'Permanent draft bonus',color:'#ffe982',art:'<g transform="rotate(-20)"><rect x="-19" y="-19" width="38" height="38" rx="6"/>'+repeat(4,'<circle cx="10" cy="10" r="3" fill="currentColor"/>')+'<circle r="3" fill="currentColor"/></g>'},
  {name:'Void Mirror',desc:'Every 3 seconds, consume nearby shots and fire 8 piercing lances. Each shot absorbed adds 35% power, up to 12 shots.',trait:'Bullet conversion',color:'#ce99ff',art:repeat(8,'<path d="M0 10 -3 20 0 28 3 20Z"/>')+orbit(9)},
  {name:'Forbidden Prism',desc:'Unlock Kaleidoscope, Afterimage Engine and Whiteout together. Gain radial volleys, dash echoes and bursts on frozen kills.',trait:'Three evolutions',color:'#ff9bea',art:gem+repeat(3,'<path d="M0 -32 28 16 -28 16Z" opacity=".6"/>')},
];

export function branchName(g:Game,id:number):string {
  const b=g.ascension(id);
  return b ? PATHS[id*2+b-1]!.name : '';
}

export function treasureNames(g:Game) {
  const bits=g.artifact_bits();
  return {
    rule: ANOMALIES[g.anomaly_id()]![0],
    branches: FAMILIES.map((_,i)=>branchName(g,i)).filter(Boolean),
    artifacts: ARTIFACTS.filter((_,i)=>bits & (1<<i)).map(p=>p.name),
  };
}

export function describeTreasure(type:number, id:number) {
  const asc=type===3;
  const prize=(asc?PATHS:ARTIFACTS)[id]!;
  const color=prize.color??colors[id>>1]!;
  const kind=asc?'Ascension':id>=8?'Mythic':'Rare';
  return {...prize, color, kind};
}

export function treasureCard(g:Game,slot:number,card:HTMLButtonElement) {
  const id=g.level_choice(slot);
  const type=g.level_choice_type(slot);
  const {name,desc,trait,kind,color,art}=describeTreasure(type,id);
  const path=g.level_choice_type(0)===3;
  const label=type===3 ? `Path ${id%2?'B':'A'}` : path?'Trade':'Artifact';
  card.style.setProperty('--sc',color);
  card.classList.add('treasure',kind.toLowerCase());
  const ticks=Array.from({length:32},(_,i)=>`<path transform="rotate(${11.25*i})" d="M0 -47v${i%4===0?6:2}"/>`).join('');
  card.innerHTML=`<span class="prize-grade">${kind} · ${label} <kbd>${slot+1}</kbd></span>
    <svg aria-hidden="true" class="prize-icon" viewBox="-55 -55 110 110" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round">
      <g class="prize-halo" opacity=".7">${ticks}${orbit(38)}<path d="M-50 0H-29M29 0H50M0 -50V-29M0 29V50"/><rect x="-32" y="-32" width="64" height="64" transform="rotate(45)" opacity=".4"/></g>
      <g class="prize-mark" stroke-width="2.2">${art}</g>
    </svg>
    <strong>${name}</strong><span class="prize-effect">${desc}</span>
    <span class="prize-trait">${trait}</span>`;
}

export function treasureSummary(g:Game, detailed=false) {
  const [name,desc,color]=ANOMALIES[g.anomaly_id()]!;
  const bits=g.artifact_bits();
  const cards=ARTIFACTS.map((p,i)=>bits & (1<<i)
    ? `<span style="color:${p.color}">${p.name}${i===8&&g.phoenix_spent()?' · spent':''}</span>` : '').join('');
  const guide=[...FAMILIES.map((_,id)=>g.ascension(id)?PATHS[id*2+g.ascension(id)-1]:undefined),
    ...ARTIFACTS.filter((_,id)=>bits&(1<<id))].filter((p):p is Prize=>!!p);
  return `<section class="treasure-summary"><b style="color:${color}">${name}</b> · ${desc}
    ${cards?`<div>${cards}</div>`:''}
    ${detailed&&guide.length?`<details><summary>Weapon and artifact effects</summary>
      ${guide.map(p=>`<p><b>${p.name}</b> · ${p.desc}</p>`).join('')}</details>`:''}</section>`;
}
