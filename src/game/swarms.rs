//! Swells of fragile drones between the regular, heavier enemy spawns.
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
    // Reuse the collision scratch buffer. Deaths can change indices, so no
    // per-drone state persists here from one update to the next.
    pub(super) pushes: Vec<Vec2>,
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
    /// Retire spent squadrons without granting false kills or XP.
    fn remaining_drones(&mut self) -> usize {
        let extent = self.screen_size * 0.55 + Vec2::splat(40.0);
        let frame = self.player_frame;
        let before = self.enemies.len();
        let mut drones = 0;
        self.enemies.retain(|e| {
            if matches!(e.state, EnemyState::Formation { .. }) {
                if e.state_timer > LAST_PASS && e.hp > 0.0 {
                    let delta = frame.delta_to(e.pos);
                    if delta.abs().cmpgt(extent).any()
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
        if breather || self.boss_breather_timer > 0.0 {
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
            self.schedule_squadron(drones, cap);
        }
    }

    fn schedule_squadron(&mut self, drones: usize, cap: usize) {
        // Let bosses establish their telegraph and first attack in clear space.
        if self
            .boss
            .as_ref()
            .is_some_and(|b| b.state != BossState::Active || b.active_time < 4.0)
        {
            return;
        }
        let boss = self.boss.is_some();
        let rush = self.is_rush();
        let elapsed = self.time / if rush { RUSH_LENGTH } else { SESSION_LENGTH };
        let rank = self.rank as f32 / if rush { 22.0 } else { 42.0 };
        let pressure = (elapsed * 0.60 + rank * 0.40).clamp(0.0, 1.0);
        let cleared = self.kills_total.saturating_sub(self.swarms.last_kills);
        let dominant = self.swarms.last_size > 0 && cleared * 4 >= self.swarms.last_size * 3;
        let recovering = self.player.hp < self.player.max_hp * 0.32;
        let mut scale = if recovering {
            0.60
        } else if dominant {
            1.25
        } else {
            1.0
        };
        if self.screen_size.min_element() < 500.0 {
            scale *= 0.78;
        }
        // Keep fodder fragile even when whole ranks disappear in a single attack.
        let target = ((24.0 + pressure * 265.0) * scale) as usize;
        let swarm_cap = if boss {
            26 + (pressure * 52.0) as usize
        } else {
            460
        };
        let free = cap
            .saturating_sub(self.enemies.len())
            .min(swarm_cap.saturating_sub(drones));
        let count = if boss { target / 3 } else { target }
            .min(free)
            .min(MAX_PACK);
        if count < MIN_GROUP || count < target.min(swarm_cap) / 4 {
            self.swarms.next = self.time + 0.45;
            return;
        }
        let pattern = match self.swarms.sequence % 3 {
            0 => Pattern::Pincer,
            1 => Pattern::Ribbons,
            _ => Pattern::Ring,
        };
        let angle = if self.swarms.sequence == 0 {
            // Open along the long edge with room to read the first approach.
            let axis = if self.screen_size.y > self.screen_size.x {
                FRAC_PI_2
            } else {
                0.0
            };
            axis + self.rng.range(-0.24, 0.24)
        } else {
            self.rng.angle()
        };
        let axes = (self.screen_size * Vec2::new(0.39, 0.38))
            .clamp(Vec2::splat(150.0), Vec2::splat(580.0));
        self.launch_formation(
            Formation {
                pattern,
                angle,
                axes,
                count,
            },
            pressure,
        );
        self.swarms.sequence += 1;
        self.swarms.last_kills = self.kills_total;
        self.swarms.last_size = count as u32;

        // Chain skillful clears into the next volley sooner. Keep the longer
        // gap after a ring for fragile builds and during boss telegraphs.
        let relentless = dominant && !recovering && !boss && self.rank >= 9;
        let rest = match (pattern, relentless) {
            (Pattern::Ring, true) => 0.85,
            (Pattern::Ring, false) => 2.5,
            _ => 0.0,
        };
        let base = if rush { 5.6 } else { 6.5 };
        let cadence = base - pressure * 3.5 - if relentless { 1.2 } else if dominant { 0.55 } else { 0.0 };
        let relief = if recovering { 2.0 } else { 0.0 };
        self.swarms.next =
            self.time + cadence.max(1.65) + rest + relief + if boss { 3.0 } else { 0.0 };
    }

    fn launch_formation(&mut self, formation: Formation, pressure: f32) {
        // Preserve XP pacing and avoid hundreds of gem updates per discharge.
        // Early drones all pay out, later ranks carry a more dispersed bounty.
        let stride = 1 + (pressure * if self.is_rush() { 7.0 } else { 3.0 }) as usize;
        // Late Rush needs pressure against builds that erase the unarmored
        // ranks immediately. Give each formation a different counterplay.
        let counter = self.is_rush()
            && self.time >= 100.0
            && self.rank >= 10
            && self.player.hp >= self.player.max_hp * 0.32;
        let escorts = if counter {
            (formation.count / 32).min(8)
        } else if self.boss.is_none() && self.time > 30.0 {
            (formation.count / 56).min(4)
        } else {
            0
        };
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
            let speed = (distance / (3.9 - pressure * 1.55)).clamp(62.0, 235.0);
            let inward = nearest_globe_delta(pos, self.player.pos).normalize_or_zero();
            let dir = inward.rotate(Vec2::from_angle(bank as f32 * 0.16));
            let color = match bank.abs() {
                0 => [1.0, 0.33, 0.37],
                1 => [1.0, 0.34, 0.55],
                _ => [1.0, 0.45, 0.31],
            };
            let hp = 32.0 + 58.0 * pressure;
            self.enemies.push(Enemy {
                pos,
                kind: EnemyKind::Drone,
                state: EnemyState::Formation { bank },
                state_timer: 0.0,
                radius: 8.0,
                hp,
                spawn_hp: hp,
                speed,
                charge_dir: dir * speed,
                color,
                contact_damage: 4.0 + 6.0 * pressure,
                slow_timer: 0.0,
                no_xp: i % stride != 0,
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
pub(super) fn steer(drone: &mut Enemy, bank: i8, intercept: Vec2, dt: f32) {
    drone.state_timer += dt;
    let age = drone.state_timer;
    if age < 1.2 {
        let turn = match bank.abs() {
            1 => 0.32,
            2 => (age * 5.4).cos() * 0.95,
            _ => 0.0,
        };
        let angle = turn * bank as f32 * dt;
        drone.charge_dir = drone.charge_dir.rotate(Vec2::from_angle(angle));
    } else if (bank != 0 && age < 2.1) || age >= 4.2 {
        let delta = nearest_globe_delta(drone.pos, intercept);
        let target =
            delta.normalize_or_zero() * drone.speed * if age >= LAST_PASS { -1.4 } else { 1.0 };
        // Limited acceleration: a late change of direction beats prediction.
        let correction = (target - drone.charge_dir).clamp_length_max(drone.speed * 3.5 * dt);
        drone.charge_dir += correction;
    }
    let step = drone.charge_dir * dt;
    move_on_globe_transport(&mut drone.pos, &mut drone.charge_dir, step);
}
