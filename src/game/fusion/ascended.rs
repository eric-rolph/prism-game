//! Alternative attack patterns for the four fusion weapons. Impact shapes and
//! beam style tags map directly to the instanced shaders in web/src/shaders.ts.
use super::*;

pub(super) const BALL_LIGHTNING: u8 = 22;
pub(super) const STORM_GRID: u8 = 23;
pub(super) const SATURN: u8 = 24;
pub(super) const STAR_SLING: u8 = 25;
pub(super) const SOLAR_LANCE: u8 = 26;
pub(super) const METEOR_CHOIR: u8 = 27;
pub(super) const TWIN_HORIZONS: u8 = 28;
pub(super) const WHITE_HOLE: u8 = 29;

const ORB_RADIUS: f32 = 72.0;
const LANCE_RADIUS: f32 = 36.0;
pub(super) const LINK_RADIUS: f32 = 24.0;

impl Game {
    /// Damage the swept capsule once per enemy, independent of how many
    /// visual segments form the beam. All queries use the grid's tangent frame.
    pub(super) fn cut_segment(
        &mut self,
        start: Vec2,
        end: Vec2,
        radius: f32,
        damage: f32,
        slow: f32,
        shatter: bool,
    ) {
        self.gpu_swarm.cut(start, end, radius, damage);
        self.ensure_spatial_grid();
        let p = nearest_globe_delta(self.player.pos, start);
        let q = nearest_globe_delta(self.player.pos, end);
        self.spatial.query_segment(p, q, radius, |k| {
            let e = &mut self.enemies[k];
            if e.hp > 0.0
                && capsule_circle_intersect(p, q, radius, self.spatial.local_pos(k), e.radius)
            {
                let dealt = if shatter && e.slow_timer > 0.0 {
                    2.0 * damage
                } else {
                    damage
                };
                e.hp -= dealt;
                e.slow_timer = e.slow_timer.max(slow);
                self.total_damage_dealt += dealt;
                self.hit_flash_positions.push(e.pos);
            }
        });
    }

    pub(in crate::game) fn piercing_link(
        &mut self,
        start: Vec2,
        end: Vec2,
        radius: f32,
        damage: f32,
        slow: f32,
    ) {
        self.cut_segment(start, end, radius, damage, slow, false);
        // Reuse physical shield and lobe intersections, including boss seals.
        self.damage_boss_with_secondary_beam(start, end, radius, damage * 0.45);
    }

    pub(super) fn ball_lightning(&mut self, dt: f32, tier: u8, haste: f32) {
        let attack_dt = dt * haste;
        let a = &mut self.fusion.attacks;
        let start = a.orb.unwrap_or(self.player.pos);
        a.orb_delay -= attack_dt;
        if a.orb_delay <= 0.0 {
            let target = self
                .fusion_target(self.player.pos, true, 0.0)
                .unwrap_or_else(|| {
                    self.player_frame
                        .endpoint(Vec2::from_angle(self.time * 2.4) * 124.0)
                });
            let a = &mut self.fusion.attacks;
            a.orb_delay = 0.24;
            a.orb_target = target;
        }
        let delta = nearest_globe_delta(start, self.fusion.attacks.orb_target);
        let end =
            tangent_endpoint_on_globe(start, delta.clamp_length_max(615.0 * dt * haste.sqrt()));
        self.fusion.attacks.orb = Some(end);
        let damage = (870.0 + 240.0 * tier as f32) * attack_dt * self.fusion_power();
        self.piercing_link(start, end, ORB_RADIUS, damage, 1.65);
        self.thunderhead(attack_dt, tier, end);
    }

    pub(super) fn storm_grid(&mut self, tier: u8) {
        if self.fusion.attacks.cooldowns[THUNDER] > 0.0 {
            return;
        }
        self.ensure_spatial_grid();
        // Prefer deep targets to maximize the number of bodies skewered by
        // each spoke. Rotate the sector boundaries between casts.
        let mut targets = [None; 6];
        let mut best = [-1.0; 6];
        let reach = (self.screen_size.y * 0.68).clamp(380.0, 620.0);
        let sector = |p: Vec2| {
            let angle = (p.y.atan2(p.x) + self.time * 0.4).rem_euclid(TAU);
            ((angle * (6.0 / TAU)) as usize).min(5)
        };
        for (i, enemy) in self.enemies.iter().enumerate() {
            let p = self.spatial.local_pos(i);
            let d = p.length_squared();
            if enemy.hp > 0.0 && d <= reach * reach {
                let s = sector(p);
                if d > best[s] {
                    best[s] = d;
                    targets[s] = Some(enemy.pos);
                }
            }
        }
        if let Some(b) = &self.boss {
            let p = nearest_globe_delta(self.player.pos, b.pos);
            if b.state == BossState::Active && b.hp > 0.0 && p.length_squared() <= reach * reach {
                targets[sector(p)] = Some(b.pos);
            }
        }
        if targets.iter().all(Option::is_none) {
            targets[0] = self.gpu_swarm.target(self.time)
                .filter(|p| globe_distance(self.player.pos, *p) <= reach);
        }
        let a = &mut self.fusion.attacks;
        if targets.iter().all(Option::is_none) {
            a.cooldowns[THUNDER] = 0.12;
            return;
        }
        self.audio_event_bits |= AUDIO_THUNDERHEAD;
        a.cooldowns[THUNDER] = 1.96 - 0.22 * tier as f32;
        let power = self.fusion_power() * (172.0 + 84.0 * tier as f32);
        for to in targets.into_iter().flatten() {
            self.piercing_link(self.player.pos, to, 26.0, power * 0.72, 1.65);
            self.fork(self.player.pos, to, 63.0 + 11.0 * tier as f32, power);
        }
    }

    pub(super) fn aim_sling(&mut self, attack_dt: f32, launch: bool, tier: u8) {
        let a = &mut self.fusion.attacks;
        a.sling_progress += attack_dt / (1.34 - 0.12 * tier as f32);
        if launch || a.blade_shape != STAR_SLING || a.sling_progress >= 1.0 {
            let target = self.fusion_target(self.player.pos, true, 0.0);
            let axis = target.map_or(self.time * 2.0, |p| {
                self.player_frame.delta_to(p).to_angle()
            });
            let a = &mut self.fusion.attacks;
            a.sling_axis = axis;
            a.sling_progress = 0.0;
            // Starting a new throw on dash must not draw an invisible cutting
            // line all the way from the previous trajectory to the new one.
            if launch {
                a.last_blades.fill(None);
            }
        }
    }

    pub(super) fn solar_lance(&mut self, attack_dt: f32, tier: u8) {
        let level = tier as f32;
        if self.fusion.attacks.lance.is_none() {
            if self.fusion.attacks.cooldowns[SUN] > 0.0 {
                return;
            }
            let Some(target) = self.fusion_target(self.player.pos, true, 0.0) else {
                self.fusion.attacks.cooldowns[SUN] = 0.10;
                return;
            };
            let a = &mut self.fusion.attacks;
            a.cooldowns[SUN] = 2.5 - level * 0.26;
            a.sweep_axis = self.player_frame.delta_to(target).to_angle();
            a.sweep_progress = 0.0;
            self.audio_event_bits |= AUDIO_SUNFALL;
        }
        let a = &mut self.fusion.attacks;
        if a.sweep_progress >= 1.0 {
            a.lance = None;
            return;
        }
        // Slow down at the center of the sweep over the original target.
        let x = 2.0 * a.sweep_progress - 1.0;
        let angle = a.sweep_axis + x * (0.51 + 0.42 * x * x);
        let reach = (self.screen_size.x * 0.60).clamp(625.0, 890.0);
        let end = self.player_frame.endpoint(Vec2::from_angle(angle) * reach);
        a.lance = Some(end);
        let step = attack_dt.min((1.0 - a.sweep_progress) * 1.24);
        a.sweep_progress += step / 1.24;
        let power = (1440.0 + 545.0 * level) * self.fusion_power() * step;
        self.piercing_link(self.player.pos, end, LANCE_RADIUS, power, 0.0);
    }

    pub(super) fn meteor_choir(&mut self, attack_dt: f32, tier: u8) {
        let level = tier as f32;
        let power = self.fusion_power();
        let a = &mut self.fusion.attacks;
        if let Some((center, count)) = a.meteor {
            a.sun_delay -= attack_dt;
            if a.sun_delay > 0.0 {
                return;
            }
            a.sun_delay += 0.094;
            a.suns_left -= 1;
            let angle = TAU * a.suns_left as f32 / count as f32;
            let pos = tangent_endpoint_on_globe(center, Vec2::from_angle(angle) * 153.0);
            if a.suns_left == 0 {
                a.meteor = None;
            }
            self.solar_blast(pos, 102.0 + level * 9.0, (290.0 + 98.0 * level) * power);
        } else if a.cooldowns[SUN] <= 0.0 {
            let Some(pos) = self.fusion_target(self.player.pos, true, 0.0) else {
                self.fusion.attacks.cooldowns[SUN] = 0.10;
                return;
            };
            let a = &mut self.fusion.attacks;
            a.cooldowns[SUN] = 2.88 - 0.22 * level;
            a.suns_left = 2 + tier * 2;
            a.meteor = Some((pos, a.suns_left));
            a.sun_delay = 0.18;
            self.audio_event_bits |= AUDIO_SUNFALL;
            self.solar_blast(pos, 170.0, (460.0 + 185.0 * level) * power);
        }
    }

    pub(super) fn white_hole(&mut self, dt: f32, tier: u8, sun: u8) {
        let level = tier as f32;
        let haste = self.fusion_haste();
        let a = &mut self.fusion.attacks;
        if a.pulses_left == 0 {
            if a.cooldowns[TIDE] > 0.0 {
                return;
            }
            a.cooldowns[TIDE] = 4.25 - 0.48 * level;
            a.pulses_left = 3;
            a.pulse_delay = 0.0;
        }
        a.pulse_delay -= dt * haste;
        if a.pulse_delay > 0.0 {
            return;
        }
        a.pulse_delay += 0.36;
        a.pulses_left -= 1;
        let final_pulse = a.pulses_left == 0;
        let radius = 140.0 + 30.0 * level + 100.0 * (2 - a.pulses_left) as f32;
        let damage = (272.0 + 146.0 * level) * self.fusion_power();
        let center = self.player.pos;
        self.gpu_swarm.white_hole(center, radius, damage);
        self.damage_area_tactical(center, radius, damage, 0.0, 0.48, 0.48);
        // Evaluate the outward impulse in each target's tangent frame so
        // crossing a pole cannot invert the wave or break formation headings.
        self.spatial.query_circle(Vec2::ZERO, radius, |i| {
            let e = &mut self.enemies[i];
            let d = self.spatial.local_pos(i).length();
            if e.hp <= 0.0 || d <= 1.0 || d >= radius {
                return;
            }
            let travel = -nearest_globe_delta(e.pos, center).normalize_or_zero()
                * (94.0 * (1.0 - d / radius));
            if matches!(e.state, EnemyState::Formation { .. }) {
                move_on_globe_transport(&mut e.pos, &mut e.charge_dir, travel);
            } else {
                move_on_globe(&mut e.pos, travel);
            }
        });
        self.mark_spatial_dirty();
        self.impact(TIDE, WHITE_HOLE, center, radius);
        if final_pulse {
            self.audio_event_bits |= AUDIO_EVENTIDE;
            self.shake_amount = self.shake_amount.max(4.6);
            self.corona(center, radius, level, sun);
        }
    }

    /// Emit sustained beams directly into the GPU buffer. No accumulation of
    /// stale rays behind the sweep, independent of refresh rate or slow motion.
    pub(super) fn draw_ascended(&mut self) {
        let a = &self.fusion.attacks;
        let t = self.time.fract().min(0.999);
        if let Some(pos) = a.orb {
            let p = self.camera_project(pos);
            self.circle_buf.push(CircleInstance {
                x: p.x,
                y: p.y,
                radius: ORB_RADIUS,
                r: 0.18,
                g: 0.86,
                b: 1.0,
                a: 1.0,
                glow: 1.8,
                shape: BALL_LIGHTNING as f32 + t,
            });
        }
        if let Some(pos) = a.lance {
            let p = self.camera_project(pos);
            self.beam_buf.push(BeamInstance {
                x0: self.camera.x,
                y0: self.camera.y,
                x1: p.x,
                y1: p.y,
                thickness: LANCE_RADIUS * 2.0,
                r: 1.0,
                g: 0.52,
                b: 0.12,
                a: 1.0,
                glow: -1.0,
            });
            let lens = self.camera + (p - self.camera).normalize_or_zero() * 74.0;
            self.circle_buf.push(CircleInstance {
                x: lens.x,
                y: lens.y,
                radius: 51.0,
                r: 1.0,
                g: 0.57,
                b: 0.10,
                a: 1.0,
                glow: 1.8,
                shape: SOLAR_LANCE as f32 + t,
            });
        }
        let mut twins = a
            .impacts
            .iter()
            .filter(|fx| fx.shape == TWIN_HORIZONS && fx.age < COLLAPSE * LIFETIMES[TIDE]);
        if let (Some(first), Some(second)) = (twins.next(), twins.next()) {
            let p = self.camera_project(first.pos);
            let q = self.camera_project(second.pos);
            self.beam_buf.push(BeamInstance {
                x0: p.x,
                y0: p.y,
                x1: q.x,
                y1: q.y,
                thickness: LINK_RADIUS * 2.0,
                r: 0.9,
                g: 0.18,
                b: 0.95,
                a: 1.0,
                glow: -2.0,
            });
        }
    }
}
