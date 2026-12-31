use super::*;
use std::f32::consts::{PI, TAU};

#[path = "ascended.rs"]
mod ascended;
use ascended::*;
#[path = "convergence.rs"]
mod convergence;

#[cfg(test)]
#[path = "ascended_tests.rs"]
mod ascended_tests;

const THUNDER: usize = 0;
const RAZOR: usize = 1;
const SUN: usize = 2;
const TIDE: usize = 3;
const LIFETIMES: [f32; 4] = [0.44, 1.0, 0.68, 1.65];
const COLLAPSE: f32 = 0.7;
const COLORS: [[f32; 3]; 4] = [
    [0.28, 0.92, 1.0],
    [0.77, 0.47, 1.0],
    [1.0, 0.55, 0.08],
    [1.0, 0.25, 0.83],
];

#[derive(Clone, Copy)]
struct Impact {
    kind: usize,
    shape: u8,
    pos: Vec2,
    radius: f32,
    age: f32,
    duration: f32,
}

#[derive(Default)]
pub(super) struct Attacks {
    convergence: convergence::Convergence,
    cooldowns: [f32; 4],
    impacts: Vec<Impact>,
    angle: f32,
    flare: f32,
    orbit: f32,
    teeth: usize,
    blade_radius: f32,
    blade_shape: u8,
    last_blades: [Option<Vec2>; 12],
    sling_axis: f32,
    sling_progress: f32,
    orb: Option<Vec2>,
    orb_target: Vec2,
    orb_delay: f32,
    sweep_axis: f32,
    sweep_progress: f32,
    lance: Option<Vec2>,
    meteor: Option<(Vec2, u8)>,
    pulses_left: u8,
    pulse_delay: f32,
    bolt_from: Vec2,
    bolt_left: u8,
    bolt_delay: f32,
    suns_left: u8,
    sun_delay: f32,
}

impl Attacks {
    fn blade_offset(&self, i: usize) -> Vec2 {
        let turn = TAU * i as f32 / self.teeth as f32;
        match self.blade_shape {
            SATURN if i >= self.teeth / 2 => {
                Vec2::from_angle(-self.angle + turn * 2.0) * (self.orbit + 90.0)
            }
            SATURN => Vec2::from_angle(self.angle + turn * 2.0) * self.orbit,
            STAR_SLING => {
                let fan = i as f32 - (self.teeth - 1) as f32 * 0.5;
                let arc = (self.sling_progress * TAU).sin() * 0.28;
                Vec2::from_angle(self.sling_axis + fan * 0.31 + arc) * self.orbit
            }
            _ => Vec2::from_angle(self.angle + turn) * self.orbit,
        }
    }
}

impl Game {
    fn impact(&mut self, kind: usize, shape: u8, pos: Vec2, radius: f32) {
        self.fusion.attacks.impacts.push(Impact {
            kind,
            shape,
            pos,
            radius,
            age: 0.0,
            duration: if shape == WHITE_HOLE {
                0.62
            } else {
                LIFETIMES[kind]
            },
        });
    }

    // Index into the existing player-relative tangent grid. For crowd attacks,
    // score the nearest candidate in each angular sector by its live neighbors.
    // Only twelve local queries are needed even at peak swarm density.
    pub(in crate::game) fn fusion_target(&mut self, from: Vec2, cluster: bool, skip: f32) -> Option<Vec2> {
        self.ensure_spatial_grid();
        let local = nearest_globe_delta(self.player.pos, from);
        let reach = (self.screen_size.y * 0.64).clamp(365.0, 610.0);
        let swarm = || self.gpu_swarm.target(self.time)
            .filter(|p| (skip..reach).contains(&globe_distance(from, *p)));
        let boss = || {
            self.boss
                .as_ref()
                .filter(|b| {
                    b.state == BossState::Active
                        && b.hp > 0.0
                        && (skip..reach).contains(&globe_distance(from, b.pos))
                })
                .map(|b| b.pos)
        };
        if !cluster {
            return self.spatial.nearest(local, |i| {
                let d = self.spatial.local_pos(i).distance_squared(local);
                self.enemies[i].hp > 0.0 && d >= skip * skip && d <= reach * reach
            }).map(|i| self.enemies[i].pos).or_else(boss).or_else(swarm);
        }

        let mut sectors = [None; 12];
        let mut best = [f32::MAX; 12];
        for (i, e) in self.enemies.iter().enumerate() {
            if e.hp <= 0.0 {
                continue;
            }
            let p = self.spatial.local_pos(i);
            let d = p.distance_squared(local);
            if d < skip * skip || d > reach * reach {
                continue;
            }
            let sector = (((p.y.atan2(p.x) + PI) * (12.0 / TAU)) as usize).min(11);
            if d < best[sector] {
                sectors[sector] = Some(i);
                best[sector] = d;
            }
        }
        let mut score = f32::NEG_INFINITY;
        let mut selection = None;
        for i in sectors.into_iter().flatten() {
            let p = self.spatial.local_pos(i);
            let mut value = -p.distance(local) * 0.011;
            self.spatial.query_circle(p, 106.0, |k| {
                if self.enemies[k].hp > 0.0
                    && p.distance_squared(self.spatial.local_pos(k)) < 106.0 * 106.0
                {
                    value += 1.0;
                }
            });
            if value > score {
                selection = Some(self.enemies[i].pos);
                score = value;
            }
        }
        selection.or_else(boss).or_else(swarm)
    }

    pub(in crate::game) fn fusion_power(&self) -> f32 {
        // Keep pace with the rising health curve without erasing boss phases.
        let minutes = (self.time / 60.0).min(18.0);
        self.global_damage_mult() * 1.24_f32.powf(minutes)
    }

    fn fork(&mut self, from: Vec2, to: Vec2, radius: f32, power: f32) {
        let delta = nearest_globe_delta(from, to);
        let side = delta.normalize_or_zero().perp() * delta.length().min(115.0) * 0.11;
        let mut start = from;
        for (i, bend) in [0.55, -0.72, 0.96, -0.32, 0.0].into_iter().enumerate() {
            let end = if i == 4 {
                to
            } else {
                tangent_endpoint_on_globe(from, delta * ((i + 1) as f32 / 5.0) + side * bend)
            };
            self.beams.push(Beam {
                start,
                end,
                life: 0.0,
                max_life: 0.18,
                thickness: 2.6,
                color: COLORS[THUNDER],
                is_echo: false,
            });
            start = end;
        }
        self.damage_area(to, radius, power, 0.0, 1.65, 0.58);
        let shape = if self.ascension(THUNDER as u8) == 2 {
            STORM_GRID
        } else {
            8
        };
        self.impact(THUNDER, shape, to, radius);
    }

    fn thunderhead(&mut self, dt: f32, tier: u8, origin: Vec2) {
        let a = &mut self.fusion.attacks;
        let first = a.cooldowns[THUNDER] <= 0.0 && a.bolt_left == 0;
        if first {
            a.bolt_left = [0, 3, 5, 9][tier as usize];
            a.bolt_from = origin;
            a.bolt_delay = 0.0;
            a.cooldowns[THUNDER] = [0.0, 2.1, 1.78, 1.48][tier as usize];
        }
        a.bolt_delay -= dt;
        if a.bolt_left == 0 || a.bolt_delay > 0.0 {
            return;
        }
        let from = a.bolt_from;
        let Some(target) = self.fusion_target(from, false, if first { 0.0 } else { 46.0 }) else {
            self.fusion.attacks.bolt_left = 0;
            if first {
                self.fusion.attacks.cooldowns[THUNDER] = 0.12;
            }
            return;
        };
        if first {
            self.audio_event_bits |= AUDIO_THUNDERHEAD;
        }
        let level = tier as f32;
        self.fork(
            from,
            target,
            34.0 + 20.0 * level,
            (122.0 + 78.0 * level) * self.fusion_power(),
        );
        let a = &mut self.fusion.attacks;
        a.bolt_left -= 1;
        a.bolt_delay += 0.078;
        a.bolt_from = target;
    }

    fn razors(&mut self, dt: f32, tier: u8, thunder: u8, haste: f32) {
        let level = tier as f32;
        let dashing = self.player.dash_timer > 0.0;
        let shape = match self.ascension(RAZOR as u8) {
            1 => SATURN,
            2 => STAR_SLING,
            _ => 9,
        };
        let launch = dashing && self.fusion.attacks.flare < 0.8;
        if shape == STAR_SLING {
            self.aim_sling(dt * haste, launch, tier);
        }
        let a = &mut self.fusion.attacks;
        if a.blade_shape != shape {
            a.last_blades.fill(None);
            a.blade_shape = shape;
        }
        if launch {
            self.audio_event_bits |= AUDIO_RAZOR_ORBIT;
        }
        a.flare = if dashing {
            1.0
        } else {
            (a.flare - dt * 1.48).max(0.0)
        };
        let burst = (a.flare * PI).sin().max(0.0);
        a.teeth = tier as usize * if shape == SATURN { 4 } else { 2 };
        a.blade_radius = 21.0 + level * 4.0 + 11.0 * burst;
        a.angle = (a.angle + dt * (3.7 + level * 0.92 + a.flare * 5.0) * haste) % TAU;
        a.orbit = 83.0 + 12.0 * level + 15.0 * (self.time * 3.2).sin() + 136.0 * burst;
        if shape == STAR_SLING {
            a.orbit = 46.0 + (a.sling_progress * PI).sin() * (350.0 + 33.0 * level);
            a.blade_radius += 10.0;
        }
        let radius = a.blade_radius;
        let scale = if shape == STAR_SLING { 2.15 } else { 1.0 };
        let dps =
            (920.0 + 560.0 * level) * (1.0 + 2.7 * a.flare) * self.fusion_power() * haste * scale;
        for i in 0..self.fusion.attacks.teeth {
            let end = self
                .player_frame
                .endpoint(self.fusion.attacks.blade_offset(i));
            let start = self.fusion.attacks.last_blades[i]
                .replace(end)
                .unwrap_or(end);
            // Swept teeth catch targets even on low frame rates and across a dash.
            self.cut_segment(start, end, radius, dt * dps, 0.0, thunder > 0);
            self.damage_boss_area(end, radius, dps * dt, 0.55);
            if launch && thunder > 0 {
                if let Some(target) = self.fusion_target(end, false, 0.0) {
                    self.fork(
                        end,
                        target,
                        65.0,
                        (132.0 + 74.0 * thunder as f32) * self.fusion_power(),
                    );
                }
            }
        }
    }

    fn solar_blast(&mut self, pos: Vec2, radius: f32, damage: f32) {
        // A short slanted ray identifies the strike point before the bloom fades.
        let offset = self.player_frame.delta_to(pos);
        self.beams.push(Beam {
            start: self
                .player_frame
                .endpoint(offset + Vec2::new(110.0, -410.0)),
            end: pos,
            life: 0.0,
            max_life: 0.22,
            thickness: 5.0,
            color: COLORS[SUN],
            is_echo: false,
        });
        self.damage_area(pos, radius, damage, 0.0, 0.0, 0.55);
        let shape = if self.ascension(SUN as u8) == 2 {
            METEOR_CHOIR
        } else {
            10
        };
        self.impact(SUN, shape, pos, radius);
        self.shake_amount = self.shake_amount.max(3.2);
    }

    fn sunfall(&mut self, dt: f32, tier: u8) {
        let a = &mut self.fusion.attacks;
        if a.cooldowns[SUN] <= 0.0 && a.suns_left == 0 {
            a.suns_left = [0, 1, 2, 4][tier as usize];
            a.sun_delay = 0.0;
            a.cooldowns[SUN] = 3.3 - tier as f32 * 0.35;
        }
        a.sun_delay -= dt;
        if a.suns_left == 0 || a.sun_delay > 0.0 {
            return;
        }
        if let Some(pos) = self.fusion_target(self.player.pos, true, 0.0) {
            let level = tier as f32;
            self.audio_event_bits |= AUDIO_SUNFALL;
            self.solar_blast(
                pos,
                82.0 + 24.0 * level,
                (305.0 + 142.0 * level) * self.fusion_power(),
            );
            self.fusion.attacks.suns_left -= 1;
            self.fusion.attacks.sun_delay += 0.21;
        } else {
            self.fusion.attacks.sun_delay = 0.1;
        }
    }

    fn eventide(&mut self, dt: f32, tier: u8, sun: u8) {
        let level = tier as f32;
        let branch = self.ascension(TIDE as u8);
        if branch == 2 {
            self.white_hole(dt, tier, sun);
        } else if self.fusion.attacks.cooldowns[TIDE] <= 0.0 {
            if let Some(pos) = self.fusion_target(self.player.pos, true, 0.0) {
                if branch == 1 {
                    for _ in 0..2 {
                        self.impact(TIDE, TWIN_HORIZONS, self.player.pos, 113.0 + 24.0 * level);
                    }
                } else {
                    self.impact(TIDE, 11, pos, 131.0 + 37.0 * level);
                }
                self.fusion.attacks.cooldowns[TIDE] = 5.05 - 0.68 * level;
            } else {
                self.fusion.attacks.cooldowns[TIDE] = 0.13;
            }
        }
        let collapse = LIFETIMES[TIDE] * COLLAPSE;
        // A draft may change the branch mid-attack. Existing wells keep their
        // original behavior through collapse, independent of the next cast.
        let mut first = None;
        let count = self.fusion.attacks.impacts.len();
        for i in 0..count {
            let well = &mut self.fusion.attacks.impacts[i];
            if well.kind != TIDE || well.shape == WHITE_HOLE || well.age >= collapse {
                continue;
            }
            let step = dt.min(collapse - well.age);
            if well.shape == TWIN_HORIZONS {
                let axis = Vec2::from_angle((self.time + well.age) * 1.58);
                let offset = axis * (153.0 + 23.0 * level);
                well.pos =
                    self.player_frame
                        .endpoint(if first.is_none() { offset } else { -offset });
            }
            let well = *well;
            if well.shape == TWIN_HORIZONS {
                if let Some(start) = first {
                    let damage =
                        (1360.0 + 420.0 * level) * self.fusion_power() * step * self.fusion_haste();
                    self.piercing_link(start, well.pos, LINK_RADIUS, damage, 0.25);
                } else {
                    first = Some(well.pos);
                }
            }
            self.pull_well(well.pos, well.radius, step, level);
            if well.age + dt >= collapse {
                let power = self.fusion_power();
                self.audio_event_bits |= AUDIO_EVENTIDE;
                self.damage_area(
                    well.pos,
                    well.radius,
                    (418.0 + 225.0 * level) * power,
                    0.0,
                    0.0,
                    0.68,
                );
                self.shake_amount = self.shake_amount.max(5.4);
                self.corona(well.pos, well.radius, level, sun);
            }
        }
    }

    fn pull_well(&mut self, pos: Vec2, radius: f32, step: f32, level: f32) {
        self.gpu_swarm.well(pos, radius);
        // Integrate an inward and a tangential component, with a softer core.
        // The local tangent is evaluated at each enemy so it works over poles.
        let mut moved = false;
        let center = globe_normal(pos);
        let cached = !self.spatial_dirty && self.spatial_count == self.enemies.len();
        for (i, e) in self.enemies.iter_mut().enumerate() {
            if e.hp <= 0.0 {
                continue;
            }
            let n = if cached { self.spatial.normal(i) } else { globe_normal(e.pos) };
            if n.distance_squared(center) * GLOBE_RADIUS.powi(2) > (radius + e.radius).powi(2) {
                continue;
            }
            let frame = GlobeFrame::from_pos(e.pos);
            let inward = frame.delta_to_normal(center);
            let d = inward.length();
            if d > radius + e.radius || d < 1.0 {
                continue;
            }
            let flow = inward / d.max(45.0);
            let drift = (flow * (193.0 + level * 62.0) + flow.perp() * 168.0) * step;
            let travel = drift.clamp_length_max(d * 0.66);
            if matches!(e.state, EnemyState::Formation { .. }) {
                frame.move_transport(&mut e.pos, &mut e.charge_dir, travel);
            } else {
                e.pos = frame.endpoint(travel);
            }
            e.slow_timer = e.slow_timer.max(0.36);
            moved = true;
        }
        if moved {
            self.mark_spatial_dirty();
        }
    }

    fn corona(&mut self, center: Vec2, radius: f32, level: f32, sun: u8) {
        // Combining the two families turns a gravity collapse into a corona.
        if sun > 0 {
            let power = self.fusion_power();
            let count = 2 + sun;
            for j in 0..count {
                let axis = Vec2::from_angle(self.time + TAU * j as f32 / count as f32);
                let pos = tangent_endpoint_on_globe(center, axis * radius * 0.86);
                self.solar_blast(
                    pos,
                    89.0 + sun as f32 * 13.0,
                    (255.0 + 70.0 * level) * power,
                );
            }
        }
    }

    pub(in crate::game) fn update_fusions(&mut self, dt: f32) {
        let tiers = RECIPES.map(|r| tier(&self.inventory, &r));
        if tiers == [0; 4] {
            return;
        }
        let haste = self.fusion_haste();
        let attack_dt = dt * haste;
        for timer in &mut self.fusion.attacks.cooldowns {
            *timer -= attack_dt;
        }
        self.update_convergence(dt, tiers, haste);
        if tiers[TIDE] > 0 {
            self.eventide(dt, tiers[TIDE], tiers[SUN]);
        }
        if tiers[THUNDER] > 0 {
            match self.ascension(THUNDER as u8) {
                1 => self.ball_lightning(dt, tiers[THUNDER], haste),
                2 => self.storm_grid(tiers[THUNDER]),
                _ => self.thunderhead(attack_dt, tiers[THUNDER], self.player.pos),
            }
        }
        if tiers[RAZOR] > 0 {
            self.razors(dt, tiers[RAZOR], tiers[THUNDER], haste);
        }
        if tiers[SUN] > 0 {
            match self.ascension(SUN as u8) {
                1 => self.solar_lance(attack_dt, tiers[SUN]),
                2 => self.meteor_choir(attack_dt, tiers[SUN]),
                _ => self.sunfall(attack_dt, tiers[SUN]),
            }
        }
        self.fusion.attacks.impacts.retain_mut(|fx| {
            fx.age += dt;
            fx.age < fx.duration
        });
    }

    pub(in crate::game) fn draw_fusions(&mut self) {
        self.draw_ascended();
        self.draw_convergence();
        let a = &self.fusion.attacks;
        for fx in &a.impacts {
            let p = self.camera_project(fx.pos);
            let [r, g, b] = COLORS[fx.kind];
            self.circle_buf.push(CircleInstance {
                x: p.x,
                y: p.y,
                radius: fx.radius,
                r,
                g,
                b,
                a: 0.96,
                glow: 1.5,
                shape: fx.shape as f32 + (fx.age / fx.duration).min(0.999),
            });
        }
        for i in 0..a.teeth {
            let p = self.camera + a.blade_offset(i);
            let [r, g, b] = COLORS[RAZOR];
            self.circle_buf.push(CircleInstance {
                x: p.x,
                y: p.y,
                radius: a.blade_radius,
                r,
                g,
                b,
                a: 1.0,
                glow: 1.5,
                shape: a.blade_shape as f32 + self.time.fract().min(0.999),
            });
        }
    }
}
