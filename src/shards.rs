//! Shard system: the light-operator upgrades the player collects.
//!
//! Shards fall into five trigger categories:
//!  - Fire-time modifiers (Split, Refract, Mirror, Chromatic, Lens) — the
//!    `compose_salvo` pipeline below threads through these in order.
//!  - Hit-time effects (Diffract, Siphon, Frost) — applied in `src/game/combat.rs`
//!    when a beam damages an enemy.
//!  - Timing modifier (Echo) — queues delayed re-fires; handled in `src/game/combat.rs`
//!    and `src/game/update.rs`.
//!  - Passive / triggered effects (Halo, Cascade, Interference) — their own
//!    update code in `src/game/` (`update.rs` and `combat.rs`).
//!  - Extra weapon emitters (Arc, Minefield, Lance) — timer-driven in `src/game/weapons.rs`.
//!  - Defensive effects (Barrier, Thorns) — handled in `src/game/combat.rs` and `src/game/update.rs`.

#[cfg(test)]
use crate::entities::Enemy;
use crate::math::Rng;
use glam::Vec2;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum ShardKind {
    Split = 0,
    Refract = 1,
    Mirror = 2,
    Chromatic = 3,
    Lens = 4,
    Diffract = 5,
    Echo = 6,
    Halo = 7,
    Cascade = 8,
    Interference = 9,
    Siphon = 10,
    Frost = 11,
    Barrier = 12,
    Thorns = 13,
    Magnet = 14,
    Momentum = 15,
    // Passive shards.
    Armor = 16,
    Luck = 17,
    PrismHeart = 18,
    PhaseStep = 19,
    Arc = 20,
    Minefield = 21,
    Lance = 22,
}

pub const SHARD_COUNT: usize = 23;
pub const MAX_SHARD_LEVEL: u8 = 6;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum EvolutionKind {
    AfterimageEngine = 0,
    Whiteout = 1,
    Kaleidoscope = 2,
    Singularity = 3,
    SolarCrown = 4,
}

pub const EVOLUTION_COUNT: usize = 5;

impl EvolutionKind {
    pub fn from_index(i: u8) -> Option<Self> {
        match i {
            0 => Some(Self::AfterimageEngine),
            1 => Some(Self::Whiteout),
            2 => Some(Self::Kaleidoscope),
            3 => Some(Self::Singularity),
            4 => Some(Self::SolarCrown),
            _ => None,
        }
    }

    pub fn as_index(self) -> usize {
        self as usize
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum OverclockKind {
    /// +12% permanent Global Prism & Sniper Damage
    PrismAmplify = 0,
    /// +12% permanent Auto-Salvo Fire Rate
    CadenceBoost = 1,
    /// +30 Max Hull + Full Hull Restore
    HullAscension = 2,
    /// +14% Move Speed & +36 px Dash Reach
    HyperPhase = 3,
}

pub const OVERCLOCK_COUNT: usize = 4;

impl OverclockKind {
    pub fn from_index(i: u8) -> Option<Self> {
        match i {
            0 => Some(Self::PrismAmplify),
            1 => Some(Self::CadenceBoost),
            2 => Some(Self::HullAscension),
            3 => Some(Self::HyperPhase),
            _ => None,
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum UpgradeOffer {
    Shard(ShardKind),
    Evolution(EvolutionKind),
    Overclock(OverclockKind),
    Ascension(u8),
    Artifact(u8),
}

impl ShardKind {
    pub fn from_index(i: u8) -> Option<Self> {
        match i {
            0 => Some(Self::Split),
            1 => Some(Self::Refract),
            2 => Some(Self::Mirror),
            3 => Some(Self::Chromatic),
            4 => Some(Self::Lens),
            5 => Some(Self::Diffract),
            6 => Some(Self::Echo),
            7 => Some(Self::Halo),
            8 => Some(Self::Cascade),
            9 => Some(Self::Interference),
            10 => Some(Self::Siphon),
            11 => Some(Self::Frost),
            12 => Some(Self::Barrier),
            13 => Some(Self::Thorns),
            14 => Some(Self::Magnet),
            15 => Some(Self::Momentum),
            16 => Some(Self::Armor),
            17 => Some(Self::Luck),
            18 => Some(Self::PrismHeart),
            19 => Some(Self::PhaseStep),
            20 => Some(Self::Arc),
            21 => Some(Self::Minefield),
            22 => Some(Self::Lance),
            _ => None,
        }
    }

    pub fn as_index(self) -> usize {
        self as usize
    }
}

#[derive(Default, Clone)]
pub struct Inventory {
    pub levels: [u8; SHARD_COUNT],
    pub evolutions: [bool; EVOLUTION_COUNT],
    pub banished: [bool; SHARD_COUNT],
}

impl Inventory {
    pub fn level(&self, kind: ShardKind) -> u8 {
        self.levels[kind.as_index()]
    }

    pub fn banish(&mut self, kind: ShardKind) -> bool {
        let i = kind.as_index();
        if self.banished[i] {
            false
        } else {
            self.banished[i] = true;
            true
        }
    }

    pub fn is_banished(&self, kind: ShardKind) -> bool {
        self.banished[kind.as_index()]
    }

    pub fn maxed_shard_count(&self) -> usize {
        self.levels.iter().filter(|&&l| l >= MAX_SHARD_LEVEL).count()
    }

    pub fn upgrade(&mut self, kind: ShardKind) -> bool {
        let i = kind.as_index();
        if self.levels[i] < MAX_SHARD_LEVEL {
            self.levels[i] += 1;
            true
        } else {
            false
        }
    }

    pub fn is_maxed(&self, kind: ShardKind) -> bool {
        self.levels[kind.as_index()] >= MAX_SHARD_LEVEL
    }

    pub fn has_evolution(&self, evolution: EvolutionKind) -> bool {
        self.evolutions[evolution.as_index()]
    }

    pub fn unlock_evolution(&mut self, evolution: EvolutionKind) -> bool {
        let i = evolution.as_index();
        if self.evolutions[i] {
            false
        } else {
            self.evolutions[i] = true;
            true
        }
    }

    pub fn active_evolution_bits(&self) -> u32 {
        let mut bits = 0u32;
        for (i, unlocked) in self.evolutions.iter().enumerate() {
            if *unlocked {
                bits |= 1 << i;
            }
        }
        bits
    }

    pub fn evolution_ready(&self, evolution: EvolutionKind) -> bool {
        if self.has_evolution(evolution) {
            return false;
        }
        match evolution {
            EvolutionKind::AfterimageEngine => {
                self.is_maxed(ShardKind::Echo) && self.is_maxed(ShardKind::Momentum)
            }
            EvolutionKind::Whiteout => {
                self.is_maxed(ShardKind::Frost) && self.is_maxed(ShardKind::Diffract)
            }
            EvolutionKind::Kaleidoscope => {
                self.is_maxed(ShardKind::Split) && self.is_maxed(ShardKind::Mirror)
            }
            EvolutionKind::Singularity => {
                self.is_maxed(ShardKind::Magnet) && self.is_maxed(ShardKind::Interference)
            }
            EvolutionKind::SolarCrown => {
                self.is_maxed(ShardKind::Halo) && self.is_maxed(ShardKind::Barrier)
            }
        }
    }

    fn available_evolutions(&self) -> Vec<EvolutionKind> {
        (0..EVOLUTION_COUNT as u8)
            .filter_map(EvolutionKind::from_index)
            .filter(|e| self.evolution_ready(*e))
            .collect()
    }

    /// Three upgrade offers for the next level-up. Ready evolutions occupy one
    /// slot, then remaining slots are filled with normal shard offers, and any
    /// remaining slots (or Endless / high-maxed pools) offer Hyper-Prism Overclocks!
    #[allow(dead_code)]
    pub fn roll_choices(&self, rng: &mut Rng) -> [Option<UpgradeOffer>; 3] {
        self.roll_choices_with_overclock(rng, false)
    }

    pub fn roll_choices_with_overclock(
        &self,
        rng: &mut Rng,
        endless_mode: bool,
    ) -> [Option<UpgradeOffer>; 3] {
        let mut result = [None, None, None];
        let mut slot = 0usize;
        let evolutions = self.available_evolutions();
        if !evolutions.is_empty() {
            let pick = (rng.next_u32() as usize) % evolutions.len();
            result[slot] = Some(UpgradeOffer::Evolution(evolutions[pick]));
            slot += 1;
        }

        // In Endless Mode or once 5+ shards are maxed, occasionally surface a Hyper-Prism Overclock!
        let offer_overclock_slot =
            slot < 3 && (endless_mode || self.maxed_shard_count() >= 5) && (rng.next_u32() % 3 == 0);

        for shard in self.roll_shard_choices(rng) {
            if slot >= result.len() {
                break;
            }
            if offer_overclock_slot && slot == 2 {
                break;
            }
            if let Some(kind) = shard {
                result[slot] = Some(UpgradeOffer::Shard(kind));
                slot += 1;
            }
        }

        // Fill any open slot (e.g. maxed pool or endless overclock slot) with distinct Hyper-Prism Overclocks.
        let mut used_oc = [false; OVERCLOCK_COUNT];
        while slot < result.len() {
            let mut pick = (rng.next_u32() as usize) % OVERCLOCK_COUNT;
            for _ in 0..OVERCLOCK_COUNT {
                if !used_oc[pick] {
                    break;
                }
                pick = (pick + 1) % OVERCLOCK_COUNT;
            }
            used_oc[pick] = true;
            if let Some(oc) = OverclockKind::from_index(pick as u8) {
                result[slot] = Some(UpgradeOffer::Overclock(oc));
            }
            slot += 1;
        }

        result
    }

    /// Three random shard kinds to offer at the next level-up.
    /// Luck level boosts rare/legendary shard weights; passive shards appear
    /// slightly less often than active ones; at least one active (non-passive,
    /// non-defensive) shard is always included if possible.
    fn roll_shard_choices(&self, rng: &mut Rng) -> [Option<ShardKind>; 3] {
        let defensive = [
            ShardKind::Siphon,
            ShardKind::Barrier,
            ShardKind::Frost,
            ShardKind::Thorns,
            ShardKind::Armor,
            ShardKind::PrismHeart,
        ];
        let rare_shards = [
            ShardKind::Refract,
            ShardKind::Diffract,
            ShardKind::Echo,
            ShardKind::Halo,
            ShardKind::Thorns,
            ShardKind::PhaseStep,
            ShardKind::Arc,
            ShardKind::Lance,
        ];
        let legendary_shards = [
            ShardKind::Cascade,
            ShardKind::Interference,
            ShardKind::Minefield,
        ];
        let luck = self.levels[ShardKind::Luck as usize];

        let mut candidates: Vec<(ShardKind, f32)> = (0..SHARD_COUNT as u8)
            .filter_map(ShardKind::from_index)
            .filter(|s| !self.is_maxed(*s) && !self.is_banished(*s))
            .map(|s| {
                let weight = if matches!(s, ShardKind::Siphon | ShardKind::Barrier)
                    && self.levels[s.as_index()] >= 2
                {
                    0.4
                } else if matches!(s, ShardKind::Armor | ShardKind::PrismHeart) {
                    0.65
                } else if s == ShardKind::Luck {
                    0.78
                } else if legendary_shards.contains(&s) {
                    1.0 + luck as f32 * 0.50
                } else if rare_shards.contains(&s) {
                    1.0 + luck as f32 * 0.25
                } else {
                    1.0
                };
                (s, weight)
            })
            .collect();

        let mut result = [None, None, None];
        for slot in &mut result {
            if candidates.is_empty() {
                break;
            }
            let total: f32 = candidates.iter().map(|(_, w)| w).sum();
            if total <= 0.0 {
                break;
            }
            let mut roll = rng.unit() * total;
            let mut pick = candidates.len() - 1;
            for (i, (_, w)) in candidates.iter().enumerate() {
                roll -= w;
                if roll <= 0.0 {
                    pick = i;
                    break;
                }
            }
            *slot = Some(candidates.swap_remove(pick).0);
        }

        // Guarantee at least one active (non-passive, non-defensive) option.
        if result
            .iter()
            .filter_map(|r| *r)
            .all(|s| defensive.contains(&s))
        {
            let active: Vec<(ShardKind, f32)> = (0..SHARD_COUNT as u8)
                .filter_map(ShardKind::from_index)
                .filter(|s| !self.is_maxed(*s) && !self.is_banished(*s) && !defensive.contains(s))
                .map(|s| {
                    let w = if legendary_shards.contains(&s) {
                        1.0 + luck as f32 * 0.50
                    } else if rare_shards.contains(&s) {
                        1.0 + luck as f32 * 0.25
                    } else if s == ShardKind::Luck {
                        0.78
                    } else {
                        1.0
                    };
                    (s, w)
                })
                .collect();
            if !active.is_empty() {
                let total: f32 = active.iter().map(|(_, w)| w).sum();
                let mut roll = rng.unit() * total;
                let mut pick = active.len() - 1;
                for (i, (_, w)) in active.iter().enumerate() {
                    roll -= w;
                    if roll <= 0.0 {
                        pick = i;
                        break;
                    }
                }
                result[0] = Some(active[pick].0);
            }
        }

        result
    }

    /// Check if a synergy pair is active (both shards at level 3+).
    pub fn has_synergy(&self, a: ShardKind, b: ShardKind) -> bool {
        self.levels[a.as_index()] >= 3 && self.levels[b.as_index()] >= 3
    }

    /// Bitmask of fully active synergies (both shards at level 3+). Bit i
    /// corresponds to SYNERGIES[i].
    pub fn active_synergy_bits(&self) -> u32 {
        let mut bits = 0u32;
        for (i, &(a, b, _)) in SYNERGIES.iter().enumerate() {
            if self.has_synergy(a, b) {
                bits |= 1 << i;
            }
        }
        bits
    }

    /// Bitmask of near-active synergies: one shard is at 3+ and the other is
    /// owned (1+) but not yet enough to activate. Excludes already-active ones.
    pub fn near_synergy_bits(&self) -> u32 {
        let mut bits = 0u32;
        for (i, &(a, b, _)) in SYNERGIES.iter().enumerate() {
            if self.has_synergy(a, b) {
                continue;
            }
            let la = self.levels[a.as_index()];
            let lb = self.levels[b.as_index()];
            if (la >= 3 && lb >= 1) || (lb >= 3 && la >= 1) {
                bits |= 1 << i;
            }
        }
        bits
    }
}

/// Canonical synergy table: (shard_a, shard_b, name). Bit i in
/// `active_synergy_bits` / `near_synergy_bits` corresponds to entry i here.
/// Must stay in index-lock with SYNERGY_NAMES in web/src/main.ts.
pub const SYNERGY_COUNT: usize = 19;
pub const SYNERGIES: &[(ShardKind, ShardKind, &'static str)] = &[
    (ShardKind::Split, ShardKind::Cascade, "CHAIN REACTION"),
    (ShardKind::Split, ShardKind::Frost, "BLIZZARD"),
    (ShardKind::Mirror, ShardKind::Diffract, "SUPERNOVA"),
    (ShardKind::Lens, ShardKind::Chromatic, "PRISM CANNON"),
    (ShardKind::Refract, ShardKind::Echo, "TRACKING ECHO"),
    (ShardKind::Halo, ShardKind::Frost, "FROZEN ORBIT"),
    (ShardKind::Halo, ShardKind::Momentum, "EVENT HORIZON"),
    (ShardKind::Siphon, ShardKind::Thorns, "BLOOD PACT"),
    (ShardKind::Thorns, ShardKind::Cascade, "MARTYRDOM"),
    (ShardKind::Barrier, ShardKind::Interference, "RESONANCE"),
    (ShardKind::Magnet, ShardKind::Interference, "GRAVITY WELL"),
    (ShardKind::Arc, ShardKind::Frost, "STATIC FREEZE"),
    (ShardKind::Arc, ShardKind::Cascade, "STORM FRONT"),
    (ShardKind::Minefield, ShardKind::Magnet, "GRAVITY MINES"),
    (
        ShardKind::Minefield,
        ShardKind::Interference,
        "SEISMIC FIELD",
    ),
    (ShardKind::Minefield, ShardKind::Arc, "TRIPWIRE GRID"),
    (ShardKind::Minefield, ShardKind::PhaseStep, "PHASE WAKE"),
    (ShardKind::Lance, ShardKind::Lens, "RAIL FOCUS"),
    (ShardKind::Lance, ShardKind::Siphon, "SURGICAL DRAIN"),
];

/// Wavelength band carried by a beam for Cauchy chromatic dispersion.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum SpectralBand {
    Broadband,
    Red,
    Green,
    Blue,
}

/// A ready-to-fire logical beam ray with concrete world-space endpoints
/// (plus optional intermediate polyline waypoints when refracted).
#[derive(Clone, Debug)]
pub struct BeamRequest {
    pub start: Vec2,
    pub end: Vec2,
    pub waypoints: Vec<Vec2>,
    pub thickness: f32,
    pub damage: f32,
    pub color: [f32; 3],
    pub band: SpectralBand,
}

impl BeamRequest {
    pub fn straight(
        start: Vec2,
        end: Vec2,
        thickness: f32,
        damage: f32,
        color: [f32; 3],
    ) -> Self {
        Self {
            start,
            end,
            waypoints: Vec::new(),
            thickness,
            damage,
            color,
            band: SpectralBand::Broadband,
        }
    }

    pub fn initial_dir(&self) -> Vec2 {
        let first_end = self.waypoints.first().copied().unwrap_or(self.end);
        (first_end - self.start).normalize_or_zero()
    }

    pub fn total_length(&self) -> f32 {
        let mut total = 0.0;
        let mut prev = self.start;
        for &w in &self.waypoints {
            total += (w - prev).length();
            prev = w;
        }
        total + (self.end - prev).length()
    }
}

const BEAM_REACH: f32 = 450.0;
const BEAM_THICKNESS: f32 = 2.8;
const BEAM_DAMAGE: f32 = 40.0;
const BEAM_COLOR: [f32; 3] = [0.55, 1.0, 1.0];

/// Hard cap on beams per salvo to prevent combinatorial explosion.
const MAX_SALVO_BEAMS: usize = 96;

/// Maps hue 0..1 → fully-saturated RGB (value = 1). Used for rainbow ring beams.
fn hue_to_rgb(h: f32) -> [f32; 3] {
    let h = h.rem_euclid(1.0);
    let h6 = h * 6.0;
    let i = h6 as u32;
    let f = h6 - i as f32;
    match i % 6 {
        0 => [1.0, f, 0.0],
        1 => [1.0 - f, 1.0, 0.0],
        2 => [0.0, 1.0, f],
        3 => [0.0, 1.0 - f, 1.0],
        4 => [f, 0.0, 1.0],
        _ => [1.0, 0.0, 1.0 - f],
    }
}

/// Reference path for testing the spatially indexed homing implementation.
#[cfg(test)]
pub fn compose_salvo(
    player_pos: Vec2,
    target: Vec2,
    enemies: &[Enemy],
    inventory: &Inventory,
) -> Vec<BeamRequest> {
    compose_salvo_tracking(player_pos, target, inventory, false, |pos| nearest_enemy_pos(pos, enemies))
}

/// Compose one salvo. Only refracted beams query the target index.
pub fn compose_salvo_tracking(
    player_pos: Vec2,
    target: Vec2,
    inventory: &Inventory,
    compact: bool,
    nearest: impl Fn(Vec2) -> Option<Vec2>,
) -> Vec<BeamRequest> {
    let base_dir = (target - player_pos).normalize_or_zero();
    if base_dir.length_squared() < 1e-4 {
        return Vec::new();
    }

    // Stage 1: expand the direction set.
    let mut directions = vec![base_dir];
    directions = apply_mirror(&directions, inventory.level(ShardKind::Mirror));
    directions = apply_split(&directions, inventory.level(ShardKind::Split));

    // Cap directions before generating full beams.
    directions.truncate(MAX_SALVO_BEAMS);

    // Stage 2: concrete base beams.
    let mut beams: Vec<BeamRequest> = directions
        .iter()
        .map(|&d| {
            BeamRequest::straight(
                player_pos,
                player_pos + d * BEAM_REACH,
                BEAM_THICKNESS,
                BEAM_DAMAGE,
                BEAM_COLOR,
            )
        })
        .collect();

    // Stage 2.5: Per-shard beam tinting for visual variety as upgrades stack.
    {
        let frost = inventory.level(ShardKind::Frost);
        let refract = inventory.level(ShardKind::Refract);
        let siphon = inventory.level(ShardKind::Siphon);
        let split = inventory.level(ShardKind::Split);
        let n = beams.len().max(1);
        for (i, b) in beams.iter_mut().enumerate() {
            let [mut cr, mut cg, mut cb] = b.color;
            // Frost: shift toward ice blue as level increases.
            if frost > 0 {
                let t = (frost as f32 / 6.0) * 0.55;
                cr = cr * (1.0 - t) + 0.3 * t;
                cg = cg * (1.0 - t) + 0.85 * t;
                cb = cb * (1.0 - t) + 1.0 * t;
            }
            // Refract: shift toward violet.
            if refract > 0 {
                let t = (refract as f32 / 6.0) * 0.45;
                cr = cr * (1.0 - t) + 0.75 * t;
                cg = cg * (1.0 - t) + 0.2 * t;
                cb = cb * (1.0 - t) + 1.0 * t;
            }
            // Siphon: warm red-gold accent (life drain energy).
            if siphon > 0 {
                let t = (siphon as f32 / 6.0) * 0.28;
                cr = (cr + t * 0.6).min(1.0);
                cg = (cg - t * 0.08).max(0.35);
            }
            // Split L3+: spread hue across fan directions for visible banding.
            if split >= 3 && n > 1 {
                let phase = i as f32 / (n - 1).max(1) as f32;
                let [hr, hg, hb] = hue_to_rgb(phase * 0.28 + 0.45);
                let t = ((split as f32 - 2.0) / 4.0) * 0.30;
                cr = cr * (1.0 - t) + hr * t;
                cg = cg * (1.0 - t) + hg * t;
                cb = cb * (1.0 - t) + hb * t;
            }
            b.color = [cr, cg, cb];
        }
    }

    // Stage 3: linear modifiers.
    apply_lens(&mut beams, inventory.level(ShardKind::Lens));
    apply_chromatic(&mut beams, inventory.level(ShardKind::Chromatic));

    // Synergy: PRISM CANNON (Lens+Chromatic 3+) — RGB beams deal +50% damage.
    if inventory.has_synergy(ShardKind::Lens, ShardKind::Chromatic) {
        for b in beams.iter_mut() {
            b.damage *= 1.5;
        }
    }

    // Stage 4: curve-fit each straight beam into a homing polyline.
    // Synergy: TRACKING ECHO (Refract+Echo 3+) — double homing blend.
    let homing_boost = inventory.has_synergy(ShardKind::Refract, ShardKind::Echo);
    // Chromatic can triple the fan. Avoid homing and allocating polylines
    // for beams that would only be discarded by the final salvo cap.
    beams.truncate(MAX_SALVO_BEAMS);
    apply_refract(
        &mut beams,
        nearest,
        inventory.level(ShardKind::Refract),
        homing_boost,
        compact,
    );

    // Mirror level 5+: add 32 equally-spaced ring beams at reduced damage.
    let mirror_level = inventory.level(ShardKind::Mirror);
    if mirror_level >= 5 {
        let ring_count = 32usize;
        let step = std::f32::consts::TAU / ring_count as f32;
        let base_angle = base_dir.y.atan2(base_dir.x);
        let ring_damage = BEAM_DAMAGE * 0.4;
        for i in 0..ring_count {
            if beams.len() >= MAX_SALVO_BEAMS {
                break;
            }
            let a = base_angle + step * i as f32;
            let dir = Vec2::new(a.cos(), a.sin());
            beams.push(BeamRequest::straight(
                player_pos,
                player_pos + dir * BEAM_REACH,
                BEAM_THICKNESS * 0.6,
                ring_damage,
                hue_to_rgb(i as f32 / ring_count as f32),
            ));
        }
    }

    // Kaleidoscope evolution: 24 ring beams instead of 12 (the burst is fired
    // separately in `src/game/combat.rs` via `fire_kaleidoscope_burst`, but we
    // add salvo ring beams here to reinforce the effect with higher beam count).
    if inventory.has_evolution(EvolutionKind::Kaleidoscope) {
        let ring_count = 24usize;
        let step = std::f32::consts::TAU / ring_count as f32;
        let base_angle = base_dir.y.atan2(base_dir.x);
        for i in 0..ring_count {
            if beams.len() >= MAX_SALVO_BEAMS {
                break;
            }
            let a = base_angle + step * i as f32;
            let dir = Vec2::new(a.cos(), a.sin());
            beams.push(BeamRequest::straight(
                player_pos,
                player_pos + dir * BEAM_REACH * 0.8,
                BEAM_THICKNESS * 0.7,
                BEAM_DAMAGE * 0.35,
                hue_to_rgb(i as f32 / ring_count as f32 + 0.07),
            ));
        }
    }

    // Final hard cap.
    beams.truncate(MAX_SALVO_BEAMS);

    beams
}

fn apply_mirror(dirs: &[Vec2], level: u8) -> Vec<Vec2> {
    if level == 0 {
        return dirs.to_vec();
    }
    // Doubling per level: 2, 4, 8, 16, 32 evenly spaced copies.
    let copies = 1usize << level as usize;
    let step = std::f32::consts::TAU / copies as f32;
    let mut out = Vec::with_capacity(dirs.len() * copies);
    for &d in dirs {
        let base = d.y.atan2(d.x);
        for i in 0..copies {
            let a = base + step * i as f32;
            out.push(Vec2::new(a.cos(), a.sin()));
        }
    }
    out
}

fn apply_split(dirs: &[Vec2], level: u8) -> Vec<Vec2> {
    if level == 0 {
        return dirs.to_vec();
    }
    // (2L+1) beams spread over 20°·L total.
    let n = 2 * level as i32 + 1;
    let spread = (std::f32::consts::PI / 9.0) * level as f32;
    let step = spread / (n - 1) as f32;
    let start = -spread * 0.5;
    let mut out = Vec::with_capacity(dirs.len() * n as usize);
    for &d in dirs {
        let base = d.y.atan2(d.x);
        for i in 0..n {
            let a = base + start + step * i as f32;
            out.push(Vec2::new(a.cos(), a.sin()));
        }
    }
    out
}

fn apply_lens(beams: &mut [BeamRequest], level: u8) {
    if level == 0 {
        return;
    }
    let thick_mult = 1.0 + 0.4 * level as f32;
    let dmg_mult = 1.0 + 0.2 * level as f32;
    for b in beams.iter_mut() {
        b.thickness *= thick_mult;
        b.damage *= dmg_mult;
    }
}

fn apply_chromatic(beams: &mut Vec<BeamRequest>, level: u8) {
    if level == 0 {
        return;
    }
    // Each beam refracts into R, G, B with angular separation and a slight
    // damage bonus from the "focusing" metaphor.
    let offset_rad = (1.6 * level as f32).to_radians();
    let dmg_mult = 1.0 + 0.15 * level as f32;

    let original = std::mem::take(beams);
    beams.reserve(original.len() * 3);
    for b in original {
        let delta = b.end - b.start;
        let base_a = delta.y.atan2(delta.x);
        let reach = delta.length();
        for &(angle_off, color, band) in &[
            (offset_rad, [1.0, 0.35, 0.4], SpectralBand::Red),
            (0.0, [0.35, 1.0, 0.55], SpectralBand::Green),
            (-offset_rad, [0.4, 0.6, 1.0], SpectralBand::Blue),
        ] {
            let a = base_a + angle_off;
            let dir = Vec2::new(a.cos(), a.sin());
            beams.push(BeamRequest {
                start: b.start,
                end: b.start + dir * reach,
                waypoints: Vec::new(),
                thickness: b.thickness,
                damage: b.damage * dmg_mult,
                color,
                band,
            });
        }
    }
}

fn apply_refract(
    beams: &mut [BeamRequest],
    nearest: impl Fn(Vec2) -> Option<Vec2>,
    level: u8,
    homing_boost: bool,
    compact: bool,
) {
    if level == 0 {
        return;
    }
    // Concentrate the extra tracking into the two retained segments. Keep
    // Refract levels and the Tracking Echo synergy effective in long runs.
    let segments = if compact { 2 } else { level as usize * 2 };
    let mut blend = if homing_boost { 0.65 } else { 0.35 };
    if compact {
        blend += (1.0 - blend) * (level - 1) as f32 * 0.08;
    }
    for b in beams {
        let delta = b.end - b.start;
        let full_len = delta.length();
        if full_len < 1.0 {
            continue;
        }
        let seg_len = full_len / segments as f32;
        let mut pos = b.start;
        let mut dir = delta / full_len;
        let mut waypoints = Vec::with_capacity(segments.saturating_sub(1));
        for seg_idx in 0..segments {
            // Bias direction toward nearest living enemy from the current head.
            if let Some(nearest) = nearest(pos) {
                let to_enemy = (nearest - pos).normalize_or_zero();
                if to_enemy.length_squared() > 0.0 {
                    let mixed = dir * (1.0 - blend) + to_enemy * blend;
                    if mixed.length_squared() > 1e-6 {
                        dir = mixed.normalize();
                    }
                }
            }
            pos += dir * seg_len;
            if seg_idx + 1 < segments {
                waypoints.push(pos);
            }
        }
        b.end = pos;
        b.waypoints = waypoints;
    }
}

#[cfg(test)]
fn nearest_enemy_pos(from: Vec2, enemies: &[Enemy]) -> Option<Vec2> {
    enemies
        .iter()
        .filter(|e| e.hp > 0.0)
        .map(|e| (e.pos, (e.pos - from).length_squared()))
        .min_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
        .map(|(p, _)| p)
}
