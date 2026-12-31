// Bootstrap for Prism — wires WASM ↔ WebGL2 Spectral Renderer ↔ 2D Tactical/Aim Overlay
// ↔ Input (KB/Mouse/Touch/Twin-Stick Gamepad) ↔ Multi-Section Adaptive Music & Harmonic SFX.

import { coreIcon, Mode, MODES, setupDialogs, starfield, syncLobbySettings } from './lobby.js';
import { createConvergence, createFusions, createOpeningFusion, fusionReward, fusionSummary } from './fusions.js';
import { ANOMALIES, FAMILIES, describeTreasure, treasureCard, treasureNames, treasureSummary } from './treasures.js';
import { drawCrossfire } from './crossfire.js';
import { drawBossChallenge, FINALE_NAMES } from './bossChallenge.js';
import './coreBurst.css';
import './wing.css';
import './blitz.css';
import { type BlitzResult, blitzResult, validBlitz, createBlitzHud, splitTable } from './blitz.js';
import { createWingHud, wingHelp, wingStats, WING_COLORS } from './wing.js';
import { drawWing } from './wingArt.js';
import { finishMedals, paintMedals } from './medals.js';
import { burstStats, createBurstHud, POWERS } from './coreBurst.js';
import { RiftOverlay } from './rifts.js';
import init, { Game } from '../wasm/prism.js';
import { Flights, SQUAD_STRIDE } from './fleet.js';
import { Swarm } from './swarm.js';
import { streamView } from './stream.js';
import { Renderer, VisualQuality } from './renderer.js';
import { Input } from './input.js';
import { AudioManager } from './audio.js';
import { OverlayRenderer } from './overlay.js';
import { getEvolutionSvg, getShardSvg } from './shardIcons.js';
import { GhostNetwork, getSavedCallsign, saveCallsign } from './ghosts.js';

const CIRCLE_STRIDE_FLOATS = 9;
const BEAM_STRIDE_FLOATS = 10;       // layout from WASM (read only)
const POPUP_STRIDE_FLOATS = 4;
const AIM_TARGET_STRIDE_FLOATS = 10;

const AUDIO_BOSS_SPAWN = 1 << 2;
const AUDIO_SHIELD_BREAK = 1 << 4;
const AUDIO_EVOLUTION = 1 << 8;
const AUDIO_AIM_HIT = 1 << 9;
const AUDIO_AIM_COMPLETE = 1 << 10;
const AUDIO_AIM_MISS = 1 << 11;
const AUDIO_GHOST_LOCK = 1 << 12;
const AUDIO_GHOST_SHOT = 1 << 13;
const AUDIO_DEADEYE_VOLLEY = 1 << 15;
const AUDIO_OBELISK_CAPTURE = 1 << 16;
const AUDIO_WEAKPOINT_CRIT = 1 << 17;
const AUDIO_SURGE_TIER_UP = 1 << 18;

// Must stay in index-lock with Rust's SYNERGIES const (src/shards.rs).
const SYNERGY_NAMES: string[] = [
  'CHAIN REACTION', 'BLIZZARD', 'SUPERNOVA', 'PRISM CANNON', 'TRACKING ECHO',
  'FROZEN ORBIT', 'EVENT HORIZON', 'BLOOD PACT', 'MARTYRDOM', 'RESONANCE', 'GRAVITY WELL',
  'STATIC FREEZE', 'STORM FRONT', 'GRAVITY MINES', 'SEISMIC FIELD', 'TRIPWIRE GRID', 'PHASE WAKE',
  'RAIL FOCUS', 'SURGICAL DRAIN',
];

// Index-locked synergy partner map [shardA, shardB, synergyName] matching src/shards.rs::SYNERGIES.
const SYNERGY_PAIRS: [number, number, string][] = [
  [0, 8, 'CHAIN REACTION'], [0, 11, 'BLIZZARD'], [2, 5, 'SUPERNOVA'], [3, 4, 'PRISM CANNON'],
  [1, 6, 'TRACKING ECHO'], [7, 11, 'FROZEN ORBIT'], [7, 15, 'EVENT HORIZON'], [10, 13, 'BLOOD PACT'],
  [13, 8, 'MARTYRDOM'], [12, 9, 'RESONANCE'], [14, 9, 'GRAVITY WELL'], [20, 11, 'STATIC FREEZE'],
  [20, 8, 'STORM FRONT'], [21, 14, 'GRAVITY MINES'], [21, 9, 'SEISMIC FIELD'], [21, 20, 'TRIPWIRE GRID'],
  [21, 19, 'PHASE WAKE'], [22, 4, 'RAIL FOCUS'], [22, 10, 'SURGICAL DRAIN'],
];

// Must stay in index-lock with Rust's BossKind enum (src/entities.rs).
const BOSS_NAMES: string[] = [
  'PRISM SENTINEL',
  'CHROMATIC HYDRA',
  'VOID PRISM — APEX FINALE',
  'THE PRISM LATTICE',
  'THE MIRROR SOVEREIGN',
  'THE CHRONO ECLIPSE',
];
const DAMAGE_SOURCE_NAMES: string[] = [
  'ENEMY CONTACT',
  'PROJECTILE / GHOST SNIPE',
  'BOSS CONTACT',
  'VOID SHOCKWAVE',
];
const RANK_TIMELINE_BUCKETS = 16;

// Must stay in index-lock with Rust's PrismCore enum (src/entities.rs).
interface CoreMeta { name: string; color: string; loadout: string; bonus: string }
const PRISM_CORES: CoreMeta[] = [
  { name: 'Sniper Lens', color: '#79efff', loadout: 'Lens + Refract', bonus: '+25% snipe damage, ricochets and faster Dead-Eye.' },
  { name: 'Phase Blade', color: '#c397ff', loadout: 'Phase Step II + Momentum', bonus: 'Dash 25% farther and deal double damage on your trail.' },
  { name: 'Refraction Nova', color: '#ffb95f', loadout: 'Split + Mirror', bonus: 'Fire 15% faster in a wide fan, both forward and back.' },
  { name: 'Resonance Conduit', color: '#ff78b3', loadout: 'Cascade + Arc', bonus: 'Win duels for double mastery and extra draft options.' },
];

// Must stay in index-lock with Rust's OverclockKind enum (src/shards.rs).
interface OverclockMeta { name: string; color: string; desc: string }
const OVERCLOCKS: OverclockMeta[] = [
  { name: 'PRISM AMPLIFY',   color: '#ffe58e', desc: '+12% permanent Global Prism & Sniper Damage' },
  { name: 'CADENCE BOOST',   color: '#7df4ff', desc: '+12% permanent Auto-Salvo Fire Rate' },
  { name: 'HULL ASCENSION',  color: '#66ffaa', desc: '+30 Max Hull + Instant Full Hull Restore' },
  { name: 'HYPER PHASE',     color: '#ff8df2', desc: '+14% Move Speed & +36 px Phase Dash Reach' },
];

const OPTICAL_PERKS: { name: string; desc: string; color: string }[] = [
  { name: 'WEAKPOINT SIGHT',     desc: 'ALL BOSS WEAKPOINTS & REFLECTORS TAKE +40% SNIPER CRIT', color: '#7df4ff' },
  { name: 'PRISM RICOCHET',      desc: 'EVERY MANUAL SNIPER SHOT BOUNCES TO AN EXTRA TARGET',    color: '#c99bff' },
  { name: 'PHASE REFUND',        desc: 'COUNTER-SNIPING A GHOST INSTANTLY RESETS PHASE DASH',    color: '#5fffff' },
  { name: 'SPECTRAL OVERCLOCK',  desc: '+25% GLOBAL DAMAGE & ULTRA-WIDE GOLDEN DEAD-EYE',        color: '#ffe875' },
];

// Must stay in index-lock with Rust's ShardKind enum (src/shards.rs).
type Rarity = 'common' | 'rare' | 'legendary' | 'evolution';
interface ShardMeta { name: string; color: string; desc: string; synergies: string[]; rarity: Rarity; mouseTip?: string }
interface EvolutionMeta { name: string; color: string; desc: string; recipe: string }
const SHARDS: ShardMeta[] = [
  { name: 'SPLIT',        color: '#8effa3', rarity: 'common',    desc: 'Fan out more beams per volley',              mouseTip: 'Wing sniper lances + scales Surge fire-rate boost',       synergies: ['CASCADE → CHAIN REACTION', 'FROST → BLIZZARD'] },
  { name: 'REFRACT',      color: '#7fd3ff', rarity: 'rare',      desc: 'Beams curve toward nearest enemy',           mouseTip: 'Sniper shots ricochet + fires in Ghost Phantom Salvo',    synergies: ['ECHO → TRACKING ECHO'] },
  { name: 'MIRROR',       color: '#c9a3ff', rarity: 'common',    desc: 'Fire symmetrically in every direction',      mouseTip: 'Sniper fires rear/quad mirror lances + Ghost Salvo',      synergies: ['DIFFRACT → SUPERNOVA'] },
  { name: 'CHROMATIC',    color: '#ffa3c9', rarity: 'common',    desc: 'Split into red / green / blue sub-rays',     mouseTip: 'Applies Prism Mark (+35% DMG & RGB burst on death)',      synergies: ['LENS → PRISM CANNON'] },
  { name: 'LENS',         color: '#ffe58e', rarity: 'common',    desc: 'Focus thicker, heavier optical beams',       mouseTip: 'Wider target hitboxes, heavier rail & bigger Ghost nova', synergies: ['CHROMATIC → PRISM CANNON'] },
  { name: 'DIFFRACT',     color: '#8efff4', rarity: 'rare',      desc: 'Impacts scatter into radial starbursts',     mouseTip: 'Every sniper hit erupts into radial Diffract starbursts', synergies: ['MIRROR → SUPERNOVA'] },
  { name: 'ECHO',         color: '#ff9d6c', rarity: 'rare',      desc: 'Delayed reverberating second salvo',         mouseTip: 'Delayed 120ms sniper echo + scales Surge fire-rate',      synergies: ['REFRACT → TRACKING ECHO'] },
  { name: 'HALO',         color: '#f5f5bc', rarity: 'rare',      desc: 'Orbital crystal beads slice on contact',     mouseTip: 'Surge spins Halos up to 2.4× faster & widens orbit',      synergies: ['FROST → FROZEN ORBIT', 'MOMENTUM → EVENT HORIZON'] },
  { name: 'CASCADE',      color: '#ff6f91', rarity: 'legendary', desc: 'Kills fork into chain-reaction rays',        mouseTip: 'Ghost Duel wins detonate a full chain starburst',         synergies: ['SPLIT → CHAIN REACTION', 'THORNS → MARTYRDOM'] },
  { name: 'INTERFERENCE', color: '#9a9dff', rarity: 'legendary', desc: 'Standing-wave rings ripple outward',         mouseTip: 'Surge accelerates waves & emits ring from Ghost kills',   synergies: ['BARRIER → RESONANCE', 'MAGNET → GRAVITY WELL', 'MINEFIELD → SEISMIC FIELD'] },
  { name: 'SIPHON',       color: '#a3ffdb', rarity: 'common',    desc: 'Beam hits restore up to 8 hull per volley',            mouseTip: 'Every aim hit & Ghost kill siphons instant Hull HP',      synergies: ['THORNS → BLOOD PACT'] },
  { name: 'FROST',        color: '#b3e5fc', rarity: 'common',    desc: 'Cryo-chill enemies slowed by beams',         mouseTip: 'Slows Ghosts + aim hits unleash Cryo Nova frost fields',  synergies: ['HALO → FROZEN ORBIT', 'SPLIT → BLIZZARD'] },
  { name: 'BARRIER',      color: '#64b5f6', rarity: 'common',    desc: 'Regenerating shield absorbs + burns',        mouseTip: 'Aim hits recharge Shield instantly + Surge boosts regen', synergies: ['INTERFERENCE → RESONANCE'] },
  { name: 'THORNS',       color: '#ef5350', rarity: 'rare',      desc: 'Hull damage triggers retaliatory rays',      mouseTip: 'Ghost Duel wins fire radial retaliatory crystal darts',   synergies: ['SIPHON → BLOOD PACT', 'CASCADE → MARTYRDOM'] },
  { name: 'MAGNET',       color: '#7cffd4', rarity: 'common',    desc: 'Vacuum radiance crystals from afar',         mouseTip: 'Surge amplifies XP Vacuum up to 6× + snaps arena gems',   synergies: ['INTERFERENCE → GRAVITY WELL', 'MINEFIELD → GRAVITY MINES'] },
  { name: 'MOMENTUM',     color: '#d7ff6f', rarity: 'common',    desc: 'Faster glide & +12 px longer Phase Dash',    mouseTip: 'Surge supercharges move speed & cuts Dash cooldown',      synergies: ['HALO → EVENT HORIZON'] },
  { name: 'ARMOR',        color: '#9ab8d0', rarity: 'common',    desc: 'Reduce all incoming damage 8% / level',      mouseTip: 'Scales global Surge DMG power & mitigates Ghost snipes',  synergies: [] },
  { name: 'LUCK',         color: '#ffd740', rarity: 'rare',      desc: 'Boost rare & legendary shard rolls',         mouseTip: 'Spawns Golden Ace Phantoms + faster Surge charge rate',   synergies: [] },
  { name: 'PRISM HEART',  color: '#ff7eb3', rarity: 'common',    desc: '+15 max hull & stronger rank-up heal',       mouseTip: 'Amplifies instant Hull heal triggered by aim hits',       synergies: [] },
  { name: 'PHASE STEP',   color: '#5fffff', rarity: 'rare',      desc: '+32 px Dash reach/lvl + Warp Ribbon slice',  mouseTip: 'Counter-sniping Ghosts instantly refunds Phase Dash',     synergies: ['MINEFIELD → PHASE WAKE'] },
  { name: 'ARC',          color: '#b58cff', rarity: 'rare',      desc: 'Chain lightning arcs across crowds',         mouseTip: 'Surge adds +4 Arc jumps + fires lightning from targets',  synergies: ['FROST → STATIC FREEZE', 'CASCADE → STORM FRONT', 'MINEFIELD → TRIPWIRE GRID'] },
  { name: 'MINEFIELD',    color: '#7dff98', rarity: 'legendary', desc: 'Seed faceted charges that pull & burst',     mouseTip: 'Surge III+ & Ghost wins seed supercharged Mines on hit',  synergies: ['MAGNET → GRAVITY MINES', 'INTERFERENCE → SEISMIC FIELD', 'ARC → TRIPWIRE GRID', 'PHASE STEP → PHASE WAKE'] },
  { name: 'LANCE',        color: '#fff06a', rarity: 'rare',      desc: 'Periodic heavy piercing rail shot',          mouseTip: 'Scales sniper DMG + every aim hit shaves Lance cooldown', synergies: ['LENS → RAIL FOCUS', 'SIPHON → SURGICAL DRAIN'] },
];

// Must stay in index-lock with Rust's EvolutionKind enum (src/shards.rs).
const EVOLUTIONS: EvolutionMeta[] = [
  { name: 'AFTERIMAGE ENGINE', color: '#ffb547', desc: 'Dashing leaves firing echoes at your old position', recipe: 'ECHO 6 + MOMENTUM 6' },
  { name: 'WHITEOUT',          color: '#b9f4ff', desc: 'Frozen kills erupt into freezing rays & deep frost fields', recipe: 'FROST 6 + DIFFRACT 6' },
  { name: 'KALEIDOSCOPE',      color: '#cc88ff', desc: 'Every salvo unleashes a 12-ray great-circle prism ring', recipe: 'SPLIT 6 + MIRROR 6' },
  { name: 'SINGULARITY',       color: '#7a6bff', desc: 'Interference rings become spiraling gravity wells (+75% DMG)', recipe: 'MAGNET 6 + INTERFERENCE 6' },
  { name: 'SOLAR CROWN',       color: '#ffec66', desc: 'Halo hits recharge barrier; barrier blocks flare all orbitals', recipe: 'HALO 6 + BARRIER 6' },
];

type RunOutcome = 'VICTORY' | 'DEATH';
interface StoredShard { name: string; level: number }
interface StoredRunSummary {
  version: 1;
  savedAt: string;
  outcome: RunOutcome;
  seed?: number;
  daily?: boolean;
  links?: number;
  blitz?: BlitzResult;
  goldLinks?: number;
  openingFusion?: number;
  core?: number;
  deathCause?: string;
  score: number;
  timeSeconds: number;
  rank: number;
  peakRank: number;
  kills: number;
  peakStreak?: number;
  bossKills: number;
  damageTaken: number;
  barrierAbsorbed: number;
  gems: number;
  skips?: number;
  rerolls?: number;
  aimTier?: number;
  aimDrills?: number;
  maxObserved?: { enemies: number; circles: number; beams: number; sprites?: number; swarm?: number };
  swarmKills?: number;
  synergies: string[];
  evolutions?: string[];
  topShards: StoredShard[];
  loadout?: ReturnType<typeof treasureNames>;
}

const BEST_RUNS_STORAGE_KEY = 'prism.bestRuns.v1';
const QUALITY_STORAGE_KEY = 'prism.visualQuality.v1';
const NUMBERS_STORAGE_KEY = 'prism.damageNumbers.v1';
const CORE_STORAGE_KEY = 'prism.selectedCore.v1';
const MAX_STORED_RUNS = 5;

const formatTime = (secondsRaw: number): string => {
  const s = Math.max(0, Math.floor(secondsRaw));
  const m = Math.floor(s / 60);
  const r = s % 60;
  return `${m}:${r < 10 ? '0' : ''}${r}`;
};

const formatCompact = (n: number): string => {
  if (n >= 1_000_000) return `${(n / 1_000_000).toFixed(2)}M`;
  if (n >= 10_000) return `${(n / 1000).toFixed(1)}K`;
  return String(Math.round(n));
};

const escapeHtml = (text: string): string =>
  text.replace(/[&<>"']/g, (ch) => {
    switch (ch) {
      case '&': return '&amp;';
      case '<': return '&lt;';
      case '>': return '&gt;';
      case '"': return '&quot;';
      default: return '&#39;';
    }
  });

const getDailySeedInfo = (): { dateLabel: string; seed: number } => {
  const now = new Date();
  const y = now.getUTCFullYear();
  const m = String(now.getUTCMonth() + 1).padStart(2, '0');
  const d = String(now.getUTCDate()).padStart(2, '0');
  const dateLabel = `${y}-${m}-${d}`;
  const key = `PRISM-DAILY-${dateLabel}`;
  let h = 2166136261 >>> 0;
  for (let i = 0; i < key.length; i++) {
    h ^= key.charCodeAt(i);
    h = Math.imul(h, 16777619) >>> 0;
  }
  return { dateLabel, seed: (h || 1) >>> 0 };
};

const isStoredShard = (v: unknown): v is StoredShard => {
  if (typeof v !== 'object' || v === null) return false;
  const s = v as Partial<StoredShard>;
  return typeof s.name === 'string' && typeof s.level === 'number';
};

const isStoredRunSummary = (v: unknown): v is StoredRunSummary => {
  if (typeof v !== 'object' || v === null) return false;
  const r = v as Partial<StoredRunSummary>;
  return r.version === 1 &&
    (r.outcome === 'VICTORY' || r.outcome === 'DEATH') &&
    typeof r.savedAt === 'string' &&
    (r.seed === undefined || (typeof r.seed === 'number' && Number.isInteger(r.seed))) &&
    (r.core === undefined || (Number.isInteger(r.core) && r.core >= 0 && r.core < PRISM_CORES.length)) &&
    (r.links === undefined || (Number.isInteger(r.links) && r.links >= 0 && r.links <= 15)) &&
    (r.openingFusion === undefined || (Number.isInteger(r.openingFusion) && r.openingFusion >= 0 && r.openingFusion < 4)) &&
    (r.goldLinks === undefined || (Number.isInteger(r.goldLinks) && r.goldLinks >= 0 && r.goldLinks <= (r.links ?? 0))) &&
    typeof r.score === 'number' &&
    typeof r.timeSeconds === 'number' &&
    typeof r.rank === 'number' &&
    typeof r.peakRank === 'number' &&
    typeof r.kills === 'number' &&
    typeof r.bossKills === 'number' &&
    (r.blitz === undefined || (r.links === undefined && validBlitz(r.blitz, r.bossKills))) &&
    typeof r.damageTaken === 'number' &&
    typeof r.barrierAbsorbed === 'number' &&
    typeof r.gems === 'number' &&
    Array.isArray(r.synergies) &&
    r.synergies.every((s) => typeof s === 'string') &&
    Array.isArray(r.topShards) &&
    r.topShards.every(isStoredShard);
};

const compareRuns = (a: StoredRunSummary, b: StoredRunSummary): number => {
  if (a.score !== b.score) return b.score - a.score;
  if (a.outcome !== b.outcome) return a.outcome === 'VICTORY' ? -1 : 1;
  if (a.blitz && b.blitz) {
    const total = (b: BlitzResult) => b.splits.reduce((t, n) => t + n, 0);
    return total(a.blitz) - total(b.blitz);
  }
  if (a.timeSeconds !== b.timeSeconds) return b.timeSeconds - a.timeSeconds;
  if (a.peakRank !== b.peakRank) return b.peakRank - a.peakRank;
  return b.kills - a.kills;
};

const recordsKey = (mode: Mode) => mode === 'blitz' ? 'prism.blitzRuns.v1'
  : mode === 'rush' ? 'prism.rushRuns.v1' : BEST_RUNS_STORAGE_KEY;

const readStoredRuns = (mode: Mode): StoredRunSummary[] => {
  try {
    const raw = window.localStorage.getItem(recordsKey(mode));
    if (!raw) return [];
    const parsed: unknown = JSON.parse(raw);
    if (!Array.isArray(parsed)) return [];
    return parsed.filter(isStoredRunSummary).filter(r => !!r.blitz === (mode === 'blitz')).sort(compareRuns).slice(0, MAX_STORED_RUNS);
  } catch {
    return [];
  }
};

const saveRunSummary = (summary: StoredRunSummary): {
  runs: StoredRunSummary[];
  isNewBest: boolean;
  storageOk: boolean;
} => {
  const board = summary.blitz ? 'blitz' : summary.links !== undefined ? 'rush' : 'classic';
  const prev = readStoredRuns(board);
  const prevBest = prev[0];
  const isNewBest = !prevBest || compareRuns(summary, prevBest) < 0;
  const runs = [...prev, summary].sort(compareRuns).slice(0, MAX_STORED_RUNS);
  let storageOk = true;
  try {
    window.localStorage.setItem(recordsKey(board), JSON.stringify(runs));
  } catch {
    storageOk = false;
  }
  return { runs, isNewBest, storageOk };
};

const buildRankSparklineSvg = (game: Game, minutesActive: number): string => {
  // Each completed bucket holds the highest rank reached during that minute.
  const vals = [0];
  const completed = Math.min(RANK_TIMELINE_BUCKETS - 1, Math.ceil(minutesActive) - 1);
  for (let i = 0; i < completed; i++) vals.push(game.rank_at_minute(i));
  vals.push(game.rank());
  const count = vals.length;
  const maxVal = Math.max(1, ...vals);
  const w = 320;
  const h = 58;
  const pts = vals.map((v, i) => {
    const fraction = i === count - 1 ? 1 : i / Math.max(minutesActive, 1);
    const x = fraction * (w - 8) + 4;
    const y = h - 6 - (v / maxVal) * (h - 14);
    return [x, y] as const;
  });
  const line = pts.map(([x, y]) => `${x.toFixed(1)},${y.toFixed(1)}`).join(' ');
  const area = `4,${h - 4} ${line} ${(w - 4).toFixed(1)},${h - 4}`;
  return (
    `<svg class="sparkline-svg" viewBox="0 0 ${w} ${h}" preserveAspectRatio="none">` +
    `<defs><linearGradient id="sparkFill" x1="0" y1="0" x2="0" y2="1">` +
    `<stop offset="0%" stop-color="#7df4ff" stop-opacity="0.35"/>` +
    `<stop offset="100%" stop-color="#7df4ff" stop-opacity="0.02"/>` +
    `</linearGradient></defs>` +
    `<polygon points="${area}" fill="url(#sparkFill)"/>` +
    `<polyline points="${line}" fill="none" stroke="#7df4ff" stroke-width="2" stroke-linejoin="round"/>` +
    `</svg>`
  );
};

const SURGE_NAMES = ['', 'I · FOCUSED', 'II · AMPLIFIED', 'III · SUPERCHARGED', 'IV · HYPER-PRISM'];

function updateText(element: HTMLElement, value: string) {
  if (element.textContent !== value) element.textContent = value;
}

async function main(): Promise<void> {
  const canvasEl = document.getElementById('canvas');
  const overlayCanvasEl = document.getElementById('overlay-canvas');
  if (!(canvasEl instanceof HTMLCanvasElement)) throw new Error('missing #canvas');
  if (!(overlayCanvasEl instanceof HTMLCanvasElement)) throw new Error('missing #overlay-canvas');
  const canvas: HTMLCanvasElement = canvasEl;
  const overlayCanvas: HTMLCanvasElement = overlayCanvasEl;

  const getEl = (id: string): HTMLElement => {
    const el = document.getElementById(id);
    if (!el) throw new Error(`missing #${id} in index.html`);
    return el;
  };

  const hudEl = getEl('hud');
  const statusEl = getEl('status');
  const rankEl = getEl('rank');
  const killsEl = getEl('kills');
  const xpFillEl = getEl('xp-fill');
  const trayEl = getEl('shards-tray');
  const levelupEl = getEl('levelup');
  const levelupTitleEl = getEl('levelup-title');
  const levelupRankEl = getEl('levelup-rank');
  const levelupCardsEl = getEl('levelup-cards');
  const levelupFooterEl = getEl('levelup-footer');
  const anomalyEl = getEl('anomaly');
  const anomalyFill = getEl('anomaly-progress');
  let phoenixUsed = false;
  let reward: ReturnType<typeof describeTreasure> | undefined;
  const timerEl = getEl('timer');
  const waveLabelEl = getEl('wave-label');
  const endlessBadgeEl = getEl('endless-badge');
  const xpRankLabelEl = getEl('xp-rank-label');
  const xpValEl = getEl('xp-val');
  const dashStatusEl = getEl('dash-status');
  const hpValEl = getEl('hp-val');
  const hpFillEl = getEl('hp-fill');
  const dashFillEl = getEl('dash-fill');
  const waveClearEl = getEl('wave-clear');
  const comboWrapEl = getEl('combo-wrap');
  const comboValEl = getEl('combo-val');
  const comboFillEl = getEl('combo-fill');
  const synergiesHudEl = getEl('synergies-hud');
  const bossHudEl = getEl('boss-hud');
  const bossNameEl = getEl('boss-name');
  const bossFillEl = getEl('boss-fill');
  const sysBarEl = getEl('sys-bar');
  const sysBarLeftEl = getEl('sys-bar-left');
  const sysMusicBtn = getEl('sys-music-btn') as HTMLButtonElement;
  const sysMuteBtn = getEl('sys-mute-btn') as HTMLButtonElement;
  const sysPauseBtn = getEl('sys-pause-btn') as HTMLButtonElement;

  const aimHudEl = getEl('aim-hud');
  const aimTierValEl = getEl('aim-tier-val');
  const aimComboValEl = getEl('aim-combo-val');
  const surgeWrapEl = getEl('surge-wrap');
  const surgeLabelEl = getEl('surge-label');
  const surgeTierBadgeEl = getEl('surge-tier-badge');
  const surgeFillEl = getEl('surge-fill');
  const overdriveTextEl = getEl('overdrive-text');
  const overdrivePctEl = getEl('overdrive-pct');
  const overdriveFillEl = getEl('overdrive-fill');
  const aimDrillValEl = getEl('aim-drill-val');
  const aimAccValEl = getEl('aim-acc-val');

  const titleScreenEl = getEl('title-screen');
  const callsignInputEl = getEl('callsign-input') as HTMLInputElement;
  const ghostNetStatusEl = getEl('ghost-net-status');
  const coreGridEl = getEl('core-grid');
  const btnPlay = getEl('btn-play') as HTMLButtonElement;
  const titleBestEl = getEl('title-best');

  const deathScreenEl = getEl('death-screen');
  const deathTitleEl = getEl('death-title');
  const deathScoreEl = getEl('death-score');
  const deathStatsEl = getEl('death-stats');
  const deathRestartEl = getEl('death-restart') as HTMLButtonElement;
  const btnContinueEndless = getEl('btn-continue-endless') as HTMLButtonElement;
  const btnCopyTelemetry = getEl('btn-copy-telemetry') as HTMLButtonElement;

  const pauseMenuEl = getEl('pause-menu');
  const pauseNowPlayingEl = getEl('pause-now-playing');
  const pauseBuildEl = getEl('pause-build');
  const btnResume = getEl('btn-resume') as HTMLButtonElement;
  const btnRestartPause = getEl('btn-restart-pause') as HTMLButtonElement;
  const btnToggleMusic = getEl('btn-toggle-music') as HTMLButtonElement;
  const btnToggleSound = getEl('btn-toggle-sound') as HTMLButtonElement;
  const btnToggleFx = getEl('btn-toggle-fx') as HTMLButtonElement;
  const btnToggleNumbers = getEl('btn-toggle-numbers') as HTMLButtonElement;

  // Boot WASM.
  const wasm = await init();
  const memory: WebAssembly.Memory = wasm.memory;

  // Build synergy tags & shard tray.
  synergiesHudEl.innerHTML = '';
  const synergyTags: HTMLElement[] = [];
  for (const name of SYNERGY_NAMES) {
    const tag = document.createElement('div');
    tag.className = 'synergy-tag';
    tag.textContent = '⚡ ' + name;
    tag.style.display = 'none';
    synergiesHudEl.appendChild(tag);
    synergyTags.push(tag);
  }

  trayEl.innerHTML = '';
  const pips: HTMLElement[] = [];
  for (let i = 0; i < SHARDS.length; i++) {
    const wrap = document.createElement('div');
    wrap.className = 'shard-pip-wrap';
    wrap.style.display = 'none';
    wrap.title = SHARDS[i]!.name;
    const hex = document.createElement('div');
    hex.className = 'shard-pip';
    wrap.appendChild(hex);
    const lvlLabel = document.createElement('div');
    lvlLabel.className = 'shard-pip-label';
    lvlLabel.textContent = 'L0';
    wrap.appendChild(lvlLabel);
    trayEl.appendChild(wrap);
    pips.push(wrap);
  }

  const renderer = new Renderer(canvas);
  const swarm = new Swarm(getEl('swarm-layer') as HTMLCanvasElement, getEl('swarm-count'));
  const overlay = new OverlayRenderer(overlayCanvas);
  const rifts = new RiftOverlay();
  const burstHud = createBurstHud();
  const blitzHud = createBlitzHud();
  const input = new Input(canvas);
  const audio = new AudioManager();
  const wing = createWingHud(() => input.requestWing());
  const ghostNet = new GhostNetwork();

  // Pilot Callsign & Live Ghost Network Roster sync!
  let playerCallsign = getSavedCallsign();
  callsignInputEl.value = playerCallsign;
  callsignInputEl.addEventListener('change', () => {
    playerCallsign = saveCallsign(callsignInputEl.value);
    callsignInputEl.value = playerCallsign;
  });
  callsignInputEl.addEventListener('blur', () => {
    playerCallsign = saveCallsign(callsignInputEl.value);
    callsignInputEl.value = playerCallsign;
  });

  const updateGhostNetBadge = (): void => {
    const roster = ghostNet.getRoster();
    ghostNetStatusEl.classList.toggle('online', ghostNet.online);
    if (ghostNet.online) {
      const pilotWord = ghostNet.humanCount === 1 ? 'PILOT' : 'PILOTS';
      ghostNetStatusEl.textContent = `Ghost network online · ${ghostNet.humanCount} ${pilotWord.toLowerCase()} · ${roster.length} rivals`;
    } else {
      ghostNetStatusEl.textContent = `Local roster · ${roster.length} ghost rivals`;
    }
  };
  updateGhostNetBadge();

  // Playable Prism Core selector!
  let selectedCore = 0;
  try {
    const savedCore = Number(window.localStorage.getItem(CORE_STORAGE_KEY));
    if (Number.isInteger(savedCore) && savedCore >= 0 && savedCore < PRISM_CORES.length) {
      selectedCore = savedCore;
    }
  } catch { /* ignore */ }

  const openingFusion = createOpeningFusion(() => { ensureAudio(); audio.playUiSelect(); });
  let mode: Mode = 'rush';
  const coreLabels = ['Sniper', 'Phase', 'Nova', 'Conduit'];
  const selectCore = (idx: number): void => {
    selectedCore = idx;
    openingFusion.setBlitz(mode === 'blitz', Game.blitz_default(idx));
    const core = PRISM_CORES[idx]!;
    const detail = getEl('core-detail');
    detail.style.setProperty('--cc', core.color);
    const power = POWERS[idx]!;
    detail.innerHTML = `<b>${core.name}</b><span>${core.loadout}</span><br>${mode === 'blitz' && idx === 3 ? 'Start with two mastery stacks and extra draft options.' : core.bonus}` +
      `<small class="power-hint"><strong>${power.name}</strong> · ${power.hint}</small>`;
    Array.from(coreGridEl.children).forEach((b, i) => b.setAttribute('aria-pressed', String(i === idx)));
  };
  PRISM_CORES.forEach((core, idx) => {
    const btn = document.createElement('button');
    btn.type = 'button';
    btn.className = 'core-card';
    btn.style.setProperty('--cc', core.color);
    btn.setAttribute('aria-label', core.name);
    btn.innerHTML = coreIcon(idx) + coreLabels[idx];
    btn.onclick = () => {
      ensureAudio();
      audio.playUiSelect();
      selectCore(idx);
      try { window.localStorage.setItem(CORE_STORAGE_KEY, String(idx)); } catch { /* private browsing */ }
    };
    coreGridEl.appendChild(btn);
  });
  selectCore(selectedCore);
  paintMedals(coreGridEl, coreLabels);


  const syncGhostsIntoWasm = (targetGame: Game): void => {
    targetGame.clear_ghost_profiles();
    for (const g of ghostNet.getRoster()) {
      targetGame.register_ghost_profile(
        g.rosterIndex,
        g.core,
        g.style,
        g.peakRank,
        g.aimTier,
        g.hue,
      );
    }
  };

  void ghostNet.fetchLiveRoster().then(() => {
    updateGhostNetBadge();
    if (game) {
      if (game.active_ghost_id() < 0) {
        pendingGhostSync = false;
        syncGhostsIntoWasm(game);
      } else {
        pendingGhostSync = true;
      }
    }
  });

  // Restore saved preferences.
  let numbersEnabled = true;
  try {
    if (localStorage.getItem('prism.musicMuted') === '1') audio.toggleMusic();
    if (localStorage.getItem('prism.sfxMuted') === '1') audio.toggleSfx();
    const savedQ = window.localStorage.getItem(QUALITY_STORAGE_KEY);
    if (savedQ === 'high' || savedQ === 'balanced' || savedQ === 'reduced') renderer.setQuality(savedQ);
    numbersEnabled = window.localStorage.getItem(NUMBERS_STORAGE_KEY) !== '0';
    overlay.setEnabled(numbersEnabled);
  } catch { /* ignore */ }

  const syncSettingsButtons = (): void => {
    const sfxMuted = audio.isSfxMuted();
    const musicMuted = audio.isMusicMuted();
    btnToggleSound.textContent = sfxMuted ? 'SFX: OFF' : 'SFX: ON';
    sysMuteBtn.textContent = sfxMuted ? 'SFX: OFF' : 'SFX: ON';
    btnToggleMusic.textContent = musicMuted ? 'MUSIC: OFF' : 'MUSIC: ON';
    sysMusicBtn.textContent = musicMuted ? 'MUSIC: OFF' : 'MUSIC: ON';
    btnToggleFx.textContent = `FX: ${renderer.getQuality().toUpperCase()}`;
    btnToggleNumbers.textContent = numbersEnabled ? 'NUMBERS: ON' : 'NUMBERS: OFF';
    syncLobbySettings();
  };
  syncSettingsButtons();

  const ensureAudio = (): void => {
    if (!audio.isInitialized()) audio.init();
    audio.resume();
  };
  window.addEventListener('keydown', ensureAudio, { once: true });
  window.addEventListener('pointerdown', ensureAudio, { once: true });

  const DPR_CAP = 2;
  let viewW = 0;
  let viewH = 0;
  let pixelW = 0;
  let pixelH = 0;

  const applySize = (): void => {
    viewW = window.innerWidth;
    viewH = window.innerHeight;
    const dpr = Math.min(window.devicePixelRatio || 1, DPR_CAP);
    pixelW = Math.max(1, Math.floor(viewW * dpr));
    pixelH = Math.max(1, Math.floor(viewH * dpr));
    canvas.width = pixelW;
    canvas.height = pixelH;
    canvas.style.width = viewW + 'px';
    canvas.style.height = viewH + 'px';
    overlay.resize(viewW, viewH, dpr);
  };
  applySize();

  let daily = getDailySeedInfo();
  const urlParams = new URLSearchParams(window.location.search);
  const urlSeedRaw = urlParams.get('seed');
  const urlSeed = urlSeedRaw && /^\d+$/.test(urlSeedRaw) ? (Number(urlSeedRaw) >>> 0) : null;
  const entryPoint = urlParams.get('practice');
  let practice = entryPoint === 'gauntlet' || entryPoint === 'star-eater';
  const autoStart = practice || urlParams.get('autostart') === '1' || urlSeed !== null;

  const drawStars = starfield();
  const dialog = setupDialogs((panel) => {
    paintMedals(coreGridEl, coreLabels, panel);
    for (const board of ['rush', 'blitz', 'classic'] as const) {
      const rush = board === 'rush';
      const runs = readStoredRuns(board);
      const header = document.createElement('h3');
      header.textContent = board === 'classic' ? 'Classic & Daily' : MODES[board].name;
      panel.append(header);
      if (!runs.length) {
        panel.insertAdjacentHTML('beforeend', '<p>Finish a run to record your score here.</p>');
      }
      runs.forEach((r, i) => {
        const row = document.createElement('div');
        row.className = 'record-line';
        const info = r.blitz ? `${r.bossKills}/6 bosses · ${r.blitz.left.toFixed(1)}s left` : rush ? `${r.links ?? 0} links${r.goldLinks ? ` · ★ ${r.goldLinks}` : ''}` : r.daily ? 'Daily' : 'Classic';
        row.textContent = `${i + 1}.  ${formatTime(r.timeSeconds)}  ·  ${info}  ·  Rank ${r.peakRank}`;
        if (!r.blitz && r.loadout && typeof r.loadout.rule === 'string') {
          row.append(document.createTextNode(' · ' + r.loadout.rule));
        }
        const pts = document.createElement('strong');
        pts.textContent = r.score.toLocaleString() + ' pts';
        row.append(pts);
        if (r.seed !== undefined) {
          const retry = document.createElement('button');
          retry.textContent = 'Retry';
          retry.title = `Replay seed #${r.seed} in ${MODES[board].name}`;
          retry.onclick = () => {
            dialog.close();
            if (r.core !== undefined) selectCore(r.core);
            // Previous daily seeds are practice runs, independent of today's Daily.
            selectMode(board);
            openingFusion.choose(r.openingFusion ?? -1);
            startNewRun(r.seed!);
          };
          row.append(retry);
        }
        panel.append(row);
        if (r.blitz) {
          const splits = document.createElement('details');
          splits.innerHTML = '<summary>Fight times</summary>' + splitTable(r.blitz);
          panel.append(splits);
        }
      });
    }
  });
  const modeButtons = Array.from(document.querySelectorAll<HTMLButtonElement>('[data-mode]'));
  const updateTitleBestBadge = (): void => {
    const best = readStoredRuns(mode)[0];
    titleBestEl.textContent = best
      ? `Best ${mode === 'blitz' ? 'Blitz' : mode === 'rush' ? 'rush' : '15 min run'} · ${best.score.toLocaleString()} pts · Rank ${best.peakRank}`
      : '';
  };
  const selectMode = (next: Mode): void => {
    mode = next;
    selectCore(selectedCore);
    if (mode === 'daily') daily = getDailySeedInfo();
    const entry = MODES[mode];
    modeButtons.forEach(b => b.setAttribute('aria-pressed', String(b.dataset.mode === next)));
    const detail = mode === 'daily' ? `Shared seed for ${daily.dateLabel} UTC.` : entry.detail;
    getEl('mode-detail').innerHTML = `<b>${entry.duration}</b>${detail}`;
    updateTitleBestBadge();
  };
  for (const b of modeButtons) {
    b.onclick = () => {
      ensureAudio();
      audio.playUiSelect();
      selectMode(b.dataset.mode as Mode);
    };
  }
  const requestedMode = urlParams.get('mode');
  selectMode(practice ? 'classic' : requestedMode === 'blitz' ? 'blitz' :
    autoStart && requestedMode !== 'rush' ? 'classic' : 'rush');
  btnPlay.disabled = false;
  btnPlay.querySelector('span')!.textContent = 'Start run';


  let currentSeed = urlSeed ?? ((Math.random() * 0xffffffff) >>> 0);
  let last = performance.now();
  let fpsLast = last;
  let fpsFrames = 0;
  let game = new Game(viewW, viewH, currentSeed);
  let pendingGhostSync = false;
  ghostNet.setActiveGhostProvider(() => game.active_ghost_id());
  let isStarted = autoStart;
  let isPaused = false;
  let modalShown = false;
  let deathShown = false;
  let modalFocusIdx = 0;
  let hitStopTimer = 0;
  let lastRunTelemetryText = '';

  const flights: Flights = { data: new Float32Array(0), count: 0, width: 1 };
  let circlesLen = 0;
  let circlesView: Float32Array = new Float32Array(0);
  let beamsLen = 0;
  let beamsView: Float32Array = new Float32Array(0);
  let popupsLen = 0;
  let popupsView: Float32Array = new Float32Array(0);
  let aimTargetsPtr = -1;
  let aimTargetsLen = 0;
  let aimTargetsView: Float32Array = new Float32Array(0);

  const resetWasmViews = (): void => {
    renderer.resetStats();
    flights.count = 0;
    flights.data = new Float32Array(0);
    circlesLen = 0; circlesView = new Float32Array(0);
    beamsLen = 0; beamsView = new Float32Array(0);
    popupsLen = 0; popupsView = new Float32Array(0);
    aimTargetsPtr = -1; aimTargetsLen = 0; aimTargetsView = new Float32Array(0);
  };

  const refreshBuffers = (): void => {
    flights.count = game.squads_len();
    // Thin the cosmetic wings as the independent front fills the arena.
    flights.width = Math.ceil(game.squad_width() / (1 + Math.min(4, swarm.active / 55_000)));
    flights.data = streamView(flights.data, memory, game.squads_ptr(), flights.count * SQUAD_STRIDE);
    circlesLen = game.circles_len();
    circlesView = streamView(circlesView, memory, game.circles_ptr(), circlesLen * CIRCLE_STRIDE_FLOATS);
    beamsLen = game.beams_len();
    beamsView = streamView(beamsView, memory, game.beams_ptr(), beamsLen * BEAM_STRIDE_FLOATS);
    popupsLen = game.popups_len();
    popupsView = streamView(popupsView, memory, game.popups_ptr(), popupsLen * POPUP_STRIDE_FLOATS);
    // Touch hit testing uses the exact length of its target view.

    const aPtr = game.aim_targets_ptr();
    const aLen = game.aim_targets_len();
    if (aPtr !== aimTargetsPtr || aLen !== aimTargetsLen || aimTargetsView.buffer !== memory.buffer) {
      aimTargetsPtr = aPtr; aimTargetsLen = aLen;
      aimTargetsView = aLen > 0 ? new Float32Array(memory.buffer, aPtr, aLen * AIM_TARGET_STRIDE_FLOATS) : new Float32Array(0);
    }
  };

  // HUD change-detection cache.
  let lastRank = -1;
  let lastKills = -1;
  let lastScore = -1;
  let lastXpPct = -1;
  let lastXp = -1;
  let lastXpNeeded = -1;
  let lastHp = -1;
  let lastMaxHp = -1;
  let lastHpPct = -1;
  let lastDashReady = false;
  let lastDashDistPx = -1;
  let lastTimerStr = '';
  let lastWaveLabel = '';
  let lastBossActive = false;
  let lastBossLabel = '';
  let lastBossPct = -1;
  let lastStreak = -1;
  let lastBadge = '';
  const lastPipLevels: number[] = new Array(SHARDS.length).fill(-1);
  let lastActiveBits = -1;
  let lastNearBits = -1;
  let announcedSynergyBits = 0;
  let announcedEvoBits = 0;
  let announcedPerkBits = 0;
  let lastDuelsWon = 0;
  let lastGhostAlertId = -1;

  const fusions = createFusions(() => game, SHARDS, () => audio.playUiSelect());
  const convergence = createConvergence(pair => audio.playConvergence(pair));
  const resetHudCache = (): void => {
    fusions.reset();
    convergence.reset();
    lastRank = -1; lastKills = -1; lastScore = -1;
    lastXpPct = -1; lastXp = -1; lastXpNeeded = -1;
    lastHp = -1; lastMaxHp = -1; lastHpPct = -1;
    lastDashReady = false; lastDashDistPx = -1; lastTimerStr = ''; lastWaveLabel = '';
    lastBossActive = false; lastBossLabel = ''; lastBossPct = -1;
    lastStreak = -1; lastBadge = '';
    lastPipLevels.fill(-1);
    lastActiveBits = -1; lastNearBits = -1;
    announcedSynergyBits = game.active_synergy_bits(); announcedEvoBits = game.active_evolution_bits();
    announcedPerkBits = 0; lastDuelsWon = 0; lastGhostAlertId = -1;
  };

  const syncCursorVisibility = (): void => {
    const inactive = !isStarted || isPaused || modalShown || deathShown;
    if (sysBarEl.inert !== inactive) sysBarEl.inert = inactive;
    const hide = !inactive && input.isMouseAiming();
    document.body.classList.toggle('aim-cursor-hidden', hide);
  };

  let previousRule = -1;
  const startNewRun = (seed: number): void => {
    if (!autoStart || navigator.userActivation?.hasBeenActive) { ensureAudio(); audio.playUiSelect(); }
    playerCallsign = saveCallsign(callsignInputEl.value);
    callsignInputEl.value = playerCallsign;
    currentSeed = seed >>> 0;
    swarm.reset(practice);
    game.free();
    game = new Game(viewW, viewH, currentSeed);
    game.set_prism_core(selectedCore);
    wing.reset();
    burstHud.reset(selectedCore, PRISM_CORES[selectedCore]!.color);
    if (practice) game.start_gauntlet_practice(entryPoint === 'star-eater');
    else game.focus_fusion(openingFusion.selected);
    if (mode === 'rush') { game.enable_rush(); rifts.reset(); }
    if (mode === 'blitz') game.enable_blitz();
    blitzHud.reset(game.is_blitz(), game.is_blitz() ? readStoredRuns('blitz')[0]?.blitz : undefined);
    if (document.activeElement instanceof HTMLElement) document.activeElement.blur();
    hudEl.classList.toggle('rush', game.is_rush());
    bossHudEl.classList.remove('shown');
    endlessBadgeEl.classList.remove('shown');
    getEl('rift-guide').hidden = !game.is_rush();
    pendingGhostSync = false;
    syncGhostsIntoWasm(game);
    resetWasmViews();
    resetHudCache();
    if (practice) {
      announcedPerkBits = game.optical_perk_bits();
      killsEl.textContent = 'PRACTICE';
    }
    phoenixUsed = false;
    reward = undefined;
    overlay.clear();
    input.clearKeys();
    isStarted = true;
    isPaused = false;
    modalShown = false;
    deathShown = false;
    hitStopTimer = 0;
    sysBarEl.inert = false;
    titleScreenEl.classList.remove('shown');
    pauseMenuEl.classList.remove('shown');
    levelupEl.classList.remove('shown');
    deathScreenEl.classList.remove('shown');
    hudEl.classList.remove('hidden');
    aimHudEl.classList.add('shown');
    audio.duck(false);
    sysBarLeftEl.textContent = practice ? 'Practice' : MODES[mode].name;
    const [rule, effect, color] = ANOMALIES[game.anomaly_id()]!;
    anomalyEl.style.setProperty('--rule',color);
    previousRule = game.anomaly_id();
    anomalyEl.title = effect;
    getEl('anomaly-name').textContent = rule;
    if (!practice && !game.is_blitz()) overlay.announce(rule.toUpperCase(), color, effect);
    fpsFrames = 0;
    fpsLast = last = performance.now();
  };

  // Draw a complete cycle without replacement. Keep the anomaly encoded
  // in the seed, so saved replays and Daily don't depend on this session.
  const cycle: number[] = [];
  const freshSeed = (): number => {
    if (!cycle.length) cycle.push(...ANOMALIES.map((_,i) => i));
    const candidates = cycle.filter(id => id !== previousRule || cycle.length === 1);
    const id = candidates[Math.floor(Math.random()*candidates.length)]!;
    cycle.splice(cycle.indexOf(id),1);
    return Math.floor(Math.random()*Math.floor(0x100000000 / ANOMALIES.length))*ANOMALIES.length + id;
  };

  const launch = (): void => {
    if (mode === 'daily') daily = getDailySeedInfo();
    const seed = mode === 'daily' ? daily.seed : freshSeed();
    startNewRun(seed);
  };
  btnPlay.addEventListener('click', launch);

  const returnToLobby = (): void => {
    swarm.reset();
    if (practice) {
      practice = false;
      // A normal launch or a retry from Records must leave practice.
      const url = new URL(location.href);
      url.searchParams.delete('practice');
      history.replaceState(null, '', url);
    }
    isStarted = isPaused = modalShown = deathShown = false;
    for (const layer of [pauseMenuEl, deathScreenEl, levelupEl]) layer.classList.remove('shown');
    hudEl.classList.add('hidden');
    waveClearEl.classList.remove('shown');
    titleScreenEl.classList.add('shown');
    audio.stopCombatVoices();
    updateTitleBestBadge();
    input.clearKeys();
    overlay.clear();
    syncCursorVisibility();
    audio.duck(false);
    btnPlay.focus({preventScroll: true});
  };
  getEl('pause-home').onclick = returnToLobby;
  getEl('death-home').onclick = returnToLobby;

  // Use the same initialization path for replay links and menu launches.
  if (autoStart) startNewRun(currentSeed);


  // --- Pause Deck + Build Inspector --------------------------------------

  const renderPauseBuild = (): void => {
    pauseNowPlayingEl.textContent = `♪ ${audio.getNowPlaying()}`;
    const owned = SHARDS.map((s, i) => ({
      name: s.name, color: s.color, lvl: game.inventory_level(i),
    })).filter((s) => s.lvl > 0).sort((a, b) => b.lvl - a.lvl);
    const activeSyn = SYNERGY_NAMES.filter((_, i) => ((game.active_synergy_bits() >>> i) & 1) === 1);
    const activeEvo = EVOLUTIONS.filter((_, i) => ((game.active_evolution_bits() >>> i) & 1) === 1).map((e) => e.name);
    const dps = game.total_damage_dealt() / Math.max(1, game.timer());
    const shots = game.aim_shots();
    const acc = shots > 0 ? Math.round((game.aim_hits() / shots) * 100) : 0;

    const shardBars = owned.length > 0
      ? owned.slice(0, 8).map((s) =>
        `<div class="spectrum-bar-row">` +
          `<span class="spectrum-bar-name" style="color:${s.color}">${s.name}</span>` +
          `<div class="spectrum-bar-track"><div class="spectrum-bar-fill" style="width:${(s.lvl / 6) * 100}%;background:${s.color}"></div></div>` +
          `<span class="spectrum-bar-lvl" style="color:${s.color}">L${s.lvl}</span>` +
        `</div>`,
      ).join('')
      : '<div style="opacity:0.5;padding:6px 0">Collect diamond crystal gems to forge your shard spectrum.</div>';

    const synLine = activeSyn.length > 0
      ? `<div style="margin-top:8px;color:#ffd95e">⚡ SYNERGIES · ${activeSyn.map(escapeHtml).join(' / ')}</div>`
      : '';
    const evoLine = activeEvo.length > 0
      ? `<div style="margin-top:4px;color:#ffba49">★ EVOLUTIONS · ${activeEvo.map(escapeHtml).join(' / ')}</div>`
      : '';
    const aimLine =
      `<div style="margin-top:6px;color:#ff8df2">OPTICAL MASTERY · ${game.optical_stacks()} STACKS (+${game.optical_damage_bonus_pct()}% DMG) · PEAK SURGE T${game.surge_peak_tier()}${game.is_blitz() ? '' : ` · ${game.ghost_duels_won()} DUELS`} · ${acc}% ACC · DASH ${Math.round(game.dash_distance_px())}M</div>`;

    pauseBuildEl.innerHTML =
      `<div style="display:flex;justify-content:space-between;color:#eefaff;margin-bottom:10px">` +
        `<span>${practice ? 'Unranked practice' : MODES[mode].name} · ${escapeHtml(PRISM_CORES[game.prism_core()]?.name ?? 'PRISM CORE')} · #${game.seed()}</span>` +
        `<span>${formatCompact(dps)} DPS · PEAK ×${game.peak_kill_streak()}</span>` +
      `</div>` +
      `<div style="color:${PRISM_CORES[selectedCore]!.color};margin-bottom:8px">${POWERS[selectedCore]!.name} · ${burstStats(game)}<br>${POWERS[selectedCore]!.hint} ${input.usingTouch() ? 'Tap Burst' : input.hasGamepad() ? 'Press Y' : 'Press E'} to fire. Parry pink shots or ${game.is_blitz() ? 'seals' : 'red lanes'} with a dash to recharge 6s faster.</div>` +
      wingHelp(game, input.usingTouch(), input.hasGamepad()) +
      (game.is_blitz() ? '' : `<div style="color:#ffaf9b;margin-bottom:8px">Pressure ${Math.floor(game.pressure()*100)}% · Move out of the red lanes or dash when the dotted lines meet.</div>`) +
      (swarm.active ? `<div style="color:#ffc399;margin-bottom:8px">Swarm · ${swarm.active.toLocaleString()} active · ${game.swarm_kills().toLocaleString()} destroyed</div>` : '') +
      (game.is_blitz() ? `<p>This fight · ${game.blitz_elapsed().toFixed(2)}s. Each win adds 5s. Trade a relic for 3s or take the upgrade for full hull. Dash through a seal at impact for +1s. Up to three parries per fight add time.</p>${splitTable(blitzResult(game))}` : '') +
      (game.is_rush() ? `<div class="gold-stats">★ ${game.rush_gold_links()} gold · +${game.rush_bonus()} pts · Best chain ${game.rush_peak_chain()}<br>After gate 2, go straight to 3 for up to 8 hull or take ★ → 3 in 2.5s for a sweeping laser.</div>` : '') +
      treasureSummary(game, true) + fusionSummary(game, true) + shardBars + synLine + evoLine + aimLine +
      `<div class="pause-perks">${OPTICAL_PERKS.map((perk, i) =>
        `<span style="color:${game.optical_stacks() >= [3, 7, 12, 20][i]! ? perk.color : '#8396b8'}">${[3, 7, 12, 20][i]} · ${escapeHtml(perk.name)}</span>`,
      ).join('')}</div>`;
  };

  const togglePause = (): void => {
    if (!isStarted || deathShown || modalShown) return;
    isPaused = !isPaused;
    if (document.activeElement instanceof HTMLElement) document.activeElement.blur();
    if (isPaused) {
      audio.stopCombatVoices();
      renderPauseBuild();
      pauseMenuEl.classList.add('shown');
      audio.duck(true);
    } else {
      pauseMenuEl.classList.remove('shown');
      audio.duck(false);
      input.clearKeys();
      last = performance.now();
    }
    syncCursorVisibility();
  };

  document.addEventListener('visibilitychange', () => {
    if (document.hidden && !isPaused) togglePause();
  });
  btnResume.addEventListener('click', togglePause);
  sysPauseBtn.addEventListener('click', togglePause);
  btnRestartPause.addEventListener('click', launch);

  const handleToggleSfx = (): void => {
    ensureAudio();
    const muted = audio.toggleSfx();
    try { localStorage.setItem('prism.sfxMuted', muted ? '1' : '0'); } catch { /* private browsing */ }
    syncSettingsButtons();
  };
  const handleToggleMusic = (): void => {
    ensureAudio();
    const muted = audio.toggleMusic();
    if (muted) sysBarLeftEl.textContent = MODES[mode].name;
    try { localStorage.setItem('prism.musicMuted', muted ? '1' : '0'); } catch { /* private browsing */ }
    syncSettingsButtons();
  };
  for (const btn of [sysMuteBtn, sysMusicBtn, ...modeButtons, ...coreGridEl.querySelectorAll('button')]) {
    btn.addEventListener('click', e => { if (e.detail > 0) btn.blur(); });
  }
  btnToggleSound.addEventListener('click', handleToggleSfx);
  sysMuteBtn.addEventListener('click', handleToggleSfx);
  btnToggleMusic.addEventListener('click', handleToggleMusic);
  sysMusicBtn.addEventListener('click', handleToggleMusic);

  btnToggleFx.addEventListener('click', () => {
    const order: VisualQuality[] = ['high', 'balanced', 'reduced'];
    const next = order[(order.indexOf(renderer.getQuality()) + 1) % order.length]!;
    renderer.setQuality(next);
    try { window.localStorage.setItem(QUALITY_STORAGE_KEY, next); } catch { /* ignore */ }
    syncSettingsButtons();
  });

  btnToggleNumbers.addEventListener('click', () => {
    numbersEnabled = !numbersEnabled;
    overlay.setEnabled(numbersEnabled);
    try { window.localStorage.setItem(NUMBERS_STORAGE_KEY, numbersEnabled ? '1' : '0'); } catch { /* ignore */ }
    syncSettingsButtons();
  });

  window.addEventListener('resize', () => {
    applySize();
    if (game) game.resize(viewW, viewH);
    lastDashDistPx = lastKills = -1;
  });

  statusEl.textContent = 'prism';

  // --- Holographic Collectible Shard Picker ------------------------------

  const updateModalFocusVisual = (): void => {
    const cards = levelupCardsEl.querySelectorAll<HTMLButtonElement>('.shard-card');
    cards.forEach((c, idx) => c.classList.toggle('gamepad-focus', idx === modalFocusIdx));
  };

  const getSmartSynergyCallout = (shardIdx: number, nextLevel: number): { text: string; ready: boolean } | null => {
    let bestNear: string | null = null;
    for (const [a, b, synName] of SYNERGY_PAIRS) {
      if (a !== shardIdx && b !== shardIdx) continue;
      const partner = a === shardIdx ? b : a;
      const partnerLvl = game.inventory_level(partner);
      if (partnerLvl >= 3 && nextLevel >= 3 && game.inventory_level(shardIdx) < 3) {
        return { text: `⚡ UNLOCKS ${synName} NOW!`, ready: true };
      }
      if (partnerLvl > 0 && partnerLvl < 3) {
        bestNear = `◈ PAIRS WITH ${SHARDS[partner]!.name} (L${partnerLvl}) → ${synName}`;
      } else if (partnerLvl >= 3 && nextLevel < 3) {
        bestNear = `◈ ${3 - nextLevel} LVL TO UNLOCK ${synName}!`;
      }
    }
    if (bestNear) return { text: bestNear, ready: false };
    const first = SHARDS[shardIdx]?.synergies[0];
    return first ? { text: `SYN · ${first}`, ready: false } : null;
  };

  const attachHoloTilt = (card: HTMLButtonElement): void => {
    if (matchMedia('(prefers-reduced-motion: reduce)').matches) return;
    card.addEventListener('mousemove', (e) => {
      const rect = card.getBoundingClientRect();
      const px = (e.clientX - rect.left) / rect.width;
      const py = (e.clientY - rect.top) / rect.height;
      const rx = (0.5 - py) * 11;
      const ry = (px - 0.5) * 11;
      card.style.setProperty('--mx', `${(px * 100).toFixed(1)}%`);
      card.style.setProperty('--my', `${(py * 100).toFixed(1)}%`);
      card.style.transform = `translateY(-6px) rotateX(${rx.toFixed(1)}deg) rotateY(${ry.toFixed(1)}deg)`;
    });
    card.addEventListener('mouseleave', () => {
      card.style.transform = '';
    });
  };

  const renderLevelUpCards = (): void => {
    levelupCardsEl.innerHTML = '';
    levelupFooterEl.innerHTML = '';
    modalFocusIdx = 0;

    const isRelic = game.relic_chest_active();
    const rewardType = game.level_choice_type(0);
    const special = rewardType >= 3;
    levelupEl.classList.toggle('special',special);
    levelupEl.classList.toggle('vault',rewardType === 4);
    levelupEl.scrollTop = 0;
    levelupEl.classList.toggle('relic-chest', isRelic);
    levelupTitleEl.textContent = isRelic
      ? `★ RELIC CHEST · +${game.shard_gain()} SHARD LEVELS + FULL HULL RESTORE`
      : game.shard_gain() > 1 ? 'LOADED DICE · +2 SHARD LEVELS' : 'REFRACTION UPGRADE · SELECT A SHARD';
    levelupRankEl.textContent = isRelic ? 'RELIC CACHE' : `RANK ${game.rank()}`;

    if (special) {
      const asc = rewardType === 3;
      const family = FAMILIES[game.level_choice(0)>>1];
      levelupTitleEl.textContent = asc ? 'WEAPON ASCENSION · CHOOSE ONCE' : `BONUS REWARD · RANK ${game.rank()}`;
      levelupRankEl.textContent = asc ? family! : 'Artifact Vault';
      levelupFooterEl.textContent = asc
        ? 'Choose a permanent weapon form, or trade this ascension for the artifact. You keep the base weapon.'
        : 'Take one artifact for the rest of this run. This bonus costs no shard levels.';
      audio.playFusionUnlock(asc ? game.level_choice(0)>>1 : 2, 3);
    } else {
      fusions.refresh(input.usingTouch(), input.hasGamepad());
    }
    const banishCharges = game.banish_charges();

    for (let slot = 0; slot < 3; slot++) {
      const offerType = game.level_choice_type(slot);
      const offerIdx = game.level_choice(slot);
      if (offerType < 0 || offerIdx < 0) continue;

      const card = document.createElement('button');
      card.className = 'shard-card';
      card.type = 'button';

      if (special) {
        treasureCard(game, slot, card);
      } else if (offerType === 1) {
        if (offerIdx >= EVOLUTIONS.length) continue;
        const meta = EVOLUTIONS[offerIdx]!;
        card.style.setProperty('--sc', meta.color);
        card.innerHTML =
          `<div class="shard-top-row">` +
            `<div class="shard-emblem">${getEvolutionSvg(offerIdx, meta.color)}</div>` +
            `<div class="shard-tag-col">` +
              `<span class="shard-rarity evolution">★ EVOLUTION</span>` +
              `<span class="shard-hotkey-badge">[${slot + 1}]</span>` +
            `</div>` +
          `</div>` +
          `<div class="shard-name">${meta.name}</div>` +
          `<div class="shard-syn-callout ready">${meta.recipe}</div>` +
          `<div class="shard-desc">${meta.desc}</div>`;
      } else if (offerType === 2) {
        if (offerIdx >= OVERCLOCKS.length) continue;
        const meta = OVERCLOCKS[offerIdx]!;
        card.classList.add('overclock');
        card.style.setProperty('--sc', meta.color);
        card.innerHTML =
          `<div class="shard-top-row">` +
            `<div class="shard-emblem">${getEvolutionSvg(offerIdx % EVOLUTIONS.length, meta.color)}</div>` +
            `<div class="shard-tag-col">` +
              `<span class="shard-rarity overclock">✦ OVERCLOCK</span>` +
              `<span class="shard-hotkey-badge">[${slot + 1}]</span>` +
            `</div>` +
          `</div>` +
          `<div class="shard-name">${meta.name}</div>` +
          `<div class="shard-syn-callout ready">HYPER-PRISM LIMIT BREAK · STACKABLE</div>` +
          `<div class="shard-desc">${meta.desc}</div>`;
      } else {
        if (offerIdx >= SHARDS.length) continue;
        const meta = SHARDS[offerIdx]!;
        const currentLevel = game.inventory_level(offerIdx);
        const levelGain = game.shard_gain();
        const nextLevel = Math.min(6, currentLevel + levelGain);
        card.style.setProperty('--sc', meta.color);

        const diamonds = Array.from({ length: 6 }, (_, n) => {
          const lvl = n + 1;
          const cls = lvl <= currentLevel ? 'owned' : lvl <= nextLevel ? 'next' : '';
          return `<span class="shard-diamond ${cls}"></span>`;
        }).join('');

        const syn = getSmartSynergyCallout(offerIdx, nextLevel);
        const synHtml = syn
          ? `<div class="shard-syn-callout${syn.ready ? ' ready' : ''}">${escapeHtml(syn.text)}</div>`
          : '';
        const fusion = fusionReward(game, slot);
        if (fusion) card.classList.add('fusing');
        const mouseHtml = meta.mouseTip
          ? `<div class="shard-mouse-tag">⌖ AIM SURGE · ${escapeHtml(meta.mouseTip)}</div>`
          : '';
        const banishHtml = banishCharges > 0
          ? `<div class="shard-card-foot"><span class="shard-banish-btn" data-banish-slot="${slot}">BANISH ×${banishCharges}</span></div>`
          : '';

        card.innerHTML =
          `<div class="shard-top-row">` +
            `<div class="shard-emblem">${getShardSvg(offerIdx, meta.color)}</div>` +
            `<div class="shard-tag-col">` +
              `<span class="shard-rarity ${meta.rarity}">${meta.rarity}</span>` +
              `<span class="shard-hotkey-badge">[${slot + 1}]</span>` +
            `</div>` +
          `</div>` +
          `<div class="shard-name">${meta.name}</div>` +
          `<div class="shard-diamonds">${diamonds}<span class="shard-level-txt">L${currentLevel}→${nextLevel}</span></div>` +
          `<div class="shard-desc">${meta.desc}</div>` +
          (fusion || mouseHtml) +
          (fusion && !syn?.ready ? '' : synHtml) +
          banishHtml;

        const banishEl = card.querySelector<HTMLElement>('.shard-banish-btn');
        if (banishEl) {
          banishEl.addEventListener('click', (ev) => {
            ev.stopPropagation();
            audio.playUiSelect();
            game.banish_level_choice(slot);
            renderLevelUpCards();
          });
        }
      }

      attachHoloTilt(card);
      card.addEventListener('mouseenter', () => {
        audio.playUiHover();
        modalFocusIdx = slot;
        updateModalFocusVisual();
      });
      card.addEventListener('click', () => {
        audio.playUiSelect();
        takeDraft(slot);
      });
      levelupCardsEl.appendChild(card);
    }

    if (special) { updateModalFocusVisual(); return; }
    const charges = game.reroll_charges();
    const rerollBtn = document.createElement('button');
    rerollBtn.className = 'prism-btn ghost';
    rerollBtn.type = 'button';
    rerollBtn.disabled = charges === 0;
    rerollBtn.textContent = input.usingTouch() ? `Reroll ×${charges}` : `REROLL [R / Y]  ×${charges}`;
    rerollBtn.addEventListener('click', () => {
      audio.playUiSelect();
      game.reroll_level_up();
      renderLevelUpCards();
    });
    levelupFooterEl.appendChild(rerollBtn);

    const skipBtn = document.createElement('button');
    skipBtn.className = 'prism-btn ghost';
    skipBtn.type = 'button';
    skipBtn.textContent = isRelic && game.is_blitz()
      ? (input.usingTouch() ? 'Trade +3s' : 'TRADE [X / B]  +3s')
      : input.usingTouch() ? 'Skip +6 hull' : 'SKIP [X / B]  +6 HULL';
    skipBtn.addEventListener('click', () => {
      audio.playUiSelect();
      takeDraft(null);
    });
    levelupFooterEl.appendChild(skipBtn);

    updateModalFocusVisual();
  };

  // One reward can open the next draft synchronously. Rebuild all three
  // cards before accepting another input, including a queued relic chest.
  const takeDraft = (slot: number | null): void => {
    if (game.level_choice_type(0) >= 3) {
      if (slot === null) return;
      reward = describeTreasure(game.level_choice_type(slot), game.level_choice(slot));
    }
    if (slot === null) game.skip_level_up();
    else game.select_shard(slot);
    if (game.is_leveling_up()) renderLevelUpCards();
    else {
      hideLevelUpModal();
      fusions.announce((id,tier,name,color,hint) => {
        audio.playFusionUnlock(id,tier);
        overlay.announce(name, color, hint);
      });
      if (reward) {
        overlay.announce(reward.name.toUpperCase(), reward.color, reward.trait);
        reward = undefined;
      }
    }
  };

  const showLevelUpModal = (): void => {
    audio.stopCombatVoices();
    input.clearKeys();
    levelupRankEl.textContent = 'RANK ' + game.rank();
    renderLevelUpCards();
    levelupEl.classList.add('shown');
    levelupEl.scrollTop = 0;
    audio.duck(true);
    modalShown = true;
    syncCursorVisibility();
  };

  const hideLevelUpModal = (): void => {
    levelupEl.classList.remove('shown');
    levelupCardsEl.innerHTML = '';
    levelupFooterEl.innerHTML = '';
    audio.duck(false);
    modalShown = false;
    syncCursorVisibility();
  };

  // --- Bespoke Victory / Shattered Run Story Screen ----------------------

  const showDeathScreen = (victory: boolean): void => {
    const blitz = game.is_blitz() ? blitzResult(game) : undefined;
    const previous = blitz ? readStoredRuns('blitz')[0]?.blitz : undefined;
    if (victory) {
      deathTitleEl.textContent = blitz ? 'BLITZ CLEAR' : 'VICTORY';
      deathTitleEl.classList.add('victory-title');
      btnContinueEndless.classList.toggle('shown', !game.is_rush() && !blitz);
    } else {
      deathTitleEl.textContent = blitz?.timeout ? 'TIME UP' : game.is_endless() ? 'ENDLESS FALL' : 'SHATTERED';
      deathTitleEl.classList.remove('victory-title');
      btnContinueEndless.classList.remove('shown');
    }
    deathScoreEl.textContent = practice ? 'UNRANKED PRACTICE' : `${game.score()} PTS`;

    const t = game.timer();
    const timeStr = formatTime(t);
    const dmgTaken = Math.round(game.damage_taken());
    const barrierAbs = Math.round(game.barrier_absorbed());
    const bossKills = game.boss_kills_count();
    const peakStreak = game.peak_kill_streak();
    const avgDps = game.total_damage_dealt() / Math.max(1, t);
    const aimShots = game.aim_shots();
    const aimHits = game.aim_hits();
    const aimAcc = aimShots > 0 ? Math.round((aimHits / aimShots) * 100) : 0;
    const deathCauseIdx = game.death_cause();
    const deathCause = blitz?.timeout ? 'CLOCK EXPIRED' : !victory && deathCauseIdx >= 0
      ? (DAMAGE_SOURCE_NAMES[deathCauseIdx] ?? 'UNKNOWN')
      : undefined;

    const activeSynergies = SYNERGY_NAMES.filter((_, i) => ((game.active_synergy_bits() >>> i) & 1) === 1);
    const activeEvolutions = EVOLUTIONS.filter((_, i) => ((game.active_evolution_bits() >>> i) & 1) === 1).map((e) => e.name);
    const ownedShards = SHARDS.map((s, i) => ({ name: s.name, color: s.color, level: game.inventory_level(i) }))
      .filter((s) => s.level > 0)
      .sort((a, b) => b.level - a.level || a.name.localeCompare(b.name));

    const summary: StoredRunSummary = {
      version: 1,
      savedAt: new Date().toISOString(),
      outcome: victory ? 'VICTORY' : 'DEATH',
      seed: game.seed(),
      daily: mode === 'daily',
      blitz,
      links: game.is_rush() ? game.rush_links() : undefined,
      openingFusion: openingFusion.selected >= 0 ? openingFusion.selected : undefined,
      goldLinks: game.is_rush() ? game.rush_gold_links() : undefined,
      core: game.prism_core(),
      deathCause,
      score: game.score(),
      timeSeconds: Math.floor(t),
      rank: game.rank(),
      peakRank: game.peak_rank(),
      kills: game.kills_total(),
      peakStreak,
      bossKills,
      damageTaken: dmgTaken,
      barrierAbsorbed: barrierAbs,
      gems: game.gems_collected(),
      skips: game.skip_count(),
      rerolls: game.reroll_count(),
      aimTier: game.aim_tier(),
      aimDrills: game.aim_drills_completed(),
      maxObserved: {
        enemies: game.max_enemies_observed(),
        circles: game.max_circles_observed(),
        sprites: renderer.peakSprites,
        swarm: swarm.peak,
        beams: game.max_beams_observed(),
      },
      swarmKills: game.swarm_kills(),
      synergies: activeSynergies,
      evolutions: activeEvolutions,
      loadout: treasureNames(game),
      topShards: ownedShards.slice(0, 5).map(({ name, level }) => ({ name, level })),
    };
    const { runs, isNewBest, storageOk } = practice
      ? { runs: [], isNewBest: false, storageOk: true } : saveRunSummary(summary);
    updateTitleBestBadge();

    const medals = practice ? '' : finishMedals(game.prism_core(), game.burst_casts(), game.parries(), victory);
    if (!practice) paintMedals(coreGridEl, coreLabels);
    const spectrumBarsHtml = ownedShards.length > 0
      ? ownedShards.slice(0, 8).map((s) =>
        `<div class="spectrum-bar-row">` +
          `<span class="spectrum-bar-name" style="color:${s.color}">${s.name}</span>` +
          `<div class="spectrum-bar-track"><div class="spectrum-bar-fill" style="width:${(s.level / 6) * 100}%;background:${s.color};box-shadow:0 0 8px ${s.color}88"></div></div>` +
          `<span class="spectrum-bar-lvl" style="color:${s.color}">L${s.level}</span>` +
        `</div>`,
      ).join('')
      : '<div style="opacity:0.5">No shards acquired</div>';

    const synRibbon = activeSynergies.length > 0
      ? `<div style="margin-top:10px;color:#ffd95e;font-size:9px">⚡ ${activeSynergies.map(escapeHtml).join(' · ')}</div>`
      : '';
    const evoRibbon = activeEvolutions.length > 0
      ? `<div style="margin-top:4px;color:#ffba49;font-size:9px">★ ${activeEvolutions.map(escapeHtml).join(' · ')}</div>`
      : '';

    const lbHtml = runs.map((r, idx) => {
      const cur = r.savedAt === summary.savedAt ? ' current-run' : '';
      return `<div class="best-run-line${cur}">${idx + 1}. ${r.score} PTS · ${formatTime(r.timeSeconds)} · ${r.outcome}</div>`;
    }).join('');

    const leftCol =
      `<div>` +
        `<div class="recap-section-title">OPTICAL BUILD SPECTRUM</div>` +
        treasureSummary(game) + fusionSummary(game) + spectrumBarsHtml + synRibbon + evoRibbon +
        (blitz ? splitTable(blitz, previous) : game.is_rush()
          ? `<div class="recap-section-title" style="margin-top:14px">RIFT ROUTES · ${game.rush_links()} / 15 LINKED</div>` + rifts.recap(game)
          : `<div class="recap-section-title" style="margin-top:14px">RANK OVER TIME · ${timeStr}</div>` + buildRankSparklineSvg(game, t / 60)) +
      `</div>`;

    const coreName = PRISM_CORES[game.prism_core()]?.name ?? 'SNIPER LENS';
    const duelsWon = game.ghost_duels_won();
    const opticalStacks = game.optical_stacks();
    const obelisksCap = game.obelisks_captured();
    const overclocks = game.overclock_count();

    const rush = game.is_rush();
    const rightCol =
      `<div>` +
        `<div class="recap-section-title">${MODES[mode].name} · ${escapeHtml(coreName)} · #${game.seed()}</div>` +
        `<div class="dossier-row"><span class="dossier-label">SURVIVAL TIME</span><span class="dossier-val">${timeStr} (RANK ${game.rank()})</span></div>` +
        `<div class="dossier-row"><span class="dossier-label">HOSTILES SHATTERED</span><span class="dossier-val">${game.kills_total()} (PEAK ×${peakStreak})</span></div>` +
        `<div class="dossier-row"><span class="dossier-label">${POWERS[selectedCore]!.name.toUpperCase()}</span><span class="dossier-val">${burstStats(game).toUpperCase()}</span></div>` +
        `<div class="dossier-row"><span class="dossier-label">KITE LV ${game.wing_level()}</span><span class="dossier-val">${wingStats(game)}</span></div>` +
        (medals ? `<div class="dossier-row"><span class="dossier-label">CORE MEDALS</span><span class="dossier-val" style="color:#ffda80">${medals}</span></div>` : '') +
        `<div class="dossier-row"><span class="dossier-label">AVERAGE DPS</span><span class="dossier-val">${formatCompact(avgDps)} / s</span></div>` +
        (blitz
          ? `<div class="dossier-row"><span class="dossier-label">DUELS WON</span><span class="dossier-val">${bossKills} / 6 · ${blitz.left.toFixed(2)}s LEFT</span></div>`
          : `<div class="dossier-row"><span class="dossier-label">BOSSES / ${rush ? 'LINKS' : 'OBELISKS'}</span><span class="dossier-val">${bossKills} BOSS · ${rush ? `${game.rush_links()} / 15 LINKS` : `${obelisksCap} OBELISK`}${overclocks > 0 ? ` · ${overclocks} OC` : ''}</span></div>` +
        `<div class="dossier-row"><span class="dossier-label">GHOST DUELS / STACKS</span><span class="dossier-val" style="color:#ff8df2">${duelsWon} WON · ${opticalStacks} OPTICAL (+${game.optical_damage_bonus_pct()}% DMG) · SURGE T${game.surge_peak_tier()}</span></div>`) +
        `<div class="dossier-row"><span class="dossier-label">HULL DMG / SHIELD</span><span class="dossier-val">${dmgTaken} / ${barrierAbs}</span></div>` +
        (aimShots > 0 || game.aim_drills_completed() > 0
          ? `<div class="dossier-row"><span class="dossier-label">AIM MASTERY</span><span class="dossier-val" style="color:#ffd95e">TIER ${game.aim_tier()} · ${aimAcc}% ACC · PEAK ×${game.peak_aim_combo()}</span></div>`
          : '') +
        `<div class="dossier-row"><span class="dossier-label">PEAK LOAD</span><span class="dossier-val">${game.max_enemies_observed().toLocaleString()} FOES · ${renderer.peakSprites.toLocaleString()} SPRITES</span></div>` +
      (swarm.peak ? `<div class="dossier-row"><span class="dossier-label">SWARM</span><span class="dossier-val">${swarm.peak.toLocaleString()} PEAK · ${game.swarm_kills().toLocaleString()} DESTROYED</span></div>` : '') +
        (deathCause ? `<div class="dossier-row"><span class="dossier-label">FINAL BLOW</span><span class="dossier-val" style="color:#ff6b8b">${escapeHtml(deathCause)}</span></div>` : '') +
        (practice ? '' : `<div class="best-run-panel"><div class="recap-section-title" style="margin-bottom:4px">${!storageOk ? 'SCORE NOT SAVED' : isNewBest ? '★ NEW PERSONAL BEST' : blitz ? 'BLITZ RECORDS' : rush ? 'RIFT RUSH RECORDS' : '15 MIN RECORDS'}</div>${lbHtml}</div>`) +
      `</div>`;

    deathStatsEl.innerHTML = leftCol + rightCol;
    deathScreenEl.classList.add('shown');
    deathShown = true;
    audio.stopCombatVoices();
    btnCopyTelemetry.textContent = 'COPY TELEMETRY';
    syncCursorVisibility();
    if (victory) audio.playVictory();
    else audio.playDeath();

    // Publish this run's Ghost Sniper profile to the live Cloudflare Ghost Roster!
    if (!practice && !rush && !blitz && (game.rank() >= 2 || game.score() >= 150)) {
      const topShardStr = ownedShards[0] ? `${ownedShards[0].name} ${ownedShards[0].level}` : coreName;
      const inferredStyle = game.aim_drills_completed() >= 3 ? 2 : game.aim_tier() >= 3 ? 1 : 0;
      void ghostNet.submitRunGhost({
        callsign: playerCallsign,
        core: game.prism_core(),
        style: inferredStyle,
        peakRank: game.peak_rank(),
        aimTier: game.aim_tier(),
        aimCombo: game.peak_aim_combo(),
        score: game.score(),
        wave: game.wave() + 1,
        topShard: topShardStr,
      }).then(() => {
        updateGhostNetBadge();
        if (game && !deathShown) {
          if (game.active_ghost_id() < 0) {
            pendingGhostSync = false;
            syncGhostsIntoWasm(game);
          } else {
            pendingGhostSync = true;
          }
        }
      });
    }

    const shardText = ownedShards.map((s) => `${s.name} L${s.level}`).join(', ');
    lastRunTelemetryText =
      `PRISM ${practice ? 'UNRANKED PRACTICE' : MODES[mode].name} ${victory ? 'VICTORY' : 'RUN'} | ${playerCallsign} (${coreName}) | Seed #${game.seed()}${mode === 'daily' ? ` (Daily ${daily.dateLabel})` : ''}\n` +
      `Score: ${game.score()} | Time: ${timeStr} | Rank: ${game.rank()} | Kills: ${game.kills_total()} (Peak ×${peakStreak})\n` +
      `Build · ${[summary.loadout!.rule,...summary.loadout!.branches,...summary.loadout!.artifacts].join(' / ')}\n` +
      `Peak foes: ${game.max_enemies_observed()} | Peak sprites: ${renderer.peakSprites}\n` +
      (swarm.peak ? `Peak swarm: ${swarm.peak} | Swarm destroyed: ${game.swarm_kills()}\n` : '') +
      `${POWERS[selectedCore]!.name}: ${burstStats(game)}\n` +
      (blitz ? `Blitz · ${blitz.left.toFixed(2)}s left · ${blitz.splits.map(n => n.toFixed(2)).join(' / ')}\n` : '') +
      `Kite Lv ${game.wing_level()} · ${wingStats(game)}\n` +
      `Avg DPS: ${Math.round(avgDps)} | Bosses: ${bossKills}` +
      (blitz ? ` | Parries +${blitz.refunds}s | Relics +${blitz.trades*3}s\n` : ` | ${rush ? `Links: ${game.rush_links()} | Gold: ${game.rush_gold_links()} (+${game.rush_bonus()}, best chain ${game.rush_peak_chain()})` : `Obelisks: ${obelisksCap}`} | Ghost Duels: ${duelsWon} (${opticalStacks} Optical Stacks)\n`) +
      `Aim Tier: ${game.aim_tier()} (${aimAcc}% acc, Peak ×${game.peak_aim_combo()}) | Shards: ${shardText || 'none'}`;
  };

  const hideDeathScreen = (): void => {
    deathScreenEl.classList.remove('shown');
    deathShown = false;
    resetHudCache();
    syncCursorVisibility();
  };

  const doRestart = (): void => {
    if (!deathShown) return;
    launch();
  };

  btnContinueEndless.addEventListener('click', () => {
    if (!deathShown || !game.is_victory() || game.is_rush() || game.is_blitz()) return;
    ensureAudio();
    audio.playUiSelect();
    game.continue_endless();
    if (game.active_ghost_id() < 0) {
      pendingGhostSync = false;
      syncGhostsIntoWasm(game);
    } else {
      pendingGhostSync = true;
    }
    hideDeathScreen();
    input.clearKeys();
    overlay.announce('ENDLESS OVERDRIVE', '#ffd95e', 'ESCALATING WAVES & OVERDRIVE BOSSES');
    last = performance.now();
  });

  btnCopyTelemetry.addEventListener('click', () => {
    if (!lastRunTelemetryText || !navigator.clipboard?.writeText) return;
    void navigator.clipboard.writeText(lastRunTelemetryText).then(() => {
      btnCopyTelemetry.textContent = 'COPIED!';
    });
  });

  deathRestartEl.addEventListener('click', doRestart);

  window.addEventListener('keydown', (e) => {
    if (dialog.open) return;
    const targetEl = e.target as HTMLElement | null;
    if (targetEl instanceof HTMLButtonElement && (e.key === ' ' || e.key === 'Enter')) return;
    if (targetEl && (targetEl.tagName === 'INPUT' || targetEl.tagName === 'TEXTAREA')) {
      if (e.key === 'Enter') {
        targetEl.blur();
      }
      return;
    }
    if (!isStarted) {
      if (e.key === 'f' || e.key === 'F') {
        if (!e.repeat) openingFusion.cycle();
        return;
      }
      if (e.key === 'ArrowLeft' || e.key === 'ArrowRight') {
        const idx = (selectedCore + (e.key === 'ArrowLeft' ? 3 : 1)) % 4;
        (coreGridEl.children[idx] as HTMLButtonElement).click();
      }
      if (e.key === 'Enter' || e.key === ' ') {
        launch();
        e.preventDefault();
      }
      return;
    }
    if (e.key === 'Escape') {
      togglePause();
      e.preventDefault();
      return;
    }
    if (modalShown) {
      if (e.repeat) return;
      const n = parseInt(e.key, 10);
      if (n >= 1 && n <= 3) {
        audio.playUiSelect();
        takeDraft(n - 1);
        e.preventDefault();
      } else if (e.key === 'f' || e.key === 'F') {
        if (game.level_choice_type(0) < 3) fusions.cycle();
        e.preventDefault();
      } else if (e.key === 'x' || e.key === 'X') {
        audio.playUiSelect();
        takeDraft(null);
        e.preventDefault();
      } else if (e.key === 'r' || e.key === 'R') {
        if (game.reroll_charges() > 0) {
          audio.playUiSelect();
          game.reroll_level_up();
          renderLevelUpCards();
        }
        e.preventDefault();
      }
      return;
    }
    if (deathShown && (e.key === ' ' || e.key === 'Enter')) {
      doRestart();
      e.preventDefault();
    }
  });

  // --- Main RAF Loop -----------------------------------------------------

  let lastGamepadShown = false;
  const titleKeys = getEl('title-keys');
  const keyboardHints = titleKeys.innerHTML;

  const frame = (now: number): void => {
    const wall = Math.max(0, (now - last) / 1000);
    if (isStarted && !isPaused && !modalShown && !deathShown && swarm.shouldDefer(wall)) {
      // Keep 'last' and the FPS counter tied to actual game frames.
      requestAnimationFrame(frame);
      return;
    }
    const rawDt = Math.min(wall, 1 / 30);
    last = now;
    if (isPaused || modalShown || deathShown) {
      fpsLast = now;
      fpsFrames = 0;
    }

    input.setPlaying(isStarted && !isPaused && !modalShown && !deathShown);
    input.pollGamepad(modalShown || !isStarted || deathShown, rawDt);
    const padNow = input.hasGamepad();
    if (padNow !== lastGamepadShown) {
      titleKeys.innerHTML = padNow
        ? '<span><kbd>D-pad</kbd> Core</span><span><kbd>Y</kbd> Mode</span><span><kbd>X</kbd> Pin</span><span><kbd>A</kbd> Start</span>'
        : keyboardHints;
      lastGamepadShown = padNow;
    }
    if (input.consumePause()) {
      if (!isStarted && !dialog.open) launch();
      else togglePause();
    }

    // Keep the soundtrack alive without running the combat renderer behind the menu.
    if (!isStarted) {
      drawStars(now, input.peekAimOffset());
      const action = input.consumeModalAction();
      if (!dialog.open && action) {
        if (action === 'next' || action === 'prev') {
          (coreGridEl.children[(selectedCore + (action === 'next' ? 1 : 3)) % 4] as HTMLButtonElement).click();
        } else if (action === 'reroll') {
          modeButtons[(modeButtons.findIndex(b => b.dataset.mode === mode) + 1) % modeButtons.length]!.click();
        } else if (action === 'focus') openingFusion.cycle();
        else if (action === 'confirm') launch();
      }
      audio.updateMusicState({
        isTitle: true,
        energy: 0.1,
        wave: 0,
        enemyDensity: 0,
        killRate: 0,
        surgeTier: 0,
        bossActive: false,
        bossKind: -1,
        bossHpPct: 1,
        ghostActive: false,
        ghostImminent: false,
        deadeyeActive: false,
        obeliskProgress: 0,
        lowHp: 0,
      });
      requestAnimationFrame(frame);
      return;
    }

    if (deathShown) {
      const action = input.consumeModalAction();
      if (action === 'confirm') doRestart();
      if (action === 'skip') returnToLobby();
      requestAnimationFrame(frame);
      return;
    }
    if (isPaused) {
      requestAnimationFrame(frame);
      return;
    }

    // Gamepad navigation inside Level-Up modal.
    if (modalShown) {
      const act = input.consumeModalAction();
      if (act === 'prev') {
        modalFocusIdx = (modalFocusIdx + 2) % 3;
        audio.playUiHover();
        updateModalFocusVisual();
      } else if (act === 'next') {
        modalFocusIdx = (modalFocusIdx + 1) % 3;
        audio.playUiHover();
        updateModalFocusVisual();
      } else if (act === 'confirm') {
        audio.playUiSelect();
        takeDraft(modalFocusIdx);
      } else if (act === 'focus') {
        if (game.level_choice_type(0) < 3) fusions.cycle();
      } else if (act === 'reroll' && game.reroll_charges() > 0) {
        audio.playUiSelect();
        game.reroll_level_up();
        renderLevelUpCards();
      } else if (act === 'skip') {
        audio.playUiSelect();
        takeDraft(null);
      }
    }

    if (modalShown) {
      requestAnimationFrame(frame);
      return;
    }
    syncCursorVisibility();

    // Presentation-side hit-stop micro slow-mo.
    let simDt = rawDt;
    if (hitStopTimer > 0) {
      hitStopTimer = Math.max(0, hitStopTimer - rawDt);
      simDt = rawDt * 0.22;
    }

    const [ix, iy] = input.direction();
    const aim = input.consumeAim();
    let dashPressed = input.consumeDash();
    const wantOverdrive = input.consumeOverdrive();
    let overdrivePressed = false;
    if (wantOverdrive && !modalShown && !deathShown) {
      if (game.overdrive_charge() >= 1.0 && !game.deadeye_active()) {
        overdrivePressed = true;
      } else if (!game.deadeye_active()) {
        // Fallback: RMB dashes seamlessly while Dead-Eye is charging!
        dashPressed = true;
      }
    }
    game.set_input(ix, iy);
    game.set_dash_input(dashPressed);
    if (input.consumeWing() && !deathShown) {
      game.cycle_wing();
      audio.playUiSelect();
    }
    game.set_burst_input(input.consumeBurst());
    game.set_overdrive_input(overdrivePressed);
    game.set_aim_input(aim.offsetX, aim.offsetY, aim.active || input.usingTouch(), aim.clicked && !modalShown && !deathShown, aim.held && !modalShown && !deathShown);
    if (!modalShown && !deathShown) renderer.sampleFrame(rawDt);
    swarm.beforeUpdate(game);
    const before = game.timer();
    game.update(simDt);
    swarm.step(game, memory, game.timer() - before, wall, viewW, viewH, renderer.getQuality());
    // Refresh WASM typed-array views immediately after update() so aimTargetsView
    // and all render buffers reflect any Vec reallocation or memory growth.
    refreshBuffers();

    const pulseHitStop = game.hit_stop_pulse();
    if (pulseHitStop > 0.1) hitStopTimer = Math.max(hitStopTimer, 0.024 + pulseHitStop * 0.028);

    let totalShardLevels = 0;
    for (let i = 0; i < SHARDS.length; i++) totalShardLevels += game.inventory_level(i);
    const intensity = Math.min(1.0, totalShardLevels / 65.0 + game.pressure() * .48);
    const bossActive = game.boss_active();
    const eventBits = game.audio_event_bits();
    if (wing.update(game, input.usingTouch(), padNow)) audio.playTriad();
    const burstCharge = burstHud.update(game, eventBits, input.usingTouch(), padNow);
    if (game.is_rush()) rifts.update(game, eventBits, input.usingTouch(), padNow);
    const activeBits = game.active_synergy_bits();
    const activeEvoBits = game.active_evolution_bits();
    const streak = game.kill_streak();
    const aimTracking = game.aim_tracking_active();
    const aimTrackProgress = game.aim_track_progress();
    const aimCombo = game.aim_combo();
    const opticalStacks = game.optical_stacks();
    const opticalDmgPct = game.optical_damage_bonus_pct();
    const opticalPerkBits = game.optical_perk_bits();
    const focusMult = game.focus_multiplier();
    const overdriveCharge = game.overdrive_charge();
    const deadeyeActive = game.deadeye_active();
    const deadeyeTimerPct = game.deadeye_timer_pct();
    const deadeyeLocks = game.deadeye_locks_count();
    const duelsWon = game.ghost_duels_won();
    const activeGhostId = game.active_ghost_id();
    if (pendingGhostSync && activeGhostId < 0) {
      pendingGhostSync = false;
      syncGhostsIntoWasm(game);
    }
    const activeGhostGolden = game.active_ghost_is_golden();
    const surgeTier = game.surge_tier();
    const surgeEnergyPct = game.surge_energy_pct();
    const surgeDmgPct = game.surge_damage_bonus_pct();
    const surgeRatePct = game.surge_fire_rate_bonus_pct();
    const surgeMagMult = game.surge_magnet_mult();

    if (!deathShown && !modalShown) {
      let ghostImminent = false;
      for (let ti = 0; ti < aimTargetsLen; ti++) {
        const flags = Math.round(aimTargetsView[ti * AIM_TARGET_STRIDE_FLOATS + 9]!);
        if ((flags & 4) !== 0) {
          ghostImminent = true;
          break;
        }
      }
      const curHp = game.hp();
      const curMaxHp = game.max_hp();
      const musicLowHp = curMaxHp > 0 ? Math.max(0, (0.35 - curHp / curMaxHp) / 0.35) : 0;
      const enemyDensity = Math.min(1, game.pressure() * .66 + game.enemy_count() / 480);
      const burst = overlay.tallyKills(game.kills_total() + game.swarm_kills(), rawDt, renderer.getQuality() === 'reduced');
      if (burst) audio.playKillBurst(Math.min(5, burst));
      audio.tick(
        rawDt,
        game.audio_beam_count(),
        game.audio_kill_count(),
        game.audio_gem_count(),
        eventBits,
        activeBits,
        intensity,
        bossActive,
        streak,
        aimTracking,
        aimTrackProgress,
        aimCombo,
        {
          wave: game.wave(),
          enemyDensity,
          surgeTier,
          bossKind: bossActive ? game.boss_kind_index() : -1,
          bossHpPct: bossActive ? game.boss_hp_pct() : 1,
          ghostActive: activeGhostId >= 0,
          ghostImminent,
          deadeyeActive,
          obeliskProgress: game.obelisk_active() ? game.obelisk_progress() : 0,
          lowHp: musicLowHp,
        },
        selectedCore,
      );
    }

    // Visual hit-marker & tactical callout banners.
    if (eventBits & (AUDIO_AIM_HIT | AUDIO_WEAKPOINT_CRIT | AUDIO_DEADEYE_VOLLEY)) overlay.pulseHitMarker();
    if (eventBits & (AUDIO_AIM_MISS | AUDIO_GHOST_SHOT)) overlay.pulseMissMarker();
    if (eventBits & AUDIO_SURGE_TIER_UP) {
      if (surgeTier === 4) {
        overlay.announce(
          '✦ RESONANCE SURGE IV · HYPER-PRISM',
          '#ff8df2',
          `+${surgeDmgPct}% BUILD DMG · +${surgeRatePct}% RATE · ${surgeMagMult.toFixed(1)}× VACUUM`,
        );
      } else if (surgeTier === 3) {
        overlay.announce(
          '⚡ RESONANCE SURGE III · SUPERCHARGED',
          '#ffe875',
          `+${surgeDmgPct}% BUILD DMG · +${surgeRatePct}% RATE · BONUS OVERDRIVE BEAM`,
        );
      }
    }
    if (eventBits & AUDIO_AIM_COMPLETE) {
      overlay.pulseHitMarker();
      const wonGhost = activeGhostId >= 0 ? ghostNet.getByIndex(activeGhostId) : null;
      overlay.announce(
        wonGhost ? `GHOST COUNTER-SNIPED · ${wonGhost.callsign}` : `GHOST DUEL WON · TIER ${game.aim_tier()}`,
        activeGhostGolden ? '#ffe875' : '#ff73d2',
        `PHANTOM SALVO + SURGE T${surgeTier} · OPTICAL +${opticalDmgPct}% DMG`,
      );
    }
    if ((eventBits & AUDIO_GHOST_LOCK) && activeGhostId >= 0 && activeGhostId !== lastGhostAlertId) {
      lastGhostAlertId = activeGhostId;
      const g = ghostNet.getByIndex(activeGhostId);
      const label = g ? `${g.callsign}${g.isHuman ? ' (PILOT)' : ' (ACE)'}` : 'SPECTRAL SNIPER';
      overlay.announce(
        activeGhostGolden ? `★ GOLDEN ACE PHANTOM · ${label}` : `GHOST SNIPER LOCK · ${label}`,
        activeGhostGolden ? '#ffe875' : '#ff5cc8',
        'COUNTER-SNIPE THE PINK TARGET BEFORE LASER FIRES!',
      );
    } else if (activeGhostId < 0) {
      lastGhostAlertId = -1;
    }

    if (!game.is_blitz() && (eventBits & AUDIO_OBELISK_CAPTURE)) {
      overlay.announce('RELIC CHEST', '#ffe875', `+${game.shard_gain()} SHARD LEVELS · FULL HEAL`);
    }
    if (!game.is_blitz() && (eventBits & AUDIO_BOSS_SPAWN)) {
      const slot = game.finale_boss();
      if (slot) {
        overlay.announce(FINALE_NAMES[slot]!, '#ffb469', `GAUNTLET ${slot}/5 · DASH AT IMPACT TO REFLECT RED LANES`);
      } else {
        overlay.announce(`WARNING · ${BOSS_NAMES[game.boss_kind_index()] ?? 'ANCIENT PRISM'}`, '#ffad5c', 'ENTER A MINT RING OR DASH AT IMPACT');
      }
    }
    anomalyFill.style.transform = `scaleX(${game.anomaly_charge()})`;
    if (!phoenixUsed && game.phoenix_spent()) {
      phoenixUsed = true;
      audio.playFusionUnlock(2, 3);
      overlay.announce('PHOENIX', '#ffa66a', 'Reborn · +50 max hull');
    }
    if (eventBits & AUDIO_SHIELD_BREAK) overlay.announce('SHIELD SHATTERED', '#ffe26a', 'BOSS CORE EXPOSED');

    if (duelsWon > lastDuelsWon) {
      if (!practice && !game.is_rush() && !game.is_blitz()) ghostNet.reportDuelWins(duelsWon - lastDuelsWon);
      lastDuelsWon = duelsWon;
    }

    const newPerks = opticalPerkBits & ~announcedPerkBits;
    if (newPerks !== 0) {
      for (let i = 0; i < OPTICAL_PERKS.length; i++) {
        if ((newPerks >>> i) & 1) {
          const p = OPTICAL_PERKS[i]!;
          overlay.announce(`✦ PERK UNLOCKED · ${p.name}`, p.color, p.desc);
        }
      }
      announcedPerkBits = opticalPerkBits;
    }

    const newSynergies = activeBits & ~announcedSynergyBits;
    if (newSynergies !== 0) {
      for (let i = 0; i < SYNERGY_NAMES.length; i++) {
        if ((newSynergies >>> i) & 1) overlay.announce(`⚡ SYNERGY · ${SYNERGY_NAMES[i]}`, '#ffd95e');
      }
      announcedSynergyBits = activeBits;
    }
    const newEvos = activeEvoBits & ~announcedEvoBits;
    if ((eventBits & AUDIO_EVOLUTION) || newEvos !== 0) {
      for (let i = 0; i < EVOLUTIONS.length; i++) {
        if ((newEvos >>> i) & 1) overlay.announce(`★ EVOLUTION · ${EVOLUTIONS[i]!.name}`, EVOLUTIONS[i]!.color, EVOLUTIONS[i]!.desc.toUpperCase());
      }
      announcedEvoBits = activeEvoBits;
    }

    if (game.is_dead() && !deathShown) showDeathScreen(game.is_victory());

    const dashPct = game.dash_cooldown_pct();
    dashFillEl.style.width = ((1 - dashPct) * 100) + '%';
    waveClearEl.classList.toggle('shown', game.wave_clear_timer() > 0);

    const isLeveling = !deathShown && game.is_leveling_up();
    if (isLeveling && !modalShown) showLevelUpModal();
    if (!isLeveling && modalShown) hideLevelUpModal();

    // Live focus, Surge, and Dead-Eye readouts.
    {
      aimHudEl.classList.toggle('ghost-alert', activeGhostId >= 0);
      aimHudEl.classList.toggle('deadeye-ready', overdriveCharge >= 1.0 || deadeyeActive);
      const compact = viewW <= 800 || viewH <= 550;
      updateText(aimTierValEl, `FOCUS ×${focusMult.toFixed(1)}`);
      updateText(aimComboValEl, game.is_blitz() ? `PARRIES +${game.blitz_refunds()}s` : `DUELS ${duelsWon} · ◆ ${opticalStacks}`);
      const tierClass = surgeTier > 0 ? `tier-${surgeTier}` : '';
      if (surgeWrapEl.className !== tierClass) surgeWrapEl.className = tierClass;
      const surge = `${Math.round(surgeEnergyPct * 100)}%`;
      if (surgeFillEl.style.width !== surge) surgeFillEl.style.width = surge;
      if (surgeTier > 0) {
        updateText(surgeLabelEl, compact ? `Surge ${surgeTier}` : `⚡ SURGE ${SURGE_NAMES[surgeTier]}`);
        updateText(surgeTierBadgeEl, surge);
      }

      const od = `${Math.round((deadeyeActive ? deadeyeTimerPct : overdriveCharge) * 100)}%`;
      if (overdriveFillEl.style.width !== od) overdriveFillEl.style.width = od;
      overdriveFillEl.classList.toggle('ready', overdriveCharge >= 1.0 || deadeyeActive);
      const overdrive = compact ? (deadeyeActive ? `Locks ${deadeyeLocks}/6` : 'Dead-Eye')
        : deadeyeActive ? `DEAD-EYE ACTIVE · LOCKS ${deadeyeLocks}/6`
        : overdriveCharge >= 1.0 ? '★ DEAD-EYE READY [RMB / Q]' : 'DEAD-EYE CHARGE [RMB / Q]';
      updateText(overdriveTextEl, overdrive);
      updateText(overdrivePctEl, od);
      const shots = game.aim_shots();
      updateText(aimAccValEl, shots > 0 ? `${Math.round((game.aim_hits() / shots) * 100)}% ACC` : 'READY');
      if (activeGhostId >= 0) {
        const g = ghostNet.getByIndex(activeGhostId);
        updateText(aimDrillValEl, `⌖ ${g ? g.callsign : 'GHOST'}${activeGhostGolden ? ' ★ACE' : ' LOCK'}`);
      } else if (aimTargetsLen > 0) {
        const k = Math.round(aimTargetsView[3]!);
        updateText(aimDrillValEl, k === 3 ? '⌖ BOSS WEAKPOINT' : k === 0 ? 'FLICK DUELIST' : k === 1 ? 'TRACK HUNTER' : 'TRI-CLONE SNIPER');
      } else {
        updateText(aimDrillValEl, 'PRECISION LANCE');
      }
    }

    const rank = game.rank();
    if (rank !== lastRank) { rankEl.textContent = String(rank); lastRank = rank; }
    const kills = game.kills_total();
    const score = game.score();
    if (kills !== lastKills || score !== lastScore) {
      if (!practice) killsEl.textContent = viewW < 560 ? `${score} PTS` : `${kills} KILLS · ${score} PTS`;
      lastKills = kills; lastScore = score;
    }
    if (streak !== lastStreak) {
      comboWrapEl.classList.toggle('shown', streak >= 3);
      if (streak >= 3) {
        comboValEl.textContent = `×${streak} STREAK`;
        comboValEl.classList.toggle('hot', streak >= 25 && streak < 75);
        comboValEl.classList.toggle('super', streak >= 75);
      }
      lastStreak = streak;
    }
    if (streak >= 3) comboFillEl.style.width = (game.kill_streak_timer_pct() * 100) + '%';

    const xp = game.xp();
    const xpNeeded = game.xp_needed();
    const xpPct = xpNeeded > 0 ? Math.round(Math.min(100, (xp / xpNeeded) * 100)) : 0;
    if (xpPct !== lastXpPct) {
      xpFillEl.style.transition = xpPct < lastXpPct ? 'none' : '';
      xpFillEl.style.width = xpPct + '%';
      lastXpPct = xpPct;
    }
    if (xp !== lastXp || xpNeeded !== lastXpNeeded) {
      xpRankLabelEl.textContent = `RADIANCE TO RANK ${rank + 1}`;
      xpValEl.textContent = `${xp} / ${xpNeeded}`;
      lastXp = xp; lastXpNeeded = xpNeeded;
    }

    const hp = game.hp();
    const maxHp = game.max_hp();
    const hpPct = maxHp > 0 ? Math.round((hp / maxHp) * 100) : 100;
    if (hp !== lastHp || maxHp !== lastMaxHp) {
      hpValEl.textContent = `${Math.ceil(hp)} / ${Math.round(maxHp)}`;
      lastHp = hp; lastMaxHp = maxHp;
    }
    if (hpPct !== lastHpPct) {
      hpFillEl.style.width = hpPct + '%';
      hpFillEl.classList.toggle('crit', hpPct <= 25);
      hpFillEl.classList.toggle('warn', hpPct > 25 && hpPct <= 50);
      lastHpPct = hpPct;
    }

    const dashReady = dashPct === 0;
    const dashDistPx = Math.round(game.dash_distance_px());
    if (dashReady !== lastDashReady || dashDistPx !== lastDashDistPx) {
      dashStatusEl.textContent = viewW < 560 ? (dashReady ? 'READY' : '…') : `${dashReady ? 'READY' : 'CHARGING'} · ${dashDistPx}M`;
      lastDashReady = dashReady;
      lastDashDistPx = dashDistPx;
    }

    const timerStr = game.is_blitz() ? blitzHud.update(game) : formatTime(game.is_rush() ? Math.ceil(Math.max(0, 180 - game.timer())) : game.timer());
    if (timerStr !== lastTimerStr) { timerEl.textContent = timerStr; lastTimerStr = timerStr; }
    const wave = game.wave();
    const warning = game.salvo_count() > 0;
    const finalWave = !game.is_endless() && game.pressure() >= .93333;
    const slot = game.finale_boss();
    const label = game.is_blitz() ? `BLITZ · ${Math.min(6, game.boss_kills_count()+1)}/6` : warning ? (dashReady ? 'DASH TO PARRY' : 'DODGE RED') : finalWave ? 'FINAL STAND' :
      game.is_rush() ? 'RIFT RUSH' : `WAVE ${wave + 1}`;
    if (label !== lastWaveLabel) {
      waveLabelEl.textContent = label;
      waveLabelEl.classList.toggle('danger', warning || finalWave);
      lastWaveLabel = label;
    }
    const t = game.timer();
    const badge = !game.is_endless() ? '' : t < 1500 ? '∞ ENDLESS OVERDRIVE' :
      slot ? `GAUNTLET · ${slot}/5` : t < 1740 ? `NEXT DUEL · ${Math.ceil(60 - t % 60)}s` :
      `GAUNTLET · ${game.finale_kills()}/5 SLAIN`;
    if (badge !== lastBadge) {
      endlessBadgeEl.classList.toggle('shown', !!badge);
      endlessBadgeEl.textContent = lastBadge = badge;
    }
    if (t >= 1500) convergence.update(game);

    if (bossActive !== lastBossActive) {
      bossHudEl.classList.toggle('shown', bossActive);
      lastBossActive = bossActive; lastBossPct = -1; lastBossLabel = '';
    }
    let bossLabel = 'PRISM BOSS';
    if (bossActive) {
      bossLabel = FINALE_NAMES[slot] || BOSS_NAMES[game.boss_kind_index()] || 'UNKNOWN PRISM';
      if (bossLabel !== lastBossLabel) { bossNameEl.textContent = lastBossLabel = bossLabel; }
      const bossPct = Math.max(0, Math.min(100, Math.round(game.boss_hp_pct() * 100)));
      if (bossPct !== lastBossPct) { bossFillEl.style.width = bossPct + '%'; lastBossPct = bossPct; }
    }

    for (let i = 0; i < SHARDS.length; i++) {
      const lvl = game.inventory_level(i);
      if (lvl !== lastPipLevels[i]) {
        const wrap = pips[i]!;
        const hex = wrap.firstElementChild as HTMLElement;
        const lvlLabel = wrap.lastElementChild as HTMLElement;
        const color = SHARDS[i]!.color;
        if (lvl > 0) {
          wrap.style.display = '';
          hex.style.background = `linear-gradient(160deg, ${color}, ${color}88)`;
          hex.style.boxShadow = `0 0 ${8 + lvl * 2}px ${color}`;
          hex.style.borderColor = color;
          lvlLabel.textContent = `L${lvl}`;
          lvlLabel.style.color = color;
        } else {
          wrap.style.display = 'none';
        }
        lastPipLevels[i] = lvl;
      }
    }

    const nearBits = game.near_synergy_bits();
    if (activeBits !== lastActiveBits || nearBits !== lastNearBits) {
      for (let i = 0; i < synergyTags.length; i++) {
        const tag = synergyTags[i]!;
        const isActive = ((activeBits >>> i) & 1) === 1;
        const isNear = ((nearBits >>> i) & 1) === 1;
        if (isActive) { tag.style.display = ''; tag.className = 'synergy-tag active'; }
        else if (isNear) { tag.style.display = ''; tag.className = 'synergy-tag near'; }
        else { tag.style.display = 'none'; tag.className = 'synergy-tag'; }
      }
      lastActiveBits = activeBits; lastNearBits = nearBits;
    }

    const camX = game.camera_x();
    const camY = game.camera_y();
    const shakeX = game.shake_x();
    const shakeY = game.shake_y();
    const arenaR = game.arena_radius();
    input.updateTouch(dashPct, burstCharge, overdriveCharge, deadeyeActive, aimTargetsView, camX, camY, arenaR);
    const lowHpFactor = maxHp > 0 ? Math.max(0, (0.30 - hp / maxHp) / 0.30) : 0;

    renderer.render(
      pixelW, pixelH, viewW, viewH,
      [camX, camY],
      circlesView, circlesLen,
      beamsView, beamsLen,
      [shakeX, shakeY],
      now / 1000,
      arenaR,
      {
        intensity,
        screenFlash: game.screen_flash(),
        damageFlash: game.damage_flash(),
        lowHp: lowHpFactor,
        core: selectedCore,
        elapsed: game.timer(),
        bossMood: bossActive ? 1.0 : 0.0,
        duel: game.is_blitz() ? Math.min(6, game.boss_kills_count() + 1) : 0,
      },
      [
        game.cam_normal_x(), game.cam_normal_y(), game.cam_normal_z(),
        game.cam_east_x(), game.cam_east_y(), game.cam_east_z(),
        game.cam_north_x(), game.cam_north_y(), game.cam_north_z(),
      ],
      flights,
    );

    overlay.ingestPopups(popupsView, popupsLen);
    overlay.render(
      rawDt,
      camX, camY, shakeX, shakeY, arenaR,
      bossActive, game.boss_world_x(), game.boss_world_y(), bossLabel,
      {
        touch: input.usingTouch(),
        rifts: game.is_rush() ? rifts : undefined,
        active: aim.active && !modalShown && !deathShown,
        offsetX: aim.offsetX,
        offsetY: aim.offsetY,
        hovering: game.aim_hovering_target(),
        tracking: aimTracking,
        trackProgress: aimTrackProgress,
        hasPrevLink: game.aim_has_prev_link(),
        lastHitX: game.aim_last_hit_x(),
        lastHitY: game.aim_last_hit_y(),
        targetsView: aimTargetsView,
        targetsLen: aimTargetsLen,
        focusMult,
        overdriveCharge,
        deadeyeActive,
        deadeyeTimerPct,
        deadeyeLocks,
        obeliskActive: game.obelisk_active(),
        obeliskX: game.obelisk_world_x(),
        obeliskY: game.obelisk_world_y(),
        obeliskProgress: game.obelisk_progress(),
        surgeTier,
        surgeEnergyPct,
        lookupGhost: (id: number) => ghostNet.getByIndex(id),
      },
    );

    drawWing(overlayCanvas, game, viewW, viewH, shakeX, shakeY,
      renderer.getQuality() === 'reduced', WING_COLORS, wing.flash, wing.block);
    if (warning) drawCrossfire(overlayCanvas, game, viewW, viewH, shakeX, shakeY, renderer.getQuality() === 'reduced');
    drawBossChallenge(overlayCanvas, game, viewW, viewH, shakeX, shakeY, renderer.getQuality() === 'reduced');

    fpsFrames++;
    if (now - fpsLast > 500) {
      const fps = (fpsFrames * 1000) / (now - fpsLast);
      if (practice) killsEl.textContent = `PRACTICE · ${fps.toFixed(0)} FPS`;
      statusEl.textContent = `${fps.toFixed(0)} fps · ${game.enemy_count()} foes · ${renderer.spriteCount.toLocaleString()} sprites`;
      if (audio.isInitialized() && !audio.isMusicMuted()) {
        sysBarLeftEl.textContent = `♪ ${audio.getNowPlaying()}`;
      }
      fpsFrames = 0;
      fpsLast = now;
    }

    requestAnimationFrame(frame);
  };

  requestAnimationFrame(frame);
}

main().catch((err) => {
  console.error(err);
  const s = document.getElementById('status');
  const message = 'Unable to load Prism. Check WebGL 2 support and reload.';
  if (s) s.textContent = message;
  const launch = document.getElementById('launch');
  if (launch) launch.textContent = message;
});
