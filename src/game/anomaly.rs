//! One rule per seed, independent of the random stream used for spawns and drafts.
use super::*;
use std::f32::consts::TAU;

#[cfg(test)]
mod tests;

const SLIPSTREAM: u8 = 0;
const DEAD_CALM: u8 = 1;
const STAR_FORGE: u8 = 2;
const KINETIC_RETURN: u8 = 3;
const CLOSE_CALL: u8 = 4;
const ECHO_COLONY: u8 = 5;
const COLORS: [[f32; 3]; 6] = [
    [1.0, 0.52, 0.27],
    [0.64, 0.77, 1.0],
    [1.0, 0.88, 0.41],
    [0.44, 0.98, 0.86],
    [0.77, 0.55, 1.0],
    [0.36, 0.92, 1.0],
];
const WAKE_LENGTH: f32 = 2.25;
const TURRET_LIFE: f32 = 5.5;
const REPULSE_RADIUS: f32 = 222.0;
const GEM_COST: u32 = 8;
const KILL_COST: u32 = 15;

#[derive(Default)]
pub(super) struct State {
    progress: f32,
    spent: u32,
    previous: Vec2,
    dashing: bool,
    // Every effect in this list belongs to the same rule for the whole run.
    effects: Vec<Effect>,
}

#[derive(Clone, Copy, Default)]
struct Effect {
    pos: Vec2,
    origin: Vec2,
    heading: Vec2,
    age: f32,
    cooldown: f32,
}

impl Game {
    pub fn anomaly_id(&self) -> u8 {
        (self.seed % COLORS.len() as u32) as u8
    }

    pub fn anomaly_charge(&self) -> f32 {
        match self.anomaly_id() {
            SLIPSTREAM => 1.0 - self.dash_cooldown_pct(),
            STAR_FORGE => (self.gems_collected % GEM_COST) as f32 / GEM_COST as f32,
            ECHO_COLONY => (self.kills_total % KILL_COST) as f32 / KILL_COST as f32,
            _ => self.anomaly.progress.clamp(0.0, 1.0),
        }
    }

    // Find a living target in the player-relative spatial grid. Seekers do not
    // retain enemy indices across the death-resolution swap/removes.
    fn anomaly_target(&mut self, origin: Vec2) -> Option<Vec2> {
        self.ensure_spatial_grid();
        let here = nearest_globe_delta(self.player.pos, origin);
        let mut best = 530.0_f32.powi(2);
        let mut target = None;
        self.spatial.query_circle(here, 530.0, |i| {
            let d = here.distance_squared(self.spatial.local_pos(i));
            if d < best && self.enemies[i].hp > 0.0 {
                best = d;
                target = Some(self.enemies[i].pos);
            }
        });
        if let Some(boss) = &self.boss {
            if boss.state == BossState::Active
                && boss.hp > 0.0
                && globe_distance(origin, boss.pos).powi(2) < best
            {
                target = Some(boss.pos);
            }
        }
        target
    }

    fn anomaly_beam(&mut self, start: Vec2, end: Vec2, thickness: f32, max_life: f32) {
        self.beams.push(Beam {
            start,
            end,
            thickness,
            max_life,
            life: 0.0,
            is_echo: false,
            color: COLORS[self.anomaly_id() as usize],
        });
    }

    fn anomaly_cut(&mut self, start: Vec2, end: Vec2, width: f32, damage: f32) {
        self.gpu_swarm.cut(start, end, width, damage);
        self.ensure_spatial_grid();
        let p = nearest_globe_delta(self.player.pos, start);
        let q = nearest_globe_delta(self.player.pos, end);
        self.spatial.query_segment(p, q, width, |i| {
            let e = &mut self.enemies[i];
            if e.hp > 0.0
                && capsule_circle_intersect(p, q, width, self.spatial.local_pos(i), e.radius)
            {
                self.total_damage_dealt += damage.min(e.hp);
                e.hp -= damage;
                self.hit_flash_positions.push(e.pos);
            }
        });
    }

    fn repulse(&mut self, power: f32) {
        let pos = self.player.pos;
        self.damage_area(pos, REPULSE_RADIUS, 255.0 * power, 0.0, 0.36, 0.42);
        self.spatial.query_circle(Vec2::ZERO, REPULSE_RADIUS, |i| {
            let e = &mut self.enemies[i];
            if e.hp <= 0.0 {
                return;
            }
            // Apply the push in the enemy's own tangent plane. At a pole,
            // the player's local north can be the enemy's local south.
            let away = -nearest_globe_delta(e.pos, pos);
            let falloff = 1.0 - away.length() / REPULSE_RADIUS;
            if falloff > 0.0 {
                let step = away.normalize_or_zero() * 225.0 * falloff;
                // Orbiters store their distance and spin sign here, not a heading.
                if e.kind == EnemyKind::Orbiter {
                    move_on_globe(&mut e.pos, step);
                } else {
                    move_on_globe_transport(&mut e.pos, &mut e.charge_dir, step);
                }
            }
        });
        self.mark_spatial_dirty();
        self.projectiles
            .retain(|p| globe_distance(pos, p.pos) > REPULSE_RADIUS + p.radius);
        self.anomaly.effects.push(Effect {
            pos,
            ..Effect::default()
        });
        self.audio_event_bits |= AUDIO_MINE_BURST;
    }

    pub(super) fn update_anomaly(&mut self, dt: f32) {
        if dt <= 0.0 {
            return;
        }
        let id = self.anomaly_id();
        let pos = self.player.pos;
        let dashing = self.player.dash_timer > 0.0;
        let power = self.global_damage_mult() * 1.22_f32.powf((self.time / 60.0).min(18.0));
        match id {
            SLIPSTREAM => {
                if dashing && !self.anomaly.dashing {
                    // A single continuous capsule per dash, including refunded dashes.
                    if self.anomaly.effects.len() == 4 {
                        self.anomaly.effects.remove(0);
                    }
                    self.anomaly.effects.push(Effect {
                        pos,
                        origin: pos,
                        ..Effect::default()
                    });
                }
                if self.anomaly.dashing {
                    if let Some(wake) = self.anomaly.effects.last_mut() {
                        wake.pos = pos;
                    }
                }
            }
            DEAD_CALM => {
                if dashing || self.input.length_squared() > 0.01 {
                    self.anomaly.progress = 0.0;
                } else {
                    self.anomaly.progress += dt / 1.2;
                    if self.anomaly.progress >= 1.0 - 1e-6 {
                        self.anomaly.progress = 0.0;
                        let angle = self
                            .anomaly_target(pos)
                            .map(|p| self.player_frame.delta_to(p).to_angle())
                            .unwrap_or(self.time);
                        for i in 0..14 {
                            let dir = Vec2::from_angle(angle + TAU * i as f32 / 14.0);
                            let end = self.player_frame.endpoint(dir * 475.0);
                            self.anomaly_beam(pos, end, 3.2, 0.29);
                            self.anomaly_cut(pos, end, 12.0, 190.0 * power);
                        }
                        // One boss hit, even if the boss covers the star's center.
                        self.damage_boss_area(pos, 475.0, 190.0 * power, 0.42);
                        self.audio_beam_count += 14;
                    }
                }
            }
            STAR_FORGE => {
                // Bank large pickups rather than creating hundreds of seekers at once.
                if self.anomaly.spent < self.gems_collected / GEM_COST
                    && self.anomaly.effects.len() <= 9
                {
                    self.anomaly.spent += 1;
                    for i in 0..3 {
                        let angle = self.anomaly.spent as f32 * 2.4 + TAU * i as f32 / 3.0;
                        self.anomaly.effects.push(Effect {
                            pos,
                            origin: pos,
                            heading: Vec2::from_angle(angle),
                            ..Effect::default()
                        });
                    }
                }
            }
            KINETIC_RETURN => {
                let travel = -nearest_globe_delta(pos, self.anomaly.previous);
                self.anomaly.progress += travel.length() / 500.0;
                if self.anomaly.progress >= 1.0
                    && self.anomaly.effects.len() < 3
                    && travel.length_squared() > 0.0
                {
                    self.anomaly.progress -= 1.0;
                    self.anomaly.effects.push(Effect {
                        pos,
                        origin: pos,
                        heading: travel.normalize_or_zero(),
                        ..Effect::default()
                    });
                }
            }
            CLOSE_CALL => {
                self.ensure_spatial_grid();
                let mut threats = 0;
                self.spatial.query_circle(Vec2::ZERO, 134.0, |i| {
                    let e = &self.enemies[i];
                    let d = self.spatial.local_pos(i).length() - e.radius;
                    if e.hp > 0.0 && d > self.player.radius && d < 134.0 {
                        threats += 1;
                    }
                });
                if threats > 0 {
                    self.anomaly.progress += dt * (0.85 + 0.21 * threats.min(7) as f32);
                }
                if self.anomaly.progress >= 1.0 {
                    self.anomaly.progress -= 1.0;
                    self.repulse(power);
                }
            }
            ECHO_COLONY => {
                let earned = self.kills_total / KILL_COST;
                // Only the four most recent turrets persist, even on a board clear.
                self.anomaly.spent = self.anomaly.spent.max(earned.saturating_sub(4));
                while self.anomaly.spent < earned {
                    let dir = Vec2::from_angle(self.anomaly.spent as f32 * TAU / 4.0);
                    self.anomaly.spent += 1;
                    if self.anomaly.effects.len() == 4 {
                        self.anomaly.effects.remove(0);
                    }
                    self.anomaly.effects.push(Effect {
                        pos: self.player_frame.endpoint(dir * 43.0),
                        ..Effect::default()
                    });
                }
            }
            _ => unreachable!(),
        }
        self.anomaly.previous = pos;
        self.anomaly.dashing = dashing;
        let mut i = 0;
        while i < self.anomaly.effects.len() {
            let mut effect = self.anomaly.effects[i];
            effect.age += dt;
            effect.cooldown -= dt;
            if self.step_anomaly(id, &mut effect, dt, power) {
                self.anomaly.effects[i] = effect;
                i += 1;
            } else {
                self.anomaly.effects.remove(i);
            }
        }
    }

    fn step_anomaly(&mut self, id: u8, fx: &mut Effect, dt: f32, power: f32) -> bool {
        match id {
            SLIPSTREAM => {
                self.anomaly_cut(fx.origin, fx.pos, 29.0, 680.0 * power * dt);
                self.projectiles.retain(|p| {
                    !capsule_circle_intersect_globe(fx.origin, fx.pos, 29.0, p.pos, p.radius)
                });
                if fx.cooldown <= 0.0 && fx.pos != fx.origin {
                    self.anomaly_beam(fx.origin, fx.pos, 5.0, 0.19);
                    fx.cooldown = 0.09;
                }
                fx.age < WAKE_LENGTH
            }
            STAR_FORGE | KINETIC_RETURN => {
                let comet = id == STAR_FORGE;
                let target = if comet && fx.age > 0.095 {
                    self.anomaly_target(fx.pos)
                } else if !comet && fx.age > 0.39 {
                    Some(self.player.pos)
                } else {
                    None
                };
                let speed = if comet {
                    670.0
                } else if target.is_some() {
                    1290.0
                } else {
                    840.0
                };
                let start = fx.pos;
                let mut step = speed * dt;
                let mut arrived = false;
                if let Some(p) = target {
                    let delta = nearest_globe_delta(start, p);
                    arrived = delta.length() <= step + 8.0;
                    step = step.min(delta.length());
                    fx.heading = delta.normalize_or_zero();
                }
                let movement = fx.heading * step;
                move_on_globe_transport(&mut fx.pos, &mut fx.heading, movement);
                // Keep the ribbon cost bounded even on high refresh rate displays.
                if fx.cooldown <= 0.0 || arrived {
                    self.anomaly_beam(fx.origin, fx.pos, if comet { 2.3 } else { 4.0 }, 0.16);
                    fx.origin = fx.pos;
                    fx.cooldown = 0.025;
                }
                if !comet {
                    self.anomaly_cut(start, fx.pos, 32.0, 3600.0 * power * dt);
                    self.damage_boss_area(fx.pos, 32.0, 3600.0 * power * dt, 0.35);
                }
                if comet && (arrived || fx.age >= 1.15) {
                    self.damage_area(fx.pos, 78.0, 188.0 * power, 0.0, 0.0, 0.34);
                    for i in 0..6 {
                        self.particles.push(Particle {
                            pos: fx.pos,
                            vel: Vec2::from_angle(TAU * i as f32 / 6.0) * 260.0,
                            life: 0.0,
                            max_life: 0.24,
                            size: 3.2,
                            color: COLORS[id as usize],
                        });
                    }
                    return false;
                }
                !arrived && fx.age < 2.1
            }
            CLOSE_CALL => fx.age < 0.4,
            ECHO_COLONY => {
                if fx.cooldown <= 0.0 {
                    fx.cooldown = 0.1;
                    if let Some(p) = self.anomaly_target(fx.pos) {
                        self.anomaly_beam(fx.pos, p, 2.6, 0.2);
                        self.damage_area(p, 48.0, 124.0 * power, 0.0, 0.0, 0.35);
                        self.audio_beam_count += 1;
                        fx.cooldown = 0.48;
                    }
                }
                fx.age < TURRET_LIFE
            }
            _ => false,
        }
    }

    pub(super) fn draw_anomaly(&mut self) {
        let id = self.anomaly_id();
        let [r, g, b] = COLORS[id as usize];
        let mut draw = |p: Vec2, radius, shape, a| {
            self.circle_buf.push(CircleInstance {
                x: p.x,
                y: p.y,
                radius,
                r,
                g,
                b,
                a,
                glow: 1.6,
                shape,
            });
        };
        let progress = self.anomaly.progress;
        if matches!(id, DEAD_CALM | CLOSE_CALL) && progress > 0.05 {
            let count = if id == DEAD_CALM { 14 } else { 8 };
            for i in 0..count {
                let dir = Vec2::from_angle(self.time + TAU * i as f32 / count as f32);
                draw(
                    self.camera + dir * (65.0 - 37.0 * progress),
                    2.3,
                    SHAPE_ORB,
                    0.38 + progress * 0.6,
                );
            }
        }
        for fx in &self.anomaly.effects {
            let p = self.camera + self.player_frame.delta_to(fx.pos);
            match id {
                SLIPSTREAM => {
                    let start = self.camera + self.player_frame.delta_to(fx.origin);
                    for i in 0..12 {
                        let t = (i as f32 / 12.0 + fx.age * 0.43).fract();
                        let offset = Vec2::from_angle(t * TAU * 3.0 + fx.age * 9.0);
                        draw(
                            start.lerp(p, t) + offset * 18.0,
                            4.2,
                            SHAPE_ORB,
                            1.0 - fx.age / WAKE_LENGTH,
                        );
                    }
                }
                STAR_FORGE => draw(p, 9.0, SHAPE_STAR, 1.0),
                KINETIC_RETURN => {
                    draw(p, 29.0, SHAPE_RING, 0.65);
                    let arm = Vec2::from_angle(fx.age * 19.0) * 25.0;
                    for blade in [p - arm, p + arm] {
                        draw(blade, 10.0, SHAPE_PRISM, 1.0);
                    }
                }
                CLOSE_CALL => {
                    let t = fx.age / 0.4;
                    draw(
                        p,
                        REPULSE_RADIUS * (1.0 - (1.0 - t).powi(3)),
                        SHAPE_RING,
                        1.0 - t,
                    );
                }
                ECHO_COLONY => {
                    draw(p, 14.0, SHAPE_PRISM, 1.0);
                    draw(p, 22.0, SHAPE_RING, 1.0 - fx.age / TURRET_LIFE);
                }
                _ => {}
            }
        }
    }
}
