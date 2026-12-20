use super::*;
use std::f32::consts::{PI, TAU};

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
    pos: Vec2,
    radius: f32,
    age: f32,
}

#[derive(Default)]
pub(super) struct Attacks {
    cooldowns: [f32; 4],
    impacts: Vec<Impact>,
    angle: f32,
    flare: f32,
    orbit: f32,
    teeth: usize,
    blade_radius: f32,
    last_blades: [Option<Vec2>; 6],
    bolt_from: Vec2,
    bolt_left: u8,
    bolt_delay: f32,
    suns_left: u8,
    sun_delay: f32,
}

impl Attacks {
    fn blade_offset(&self, i: usize) -> Vec2 {
        Vec2::from_angle(self.angle + TAU * i as f32 / self.teeth as f32) * self.orbit
    }
}

impl Game {
    fn impact(&mut self, kind: usize, pos: Vec2, radius: f32) {
        self.fusion.attacks.impacts.push(Impact {
            kind,
            pos,
            radius,
            age: 0.0,
        });
    }

    // Index into the existing player-relative tangent grid. For crowd attacks,
    // score the nearest candidate in each angular sector by its live neighbors.
    // Only twelve local queries are needed even at peak swarm density.
    fn fusion_target(&mut self, from: Vec2, cluster: bool, skip: f32) -> Option<Vec2> {
        self.ensure_spatial_grid();
        let local = nearest_globe_delta(self.player.pos, from);
        let mut sectors = [None; 12];
        let mut best = [f32::MAX; 12];
        let reach = (self.screen_size.y * 0.64).clamp(365.0, 610.0);
        for (i, e) in self.enemies.iter().enumerate() {
            if e.hp <= 0.0 {
                continue;
            }
            let p = self.spatial.local_pos(i);
            let d = p.distance_squared(local);
            if d < skip * skip || d > reach * reach {
                continue;
            }
            let sector = if cluster {
                (((p.y.atan2(p.x) + PI) * (12.0 / TAU)) as usize).min(11)
            } else {
                0
            };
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
            if cluster {
                self.spatial.query_circle(p, 106.0, |k| {
                    if self.enemies[k].hp > 0.0
                        && p.distance_squared(self.spatial.local_pos(k)) < 106.0 * 106.0
                    {
                        value += 1.0;
                    }
                });
            }
            if value > score {
                selection = Some(self.enemies[i].pos);
                score = value;
            }
        }
        selection.or_else(|| {
            self.boss
                .as_ref()
                .filter(|b| {
                    b.state == BossState::Active
                        && b.hp > 0.0
                        && (skip..reach).contains(&globe_distance(from, b.pos))
                })
                .map(|b| b.pos)
        })
    }

    fn fusion_power(&self) -> f32 {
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
        self.impact(THUNDER, to, radius);
    }

    fn thunderhead(&mut self, dt: f32, tier: u8) {
        let a = &mut self.fusion.attacks;
        let first = a.cooldowns[THUNDER] <= 0.0 && a.bolt_left == 0;
        if first {
            a.bolt_left = [0, 3, 5, 9][tier as usize];
            a.bolt_from = self.player.pos;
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

    fn razors(&mut self, dt: f32, tier: u8, thunder: u8) {
        let level = tier as f32;
        let dashing = self.player.dash_timer > 0.0;
        let a = &mut self.fusion.attacks;
        let launch = dashing && a.flare < 0.8;
        if launch {
            self.audio_event_bits |= AUDIO_RAZOR_ORBIT;
        }
        a.flare = if dashing {
            1.0
        } else {
            (a.flare - dt * 1.48).max(0.0)
        };
        let burst = (a.flare * PI).sin().max(0.0);
        a.teeth = tier as usize * 2;
        a.blade_radius = 21.0 + level * 4.0 + 11.0 * burst;
        a.angle = (a.angle + dt * (3.7 + level * 0.92 + a.flare * 5.0)) % TAU;
        a.orbit = 83.0 + 12.0 * level + 15.0 * (self.time * 3.2).sin() + 136.0 * burst;
        let radius = a.blade_radius;
        let dps = (920.0 + 560.0 * level) * (1.0 + 2.7 * a.flare) * self.fusion_power();
        self.ensure_spatial_grid();
        for i in 0..self.fusion.attacks.teeth {
            let end = self
                .player_frame
                .endpoint(self.fusion.attacks.blade_offset(i));
            let start = self.fusion.attacks.last_blades[i]
                .replace(end)
                .unwrap_or(end);
            let p = nearest_globe_delta(self.player.pos, start);
            let q = nearest_globe_delta(self.player.pos, end);
            // Swept teeth catch targets even on low frame rates and across a dash.
            self.spatial.query_segment(p, q, radius, |k| {
                let e = &mut self.enemies[k];
                if e.hp > 0.0
                    && capsule_circle_intersect(p, q, radius, self.spatial.local_pos(k), e.radius)
                {
                    let dmg = dt
                        * dps
                        * if thunder > 0 && e.slow_timer > 0.0 {
                            2.0
                        } else {
                            1.0
                        };
                    e.hp -= dmg;
                    self.total_damage_dealt += dmg;
                    self.hit_flash_positions.push(e.pos);
                }
            });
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
        self.impact(SUN, pos, radius);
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
        if self.fusion.attacks.cooldowns[TIDE] <= 0.0 {
            if let Some(pos) = self.fusion_target(self.player.pos, true, 0.0) {
                self.impact(TIDE, pos, 131.0 + 37.0 * level);
                self.fusion.attacks.cooldowns[TIDE] = 5.05 - 0.68 * level;
            } else {
                self.fusion.attacks.cooldowns[TIDE] = 0.13;
            }
        }
        let Some(well) = self
            .fusion
            .attacks
            .impacts
            .iter()
            .find(|b| b.kind == TIDE)
            .copied()
        else {
            return;
        };
        let collapse = LIFETIMES[TIDE] * COLLAPSE;
        if well.age >= collapse {
            return;
        }
        // Integrate an inward and a tangential component, with a softer core.
        // The local tangent is evaluated at each enemy so it works over poles.
        let step = dt.min(collapse - well.age);
        let mut moved = false;
        for e in &mut self.enemies {
            if e.hp <= 0.0 {
                continue;
            }
            let inward = nearest_globe_delta(e.pos, well.pos);
            let d = inward.length();
            if d > well.radius + e.radius || d < 1.0 {
                continue;
            }
            let flow = inward / d.max(45.0);
            let drift = (flow * (193.0 + level * 62.0) + flow.perp() * 168.0) * step;
            let travel = drift.clamp_length_max(d * 0.66);
            if matches!(e.state, EnemyState::Formation { .. }) {
                move_on_globe_transport(&mut e.pos, &mut e.charge_dir, travel);
            } else {
                move_on_globe(&mut e.pos, travel);
            }
            e.slow_timer = e.slow_timer.max(0.36);
            moved = true;
        }
        if moved {
            self.mark_spatial_dirty();
        }
        if well.age + dt < collapse {
            return;
        }
        self.audio_event_bits |= AUDIO_EVENTIDE;
        let power = self.fusion_power();
        self.damage_area(
            well.pos,
            well.radius,
            (418.0 + 225.0 * level) * power,
            0.0,
            0.0,
            0.68,
        );
        self.shake_amount = self.shake_amount.max(5.4);
        // Combining the two families turns a gravity collapse into a corona.
        if sun > 0 {
            let count = 2 + sun;
            for j in 0..count {
                let axis = Vec2::from_angle(self.time + TAU * j as f32 / count as f32);
                let pos = tangent_endpoint_on_globe(well.pos, axis * well.radius * 0.86);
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
        for timer in &mut self.fusion.attacks.cooldowns {
            *timer -= dt;
        }
        if tiers[TIDE] > 0 {
            self.eventide(dt, tiers[TIDE], tiers[SUN]);
        }
        if tiers[THUNDER] > 0 {
            self.thunderhead(dt, tiers[THUNDER]);
        }
        if tiers[RAZOR] > 0 {
            self.razors(dt, tiers[RAZOR], tiers[THUNDER]);
        }
        if tiers[SUN] > 0 {
            self.sunfall(dt, tiers[SUN]);
        }
        self.fusion.attacks.impacts.retain_mut(|fx| {
            fx.age += dt;
            fx.age < LIFETIMES[fx.kind]
        });
    }

    pub(in crate::game) fn draw_fusions(&mut self) {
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
                shape: 8.0 + fx.kind as f32 + (fx.age / LIFETIMES[fx.kind]).min(0.999),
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
                shape: 9.0 + self.time.fract().min(0.999),
            });
        }
    }
}
