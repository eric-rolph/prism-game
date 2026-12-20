//! Extra weapon emitters: Arc lightning chains, Minefield & tripwires, and Lance railguns.

use super::*;

impl Game {
    fn mine_count(&self, level: u8) -> u32 {
        let idx = level.saturating_sub(1) as i32;
        let mut count = MINE_COUNT_GROWTH.powi(idx).ceil() as u32;
        if self
            .inventory
            .has_synergy(ShardKind::Minefield, ShardKind::Magnet)
        {
            count += 1 + self.inventory.level(ShardKind::Magnet) as u32 / 2;
        }
        if self
            .inventory
            .has_synergy(ShardKind::Minefield, ShardKind::Interference)
        {
            count += 1 + self.inventory.level(ShardKind::Interference) as u32 / 3;
        }
        if self
            .inventory
            .has_synergy(ShardKind::Minefield, ShardKind::Arc)
        {
            count += 1;
        }
        if self
            .inventory
            .has_synergy(ShardKind::Minefield, ShardKind::PhaseStep)
        {
            count += self.inventory.level(ShardKind::PhaseStep) as u32 / 3;
        }
        count.min(MINE_MAX_COUNT).max(1)
    }

    pub(super) fn mine_radius(&self, level: u8) -> f32 {
        let idx = level.saturating_sub(1) as i32;
        let mut radius = MINE_BASE_RADIUS * MINE_RADIUS_GROWTH.powi(idx);
        if self
            .inventory
            .has_synergy(ShardKind::Minefield, ShardKind::Magnet)
        {
            radius += self.inventory.level(ShardKind::Magnet) as f32 * 16.0;
        }
        if self
            .inventory
            .has_synergy(ShardKind::Minefield, ShardKind::Interference)
        {
            radius *= 1.0 + self.inventory.level(ShardKind::Interference) as f32 * 0.035;
        }
        if self
            .inventory
            .has_synergy(ShardKind::Minefield, ShardKind::Arc)
        {
            radius += self.inventory.level(ShardKind::Arc) as f32 * 7.0;
        }
        radius
    }

    pub(super) fn mine_damage(&self, level: u8) -> f32 {
        let idx = level.saturating_sub(1) as i32;
        let mut damage = MINE_BASE_DAMAGE * MINE_DAMAGE_GROWTH.powi(idx);
        if self
            .inventory
            .has_synergy(ShardKind::Minefield, ShardKind::Interference)
        {
            damage *= 1.18;
        }
        if self
            .inventory
            .has_synergy(ShardKind::Minefield, ShardKind::Arc)
        {
            damage *= 1.12;
        }
        if self
            .inventory
            .has_synergy(ShardKind::Minefield, ShardKind::Magnet)
        {
            damage *= 1.08;
        }
        damage
    }

    fn mine_interval(&self, level: u8) -> f32 {
        let mut interval = MINE_BASE_INTERVAL / (1.0 + level as f32 * 0.11);
        if self
            .inventory
            .has_synergy(ShardKind::Minefield, ShardKind::Interference)
        {
            interval *= 0.84;
        }
        if self
            .inventory
            .has_synergy(ShardKind::Minefield, ShardKind::Arc)
        {
            interval *= 0.93;
        }
        if self
            .inventory
            .has_synergy(ShardKind::Minefield, ShardKind::PhaseStep)
        {
            interval *= 0.94;
        }
        interval.max(0.46)
    }

    pub(super) fn emit_mine(&mut self, pos: Vec2, radius: f32, damage: f32, level: u8, effect_scale: f32) {
        let gravity_mines = self
            .inventory
            .has_synergy(ShardKind::Minefield, ShardKind::Magnet);
        let seismic = self
            .inventory
            .has_synergy(ShardKind::Minefield, ShardKind::Interference);
        let magnet = self.inventory.level(ShardKind::Magnet) as f32;
        let impulse = if gravity_mines {
            -MINE_BASE_IMPULSE * (1.0 + magnet * 0.18) * effect_scale
        } else {
            MINE_BASE_IMPULSE * 0.55 * effect_scale
        };
        let slow = if gravity_mines || seismic {
            FROST_SLOW_DURATION * (0.32 + level as f32 * 0.035)
        } else {
            0.0
        };
        let blast_radius = radius * (if seismic { 0.82 } else { 0.70 });
        let blast_damage = damage
            * effect_scale
            * (if seismic { 1.12 } else { 1.0 })
            * (if gravity_mines { 1.08 } else { 1.0 });

        let hits = self.damage_area(pos, blast_radius, blast_damage, impulse, slow, 0.38);
        self.pulses.push(InterferencePulse {
            pos,
            life: 0.0,
            max_life: MINE_PULSE_LIFETIME * effect_scale.max(0.72),
            max_radius: radius,
            kind: PulseKind::Mine,
            damage_multiplier: (1.0 + level as f32 * 0.16) * effect_scale,
        });
        if seismic {
            self.pulses.push(InterferencePulse {
                pos,
                life: 0.0,
                max_life: MINE_PULSE_LIFETIME * 1.35,
                max_radius: radius * 1.22,
                kind: PulseKind::Mine,
                damage_multiplier: (1.15 + level as f32 * 0.12) * effect_scale,
            });
        }

        self.fire_mine_tripwires(pos, radius, level, effect_scale);

        let particle_count = 10 + level as u32 * 2 + if seismic { 6 } else { 0 };
        for i in 0..particle_count {
            let a = self.rng.angle();
            let speed = self.rng.range(55.0, 185.0) * effect_scale.max(0.72);
            let color = if i % 3 == 0 {
                [1.0, 0.82, 0.34]
            } else if gravity_mines {
                [0.38, 1.0, 0.84]
            } else {
                [0.74, 1.0, 0.48]
            };
            self.particles.push(Particle {
                pos,
                vel: Vec2::new(a.cos(), a.sin()) * speed,
                life: 0.0,
                max_life: self.rng.range(0.20, 0.52),
                color,
                size: self.rng.range(1.8, 5.2),
            });
        }

        self.audio_event_bits |= AUDIO_MINE_BURST;
        self.shake_amount += if hits > 0 { 2.8 } else { 0.9 };
    }

    fn fire_mine_tripwires(&mut self, pos: Vec2, radius: f32, _level: u8, effect_scale: f32) {
        if !self
            .inventory
            .has_synergy(ShardKind::Minefield, ShardKind::Arc)
        {
            return;
        }

        let arc_level = self.inventory.level(ShardKind::Arc).max(1);
        let storm_front = self
            .inventory
            .has_synergy(ShardKind::Arc, ShardKind::Cascade);
        let static_freeze = self.inventory.has_synergy(ShardKind::Arc, ShardKind::Frost);
        let beam_count =
            MINE_TRIPWIRE_BASE_BEAMS + arc_level as u32 / 2 + if storm_front { 2 } else { 0 };
        let reach = radius * MINE_TRIPWIRE_REACH_MULT * (if storm_front { 1.16 } else { 1.0 });
        let damage = MINE_TRIPWIRE_DAMAGE
            * effect_scale
            * (1.0 + arc_level as f32 * 0.16)
            * (if storm_front { 1.16 } else { 1.0 });
        let color = if static_freeze {
            [0.58, 0.95, 1.0]
        } else {
            [0.96, 0.72, 1.0]
        };
        let base = self.rng.angle();

        for i in 0..beam_count {
            let a = base + i as f32 * std::f32::consts::TAU / beam_count as f32;
            let dir = Vec2::new(a.cos(), a.sin());
            let offset = dir * reach;
            let end = tangent_endpoint_on_globe(pos, offset);
            let thickness = 1.8 + arc_level as f32 * 0.12;
            self.gpu_swarm.cut(pos, end, thickness * 0.5, damage);
            self.ensure_spatial_grid();
            combat::visit_disk(&self.spatial, self.player.pos, pos, reach + thickness * 0.5, |idx, p| {
                let e = &mut self.enemies[idx];
                if e.hp > 0.0
                    && capsule_circle_intersect(Vec2::ZERO, offset, thickness * 0.5, p, e.radius)
                {
                    e.hp -= damage;
                    if static_freeze {
                        e.slow_timer = e.slow_timer.max(FROST_SLOW_DURATION);
                    }
                    self.hit_flash_positions.push(e.pos);
                }
            });
            self.damage_boss_with_secondary_beam(pos, end, thickness * 0.5, damage * 0.45);
            self.beams.push(Beam {
                start: pos,
                end,
                life: 0.0,
                max_life: 0.15,
                thickness,
                color,
                is_echo: false,
            });
        }
    }

    pub(super) fn update_extra_weapons(&mut self, dt: f32) {
        let surge_tier_f = self.surge_tier() as f32;
        let arc = self.inventory.level(ShardKind::Arc);
        if arc > 0 {
            self.arc_timer -= dt * (1.0 + surge_tier_f * 0.30);
            if self.arc_timer <= 0.0 {
                self.fire_arc(arc);
                let storm_front = self
                    .inventory
                    .has_synergy(ShardKind::Arc, ShardKind::Cascade);
                let interval =
                    (ARC_BASE_INTERVAL - arc as f32 * 0.07 - if storm_front { 0.16 } else { 0.0 })
                        .max(0.48);
                self.arc_timer += interval;
            }
        }

        let minefield = self.inventory.level(ShardKind::Minefield);
        if minefield > 0 {
            self.mine_timer -= dt * (1.0 + surge_tier_f * 0.28);
            if self.mine_timer <= 0.0 {
                self.drop_minefield(minefield);
                self.mine_timer += self.mine_interval(minefield);
            }
        }

        let lance = self.inventory.level(ShardKind::Lance);
        if lance > 0 {
            self.lance_timer -= dt * (1.0 + surge_tier_f * 0.30);
            if self.lance_timer <= 0.0 {
                self.fire_lance(lance);
                let rail_focus = self
                    .inventory
                    .has_synergy(ShardKind::Lance, ShardKind::Lens);
                let interval = (LANCE_BASE_INTERVAL
                    - lance as f32 * 0.14
                    - if rail_focus { 0.35 } else { 0.0 })
                .max(1.25);
                self.lance_timer += interval;
            }
        }
    }

    fn fire_arc(&mut self, level: u8) {
        let static_freeze = self.inventory.has_synergy(ShardKind::Arc, ShardKind::Frost);
        let storm_front = self
            .inventory
            .has_synergy(ShardKind::Arc, ShardKind::Cascade);
        let max_chains = 2 + level as usize + self.surge_tier() as usize + if storm_front { 2 } else { 0 };
        let chain_range = ARC_CHAIN_RANGE + level as f32 * 18.0 + self.surge_tier() as f32 * 16.0;
        let mut from = self.player.pos;
        self.ensure_spatial_grid();
        let mut used: Vec<usize> = Vec::with_capacity(max_chains);
        let mut hits: Vec<(usize, Vec2, Vec2)> = Vec::with_capacity(max_chains);
        for _ in 0..max_chains {
            let frame = GlobeFrame::from_pos(from);
            // Chord length is monotonic in arc distance. Test membership
            // only for improving candidates, then project a single winner.
            let mut best = None;
            let mut best_sq = f32::INFINITY;
            for (idx, e) in self.enemies.iter().enumerate() {
                let d = self.spatial.normal(idx).distance_squared(frame.normal);
                if d < best_sq && e.hp > 0.0 && !used.contains(&idx) {
                    best_sq = d;
                    best = Some(idx);
                }
            }
            let Some(idx) = best else { break };
            let offset = frame.delta_to_normal(self.spatial.normal(idx));
            if offset.length_squared() > chain_range * chain_range {
                break;
            }
            let target = from + offset;
            used.push(idx);
            hits.push((idx, from, target));
            from = target;
        }

        if hits.is_empty() {
            return;
        }

        let mut cascade_origins = Vec::new();
        let damage = (ARC_BASE_DAMAGE + ARC_DAMAGE_PER_LEVEL * level as f32) * self.global_damage_mult();
        for (idx, start, end) in &hits {
            if let Some(e) = self.enemies.get_mut(*idx) {
                let was_alive = e.hp > 0.0;
                let mut dmg = damage;
                if static_freeze {
                    if e.slow_timer > 0.0 {
                        dmg *= 1.35;
                    }
                    e.slow_timer = e.slow_timer.max(FROST_SLOW_DURATION * 0.8);
                }
                e.hp -= dmg;
                self.hit_flash_positions.push(e.pos);
                if storm_front && was_alive && e.hp <= 0.0 {
                    cascade_origins.push(e.pos);
                }
            }
            let thickness = ARC_BEAM_THICKNESS + level as f32 * 0.18;
            self.gpu_swarm.cut(*start, *end, thickness * 0.5, damage);
            self.beams.push(Beam {
                start: *start,
                end: *end,
                life: 0.0,
                max_life: ARC_BEAM_LIFETIME,
                thickness,
                color: if static_freeze {
                    [0.58, 0.95, 1.0]
                } else {
                    [0.86, 0.72, 1.0]
                },
                is_echo: false,
            });
        }

        if storm_front {
            let cascade_level = self.inventory.level(ShardKind::Cascade).max(1);
            for pos in cascade_origins {
                self.fire_cascade_beams(pos, cascade_level, 2, [0.55, 0.84, 1.0]);
            }
        }
        self.audio_beam_count += 1;
    }

    fn drop_minefield(&mut self, level: u8) {
        let gravity_mines = self
            .inventory
            .has_synergy(ShardKind::Minefield, ShardKind::Magnet);
        let count = self.mine_count(level);
        let radius = self.mine_radius(level) * (1.0 + self.surge_tier() as f32 * 0.05);
        let damage = self.mine_damage(level) * self.global_damage_mult();
        let anchor = self
            .find_nearest_enemy_pos_from(self.player.pos)
            .unwrap_or(self.player.pos);

        for i in 0..count {
            let mut pos = if i == 0 {
                anchor
            } else {
                let angle = self.rng.angle();
                let mut p = if gravity_mines && i % 2 == 0 {
                    anchor
                } else {
                    self.player.pos
                };
                move_on_globe(
                    &mut p,
                    Vec2::new(angle.cos(), angle.sin()) * self.rng.range(60.0, 260.0),
                );
                p
            };
            if is_polar_zone(pos) {
                pos.y = pos.y.signum() * POLAR_BOUNDARY_Y * 0.9;
            }
            let scale = self.rng.range(0.88, 1.12);
            self.emit_mine(pos, radius * scale, damage, level, 1.0);
        }
    }

    fn fire_lance(&mut self, level: u8) {
        let Some(target) = self.find_nearest_enemy_pos_from(self.player.pos) else {
            return;
        };
        let dir = nearest_globe_delta(self.player.pos, target).normalize_or_zero();
        if dir.length_squared() < 1e-4 {
            return;
        }
        let rail_focus = self
            .inventory
            .has_synergy(ShardKind::Lance, ShardKind::Lens);
        let surgical_drain = self
            .inventory
            .has_synergy(ShardKind::Lance, ShardKind::Siphon);
        let reach = LANCE_REACH * if rail_focus { 1.18 } else { 1.0 };
        let damage = (LANCE_BASE_DAMAGE + LANCE_DAMAGE_PER_LEVEL * level as f32)
            * if rail_focus { 1.55 } else { 1.0 }
            * if surgical_drain { 1.18 } else { 1.0 };
        let thickness = LANCE_THICKNESS + level as f32 * 0.65 + if rail_focus { 4.0 } else { 0.0 };

        self.fire_beam(
            BeamRequest::straight(
                self.player.pos,
                self.player.pos + dir * reach,
                thickness,
                damage,
                if surgical_drain {
                    [0.72, 1.0, 0.88]
                } else {
                    [1.0, 0.94, 0.58]
                },
            ),
            self.player.pos,
            false,
        );
    }
}
