//! Staggered attack formations that grow denser through the final boss.
//! Formations are laid out in the camera tangent plane once, then fly freely
//! on the globe. The pilot can actually leave a ring or dodge a committed pass.
use super::*;
use std::f32::consts::{FRAC_PI_2, TAU};

#[cfg(test)]
mod tests;

const FIRST_PASS: f32 = 0.55;
const MIN_GROUP: usize = 12;
const LAST_PASS: f32 = 7.5;
const MAX_PACK: usize = 320;

#[derive(Default)]
pub(super) struct SwarmDirector {
    next: f32,
    sequence: u32,
    last_size: u32,
    last_kills: u32,
    // Keep the same corridor through several pulses of a dense attack.
    heading: f32,
    remaining: u8,
    escorts_ready: f32,
    next_sweep: f32,
}

#[derive(Copy, Clone, PartialEq)]
enum Pattern {
    Pincer,
    Ribbons,
    Ring,
}

struct Formation {
    pattern: Pattern,
    angle: f32,
    axes: Vec2,
    count: usize,
}

impl Formation {
    /// The front rank is visible immediately. Deeper ranks can spill beyond
    /// the rim so the front maintains its spacing at high density.
    fn slot(&self, i: usize) -> (Vec2, i8) {
        let groups = if self.pattern == Pattern::Pincer {
            2
        } else {
            3
        };
        let wing = i % groups;
        let j = i / groups;
        let n = (self.count - wing).div_ceil(groups);
        let heading = self.angle + TAU * wing as f32 / groups as f32;

        if self.pattern == Pattern::Ribbons {
            let bank = if wing % 2 == 0 { 2 } else { -2 };
            // Stagger the files so a piercing beam can rake a whole column
            // when the player lines up with the bend.
            let start = Vec2::from_angle(heading) * self.axes;
            let forward = start.normalize_or_zero();
            let files = n.div_ceil(14).clamp(2, 8);
            let row = (j / files) as f32;
            let across = (j % files) as f32 - (files - 1) as f32 * 0.5;
            let wave = 38.0 * (row * 0.53).sin();
            return (
                start * 0.84 + forward * (20.0 * row) + forward.perp() * (wave + 18.0 * across),
                bank,
            );
        }

        // The wall has three radial escape lanes, each ~30 degrees wide,
        // aligned through every rank. Pincers leave two larger openings.
        let arc = if self.pattern == Pattern::Ring {
            1.55
        } else {
            1.19
        };
        let pitch = 21.0 / self.axes.min_element();
        let width = (arc / pitch).floor().max(6.0) as usize;
        let row = j / width;
        let slots = width.min(n - row * width);
        let u = ((j % width) as f32 + 0.5) / slots as f32 - 0.5;
        let dir = Vec2::from_angle(heading + arc * u);
        let radius = 20.0 * row as f32;
        let start = dir * self.axes;
        let offset = start + start.normalize_or_zero() * radius;
        (offset, if self.pattern == Pattern::Ring { 0 } else { 1 })
    }
}

impl Game {
    /// The same clock drives the formation director, fleet rendering and HUD.
    /// Taking fewer upgrades cannot freeze the threat at its opening strength.
    pub(super) fn swarm_pressure(&self) -> f32 {
        let duration = if self.is_rush() {
            RUSH_LENGTH
        } else {
            SESSION_LENGTH
        };
        (self.time / duration).clamp(0.0, 1.0)
    }

    // Continue tightening the formation schedule for the first five minutes
    // of Endless, without letting load grow indefinitely.
    fn front_strength(&self) -> f32 {
        self.swarm_pressure()
            + if self.endless_mode {
                ((self.time - SESSION_LENGTH) / 1200.0).clamp(0.0, 0.25)
            } else {
                0.0
            }
    }

    pub(super) fn formation_capacity(&self) -> usize {
        let p = self.front_strength();
        let peak = if self.is_rush() { 2420.0 } else { 2840.0 };
        let area = if self.screen_size.min_element() < 500.0 {
            0.6
        } else {
            1.0
        };
        let slots = (80.0 + 120.0 * p + area * peak * p * p) as usize;
        // In long runs, spend the extra density on GPU fighters instead of
        // multiplying every secondary hit by several thousand CPU leaders.
        // Specialists, interceptors and the launch cadence stay independent.
        if self.gpu_swarm.enabled() && !self.is_rush() {
            slots.min(1024)
        } else {
            slots
        }
    }

    /// Retire spent squadrons without granting false kills or XP.
    fn remaining_drones(&mut self) -> usize {
        let extent = self.screen_size * 0.55 + Vec2::splat(40.0);
        let frame = self.player_frame;
        let before = self.enemies.len();
        let mut drones = 0;
        // Moving away from an attack should free room for the next one. Only
        // project old ranks at intervals, never every tick for the whole mob.
        let sweep = self.time >= self.swarms.next_sweep;
        if sweep {
            self.swarms.next_sweep = self.time + 0.24;
        }
        self.enemies.retain(|e| {
            if matches!(e.state, EnemyState::Formation { .. }) {
                if sweep && e.state_timer > 2.15 && e.hp > 0.0 {
                    let delta = frame.delta_to(e.pos);
                    let pad = if e.state_timer > LAST_PASS {
                        0.0
                    } else {
                        165.0
                    };
                    if delta.abs().cmpgt(extent + Vec2::splat(pad)).any()
                        || delta.length_squared() > 1024.0 * 1024.0
                        || e.state_timer > 16.0
                    {
                        return false;
                    }
                }
                drones += 1;
            }
            true
        });
        self.spatial_dirty |= before != self.enemies.len();
        drones
    }

    /// Budget conventional threats separately so packs leave room for
    /// ranged enemies and specialists.
    pub(super) fn spawn_directed_wave(&mut self, dt: f32, breather: bool) {
        let drones = self.remaining_drones();
        let cap = self.enemy_cap_for_wave();
        self.update_rank_minibosses(dt, cap);
        let pressure = self.swarm_pressure();
        // The first waves pause between attacks. The final ones overlap.
        let pause_end = if self.is_rush() {
            RUSH_WAVE - pressure
        } else {
            WAVE_DURATION + self.breather_for_shape(self.wave_shape()) * (1.0 - pressure).powi(2)
        };
        if (breather && self.wave_timer <= pause_end)
            || self.boss_breather_timer > BOSS_POST_BREATHER * pressure
        {
            return;
        }
        let boss = self.boss.is_some();
        let normal_cap = if boss {
            BOSS_SPAWN_SOFT_CAP
        } else {
            100 + (self.wave as usize * 6).min(100)
        };
        let limit = cap.min(normal_cap + drones);
        if self.enemies.len() < limit {
            self.spawn_timer -= dt;
            let mut spawned = 0;
            while self.spawn_timer <= 0.0
                && self.enemies.len() < limit
                && spawned < self.max_spawns_per_frame()
            {
                self.spawn_wave_enemy();
                self.spawn_timer += self.spawn_rate_for_wave();
                spawned += 1;
            }
        }

        if self.time >= self.swarms.next.max(FIRST_PASS) {
            self.schedule_squadron(drones, cap, limit.saturating_sub(self.enemies.len()));
        }
    }

    fn schedule_squadron(&mut self, drones: usize, cap: usize, escort_slots: usize) {
        let p = self.front_strength();
        let boss = self.boss.is_some();
        // Give the first boss room to telegraph. During later fights the next
        // formation is already approaching while the boss materializes.
        if p < 0.4
            && self
                .boss
                .as_ref()
                .is_some_and(|b| b.state != BossState::Active || b.active_time < 2.0 - 4.0 * p)
        {
            return;
        }
        let cleared = self.kills_total.saturating_sub(self.swarms.last_kills);
        let dominant = self.swarms.last_size > 0 && cleared >= self.swarms.last_size * 3 / 4;
        let recovering = self.player.hp < self.player.max_hp * 0.32;
        // The clock sets a floor. Clearing a front quickly brings more ranks;
        // a wounded prism gets relief, diminishing near the finish.
        let mut scale = if recovering {
            0.62 + 0.22 * p
        } else if dominant {
            1.20
        } else {
            1.0
        };
        if self.screen_size.min_element() < 500.0 {
            scale *= 0.74;
        }
        if boss {
            scale *= (0.40 + 0.60 * p).min(1.0);
        }
        let size = 24.0 + p * (220.0 + 42.0 * p);
        let target = ((size * scale) as usize).min(MAX_PACK);
        let free = cap
            .saturating_sub(self.enemies.len())
            .min(self.formation_capacity().saturating_sub(drones));
        let count = target.min(free);
        if count < MIN_GROUP.max(target / 4) {
            self.swarms.next = self.time + 0.09;
            return;
        }

        // Multiple ranks pour through the same lanes under heavy pressure.
        // Rotate a little between ranks, then commit to a new axis and attack.
        let first = self.swarms.sequence == 0;
        let leading = self.swarms.remaining == 0;
        if leading {
            self.swarms.heading = if first {
                let axis = if self.screen_size.y > self.screen_size.x {
                    FRAC_PI_2
                } else {
                    0.0
                };
                axis + self.rng.range(-0.24, 0.24)
            } else {
                self.rng.angle()
            };
            self.swarms.remaining = (p * p * 5.0) as u8;
            self.swarms.sequence += 1;
        } else {
            self.swarms.remaining -= 1;
            self.swarms.heading += if self.swarms.sequence % 2 == 0 {
                0.045
            } else {
                -0.045
            };
        }
        let pattern = match (self.swarms.sequence - 1) % 3 {
            0 => Pattern::Pincer,
            1 => Pattern::Ribbons,
            _ => Pattern::Ring,
        };
        let angle = self.swarms.heading;
        let axes = (self.screen_size * Vec2::new(0.39, 0.38))
            .clamp(Vec2::splat(150.0), Vec2::splat(580.0));
        self.launch_formation(
            Formation {
                pattern,
                angle,
                axes,
                count,
            },
            p,
            escort_slots,
        );
        self.swarms.last_kills = self.kills_total;
        self.swarms.last_size = count as u32;

        // Accelerate by overlapping modest launches, never by dumping every
        // remaining slot into one frame. Even at peak, serve at most one batch.
        let per_second = 4.6 + p * (98.0 + p * (80.0 + 1220.0 * p));
        self.swarms.next = self.time + (size / per_second).max(0.14);
    }

    fn launch_formation(&mut self, formation: Formation, pressure: f32, escort_slots: usize) {
        // Reward spacing keeps the denser ranks from spawning a second swarm
        // of XP gems. The rank and artifact schedule still has time to matter.
        let p = pressure;
        let stride = 1 + (p * (3.0 + p * if self.is_rush() { 21.0 } else { 15.0 })) as usize;
        // The armored vanguard forces a change of course while fodder feeds
        // death chains. In Classic the fusion weapons also scale by minute.
        let minute = (self.time / 60.0).min(18.0);
        let hull = 32.0 + p * 65.0 + p.powi(3) * (470.0 * 1.24_f32.powf(minute) + 5500.0 * p * p);
        let armor_interval = if p >= 0.32 {
            (16.0 - p * 11.0).max(4.0) as usize
        } else {
            0
        };
        let counter = p >= 0.48 && self.player.hp >= self.player.max_hp * 0.32;
        let escorts = if self.time < self.swarms.escorts_ready || self.boss.is_some() {
            0
        } else if counter {
            (formation.count / 32).min(8)
        } else if self.time > 30.0 {
            (formation.count / 56).min(4)
        } else {
            0
        }
        .min(escort_slots);
        if escorts > 0 {
            self.swarms.escorts_ready = self.time + 1.8 - 0.6 * p;
        }
        for i in 0..formation.count {
            let (offset, bank) = formation.slot(i);
            let pos = self.player_frame.endpoint(offset);
            if i < escorts {
                let kind = if counter {
                    match (formation.pattern, i % 2) {
                        (Pattern::Pincer, 0) => EnemyKind::Reflector,
                        (Pattern::Pincer, _) => EnemyKind::Brute,
                        (Pattern::Ribbons, 0) => EnemyKind::Stalker,
                        (Pattern::Ribbons, _) => EnemyKind::Dasher,
                        (Pattern::Ring, 0) => EnemyKind::Anchor,
                        (Pattern::Ring, _) => EnemyKind::Emitter,
                    }
                } else {
                    EnemyKind::Brute
                };
                self.spawn_enemy_near_pos(kind, pos);
                if counter {
                    if let Some(escort) = self.enemies.last_mut() {
                        escort.hp *= 1.65;
                        escort.spawn_hp = escort.hp;
                        escort.speed *= 1.2;
                    }
                }
                continue;
            }
            let distance = offset.length();
            let armored = armor_interval > 0 && (i - escorts) % armor_interval == 0;
            let approach = (3.9 - p * 2.25).max(1.48);
            let speed = (distance / approach).clamp(62.0, 310.0) * if armored { 1.24 } else { 1.0 };
            let inward = nearest_globe_delta(pos, self.player.pos).normalize_or_zero();
            let dir = inward.rotate(Vec2::from_angle(bank as f32 * 0.16));
            let color = match bank.abs() {
                0 => [1.0, 0.33, 0.37],
                1 => [1.0, 0.34, 0.55],
                _ => [1.0, 0.45, 0.31],
            };
            let hp = hull * if armored { 2.6 + 4.0 * p } else { 1.0 };
            // Gold interceptors peel out of the curved ranks. A ring's
            // escorts stay in formation to leave the three gaps readable.
            let bank = if armored && bank != 0 { 3 } else { bank };
            self.enemies.push(Enemy {
                pos,
                kind: EnemyKind::Drone,
                state: EnemyState::Formation { bank },
                state_timer: 0.0,
                radius: 8.0 + 4.0 * p.min(1.0),
                hp,
                spawn_hp: hp,
                speed,
                charge_dir: dir * speed,
                color: if armored { [1.0, 0.68, 0.22] } else { color },
                contact_damage: 4.0 + 12.0 * p + if armored { 3.0 } else { 0.0 },
                slow_timer: 0.0,
                no_xp: (i - escorts) % stride != 0,
                spawn_grace: 0.85,
                mini_boss: None,
                prism_mark_timer: 0.0,
                link_id: 0,
                shield_broken_timer: 0.0,
            });
        }
        self.spatial_dirty = true;
    }
}

/// Fly the initial curve as a group, aim at the pilot's predicted position,
/// commit to the dive, then bank back for one more pass. Ring drones keep
/// their line through the first dive so the escape corridors stay open.
pub(super) fn steer(drone: &mut Enemy, bank: i8, intercept: glam::Vec3, dt: f32) {
    let frame = GlobeFrame::from_pos(drone.pos);
    drone.state_timer += dt;
    let age = drone.state_timer;
    let intercept_start = if bank == 3 { 0.48 } else { 1.2 };
    if age < intercept_start {
        let turn = match bank.abs() {
            1 => 0.32,
            2 => (age * 5.4).cos() * 0.95,
            _ => 0.0,
        };
        let angle = turn * bank as f32 * dt;
        drone.charge_dir = drone.charge_dir.rotate(Vec2::from_angle(angle));
    } else if (bank != 0 && age < 2.1) || age >= 4.2 {
        // Only the heading matters. Project the shared intercept onto
        // this drone's tangent axes without evaluating an arc distance.
        let tangent = Vec2::new(frame.east.dot(intercept), frame.north.dot(intercept));
        let dir = if tangent.length_squared() < 1e-12 {
            frame.delta_to_normal(intercept).normalize_or_zero()
        } else {
            tangent.normalize()
        };
        let target = dir * drone.speed * if age >= LAST_PASS { -1.4 } else { 1.0 };
        // Limited acceleration: a late change of direction beats prediction.
        let correction = (target - drone.charge_dir).clamp_length_max(drone.speed * 3.5 * dt);
        drone.charge_dir += correction;
    }
    let step = drone.charge_dir * dt;
    frame.move_transport(&mut drone.pos, &mut drone.charge_dir, step);
}
