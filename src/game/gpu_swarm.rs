//! Bridge between the tactical simulation and the independent GPU enemies.
//! The GPU only sees this tick's offensive hit shapes. Drawing a beam for
//! several frames, or drawing a hostile beam, must never repeat its damage.

use super::*;

#[cfg(test)]
mod tests;

const ATTACK_LIMIT: usize = 4096;
// Reserve 96 slots for fusions, pulses, dashes and persistent auras,
// plus a full convergence volley even during a dense beam barrage.
const LATE_RAY_LIMIT: usize = 160;
const LATE_ATTACK_LIMIT: usize = LATE_RAY_LIMIT + 96 + 16;

#[derive(Default)]
pub(super) struct Swarm {
    enabled: bool,
    compact: bool,
    shift: Vec2,
    attacks: Vec<[f32; 8]>,
    kills: u64,
    target: Option<(Vec2, f32)>,
    contact: bool,
    next_contact: f32,
    xp_budget: f32,
    xp_credit: f32,
}

impl Swarm {
    pub(super) fn enabled(&self) -> bool {
        self.enabled
    }

    pub(super) fn compact(&self) -> bool {
        self.compact
    }

    pub(super) fn begin_tick(&mut self, late: bool) {
        self.compact = self.enabled() && late;
        self.attacks.clear();
        self.shift = Vec2::ZERO;
    }

    pub(super) fn finish_tick(&mut self, previous: GlobeFrame, current: GlobeFrame) {
        if !self.enabled {
            return;
        }
        self.shift = previous.delta_to_normal(current.normal);
        // Dashes, wells and crystal pushes can move the camera between
        // attacks. Convert every world-space record in place only after
        // movement, in the same transported tangent frame as the renderer.
        for [ax, ay, bx, by, _, _, _, _] in &mut self.attacks {
            let start = Vec2::new(*ax, *ay);
            let end = Vec2::new(*bx, *by);
            let a = current.delta_to(start);
            let b = if start == end {
                a
            } else {
                current.delta_to(end)
            };
            [*ax, *ay, *bx, *by] = [a.x, a.y, b.x, b.y];
        }
    }

    // [start.xy, end.xy, outer radius, damage this step, inner radius, kind].
    // 0 is a swept capsule (or a flat aura), 1 a disc with falloff, 2 a
    // moving ring, 3 an Eventide well, 4 a repelling White Hole disc.
    fn push(&mut self, start: Vec2, end: Vec2, radius: f32, damage: f32, inner: f32, kind: u8) {
        let limit = if self.compact { LATE_ATTACK_LIMIT } else { ATTACK_LIMIT };
        if self.enabled && self.attacks.len() < limit && (damage > 0.0 || kind == 3) {
            self.attacks.push([
                start.x,
                start.y,
                end.x,
                end.y,
                radius,
                damage,
                inner,
                kind as f32,
            ]);
        }
    }

    pub(super) fn cut(&mut self, start: Vec2, end: Vec2, radius: f32, damage: f32) {
        self.push(start, end, radius, damage, 0.0, 0);
    }

    pub(super) fn ray(&mut self, start: Vec2, end: Vec2, radius: f32, damage: f32) {
        if !self.compact || self.attacks.len() < LATE_RAY_LIMIT {
            self.cut(start, end, radius, damage);
        }
    }

    pub(super) fn blast(&mut self, pos: Vec2, radius: f32, damage: f32) {
        self.push(pos, pos, radius, damage, 0.0, 1);
    }

    pub(super) fn ring(&mut self, pos: Vec2, inner: f32, outer: f32, damage: f32) {
        self.push(pos, pos, outer, damage, inner.max(0.0), 2);
    }

    pub(super) fn well(&mut self, pos: Vec2, radius: f32) {
        self.push(pos, pos, radius, 0.0, 0.0, 3);
    }

    pub(super) fn white_hole(&mut self, pos: Vec2, radius: f32, damage: f32) {
        self.push(pos, pos, radius, damage, 0.0, 4);
    }

    pub(super) fn target(&self, now: f32) -> Option<Vec2> {
        self.target
            .filter(|(_, expires)| now < *expires)
            .map(|(p, _)| p)
    }

    pub(super) fn take_xp(&mut self, dt: f32) -> u32 {
        if !self.enabled {
            return 0;
        }
        // At most 1.5% of one level per second, banking up to two seconds
        // between bursts. Budget in fractions of a rank, credit in XP.
        self.xp_budget = (self.xp_budget + dt * 0.015).min(0.03);
        let gained = self.xp_credit.floor();
        self.xp_credit -= gained;
        gained as u32
    }
}

impl Game {
    pub fn set_swarm_active(&mut self, enabled: bool) {
        self.gpu_swarm.enabled = enabled;
        if !enabled {
            let swarm = &mut self.gpu_swarm;
            swarm.begin_tick(false);
            swarm.contact = false;
            swarm.target = None;
            swarm.xp_budget = 0.0;
            swarm.xp_credit = 0.0;
        }
    }

    pub fn swarm_attacks(&self) -> &[[f32; 8]] {
        &self.gpu_swarm.attacks
    }

    pub fn swarm_shift(&self) -> Vec2 {
        self.gpu_swarm.shift
    }

    pub fn swarm_kills(&self) -> u64 {
        self.gpu_swarm.kills
    }

    /// Prefer tactical enemies and bosses. During a lull, use a recent
    /// living swarm enemy instead of shutting down auto-fire.
    pub fn swarm_target(&mut self, x: f32, y: f32) {
        let offset = Vec2::new(x, y);
        if self.gpu_swarm.enabled && !self.dead && !self.leveling_up && offset.is_finite() {
            self.gpu_swarm.target = Some((self.player_frame.endpoint(offset), self.time + 0.4));
        }
    }

    /// Called before an unpaused update with asynchronous GPU deltas.
    /// Keep machine-dependent kill counts out of scoring and death procs.
    pub fn swarm_feedback(&mut self, kills: u32, contacts: u32, active: u32) {
        if self.dead || self.leveling_up || active == 0 || !self.gpu_swarm.enabled {
            return;
        }
        let xp_needed = self.xp_needed();
        let swarm = &mut self.gpu_swarm;
        swarm.kills = swarm.kills.saturating_add(u64::from(kills));
        swarm.contact |= contacts > 0 && self.player.iframe_timer <= 0.0;
        // Reward the fraction of the field cleared, independent of the
        // number of drones the device can afford. No per-kill allocations.
        let earned = (kills as f32 / active as f32 * 0.08).min(swarm.xp_budget);
        swarm.xp_budget -= earned;
        swarm.xp_credit += earned * xp_needed as f32;
    }

    pub(super) fn resolve_swarm_contact(&mut self) {
        if std::mem::take(&mut self.gpu_swarm.contact)
            && self.time >= self.gpu_swarm.next_contact
            && self.player.iframe_timer <= 0.0
            && self.player.dash_timer <= 0.0
            && self.player.altitude <= 0.1
        {
            // A breach of any density costs one shieldable hit. Tactical
            // attacks take precedence and cannot be drowned out by drones.
            let pressure = self.swarm_pressure();
            self.gpu_swarm.next_contact = self.time + 3.0 - pressure;
            self.apply_damage_to_player(2.0 + 2.0 * pressure, DamageSource::EnemyContact);
            self.player.iframe_timer = IFRAME_DURATION;
            self.shake_amount = self.shake_amount.max(1.5);
        }
    }
}
