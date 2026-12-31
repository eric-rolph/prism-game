//! Tuning constants, audio event bitflags, SDF shape IDs, and gameplay balance parameters.

use crate::entities::EnemyKind;

pub(super) const DAMAGE_SOURCE_COUNT: usize = 4;
pub(super) const RANK_TIMELINE_BUCKETS: usize = 16; // minute buckets 0..15 for a 15-minute run.

pub(super) const UPGRADE_PICK_SHARD: u8 = 0;
pub(super) const UPGRADE_PICK_EVOLUTION: u8 = 1;
pub(super) const UPGRADE_PICK_SKIP: u8 = 2;
pub(super) const UPGRADE_PICK_OVERCLOCK: u8 = 3;
pub(super) const UPGRADE_PICK_ASCENSION: u8 = 4;
pub(super) const UPGRADE_PICK_ARTIFACT: u8 = 5;

pub(super) const PLAYER_SPEED: f32 = 340.0;
pub(super) const PLAYER_RADIUS: f32 = 6.0;

pub(super) const BEAM_LIFETIME: f32 = 0.14;
pub(super) const BEAM_COOLDOWN: f32 = 0.20;

// Dash (scales significantly with PhaseStep + Momentum + PhaseBlade core!).
pub(super) const DASH_DISTANCE: f32 = 125.0;
pub(super) const DASH_DISTANCE_PER_PHASE: f32 = 32.0;
pub(super) const DASH_DISTANCE_PER_MOMENTUM: f32 = 12.0;
pub(super) const DASH_DURATION: f32 = 0.105;
pub(super) const DASH_DURATION_PER_PHASE: f32 = 0.008;
pub(super) const DASH_COOLDOWN: f32 = 3.0;
pub(super) const DASH_BLAST_BASE_RADIUS: f32 = 96.0;
pub(super) const DASH_BLAST_RADIUS_PER_PHASE: f32 = 11.0;
pub(super) const DASH_BLAST_BASE_DAMAGE: f32 = 225.0;
pub(super) const DASH_BLAST_DAMAGE_PER_MOMENTUM: f32 = 20.0;
pub(super) const DASH_BLAST_PUSH: f32 = 260.0;
pub(super) const DASH_BLAST_LIFETIME: f32 = 0.34;
pub(super) const DASH_BLAST_BOSS_DAMAGE_MULT: f32 = 0.45;
pub(super) const DEADEYE_DURATION: f32 = 3.2;
pub(super) const DEADEYE_TIME_SCALE: f32 = 0.32;
pub(super) const DEADEYE_MAX_LOCKS: usize = 6;
pub(super) const SURGE_MAX_ENERGY: f32 = 4.0;
pub(super) const SURGE_DECAY_RATE: f32 = 0.52;
pub(super) const SURGE_HOLD_HIT: f32 = 5.0;
pub(super) const SURGE_HOLD_COMPLETE: f32 = 8.0;
pub(super) const OBELISK_FIRST_TIME: f32 = 75.0;
pub(super) const OBELISK_INTERVAL: f32 = 95.0;
pub(super) const OBELISK_RADIUS: f32 = 115.0;
pub(super) const OBELISK_CAPTURE_TIME: f32 = 7.5;
pub(super) const OBELISK_MAX_LIFE: f32 = 48.0;

// Wave system.
pub(super) const WAVE_DURATION: f32 = 30.0;
pub(super) const BASE_ENEMY_CAP: usize = 300;
pub(super) const ENEMY_CAP_PER_WAVE: usize = 35;
pub(super) const ENEMY_CAP_MULT_PER_WAVE_AFTER_5: f32 = 0.20;
pub(super) const MAX_ENEMIES: usize = 5000;

// Opening on-ramp. A fresh run starts as a trickle and reaches full spawn
// pressure by ONRAMP_DURATION; the enemy cap stays small for the first three
// waves. Late-game pacing (the wave-shape rotation, rank pressure, overdrive)
// is untouched — every on-ramp term is inert past its window.
pub(super) const ONRAMP_DURATION: f32 = 100.0; // seconds until spawn interval reaches steady state
pub(super) const ONRAMP_INTERVAL_BOOST: f32 = 2.2; // spawn-interval multiplier at t = 0
pub(super) const ONRAMP_CAP_BASE: usize = 80; // enemy cap during wave 0
pub(super) const ONRAMP_CAP_PER_WAVE: usize = 75; // cap growth for waves 1-2; full cap at wave 3
pub(super) const BASE_SPAWNS_PER_FRAME: u32 = 4;
pub(super) const MAX_SPAWNS_PER_FRAME: u32 = 14;
pub(super) const RANK_PRESSURE_START: u32 = 10;
pub(super) const RANK_PRESSURE_END: u32 = 30;
pub(super) const SESSION_LENGTH: f32 = 900.0; // 15 minutes
// Rift Rush has fifteen 12-second waves. Each has one eight-second route.
pub(super) const RUSH_LENGTH: f32 = 180.0;
pub(super) const RUSH_WAVE: f32 = 12.0;
pub(super) const RIFT_DELAY: f32 = 2.0;
pub(super) const RIFT_WINDOW: f32 = 8.0;
pub(super) const RIFT_BONUS: u32 = 500;
pub(super) const RUSH_MOMENTUM_SPEED_PER_LEVEL: f32 = 0.12;
pub(super) const RUSH_SHIELD_HP: f32 = 750.0;
pub(super) const OVERDRIVE_START: f32 = 600.0; // 10 minutes
pub(super) const WAVE_CLEAR_BANNER_DURATION: f32 = 1.5;

pub(super) const PARTICLE_COUNT_PER_DEATH: usize = 10;

// XP gems.
pub(super) const GEM_MAGNET_RADIUS: f32 = 100.0;
pub(super) const GEM_COLLECT_RADIUS: f32 = 16.0;
pub(super) const GEM_MAGNET_SPEED: f32 = 400.0;
pub(super) const GEM_LIFETIME: f32 = 20.0;
pub(super) const GEM_VISUAL_RADIUS: f32 = 7.0; // Pickup readability is sacred — gems must pop.
// Player body renders larger than its hitbox: the hero of "you are light"
// needs presence, but the dodge hitbox stays forgiving.
pub(super) const PLAYER_VISUAL_SCALE: f32 = 1.5;

// Player health.
pub(super) const PLAYER_MAX_HP: f32 = 100.0;
pub(super) const IFRAME_DURATION: f32 = 0.33;

// Passive shard scaling.
pub(super) const ARMOR_DR_PER_LEVEL: f32 = 0.08; // up to 48% DR at L6
pub(super) const PRISM_HEART_HP_PER_LEVEL: f32 = 15.0; // +15 max HP and instant heal per level
pub(super) const PRISM_HEART_HEAL_MULT_PER_LEVEL: f32 = 0.10; // +10% level-up heal per level
pub(super) const PHASE_STEP_IFRAME_PER_LEVEL: f32 = 0.12; // +0.12s i-frames per level during dash

// Screen shake.
pub(super) const SHAKE_DEATH_PX: f32 = 3.5;
pub(super) const SHAKE_HIT_PX: f32 = 5.0;
pub(super) const SHAKE_DECAY: f32 = 12.0;

// Cascade chain-kill depth cap.
pub(super) const CASCADE_MAX_DEPTH: u32 = 6;

// Emitter projectile.
pub(super) const EMITTER_RANGE: f32 = 300.0;
pub(super) const EMITTER_FIRE_INTERVAL: f32 = 1.6;
pub(super) const PROJ_SPEED: f32 = 240.0;
pub(super) const PROJ_DAMAGE: f32 = 10.0;
pub(super) const PROJ_RADIUS: f32 = 4.0;
pub(super) const PROJ_LIFETIME: f32 = 4.0;
pub(super) const PULSAR_IDLE_RADIUS: f32 = 11.0;
pub(super) const PULSAR_PULSE_RADIUS: f32 = 42.0;
pub(super) const PULSAR_DRIFT_TIME: f32 = 2.4;
pub(super) const PULSAR_PULSE_TIME: f32 = 0.85;
pub(super) const UMBRA_WEAVE_FREQ: f32 = 3.2;
pub(super) const UMBRA_WEAVE_SPEED: f32 = 48.0;
pub(super) const ORBITER_MIN_RADIUS: f32 = 42.0;
pub(super) const ORBITER_INWARD_SPEED_BASE: f32 = 9.0;
pub(super) const ORBITER_INWARD_SPEED_PER_WAVE: f32 = 0.55;

// Crystal obstacles.
pub(super) const MAX_CRYSTALS: usize = 6;
pub(super) const CRYSTAL_SPAWN_INTERVAL: f32 = 45.0;

pub(super) const BOSS_PROJ_SPEED: f32 = 210.0;
pub(super) const BOSS_PROJ_DAMAGE: f32 = 28.0;
pub(super) const BOSS_SHIELD_BURST_COUNT: u32 = 5;
// Boss HP is tuned per boss against the TTK evidence harness
// (src/game_tests.rs::boss_ttk_report; design band 20-45 s for an on-curve
// build at each milestone). The old blanket BOSS_HP_MULTIPLIER = 4.0 put the
// 5:00 Sentinel at ~171 s for a balanced 12-level build.
//
// Aura sources (Halo contact, Barrier contact, Interference pulses) deal
// AURA_BOSS_DAMAGE_MULT times their listed DPS to bosses only. Their flat
// contact numbers are tuned for crowds and amount to ~100-130 DPS combined,
// which can never finish a five-to-six-figure boss HP pool; the multiplier
// makes close-range builds a real boss archetype without touching how they
// clear regular enemies.
pub(super) const AURA_BOSS_DAMAGE_MULT: f32 = 25.0;
pub(super) const BOSS_REWARD_MULTIPLIER: u32 = 4;
pub(super) const BOSS_REWARD_GEM_BASE_COUNT: u32 = 18;
pub(super) const BOSS_ESCALATION_INTERVAL: f32 = 6.0;
pub(super) const BOSS_ESCALATION_MAX_TIER: u32 = 8;
pub(super) const BOSS_WEAPON_DAMAGE_RANK_MULT: f32 = 0.55;
pub(super) const BOSS_WEAPON_DAMAGE_ESCALATION_MULT: f32 = 0.08;

// Audio event bits (per-frame, cleared at top of update).
pub const AUDIO_RANK_UP: u32 = 1 << 0;
pub const AUDIO_PLAYER_HIT: u32 = 1 << 1;
pub const AUDIO_BOSS_SPAWN: u32 = 1 << 2;
pub const AUDIO_BOSS_PHASE: u32 = 1 << 3;
pub const AUDIO_SHIELD_BREAK: u32 = 1 << 4;
pub const AUDIO_DASH_BLAST: u32 = 1 << 5;
pub const AUDIO_MINE_BURST: u32 = 1 << 6;
pub const AUDIO_STREAK_MILESTONE: u32 = 1 << 7;
pub const AUDIO_EVOLUTION: u32 = 1 << 8;
pub const AUDIO_AIM_HIT: u32 = 1 << 9;
pub const AUDIO_AIM_COMPLETE: u32 = 1 << 10;
pub const AUDIO_AIM_MISS: u32 = 1 << 11;
pub const AUDIO_GHOST_LOCK: u32 = 1 << 12;
pub const AUDIO_GHOST_SHOT: u32 = 1 << 13;
pub const AUDIO_DEADEYE_START: u32 = 1 << 14;
pub const AUDIO_DEADEYE_VOLLEY: u32 = 1 << 15;
pub const AUDIO_OBELISK_CAPTURE: u32 = 1 << 16;
pub const AUDIO_WEAKPOINT_CRIT: u32 = 1 << 17;
pub const AUDIO_SURGE_TIER_UP: u32 = 1 << 18;
pub const AUDIO_RIFT_OPEN: u32 = 1 << 19;
pub const AUDIO_RIFT_TOUCH: u32 = 1 << 20;
pub const AUDIO_RIFT_BURST: u32 = 1 << 21;
pub const AUDIO_RIFT_EXPIRE: u32 = 1 << 22;
pub(super) const AUDIO_THUNDERHEAD: u32 = 1 << 23;
pub(super) const AUDIO_RAZOR_ORBIT: u32 = 1 << 24;
pub(super) const AUDIO_SUNFALL: u32 = 1 << 25;
pub(super) const AUDIO_EVENTIDE: u32 = 1 << 26;
pub(super) const AUDIO_RIFT_STAR: u32 = 1 << 27;
pub(super) const AUDIO_RIFT_GOLD: u32 = 1 << 28;
pub(super) const AUDIO_BURST: u32 = 1 << 29;
pub(super) const AUDIO_PARRY: u32 = 1 << 30;

// GPU SDF shape identifiers packed into CircleInstance::shape.
pub(super) const SHAPE_ORB: f32 = 0.0;
pub(super) const SHAPE_DIAMOND: f32 = 1.0;
pub(super) const SHAPE_HEX: f32 = 2.0;
pub(super) const SHAPE_CHEVRON: f32 = 3.0;
pub(super) const SHAPE_RING: f32 = 4.0;
pub(super) const SHAPE_PRISM: f32 = 5.0;
pub(super) const SHAPE_STAR: f32 = 6.0;
pub(super) const SHAPE_PLAYER: f32 = 7.0;
// 8..=11 carry fusion progress in the fractional part. Keep body IDs in
// sync with the SDF dispatch in web/src/shaders.ts.
pub(super) const SHAPE_DASHER: f32 = 12.0;
pub(super) const SHAPE_SPLITTER: f32 = 13.0;
pub(super) const SHAPE_ORBITER: f32 = 14.0;
pub(super) const SHAPE_EMITTER: f32 = 15.0;
pub(super) const SHAPE_UMBRA: f32 = 16.0;
pub(super) const SHAPE_WEAVER: f32 = 17.0;
pub(super) const SHAPE_REFLECTOR: f32 = 18.0;
pub(super) const SHAPE_ANCHOR: f32 = 19.0;
pub(super) const SHAPE_STALKER: f32 = 20.0;
pub(super) const SHAPE_CARRIER: f32 = 21.0;

// Floating combat popup kinds.
pub(super) const POPUP_NORMAL: f32 = 0.0;
pub(super) const POPUP_CRIT: f32 = 1.0;
pub(super) const POPUP_HEAL: f32 = 2.0;
pub(super) const POPUP_BREAK: f32 = 3.0;
pub(super) const MAX_POPUPS_PER_FRAME: usize = 48;
pub(super) const KILL_STREAK_WINDOW: f32 = 3.4;
pub(super) const ENEMY_SEPARATION_SPEED: f32 = 58.0;
pub(super) const BOSS_CLEAR_RADIUS: f32 = 260.0;

// Boss milestones (6 distinct multi-phase bosses across a 15-minute run!).
pub(super) const LATTICE_SPAWN_TIME: f32 = 150.0; // 2:30
pub(super) const LATTICE_HP: f32 = 36_000.0;
pub(super) const LATTICE_RADIUS: f32 = 42.0;
pub(super) const LATTICE_SPOKE_LENGTH: f32 = 250.0;
pub(super) const LATTICE_RELAY_DIST: f32 = 148.0;
pub(super) const SENTINEL_SPAWN_TIME: f32 = 300.0; // 5:00
pub(super) const SOVEREIGN_SPAWN_TIME: f32 = 450.0; // 7:30
pub(super) const SOVEREIGN_HP: f32 = 155_000.0;
pub(super) const SOVEREIGN_RADIUS: f32 = 34.0;
pub(super) const SOVEREIGN_DECOY_ORBIT: f32 = 115.0;
pub(super) const HYDRA_SPAWN_TIME: f32 = 600.0; // 10:00
pub(super) const ECLIPSE_SPAWN_TIME: f32 = 750.0; // 12:30
pub(super) const ECLIPSE_HP: f32 = 460_000.0;
pub(super) const ECLIPSE_RADIUS: f32 = 48.0;
pub(super) const HYDRA_HP_PER_LOBE: f32 = 100_000.0;
pub(super) const HYDRA_ORBIT_RADIUS: f32 = 58.0;
pub(super) const HYDRA_ORBIT_SPEED: f32 = 0.55;
pub(super) const HYDRA_LOBE_RADIUS: f32 = 20.0;
pub(super) const HYDRA_CONTACT_DAMAGE: f32 = 45.0;
pub(super) const HYDRA_BODY_SPEED: f32 = 65.0;
pub(super) const HYDRA_FIRE_INTERVAL: f32 = 1.3;
pub(super) const HYDRA_LOBE_COLORS: [[f32; 3]; 3] = [[1.0, 0.22, 0.18], [0.18, 1.0, 0.32], [0.28, 0.52, 1.0]];
pub(super) const HYDRA_LOBE_ADDS: [EnemyKind; 3] = [EnemyKind::Dasher, EnemyKind::Emitter, EnemyKind::Orbiter];
pub(super) const BOSS_TELEGRAPH_TIME: f32 = 2.0;
pub(super) const BOSS_DEATH_TIME: f32 = 1.0;
pub(super) const BOSS_POST_BREATHER: f32 = 3.0;
pub(super) const BOSS_SPAWN_SOFT_CAP: usize = 45;
pub(super) const SENTINEL_HP: f32 = 62_000.0;
pub(super) const SENTINEL_RADIUS: f32 = 46.0;
pub(super) const SENTINEL_BASE_SPEED: f32 = 44.0;
pub(super) const SENTINEL_SHIELD_HP: f32 = 4_400.0;
pub(super) const SENTINEL_SHIELD_RADIUS: f32 = 12.0;
pub(super) const SENTINEL_SHIELD_ORBIT: f32 = 72.0;
pub(super) const SENTINEL_SHIELD_SPIN: f32 = 1.35;
pub(super) const VOID_PRISM_SPAWN_TIME: f32 = 840.0; // 14:00 apex finale!
pub(super) const VOID_PRISM_HP: f32 = 700_000.0;
pub(super) const VOID_PRISM_RADIUS: f32 = 50.0;
pub(super) const VOID_PRISM_BASE_SPEED: f32 = 34.0;
pub(super) const VOID_PRISM_P2_SPEED: f32 = 55.0;
pub(super) const VOID_PRISM_CONTACT_DAMAGE: f32 = 60.0;
pub(super) const VOID_PRISM_P2_CONTACT_DAMAGE: f32 = 78.0;
pub(super) const VOID_PRISM_SHOCKWAVE_INTERVAL_P1: f32 = 2.0;
pub(super) const VOID_PRISM_SHOCKWAVE_INTERVAL_P2: f32 = 1.2;
pub(super) const VOID_PRISM_SHOCKWAVE_MAX_RADIUS: f32 = 380.0;
pub(super) const VOID_PRISM_SHOCKWAVE_DAMAGE: f32 = 30.0;
pub(super) const VOID_PRISM_PULL_STRENGTH: f32 = 150.0;
pub(super) const VOID_SHOCKWAVE_IFRAME_DURATION: f32 = 0.25;

// Traversable globe.
// World x/y coordinates are arc lengths on an equirectangular chart:
// x = longitude * radius, y = latitude * radius. Longitude wraps; crossing a
// pole reflects latitude and rotates longitude 180 degrees.
pub(super) const GLOBE_RADIUS: f32 = 1200.0;
pub(super) const CRYSTAL_FIRST_WAVE: u32 = 3;

// Shard-specific constants. Split / Mirror / Chromatic / Lens / Refract
// all live in the shards module; these are for the runtime-side shards.
pub(super) const HALO_DPS: f32 = 38.0;

pub(super) const INTERFERENCE_DPS: f32 = 60.0;
pub(super) const INTERFERENCE_RING_THICKNESS: f32 = 12.0;

// Siphon: HP healed per beam hit (scaled by level).
pub(super) const SIPHON_HEAL_PER_HIT: f32 = 1.0;
pub(super) const SIPHON_MAX_HEAL_PER_SALVO: f32 = 8.0;

// Frost: slow duration per level.
pub(super) const FROST_SLOW_DURATION: f32 = 1.2;
pub(super) const FROST_SLOW_FACTOR: f32 = 0.4; // speed multiplier when frozen

// Barrier: shield HP per level, regen rate.
pub(super) const BARRIER_HP_PER_LEVEL: f32 = 18.0;
pub(super) const BARRIER_REGEN_PER_SEC: f32 = 2.0;
pub(super) const BARRIER_CONTACT_DPS: f32 = 50.0;
pub(super) const BARRIER_RADIUS: f32 = 50.0;

// Thorns: beams fired when taking damage.
pub(super) const THORNS_BEAMS_PER_LEVEL: u8 = 3;
pub(super) const THORNS_BEAM_REACH: f32 = 200.0;
pub(super) const THORNS_BEAM_DAMAGE: f32 = 40.0;
pub(super) const THORNS_BEAM_THICKNESS: f32 = 2.0;
pub(super) const THORNS_BEAM_LIFETIME: f32 = 0.12;

pub(super) const ECHO_DELAY: f32 = 0.08;
pub(super) const AFTERIMAGE_ENGINE_DELAYS: [f32; 2] = [0.06, 0.16];
pub(super) const AFTERIMAGE_ENGINE_PARTICLES: u32 = 14;
pub(super) const MAGNET_RADIUS_PER_LEVEL: f32 = 45.0;
pub(super) const MAGNET_SPEED_PER_LEVEL: f32 = 70.0;
pub(super) const MOMENTUM_SPEED_PER_LEVEL: f32 = 0.16;
pub(super) const MOMENTUM_DASH_REDUCTION_PER_LEVEL: f32 = 0.0375;

// Blizzard: frost field dropped on frozen enemy death.
pub(super) const BLIZZARD_FIELD_RADIUS: f32 = 72.0;
pub(super) const BLIZZARD_FIELD_LIFETIME: f32 = 2.8;
pub(super) const MAX_FROST_FIELDS: usize = 12;
pub(super) const WHITEOUT_FIELD_RADIUS: f32 = 108.0;
pub(super) const WHITEOUT_FIELD_LIFETIME: f32 = 4.2;
pub(super) const WHITEOUT_STARBURST_BEAMS: u8 = 8;
pub(super) const WHITEOUT_STARBURST_REACH: f32 = 155.0;
pub(super) const WHITEOUT_STARBURST_DAMAGE: f32 = 28.0;
pub(super) const WHITEOUT_STARBURST_THICKNESS: f32 = 2.4;
pub(super) const WHITEOUT_STARBURST_LIFETIME: f32 = 0.16;
pub(super) const WHITEOUT_MAX_CHAIN_DEPTH: u32 = 3;

// Kaleidoscope: radial great-circle burst on every primary fire.
pub(super) const KALEIDOSCOPE_BEAMS: usize = 12;
pub(super) const KALEIDOSCOPE_REACH: f32 = 260.0;
pub(super) const KALEIDOSCOPE_DAMAGE: f32 = 30.0;
pub(super) const KALEIDOSCOPE_THICKNESS: f32 = 2.2;
pub(super) const KALEIDOSCOPE_LIFETIME: f32 = 0.12;

// Singularity: Interference pulses become powerful gravity wells.
pub(super) const SINGULARITY_PULL_MULT: f32 = 3.0;
pub(super) const SINGULARITY_PULL_RANGE_BONUS: f32 = 180.0;
pub(super) const SINGULARITY_DAMAGE_MULT: f32 = 1.75;

// Solar Crown: Halo contacts regen barrier; barrier hits flare halos.
pub(super) const SOLAR_CROWN_BARRIER_REGEN_PER_CONTACT: f32 = 8.0;
pub(super) const SOLAR_CROWN_FLARE_PARTICLES: u32 = 6;

pub(super) const PRISM_CANNON_INTERVAL: f32 = 1.8;
pub(super) const PRISM_CANNON_DAMAGE_MULT: f32 = 4.0;
pub(super) const PRISM_CANNON_THICKNESS_MULT: f32 = 3.5;
pub(super) const BLOOD_PACT_RANGE: f32 = 90.0;
pub(super) const SPAWN_GRACE: f32 = 0.50;
pub(super) const FROZEN_ORBIT_TRAIL_INTERVAL: f32 = 0.35;
pub(super) const FROZEN_ORBIT_TRAIL_RADIUS: f32 = 28.0;
pub(super) const FROZEN_ORBIT_TRAIL_LIFETIME: f32 = 1.2;

pub(super) const DIFFRACT_MINI_DAMAGE: f32 = 35.0;
pub(super) const DIFFRACT_MINI_REACH: f32 = 95.0;
pub(super) const DIFFRACT_MINI_THICKNESS: f32 = 1.7;
pub(super) const DIFFRACT_MINI_LIFETIME: f32 = 0.10;

pub(super) const CASCADE_DAMAGE: f32 = 40.0;
pub(super) const CASCADE_REACH: f32 = 130.0;
pub(super) const CASCADE_THICKNESS: f32 = 2.0;
pub(super) const CASCADE_LIFETIME: f32 = 0.14;

// --- Altitude ---

pub(super) const MINI_BOSS_BASE_INTERVAL: f32 = 52.0;
pub(super) const MINI_BOSS_MIN_INTERVAL: f32 = 24.0;
pub(super) const MINI_BOSS_ACTIVE_CAP_LATE: usize = 2;
pub(super) const MINI_BOSS_XP_BASE: u32 = 18;

// Extra weapon shards.
pub(super) const ARC_BASE_INTERVAL: f32 = 1.15;
pub(super) const ARC_CHAIN_RANGE: f32 = 240.0;
pub(super) const ARC_BASE_DAMAGE: f32 = 34.0;
pub(super) const ARC_DAMAGE_PER_LEVEL: f32 = 8.0;
pub(super) const ARC_BEAM_LIFETIME: f32 = 0.10;
pub(super) const ARC_BEAM_THICKNESS: f32 = 2.0;
pub(super) const MINE_BASE_INTERVAL: f32 = 1.9;
pub(super) const MINE_BASE_RADIUS: f32 = 130.0;
pub(super) const MINE_RADIUS_GROWTH: f32 = 1.12;
pub(super) const MINE_COUNT_GROWTH: f32 = 1.50;
pub(super) const MINE_BASE_DAMAGE: f32 = 135.0;
pub(super) const MINE_DAMAGE_GROWTH: f32 = 1.32;
pub(super) const MINE_BASE_IMPULSE: f32 = 125.0;
pub(super) const MINE_MAX_COUNT: u32 = 18;
pub(super) const MINE_PULSE_LIFETIME: f32 = 0.55;
pub(super) const MINE_TRIPWIRE_BASE_BEAMS: u32 = 6;
pub(super) const MINE_TRIPWIRE_DAMAGE: f32 = 34.0;
pub(super) const MINE_TRIPWIRE_REACH_MULT: f32 = 0.68;
pub(super) const LANCE_BASE_INTERVAL: f32 = 2.9;
pub(super) const LANCE_REACH: f32 = 620.0;
pub(super) const LANCE_BASE_DAMAGE: f32 = 130.0;
pub(super) const LANCE_DAMAGE_PER_LEVEL: f32 = 42.0;
pub(super) const LANCE_THICKNESS: f32 = 5.0;

pub(super) const POLAR_BOUNDARY_Y: f32 = GLOBE_RADIUS * 1.0; // |y| > this = polar zone

// Dash-jump arc. Every dash launches a brief hop; altitude = sin(t/T * π).
// Phase Step extends jump duration by 35% per level (up to ~2.4× at L6).
pub(super) const JUMP_DURATION: f32 = 0.55;

// --- VoidShell ---
pub(super) const VOID_SHELL_RADIUS: f32 = 11.0;
pub(super) const VOID_SHELL_DESCENT_TIME: f32 = 2.5; // seconds to descend from alt 1.0 to 0.0
pub(super) const VOID_SHELL_LAND_DAMAGE: f32 = 18.0; // area damage on landing
pub(super) const VOID_SHELL_LAND_RADIUS_DAMAGE: f32 = 70.0; // player must be within this to take damage
pub(super) const VOID_SHELL_INTERCEPT_ALTITUDE: f32 = 0.45; // player must be above this to intercept
