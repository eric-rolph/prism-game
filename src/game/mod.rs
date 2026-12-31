//! Game state and update logic.
//!
//! The simulation is organized into cohesive domain submodules under `src/game/`
//! that share `Game`'s private state via inherent `impl Game` blocks while keeping
//! internals encapsulated behind the crate's public `Game` API.

mod aim;
mod anomaly;
mod boss;
mod combat;
mod blitz;
mod burst;
mod crossfire;
mod constants;
mod enemies;
mod finale;
mod swarms;
mod fusion;
mod fleet;
mod globe;
mod gpu_swarm;
mod loot;
mod progression;
mod render;
mod rush;
mod update;
mod weapons;
mod wing;

#[cfg(test)]
#[path = "../game_tests.rs"]
mod game_tests;

use crate::entities::{
    Beam, Boss, BossKind, BossState, Crystal, Enemy, EnemyKind, EnemyState, FrostField,
    GhostProfile, Halo, InterferencePulse, MiniBossKind, Particle, Player, PrismCore,
    PrismObelisk, Projectile, PulseKind, VoidShell, VoidShockwave, XpGem, ENEMY_KIND_COUNT,
};
use crate::math::Rng;
#[cfg(test)]
use crate::shards::compose_salvo;
use crate::shards::{
    BeamRequest, EvolutionKind, Inventory, OverclockKind, ShardKind, SpectralBand,
    UpgradeOffer, SYNERGY_COUNT,
};
use crate::spatial::SpatialGrid;
use crate::{AimTargetInstance, BeamInstance, CircleInstance, DamagePopup};
use glam::Vec2;

use constants::*;
use enemies::enemy_stats;
#[cfg(test)]
use enemies::WaveShape;
use globe::*;
use progression::xp_for_rank;

pub use constants::{
    AUDIO_AIM_COMPLETE, AUDIO_AIM_HIT, AUDIO_AIM_MISS, AUDIO_BOSS_PHASE, AUDIO_BOSS_SPAWN,
    AUDIO_DASH_BLAST, AUDIO_DEADEYE_START, AUDIO_DEADEYE_VOLLEY, AUDIO_EVOLUTION,
    AUDIO_GHOST_LOCK, AUDIO_GHOST_SHOT, AUDIO_MINE_BURST, AUDIO_OBELISK_CAPTURE,
    AUDIO_PLAYER_HIT, AUDIO_RANK_UP, AUDIO_SHIELD_BREAK, AUDIO_STREAK_MILESTONE,
    AUDIO_RIFT_BURST, AUDIO_RIFT_EXPIRE, AUDIO_RIFT_OPEN, AUDIO_RIFT_TOUCH,
    AUDIO_SURGE_TIER_UP, AUDIO_WEAKPOINT_CRIT,
};

#[derive(Copy, Clone)]
enum DamageSource {
    EnemyContact = 0,
    Projectile = 1,
    BossContact = 2,
    VoidShockwave = 3,
}

impl DamageSource {
    fn as_index(self) -> usize {
        self as usize
    }
}

#[derive(Copy, Clone)]
struct UpgradePick {
    time: f32,
    offer_type: u8,
    offer_index: i32,
}

#[derive(Copy, Clone, PartialEq, Eq)]
enum AimDrillKind {
    Flick = 0,
    Track = 1,
    Micro = 2,
}

#[derive(Copy, Clone)]
struct AimTarget {
    pos: Vec2,
    radius: f32,
    kind: AimDrillKind,
    life: f32,
    max_life: f32,
    progress: f32,
    step: u32,
    total: u32,
    orbit_angle: f32,
    orbit_radius: f32,
    strafe_phase: f32,
    strafe_sign: f32,
    ghost_id: i32,
    golden: bool,
    warned: bool,
}

pub struct Game {
    time: f32,
    screen_size: Vec2,

    player: Player,
    enemies: Vec<Enemy>,
    dead_enemies: Vec<Enemy>,
    fleet: fleet::Fleet,
    crossfire: crossfire::Crossfire,
    burst: burst::Burst,
    wing: wing::Wing,
    swarms: swarms::SwarmDirector,
    gpu_swarm: gpu_swarm::Swarm,
    beams: Vec<Beam>,
    particles: Vec<Particle>,
    halos: Vec<Halo>,
    aura_normals: Vec<(glam::Vec3, bool)>,
    pulses: Vec<InterferencePulse>,
    frost_fields: Vec<FrostField>,
    gems: Vec<XpGem>,
    projectiles: Vec<Projectile>,
    crystals: Vec<Crystal>,
    boss: Option<Boss>,
    boss_trial: Option<boss::challenge::Trial>,
    finale: finale::Finale,

    input: Vec2,
    player_vel: Vec2,
    jump_timer: f32, // counts down from JUMP_DURATION; altitude = sin(t/T * π)
    dash_input: bool,
    overdrive_input: bool,
    prism_core: PrismCore,
    seed: u32,
    anomaly: anomaly::State,
    rng: Rng,

    fire_timer: f32,
    camera: Vec2,
    player_frame: GlobeFrame,

    // Wave system.
    wave: u32,
    wave_timer: f32,
    spawn_timer: f32,
    wave_clear_timer: f32,
    crystal_spawn_timer: f32,

    // Progression.
    inventory: Inventory,
    fusion: fusion::FusionState,
    loot: loot::Loot,
    cascade_rays: usize,
    beam_scratch: combat::BeamScratch,
    xp: u32,
    rank: u32,
    kills_total: u32,

    pending_echoes: Vec<f32>,
    pending_afterimages: Vec<(f32, Vec2)>,
    interference_timer: f32,
    arc_timer: f32,
    mine_timer: f32,
    lance_timer: f32,

    // Level-up modal & Relic Chest state.
    leveling_up: bool,
    level_choices: [Option<UpgradeOffer>; 3],
    reroll_charges: u32,
    banish_charges: u32,
    relic_chest_active: bool,
    pending_relic_chests: u32,
    overclock_dmg_stacks: u32,
    overclock_cadence_stacks: u32,
    overclock_phase_stacks: u32,
    overclock_count: u32,

    // Death / game-over state.
    dead: bool,
    score: u32,

    halo_trail_timer: f32,
    wave_event_fired: bool,
    rush: Option<rush::RiftRush>,
    blitz: Option<blitz::Blitz>,
    prism_cannon_timer: f32,
    lattice_spawned: bool,
    sentinel_spawned: bool,
    sovereign_spawned: bool,
    hydra_spawned: bool,
    eclipse_spawned: bool,
    void_prism_spawned: bool,
    void_cleared: bool,
    boss_breather_timer: f32,
    mini_boss_timer: f32,
    boss_kills: u32,
    void_shockwaves: Vec<VoidShockwave>,
    void_shells: Vec<VoidShell>,
    obelisk: Option<PrismObelisk>,
    obelisk_timer: f32,
    obelisks_captured: u32,
    next_weaver_link_id: u32,

    // Run telemetry (reset on restart, read at death/victory).
    damage_taken: f32,
    barrier_absorbed: f32,
    gems_collected: u32,
    kills_by_kind: [u32; ENEMY_KIND_COUNT],
    peak_rank: u32,
    damage_by_source: [f32; DAMAGE_SOURCE_COUNT],
    death_cause: Option<DamageSource>,
    rank_timeline: [u32; RANK_TIMELINE_BUCKETS],
    upgrade_pick_order: Vec<UpgradePick>,
    skip_count: u32,
    reroll_count: u32,
    synergy_times: [f32; SYNERGY_COUNT],
    max_enemies_observed: u32,
    max_circles_observed: u32,
    max_beams_observed: u32,

    // Per-frame audio event counters — cleared at the top of every update().
    audio_beam_count: u32,
    audio_kill_count: u32,
    audio_gem_count: u32,
    audio_event_bits: u32,

    // Screen shake (accumulated amplitude, decays per frame).
    shake_amount: f32,
    shake_offset: Vec2,

    // Combat juice, combo streak, visual flashes & endless mode.
    kill_streak: u32,
    kill_streak_timer: f32,
    peak_kill_streak: u32,
    screen_flash: f32,
    damage_flash: f32,
    hit_stop_pulse: f32,
    next_burst_fx: f32,
    total_damage_dealt: f32,
    endless_mode: bool,
    endless_boss_cycle: u32,
    next_endless_boss_time: f32,

    // Spatial hash grid for O(N) soft-separation & broadphase collision queries.
    spatial: SpatialGrid,
    spatial_origin: Vec2,
    spatial_count: usize,
    spatial_dirty: bool,

    // Hit-flash: list of enemy indices that were hit this frame (used by draw).
    hit_flash_positions: Vec<Vec2>,

    // Per-frame floating combat popups (world pos, value, kind), projected into popup_buf.
    raw_popups: Vec<(Vec2, f32, f32)>,
    popup_buf: Vec<DamagePopup>,

    // FPS Aim-Trainer ("Prism Focus") state & Resonance Nodes (only spawns once mouse/right-stick active).
    aim_screen_offset: Vec2,
    aim_active: bool,
    aim_clicked: bool,
    aim_held: bool,
    aim_fire_cooldown: f32,
    aim_drill_cooldown: f32,
    aim_next_drill: u32,
    aim_tier: u32,
    aim_tier_progress: i32,
    aim_combo: u32,
    peak_aim_combo: u32,
    aim_hits: u32,
    aim_shots: u32,
    aim_drills_completed: u32,
    aim_tracking_active: bool,
    aim_track_progress: f32,
    aim_hovering_target: bool,
    aim_last_hit_pos: Option<Vec2>,
    aim_targets: Vec<AimTarget>,
    aim_target_buf: Vec<AimTargetInstance>,
    // Cumulative Optical Mastery, Ghost Sniper Roster & RMB Dead-Eye Overdrive.
    optical_stacks: u32,
    ghost_duels_won: u32,
    ghost_snipes_taken: u32,
    overdrive_charge: f32,
    deadeye_timer: f32,
    deadeye_locks: Vec<Vec2>,
    ghost_profiles: Vec<GhostProfile>,
    active_ghost_id: i32,
    active_ghost_golden: bool,
    pending_sniper_echoes: Vec<(f32, Vec2, f32)>,
    spectral_salvo_counter: u32,
    // Active Resonance Surge Power-Up fueled immediately by engaging the Aim Trainer / Ghost Duels.
    surge_energy: f32,
    surge_hold_timer: f32,
    surge_peak_tier: u32,

    // Draw buffers, rebuilt every frame.
    circle_buf: Vec<CircleInstance>,
    beam_buf: Vec<BeamInstance>,
}

fn default_ghost_profiles() -> Vec<GhostProfile> {
    vec![
        GhostProfile { id: 0, core: 0, style: 0, peak_rank: 34, aim_tier: 4, hue: 0.91 },
        GhostProfile { id: 1, core: 1, style: 1, peak_rank: 41, aim_tier: 6, hue: 0.86 },
        GhostProfile { id: 2, core: 3, style: 2, peak_rank: 38, aim_tier: 5, hue: 0.95 },
        GhostProfile { id: 3, core: 2, style: 0, peak_rank: 47, aim_tier: 7, hue: 0.89 },
        GhostProfile { id: 4, core: 0, style: 1, peak_rank: 29, aim_tier: 3, hue: 0.93 },
        GhostProfile { id: 5, core: 3, style: 2, peak_rank: 52, aim_tier: 8, hue: 0.84 },
        GhostProfile { id: 6, core: 1, style: 0, peak_rank: 44, aim_tier: 6, hue: 0.96 },
        GhostProfile { id: 7, core: 2, style: 1, peak_rank: 60, aim_tier: 9, hue: 0.88 },
    ]
}

impl Game {
    pub fn new(w: f32, h: f32, seed: u32) -> Self {
        Self {
            time: 0.0,
            screen_size: Vec2::new(w.max(1.0), h.max(1.0)),
            player: Player {
                pos: Vec2::ZERO,
                radius: PLAYER_RADIUS,
                speed: PLAYER_SPEED,
                hp: PLAYER_MAX_HP,
                max_hp: PLAYER_MAX_HP,
                iframe_timer: 0.0,
                altitude: 0.0,
                dash_cooldown: 0.0,
                dash_timer: 0.0,
                dash_duration_active: DASH_DURATION,
                dash_distance_active: DASH_DISTANCE,
                dash_dir: Vec2::ZERO,
                barrier_hp: 0.0,
                barrier_max: 0.0,
            },
            enemies: Vec::with_capacity(256),
            dead_enemies: Vec::new(),
            fleet: fleet::Fleet::default(),
            crossfire: crossfire::Crossfire::default(),
            burst: burst::Burst::default(),
            wing: wing::Wing::default(),
            swarms: swarms::SwarmDirector::default(),
            gpu_swarm: gpu_swarm::Swarm::default(),
            aura_normals: Vec::new(),
            beams: Vec::with_capacity(256),
            particles: Vec::with_capacity(1024),
            halos: Vec::new(),
            pulses: Vec::with_capacity(16),
            frost_fields: Vec::new(),
            gems: Vec::with_capacity(256),
            projectiles: Vec::with_capacity(64),
            crystals: Vec::new(),
            boss: None,
            boss_trial: None,
            finale: finale::Finale::default(),
            input: Vec2::ZERO,
            player_vel: Vec2::ZERO,
            jump_timer: 0.0,
            dash_input: false,
            overdrive_input: false,
            prism_core: PrismCore::SniperLens,
            seed,
            anomaly: anomaly::State::default(),
            rng: Rng::new(seed),
            fire_timer: 0.0,
            camera: Vec2::ZERO,
            player_frame: GlobeFrame::from_pos(Vec2::ZERO),
            wave: 0,
            wave_timer: 0.0,
            spawn_timer: 0.5,
            wave_clear_timer: 0.0,
            crystal_spawn_timer: CRYSTAL_SPAWN_INTERVAL,
            inventory: Inventory::default(),
            fusion: fusion::FusionState::default(),
            loot: loot::Loot::default(),
            cascade_rays: 0,
            beam_scratch: combat::BeamScratch::default(),
            xp: 0,
            rank: 0,
            kills_total: 0,
            pending_echoes: Vec::new(),
            pending_afterimages: Vec::new(),
            interference_timer: 0.0,
            arc_timer: 0.0,
            mine_timer: 0.0,
            lance_timer: 0.0,
            leveling_up: false,
            level_choices: [None; 3],
            reroll_charges: 2,
            banish_charges: 2,
            relic_chest_active: false,
            pending_relic_chests: 0,
            overclock_dmg_stacks: 0,
            overclock_cadence_stacks: 0,
            overclock_phase_stacks: 0,
            overclock_count: 0,
            dead: false,
            score: 0,
            shake_amount: 0.0,
            shake_offset: Vec2::ZERO,
            kill_streak: 0,
            kill_streak_timer: 0.0,
            peak_kill_streak: 0,
            screen_flash: 0.0,
            damage_flash: 0.0,
            hit_stop_pulse: 0.0,
            next_burst_fx: 0.0,
            total_damage_dealt: 0.0,
            endless_mode: false,
            endless_boss_cycle: 0,
            next_endless_boss_time: SESSION_LENGTH + 150.0,
            spatial: SpatialGrid::new(),
            spatial_origin: Vec2::ZERO,
            spatial_count: 0,
            spatial_dirty: true,
            hit_flash_positions: Vec::new(),
            raw_popups: Vec::with_capacity(MAX_POPUPS_PER_FRAME),
            popup_buf: Vec::with_capacity(MAX_POPUPS_PER_FRAME),
            aim_screen_offset: Vec2::ZERO,
            aim_active: false,
            aim_clicked: false,
            aim_held: false,
            aim_fire_cooldown: 0.0,
            aim_drill_cooldown: 1.4,
            aim_next_drill: 0,
            aim_tier: 1,
            aim_tier_progress: 0,
            aim_combo: 0,
            peak_aim_combo: 0,
            aim_hits: 0,
            aim_shots: 0,
            aim_drills_completed: 0,
            aim_tracking_active: false,
            aim_track_progress: 0.0,
            aim_hovering_target: false,
            aim_last_hit_pos: None,
            aim_targets: Vec::with_capacity(8),
            aim_target_buf: Vec::with_capacity(14),
            optical_stacks: 0,
            ghost_duels_won: 0,
            ghost_snipes_taken: 0,
            overdrive_charge: 0.0,
            deadeye_timer: 0.0,
            deadeye_locks: Vec::with_capacity(DEADEYE_MAX_LOCKS),
            ghost_profiles: default_ghost_profiles(),
            active_ghost_id: -1,
            active_ghost_golden: false,
            pending_sniper_echoes: Vec::new(),
            spectral_salvo_counter: 0,
            surge_energy: 0.0,
            surge_hold_timer: 0.0,
            surge_peak_tier: 0,
            halo_trail_timer: 0.0,
            wave_event_fired: false,
            rush: None,
            blitz: None,
            prism_cannon_timer: 0.0,
            damage_taken: 0.0,
            barrier_absorbed: 0.0,
            gems_collected: 0,
            kills_by_kind: [0; ENEMY_KIND_COUNT],
            peak_rank: 0,
            damage_by_source: [0.0; DAMAGE_SOURCE_COUNT],
            death_cause: None,
            rank_timeline: [0; RANK_TIMELINE_BUCKETS],
            upgrade_pick_order: Vec::new(),
            skip_count: 0,
            reroll_count: 0,
            synergy_times: [-1.0; SYNERGY_COUNT],
            max_enemies_observed: 0,
            max_circles_observed: 0,
            max_beams_observed: 0,
            audio_beam_count: 0,
            audio_kill_count: 0,
            audio_gem_count: 0,
            audio_event_bits: 0,
            lattice_spawned: false,
            sentinel_spawned: false,
            sovereign_spawned: false,
            hydra_spawned: false,
            eclipse_spawned: false,
            void_prism_spawned: false,
            void_cleared: false,
            boss_breather_timer: 0.0,
            mini_boss_timer: MINI_BOSS_BASE_INTERVAL,
            boss_kills: 0,
            void_shockwaves: Vec::new(),
            void_shells: Vec::new(),
            obelisk: None,
            obelisk_timer: OBELISK_FIRST_TIME,
            obelisks_captured: 0,
            next_weaver_link_id: 1,
            circle_buf: Vec::with_capacity(1024),
            beam_buf: Vec::with_capacity(256),
        }
    }

    pub fn resize(&mut self, w: f32, h: f32) {
        self.screen_size = Vec2::new(w.max(1.0), h.max(1.0));
    }

    pub fn set_input(&mut self, x: f32, y: f32) {
        let v = Vec2::new(x, y);
        self.input = if v.length_squared() > 1.0 {
            v.normalize()
        } else {
            v
        };
    }

    pub fn set_dash_input(&mut self, pressed: bool) {
        self.dash_input = pressed;
    }

    pub fn set_overdrive_input(&mut self, pressed: bool) {
        if pressed {
            self.overdrive_input = true;
        }
    }

    pub fn set_prism_core(&mut self, core_idx: u8) {
        let core = PrismCore::from_index(core_idx);
        self.prism_core = core;
        // Apply starter loadout only on a fresh run (rank 0 & time == 0).
        if self.time < 0.05 && self.rank == 0 && self.inventory.levels.iter().all(|&l| l == 0) {
            match core {
                PrismCore::SniperLens => {
                    self.inventory.upgrade(ShardKind::Lens);
                    self.inventory.upgrade(ShardKind::Refract);
                }
                PrismCore::PhaseBlade => {
                    self.inventory.upgrade(ShardKind::PhaseStep);
                    self.inventory.upgrade(ShardKind::PhaseStep);
                    self.inventory.upgrade(ShardKind::Momentum);
                }
                PrismCore::RefractionNova => {
                    self.inventory.upgrade(ShardKind::Split);
                    self.inventory.upgrade(ShardKind::Mirror);
                }
                PrismCore::ResonanceConduit => {
                    self.inventory.upgrade(ShardKind::Cascade);
                    self.inventory.upgrade(ShardKind::Arc);
                    self.optical_stacks = self.optical_stacks.max(2);
                    self.reroll_charges = self.reroll_charges.max(3);
                    self.banish_charges = self.banish_charges.max(3);
                }
            }
        }
    }

    pub fn prism_core(&self) -> u8 {
        self.prism_core as u8
    }

    pub fn clear_ghost_profiles(&mut self) {
        self.ghost_profiles.clear();
    }

    pub fn register_ghost_profile(
        &mut self,
        id: u32,
        core: u8,
        style: u8,
        peak_rank: u32,
        aim_tier: u32,
        hue: f32,
    ) {
        self.ghost_profiles.push(GhostProfile {
            id,
            core: core.min(3),
            style: style % 3,
            peak_rank: peak_rank.clamp(1, 999),
            aim_tier: aim_tier.clamp(1, 10),
            hue: hue.rem_euclid(1.0),
        });
    }

    pub fn set_aim_input(
        &mut self,
        offset_x: f32,
        offset_y: f32,
        active: bool,
        clicked: bool,
        held: bool,
    ) {
        self.aim_screen_offset = Vec2::new(offset_x, offset_y);
        if active {
            self.aim_active = true;
        }
        if clicked {
            self.aim_clicked = true;
        }
        self.aim_held = held;
    }

    pub fn player_altitude(&self) -> f32 {
        self.player.altitude
    }

    pub fn dash_cooldown_pct(&self) -> f32 {
        (self.player.dash_cooldown / self.dash_cooldown_duration()).clamp(0.0, 1.0)
    }

    fn effective_player_speed(&self) -> f32 {
        let momentum = self.inventory.level(ShardKind::Momentum) as f32;
        let phase_oc = 1.0 + self.overclock_phase_stacks as f32 * 0.14;
        let surge_tier = self.surge_tier() as f32;
        let surge_speed = 1.0 + surge_tier * (0.075 + momentum * 0.015);
        // Rush has short, precise turns between rifts. Keep stacked Momentum
        // steerable on that smaller course without shortening the dash.
        let per_level = if self.is_rush() {
            RUSH_MOMENTUM_SPEED_PER_LEVEL
        } else {
            MOMENTUM_SPEED_PER_LEVEL
        };
        self.player.speed * (1.0 + momentum * per_level) * phase_oc * surge_speed
    }

    pub fn dash_distance_px(&self) -> f32 {
        let phase = self.inventory.level(ShardKind::PhaseStep) as f32;
        let momentum = self.inventory.level(ShardKind::Momentum) as f32;
        let core_mult = if self.prism_core == PrismCore::PhaseBlade {
            1.25
        } else {
            1.0
        };
        (DASH_DISTANCE
            + phase * DASH_DISTANCE_PER_PHASE
            + momentum * DASH_DISTANCE_PER_MOMENTUM
            + self.overclock_phase_stacks as f32 * 36.0)
            * core_mult
    }

    fn dash_duration_sec(&self) -> f32 {
        let phase = self.inventory.level(ShardKind::PhaseStep) as f32;
        DASH_DURATION + phase * DASH_DURATION_PER_PHASE
    }

    fn dash_cooldown_duration(&self) -> f32 {
        let momentum = self.inventory.level(ShardKind::Momentum) as f32;
        let core_mult = if self.prism_core == PrismCore::PhaseBlade {
            0.85
        } else {
            1.0
        };
        DASH_COOLDOWN
            * (1.0 - momentum * MOMENTUM_DASH_REDUCTION_PER_LEVEL).max(0.50)
            * core_mult
    }

    pub fn optical_stacks(&self) -> u32 {
        self.optical_stacks
    }

    /// Permanent cumulative Optical Precision milestones unlocked during a run:
    /// bit 0 (3+):  WEAKPOINT SIGHT — Boss & Elite crit weakpoints illuminated (3× sniper DMG)
    /// bit 1 (7+):  PRISM RICOCHET — Sniper hits bounce to nearby enemies/boss weakpoints
    /// bit 2 (12+): PHASE REFUND — Counter-sniping Ghost Phantoms refunds 65–100% Dash cooldown
    /// bit 3 (20+): SPECTRAL OVERCLOCK — Every 4th auto-salvo fires a synced precision rail at cursor
    pub fn optical_perk_bits(&self) -> u32 {
        let mut bits = 0u32;
        if self.optical_stacks >= 3 {
            bits |= 1 << 0;
        }
        if self.optical_stacks >= 7 {
            bits |= 1 << 1;
        }
        if self.optical_stacks >= 12 {
            bits |= 1 << 2;
        }
        if self.optical_stacks >= 20 {
            bits |= 1 << 3;
        }
        bits
    }

    pub fn total_shard_levels(&self) -> u32 {
        let mut s = 0u32;
        for i in 0..crate::shards::SHARD_COUNT {
            s += self.inventory.levels[i] as u32;
        }
        s
    }

    /// Unified build-power multiplier scaling with player Rank, total shard levels,
    /// active synergies, and evolutions so Aim-Trainer & Resonance Surge stay potent
    /// and transformative all the way through Rank 50+ Endless waves!
    pub fn build_power_scale(&self) -> f32 {
        let syns = self.inventory.active_synergy_bits().count_ones() as f32;
        let evos = self.inventory.active_evolution_bits().count_ones() as f32;
        1.0 + self.rank as f32 * 0.08
            + self.total_shard_levels() as f32 * 0.06
            + syns * 0.16
            + evos * 0.35
    }

    /// Active Resonance Surge power-up tier (0 = dormant, 1..=4 = Focused / Amplified / Supercharged / Hyper-Prism).
    pub fn surge_tier(&self) -> u32 {
        if self.surge_energy >= 3.25 {
            4
        } else if self.surge_energy >= 2.25 {
            3
        } else if self.surge_energy >= 1.25 {
            2
        } else if self.surge_energy >= 0.25 {
            1
        } else {
            0
        }
    }

    pub fn surge_energy_pct(&self) -> f32 {
        (self.surge_energy / SURGE_MAX_ENERGY).clamp(0.0, 1.0)
    }

    pub fn surge_hold_pct(&self) -> f32 {
        (self.surge_hold_timer / SURGE_HOLD_COMPLETE).clamp(0.0, 1.0)
    }

    pub fn surge_peak_tier(&self) -> u32 {
        self.surge_peak_tier
    }

    /// Live Surge global damage bonus %, scaling up with total drafted shard levels & synergies!
    pub fn surge_damage_bonus_pct(&self) -> u32 {
        let tier = self.surge_tier() as f32;
        if tier <= 0.0 {
            return 0;
        }
        let shard_scale = self.total_shard_levels() as f32 * 0.85
            + self.inventory.active_synergy_bits().count_ones() as f32 * 3.0;
        (tier * (22.0 + shard_scale)).round() as u32
    }

    /// Live Surge auto-salvo fire-rate bonus %, scaling further with Split & Echo levels!
    pub fn surge_fire_rate_bonus_pct(&self) -> u32 {
        let tier = self.surge_tier() as f32;
        if tier <= 0.0 {
            return 0;
        }
        let cadence_shards = self.inventory.level(ShardKind::Split) as f32
            + self.inventory.level(ShardKind::Echo) as f32;
        (tier * (22.0 + cadence_shards * 2.0)).round() as u32
    }

    /// Live Surge Radiance Vacuum multiplier (scales with Magnet shard level!).
    pub fn surge_magnet_mult(&self) -> f32 {
        let tier = self.surge_tier() as f32;
        if tier <= 0.0 {
            return 1.0;
        }
        let mag_lvl = self.inventory.level(ShardKind::Magnet) as f32;
        1.0 + tier * (0.55 + mag_lvl * 0.14)
    }

    pub fn optical_damage_bonus_pct(&self) -> u32 {
        self.optical_stacks * 5
    }

    pub fn optical_crit_bonus_pct(&self) -> u32 {
        (self.global_crit_chance() * 100.0).round() as u32
    }

    pub fn focus_multiplier(&self) -> f32 {
        (1.0 + (self.aim_combo.min(20) as f32) * 0.20).min(5.0)
    }

    pub fn global_damage_mult(&self) -> f32 {
        let optical = 1.0 + self.optical_stacks as f32 * 0.05;
        let overclock = 1.0 + self.overclock_dmg_stacks as f32 * 0.12;
        let surge = 1.0 + self.surge_damage_bonus_pct() as f32 * 0.01;
        let glass = if self.has_artifact(loot::Artifact::BlackGlass) { 2.6 } else { 1.0 };
        optical * overclock * surge * glass
    }

    pub fn global_crit_chance(&self) -> f32 {
        let core_bonus = if self.prism_core == PrismCore::SniperLens {
            0.08
        } else {
            0.0
        };
        let surge_crit = self.surge_tier() as f32 * 0.04;
        (core_bonus + self.optical_stacks as f32 * 0.02 + surge_crit).min(0.75)
    }

    pub fn effective_beam_cooldown(&self) -> f32 {
        let focus_boost = 1.0 + (self.focus_multiplier() - 1.0) * 0.105; // up to +42% fire rate at 5x Focus
        let surge_boost = 1.0 + self.surge_fire_rate_bonus_pct() as f32 * 0.01;
        let core_boost = if self.prism_core == PrismCore::RefractionNova {
            1.15
        } else {
            1.0
        };
        let oc_boost = 1.0 + self.overclock_cadence_stacks as f32 * 0.12;
        let floor = if self.surge_tier() >= 3 { 0.055 } else { 0.085 };
        (BEAM_COOLDOWN / (focus_boost * surge_boost * core_boost * oc_boost)).max(floor)
    }

    pub fn overdrive_charge(&self) -> f32 {
        self.overdrive_charge.clamp(0.0, 1.0)
    }

    pub fn deadeye_active(&self) -> bool {
        self.deadeye_timer > 0.0
    }

    pub fn deadeye_timer_pct(&self) -> f32 {
        (self.deadeye_timer / DEADEYE_DURATION).clamp(0.0, 1.0)
    }

    pub fn deadeye_locks_count(&self) -> u32 {
        self.deadeye_locks.len() as u32
    }

    pub fn ghost_duels_won(&self) -> u32 {
        self.ghost_duels_won
    }

    pub fn ghost_snipes_taken(&self) -> u32 {
        self.ghost_snipes_taken
    }

    pub fn active_ghost_id(&self) -> i32 {
        self.active_ghost_id
    }

    pub fn active_ghost_is_golden(&self) -> bool {
        self.active_ghost_golden
    }

    pub fn banish_charges(&self) -> u32 {
        if self.bonus_hand() { 0 } else { self.banish_charges }
    }

    pub fn relic_chest_active(&self) -> bool {
        self.relic_chest_active
    }

    pub fn overclock_count(&self) -> u32 {
        self.overclock_count
    }

    pub fn obelisk_active(&self) -> bool {
        self.obelisk.is_some()
    }

    pub fn obelisk_camera_pos(&self) -> Vec2 {
        self.obelisk
            .as_ref()
            .map(|o| self.camera_project(o.pos))
            .unwrap_or(self.camera)
    }

    pub fn obelisk_progress(&self) -> f32 {
        self.obelisk.as_ref().map(|o| o.progress).unwrap_or(0.0)
    }

    pub fn obelisks_captured(&self) -> u32 {
        self.obelisks_captured
    }

    fn gem_magnet_radius(&self) -> f32 {
        let base =
            GEM_MAGNET_RADIUS + self.inventory.level(ShardKind::Magnet) as f32 * MAGNET_RADIUS_PER_LEVEL;
        let radius = base * self.surge_magnet_mult();
        // Bring the first draft within reach even if the pilot misses the
        // opening course and never triggers its Surge vacuum.
        if self.is_rush() && self.rank == 0 {
            radius.max(270.0)
        } else {
            radius
        }
    }

    fn gem_magnet_speed(&self) -> f32 {
        let base =
            GEM_MAGNET_SPEED + self.inventory.level(ShardKind::Magnet) as f32 * MAGNET_SPEED_PER_LEVEL;
        let speed = base * (1.0 + self.surge_tier() as f32 * 0.25);
        if self.is_rush() && self.rank == 0 {
            speed.max(600.0)
        } else {
            speed
        }
    }

    pub fn wave_clear_timer(&self) -> f32 {
        self.wave_clear_timer
    }

    pub fn is_victory(&self) -> bool {
        if self.is_blitz() {
            return self.dead && self.boss_kills == 6 && self.player.hp > 0.0;
        }
        if self.is_rush() {
            return self.dead && self.time >= RUSH_LENGTH && self.player.hp > 0.0;
        }
        self.dead && !self.endless_mode && self.time >= SESSION_LENGTH && self.player.hp > 0.0
    }

    pub fn is_endless(&self) -> bool {
        self.endless_mode
    }

    pub fn continue_endless(&mut self) {
        if self.is_blitz() || self.is_rush() || !self.is_victory() {
            return;
        }
        self.endless_mode = true;
        self.dead = false;
        self.player.hp = self.player.max_hp;
        self.player.iframe_timer = 1.5;
        self.screen_flash = 0.85;
        self.next_endless_boss_time = self.time + 150.0;
        // Keep live HUD score current during the run.
        self.score = self.compute_score();

        self.build_draw_buffers();
    }

    pub fn boss_active(&self) -> bool {
        self.boss.is_some()
    }

    pub fn boss_kind_index(&self) -> i32 {
        match self.boss.as_ref().map(|b| b.kind) {
            Some(BossKind::Sentinel) => 0,
            Some(BossKind::Hydra) => 1,
            Some(BossKind::VoidPrism) => 2,
            Some(BossKind::PrismLattice) => 3,
            Some(BossKind::MirrorSovereign) => 4,
            Some(BossKind::ChronoEclipse) => 5,
            None => -1,
        }
    }

    pub fn boss_hp_pct(&self) -> f32 {
        self.boss
            .as_ref()
            .map(|b| (b.hp / b.max_hp).clamp(0.0, 1.0))
            .unwrap_or(0.0)
    }

    pub fn boss_camera_pos(&self) -> Vec2 {
        self.boss
            .as_ref()
            .map(|b| self.camera_project(b.pos))
            .unwrap_or(self.camera)
    }

    pub fn camera(&self) -> Vec2 {
        self.camera
    }
    pub fn cam_normal(&self) -> glam::Vec3 {
        self.player_frame.normal
    }
    pub fn cam_east(&self) -> glam::Vec3 {
        self.player_frame.east
    }
    pub fn cam_north(&self) -> glam::Vec3 {
        self.player_frame.north
    }

    pub(super) fn sync_player_frame_from_pos(&mut self) {
        let actual_n = globe_normal(self.player.pos);
        if self.player_frame.normal.distance_squared(actual_n) > 1e-8 {
            self.player_frame.transport_to_normal(actual_n);
            self.camera = self.player.pos;
        }
    }

    pub(super) fn move_player_frame(&mut self, surface_delta: Vec2) {
        self.player_frame.move_by(surface_delta);
        self.player.pos = self.player_frame.pos();
        self.camera = self.player.pos;
        self.spatial_dirty = true;
    }

    pub(super) fn shift_player_world(&mut self, delta_at_player: Vec2) {
        move_on_globe(&mut self.player.pos, delta_at_player);
        self.player_frame
            .transport_to_normal(globe_normal(self.player.pos));
        self.camera = self.player.pos;
        self.spatial_dirty = true;
    }

    pub(super) fn camera_project(&self, world_pos: Vec2) -> Vec2 {
        self.camera + self.player_frame.delta_to(world_pos)
    }

    pub(super) fn halo_world_pos(&self, h: &Halo, radius_mult: f32) -> Vec2 {
        self.player_frame
            .endpoint(Vec2::new(h.angle.cos(), h.angle.sin()) * h.radius * radius_mult)
    }

    pub(super) fn mark_spatial_dirty(&mut self) {
        self.spatial_dirty = true;
    }

    pub(super) fn ensure_spatial_grid(&mut self) {
        if self.spatial_dirty
            || self.spatial_origin != self.player.pos
            || self.spatial_count != self.enemies.len()
        {
            self.rebuild_spatial_grid();
        }
    }
    pub fn squad_data(&self) -> &[[f32; 8]] {
        &self.fleet.visible
    }

    pub fn squad_width(&self) -> usize {
        self.fleet.width
    }

    pub fn pressure(&self) -> f32 {
        self.swarm_pressure()
    }

    pub fn circles(&self) -> &[CircleInstance] {
        &self.circle_buf
    }
    pub fn beams(&self) -> &[BeamInstance] {
        &self.beam_buf
    }
    pub fn popups(&self) -> &[DamagePopup] {
        &self.popup_buf
    }
    pub fn aim_targets(&self) -> &[AimTargetInstance] {
        &self.aim_target_buf
    }
    pub fn aim_tier(&self) -> u32 {
        self.aim_tier
    }
    pub fn aim_combo(&self) -> u32 {
        self.aim_combo
    }
    pub fn peak_aim_combo(&self) -> u32 {
        self.peak_aim_combo
    }
    pub fn aim_hits(&self) -> u32 {
        self.aim_hits
    }
    pub fn aim_shots(&self) -> u32 {
        self.aim_shots
    }
    pub fn aim_drills_completed(&self) -> u32 {
        self.aim_drills_completed
    }
    pub fn aim_tracking_active(&self) -> bool {
        self.aim_tracking_active
    }
    pub fn aim_track_progress(&self) -> f32 {
        self.aim_track_progress
    }
    pub fn aim_last_hit_camera_pos(&self) -> Vec2 {
        self.aim_last_hit_pos
            .map(|p| self.camera_project(p))
            .unwrap_or(self.camera)
    }
    pub fn aim_has_prev_link(&self) -> bool {
        self.aim_last_hit_pos.is_some()
            && self
                .aim_targets
                .iter()
                .any(|t| t.kind == AimDrillKind::Flick && t.step > 1)
    }
    pub fn aim_hovering_target(&self) -> bool {
        self.aim_hovering_target
    }
    pub fn kill_streak(&self) -> u32 {
        self.kill_streak
    }
    pub fn peak_kill_streak(&self) -> u32 {
        self.peak_kill_streak
    }
    pub fn kill_streak_timer_pct(&self) -> f32 {
        (self.kill_streak_timer / KILL_STREAK_WINDOW).clamp(0.0, 1.0)
    }
    pub fn screen_flash(&self) -> f32 {
        self.screen_flash
    }
    pub fn damage_flash(&self) -> f32 {
        self.damage_flash
    }
    pub fn hit_stop_pulse(&self) -> f32 {
        self.hit_stop_pulse
    }
    pub fn total_damage_dealt(&self) -> f32 {
        self.total_damage_dealt
    }
    pub fn enemy_count(&self) -> u32 {
        self.enemies.len() as u32
    }

    // Progression accessors (exposed to JS through lib.rs).
    pub fn xp(&self) -> u32 {
        self.xp
    }
    pub fn xp_needed(&self) -> u32 {
        let next = self.rank + 1;
        if self.is_rush() {
            8 + next * 5 + next * next * 3 / 4
        } else {
            xp_for_rank(next)
        }
    }
    pub fn rank(&self) -> u32 {
        self.rank
    }
    pub fn kills_total(&self) -> u32 {
        self.kills_total
    }
    pub fn seed(&self) -> u32 {
        self.seed
    }
    pub fn is_leveling_up(&self) -> bool {
        self.leveling_up
    }
    pub fn is_dead(&self) -> bool {
        self.dead
    }
    pub fn hp(&self) -> f32 {
        self.player.hp
    }
    pub fn max_hp(&self) -> f32 {
        self.player.max_hp
    }
    pub fn barrier_hp(&self) -> f32 {
        self.player.barrier_hp
    }
    pub fn barrier_max(&self) -> f32 {
        self.player.barrier_max
    }
    pub fn score(&self) -> u32 {
        self.score
    }
    pub fn shake_x(&self) -> f32 {
        self.shake_offset.x
    }
    pub fn shake_y(&self) -> f32 {
        self.shake_offset.y
    }
    pub fn timer(&self) -> f32 {
        self.time
    }
    pub fn wave(&self) -> u32 {
        self.wave
    }
    pub fn arena_radius(&self) -> f32 {
        GLOBE_RADIUS
    }

    pub fn reroll_charges(&self) -> u32 {
        if self.bonus_hand() { 0 } else { self.reroll_charges }
    }

    // Run telemetry accessors.
    pub fn damage_taken(&self) -> f32 {
        self.damage_taken
    }
    pub fn barrier_absorbed(&self) -> f32 {
        self.barrier_absorbed
    }
    pub fn gems_collected(&self) -> u32 {
        self.gems_collected
    }
    pub fn kills_by_kind(&self, kind_idx: u8) -> u32 {
        self.kills_by_kind
            .get(kind_idx as usize)
            .copied()
            .unwrap_or(0)
    }
    pub fn peak_rank(&self) -> u32 {
        self.peak_rank
    }
    pub fn boss_kills_count(&self) -> u32 {
        self.boss_kills
    }
    pub fn damage_by_source(&self, source_idx: u8) -> f32 {
        self.damage_by_source
            .get(source_idx as usize)
            .copied()
            .unwrap_or(0.0)
    }
    pub fn death_cause(&self) -> i32 {
        self.death_cause.map(|source| source as i32).unwrap_or(-1)
    }
    pub fn rank_at_minute(&self, minute_idx: u8) -> u32 {
        self.rank_timeline
            .get(minute_idx as usize)
            .copied()
            .unwrap_or(0)
    }
    pub fn upgrade_pick_count(&self) -> u32 {
        self.upgrade_pick_order.len() as u32
    }
    pub fn upgrade_pick_type(&self, pick_idx: u32) -> i32 {
        self.upgrade_pick_order
            .get(pick_idx as usize)
            .map(|p| p.offer_type as i32)
            .unwrap_or(-1)
    }
    pub fn upgrade_pick_index(&self, pick_idx: u32) -> i32 {
        self.upgrade_pick_order
            .get(pick_idx as usize)
            .map(|p| p.offer_index)
            .unwrap_or(-1)
    }
    pub fn upgrade_pick_time(&self, pick_idx: u32) -> f32 {
        self.upgrade_pick_order
            .get(pick_idx as usize)
            .map(|p| p.time)
            .unwrap_or(0.0)
    }
    pub fn skip_count(&self) -> u32 {
        self.skip_count
    }
    pub fn reroll_count(&self) -> u32 {
        self.reroll_count
    }
    pub fn synergy_time(&self, synergy_idx: u8) -> f32 {
        self.synergy_times
            .get(synergy_idx as usize)
            .copied()
            .unwrap_or(-1.0)
    }
    pub fn max_enemies_observed(&self) -> u32 {
        self.max_enemies_observed
    }
    pub fn max_circles_observed(&self) -> u32 {
        self.max_circles_observed
    }
    pub fn max_beams_observed(&self) -> u32 {
        self.max_beams_observed
    }

    // Audio event accessors — read after update() each frame.
    pub fn audio_beam_count(&self) -> u32 {
        self.audio_beam_count
    }
    pub fn audio_kill_count(&self) -> u32 {
        self.audio_kill_count
    }
    pub fn audio_gem_count(&self) -> u32 {
        self.audio_gem_count
    }
    pub fn audio_event_bits(&self) -> u32 {
        self.audio_event_bits
    }

    pub fn restart(&mut self) {
        let w = self.screen_size.x;
        let h = self.screen_size.y;
        let seed = self.rng.next_u32();
        let core = self.prism_core;
        let rush = self.is_rush();
        let blitz = self.is_blitz();
        let pin = self.blitz.as_ref().and_then(|b| b.pin);
        let ghosts = self.ghost_profiles.clone();
        *self = Self::new(w, h, seed);
        self.ghost_profiles = ghosts;
        self.set_prism_core(core as u8);
        if rush {
            self.enable_rush();
        } else if blitz {
            self.fusion.focus = pin;
            self.enable_blitz();
        }
    }
}
