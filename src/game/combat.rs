//! Core optics combat: primary salvo beams, beam collisions, death cascades,
//! frost/whiteout/kaleidoscope procs, dash blasts, and player damage/thorns.

use super::*;

impl Game {
    pub(super) const DEATH_PARTICLE_BUDGET: usize = 540;
    const DEATH_RAY_BUDGET: usize = 72;

    // Whiteout, marks, Martyrdom and Cascade all scan for secondary hits.
    // A single frozen pack can trigger all of them on the same update.
    fn reserve_death_ray(&mut self) -> bool {
        if self.cascade_rays >= Self::DEATH_RAY_BUDGET {
            return false;
        }
        self.cascade_rays += 1;
        true
    }

    pub(super) fn push_popup(&mut self, world_pos: Vec2, value: f32, kind: f32) {
        if value < 1.0 {
            return;
        }
        if self.raw_popups.len() < MAX_POPUPS_PER_FRAME {
            self.raw_popups.push((world_pos, value, kind));
        } else if kind > POPUP_NORMAL {
            if let Some(slot) = self
                .raw_popups
                .iter_mut()
                .find(|p| p.2 <= POPUP_NORMAL)
            {
                *slot = (world_pos, value, kind);
            }
        }
    }

    pub(super) fn damage_area(
        &mut self,
        origin: Vec2,
        radius: f32,
        damage: f32,
        impulse: f32,
        slow_duration: f32,
        boss_mult: f32,
    ) -> u32 {
        self.ensure_spatial_grid();
        let mut hits = 0;
        let mut any_moved = false;
        let origin_local = nearest_globe_delta(self.player.pos, origin);
        let mut candidates: Vec<usize> = Vec::new();
        self.spatial.query_circle(origin_local, radius, |idx| {
            if idx < self.enemies.len() {
                candidates.push(idx);
            }
        });
        for idx in candidates {
            let e = &mut self.enemies[idx];
            if e.hp <= 0.0 {
                continue;
            }
            let d = globe_distance(e.pos, origin);
            if d <= radius + e.radius {
                let falloff = (1.0 - d / radius.max(1.0)).clamp(0.0, 1.0);
                let dealt = damage * (0.45 + 0.55 * falloff);
                e.hp -= dealt;
                if impulse.abs() > 0.0 && d > 1.0 {
                    let away = nearest_globe_delta(origin, e.pos).normalize_or_zero();
                    let dir = if impulse >= 0.0 { away } else { -away };
                    move_on_globe(&mut e.pos, dir * impulse.abs() * falloff);
                    any_moved = true;
                }
                if slow_duration > 0.0 {
                    e.slow_timer = e.slow_timer.max(slow_duration * (0.45 + 0.55 * falloff));
                }
                let epos = e.pos;
                self.total_damage_dealt += dealt;
                self.hit_flash_positions.push(epos);
                self.push_popup(epos, dealt, if dealt >= 95.0 { POPUP_CRIT } else { POPUP_NORMAL });
                hits += 1;
            }
        }
        if any_moved {
            self.rebuild_spatial_grid();
        }
        hits + self.damage_boss_area(origin, radius, damage, boss_mult)
    }

    pub(super) fn emit_dash_blast(&mut self, pos: Vec2, dir: Vec2) {
        let phase_step = self.inventory.level(ShardKind::PhaseStep) as f32;
        let momentum = self.inventory.level(ShardKind::Momentum) as f32;
        let afterimage = self
            .inventory
            .has_evolution(EvolutionKind::AfterimageEngine);
        let phase_wake = self
            .inventory
            .has_synergy(ShardKind::Minefield, ShardKind::PhaseStep);

        let radius = DASH_BLAST_BASE_RADIUS
            + phase_step * DASH_BLAST_RADIUS_PER_PHASE
            + if afterimage { 14.0 } else { 0.0 }
            + if phase_wake { 22.0 } else { 0.0 };
        let damage =
            DASH_BLAST_BASE_DAMAGE + momentum * DASH_BLAST_DAMAGE_PER_MOMENTUM + phase_step * 12.0;
        let hits = self.damage_area(
            pos,
            radius,
            damage,
            DASH_BLAST_PUSH,
            0.0,
            DASH_BLAST_BOSS_DAMAGE_MULT,
        );

        self.pulses.push(InterferencePulse {
            pos,
            life: 0.0,
            max_life: DASH_BLAST_LIFETIME,
            max_radius: radius * 1.08,
            kind: PulseKind::DashBlast,
            damage_multiplier: 0.75,
        });

        let base_angle = dir.y.atan2(dir.x);
        for i in 0..5 {
            let a = base_angle + (i as f32 - 2.0) * 0.58;
            let beam_dir = Vec2::new(a.cos(), a.sin());
            let end = if globe_distance(pos, self.player.pos) < 1.0 {
                self.player_frame.endpoint(beam_dir * radius * 0.78)
            } else {
                tangent_endpoint_on_globe(pos, beam_dir * radius * 0.78)
            };
            self.beams.push(Beam {
                start: pos,
                end,
                life: 0.0,
                max_life: 0.13,
                thickness: 2.4 + phase_step * 0.18,
                color: [0.58, 1.0, 0.92],
                is_echo: false,
            });
        }
        for _ in 0..14 {
            let a = self.rng.angle();
            self.particles.push(Particle {
                pos,
                vel: Vec2::new(a.cos(), a.sin()) * self.rng.range(90.0, 290.0),
                life: 0.0,
                max_life: self.rng.range(0.16, 0.38),
                color: [0.62, 1.0, 0.96],
                size: self.rng.range(2.0, 5.8),
            });
        }

        if phase_wake {
            let mine_level = self.inventory.level(ShardKind::Minefield);
            if mine_level > 0 {
                let wake_radius = self.mine_radius(mine_level) * 0.62 + phase_step * 6.0;
                let wake_damage = self.mine_damage(mine_level) * 0.52;
                self.emit_mine(pos, wake_radius, wake_damage, mine_level, 0.65);
            }
        }

        self.audio_event_bits |= AUDIO_DASH_BLAST;
        self.shake_amount += if hits > 0 { 3.8 } else { 1.5 };
    }

    pub(super) fn fire_primary(&mut self) -> bool {
        self.fire_primary_inner(true, false, None, None)
    }

    pub(super) fn fire_primary_inner(
        &mut self,
        schedule_echo: bool,
        is_echo: bool,
        target_override: Option<Vec2>,
        origin_override: Option<Vec2>,
    ) -> bool {
        let origin = origin_override.unwrap_or(self.player.pos);
        let target = match target_override.or_else(|| self.find_nearest_enemy_pos_from(origin)) {
            Some(t) => t,
            None => return false,
        };
        let mut local_enemies: Vec<Enemy> = self
            .enemies
            .iter()
            .filter(|e| e.hp > 0.0)
            .cloned()
            .map(|mut e| {
                e.pos = nearest_globe_pos(origin, e.pos);
                e
            })
            .collect();
        if let Some(boss) = &self.boss {
            if boss.state == BossState::Active && boss.hp > 0.0 {
                match boss.kind {
                    BossKind::Hydra => {
                        for i in 0..3usize {
                            if boss.lobe_alive[i] && boss.lobe_hp[i] > 0.0 {
                                let lp = Self::hydra_lobe_pos(boss, i);
                                local_enemies.push(Enemy {
                                    pos: nearest_globe_pos(origin, lp),
                                    radius: HYDRA_LOBE_RADIUS,
                                    hp: boss.lobe_hp[i],
                                    spawn_hp: boss.lobe_hp[i],
                                    speed: 0.0,
                                    kind: EnemyKind::Brute,
                                    state: EnemyState::Drifting,
                                    state_timer: 0.0,
                                    charge_dir: Vec2::ZERO,
                                    color: [1.0, 1.0, 1.0],
                                    contact_damage: 0.0,
                                    slow_timer: 0.0,
                                    no_xp: true,
                                    spawn_grace: 0.0,
                                    mini_boss: None,
                                    prism_mark_timer: 0.0,
                                    link_id: 0,
                                    shield_broken_timer: 0.0,
                                });
                            }
                        }
                    }
                    BossKind::Sentinel
                    | BossKind::VoidPrism
                    | BossKind::PrismLattice
                    | BossKind::MirrorSovereign
                    | BossKind::ChronoEclipse => {
                        local_enemies.push(Enemy {
                            pos: nearest_globe_pos(origin, boss.pos),
                            radius: boss.radius,
                            hp: boss.hp,
                            spawn_hp: boss.hp,
                            speed: 0.0,
                            kind: EnemyKind::Brute,
                            state: EnemyState::Drifting,
                            state_timer: 0.0,
                            charge_dir: Vec2::ZERO,
                            color: [1.0, 1.0, 1.0],
                            contact_damage: 0.0,
                            slow_timer: 0.0,
                            no_xp: true,
                            spawn_grace: 0.0,
                            mini_boss: None,
                            prism_mark_timer: 0.0,
                            link_id: 0,
                            shield_broken_timer: 0.0,
                        });
                    }
                }
            }
        }
        let salvo = compose_salvo(origin, target, &local_enemies, &self.inventory);
        if salvo.is_empty() {
            return false;
        }

        // Synergy: PRISM CANNON (Lens+Chromatic 3+) — periodic convergent white core shot.
        if self
            .inventory
            .has_synergy(ShardKind::Lens, ShardKind::Chromatic)
            && self.prism_cannon_timer <= 0.0
        {
            self.prism_cannon_timer = PRISM_CANNON_INTERVAL;
            let base = &salvo[0];
            let dir = base.initial_dir();
            let reach = base.total_length();
            let core = BeamRequest::straight(
                base.start,
                base.start + dir * reach,
                base.thickness * PRISM_CANNON_THICKNESS_MULT,
                base.damage * PRISM_CANNON_DAMAGE_MULT,
                [1.0, 1.0, 1.0],
            );
            self.fire_beam(core, origin, is_echo);
        }

        for req in &salvo {
            self.fire_beam(req.clone(), origin, is_echo);
        }

        // Resonance Surge Tier III+: fire an extra Surging Prismatic Overdrive Beam!
        if !is_echo && self.surge_tier() >= 3 {
            let base = &salvo[0];
            let dir = if self.aim_active && origin == self.player.pos {
                let aim_t = unproject_globe_offset(self.aim_screen_offset);
                if aim_t.length_squared() > 4.0 {
                    let aim_world = self.player_frame.endpoint(aim_t);
                    nearest_globe_delta(origin, aim_world).normalize_or_zero()
                } else {
                    base.initial_dir()
                }
            } else {
                base.initial_dir()
            };
            let reach = base.total_length() * 1.15;
            let hue = (self.time * 2.4) % 1.0;
            let surge_col = if self.surge_tier() >= 4 {
                [
                    0.55 + 0.45 * (hue * std::f32::consts::TAU).cos(),
                    0.55 + 0.45 * (hue * std::f32::consts::TAU + 2.094).cos(),
                    0.55 + 0.45 * (hue * std::f32::consts::TAU + 4.189).cos(),
                ]
            } else {
                [1.0, 0.88, 0.34]
            };
            self.fire_beam(
                BeamRequest::straight(
                    base.start,
                    base.start + dir * reach,
                    base.thickness * 1.45,
                    base.damage * 1.35,
                    surge_col,
                ),
                origin,
                false,
            );
        }

        // Kaleidoscope: after every primary salvo, emit a prismatic great-circle ring.
        if self.inventory.has_evolution(EvolutionKind::Kaleidoscope) {
            self.fire_kaleidoscope_burst(origin);
        }

        // Echo: queue L delayed salvos (only from primary fire, not from echoes).
        if schedule_echo {
            let echo = self.inventory.level(ShardKind::Echo);
            for step in 1..=echo {
                self.pending_echoes
                    .push(self.time + ECHO_DELAY * step as f32);
            }
        }

        self.audio_beam_count += 1;
        true
    }

    pub(super) fn fire_beam(&mut self, req: BeamRequest, origin: Vec2, is_echo: bool) {
        self.ensure_spatial_grid();
        let diffract = self.inventory.level(ShardKind::Diffract);
        let siphon = self.inventory.level(ShardKind::Siphon);
        let frost = self.inventory.level(ShardKind::Frost);
        let blizzard = self
            .inventory
            .has_synergy(ShardKind::Split, ShardKind::Frost);
        let global_dmg = self.global_damage_mult();
        let crit_chance = self.global_crit_chance();

        let mut pts = Vec::with_capacity(2 + req.waypoints.len());
        pts.push(req.start);
        pts.extend_from_slice(&req.waypoints);
        pts.push(req.end);

        let mut initial_steps: Vec<(f32, f32, f32)> = Vec::new();
        let mut prev_flat_dir = Vec2::ZERO;
        let mut initial_dir = Vec2::ZERO;
        for i in 0..pts.len().saturating_sub(1) {
            let d = pts[i + 1] - pts[i];
            let len = d.length();
            if len < 1e-4 {
                continue;
            }
            let flat_dir = d / len;
            if initial_steps.is_empty() {
                initial_dir = flat_dir;
                prev_flat_dir = flat_dir;
                initial_steps.push((1.0, 0.0, len));
            } else {
                let cos_a = prev_flat_dir.dot(flat_dir).clamp(-1.0, 1.0);
                let sin_a = prev_flat_dir.perp_dot(flat_dir);
                prev_flat_dir = flat_dir;
                initial_steps.push((cos_a, sin_a, len));
            }
        }
        if initial_steps.is_empty() {
            return;
        }
        let start_pos = tangent_point_on_globe(origin, pts[0]);
        let start_dir = parallel_transport_2d(origin, start_pos, initial_dir).normalize_or_zero();
        if start_dir.length_squared() < 1e-6 {
            return;
        }

        const MAX_OPTICAL_DEPTH: u8 = 6;
        const MAX_RAY_SEGMENTS_PER_FIRE: usize = 32;

        #[derive(Clone)]
        struct PendingRay {
            pos: Vec2,
            dir: Vec2,
            steps: Vec<(f32, f32, f32)>,
            thickness: f32,
            damage: f32,
            color: [f32; 3],
            band: SpectralBand,
            is_echo: bool,
            depth: u8,
            energy_frac: f32,
            allow_diffract: bool,
            skip_enemy: Option<usize>,
            skip_sentinel_shield: Option<usize>,
            inside_crystal: Option<usize>,
        }

        enum OpticalHit {
            ReflectorShield {
                s: f32,
                enemy_idx: usize,
                hit_pos: Vec2,
                refl_dir: Vec2,
            },
            SentinelShield {
                s: f32,
                shield_idx: usize,
                hit_pos: Vec2,
                refl_dir: Vec2,
            },
            Crystal {
                s: f32,
                crystal_idx: usize,
                c_pos: Vec2,
                hit_local: Vec2,
                outward_normal: Vec2,
                d_c: Vec2,
                entering: bool,
                hit_pos: Vec2,
            },
        }

        impl OpticalHit {
            fn s(&self) -> f32 {
                match *self {
                    Self::ReflectorShield { s, .. }
                    | Self::SentinelShield { s, .. }
                    | Self::Crystal { s, .. } => s,
                }
            }
        }

        let mut ray_queue = std::collections::VecDeque::new();
        ray_queue.push_back(PendingRay {
            pos: start_pos,
            dir: start_dir,
            steps: initial_steps,
            thickness: req.thickness,
            damage: req.damage,
            color: req.color,
            band: req.band,
            is_echo,
            depth: 0,
            energy_frac: 1.0,
            allow_diffract: true,
            skip_enemy: None,
            skip_sentinel_shield: None,
            inside_crystal: None,
        });

        let mut impacts: Vec<Vec2> = Vec::new();
        let mut siphon_units: f32 = 0.0;
        let mut total_segments_emitted: usize = 0;
        let player_origin = self.player.pos;

        while let Some(ray) = ray_queue.pop_front() {
            if total_segments_emitted >= MAX_RAY_SEGMENTS_PER_FIRE {
                break;
            }
            let cap_half = ray.thickness * 0.5;
            let heavy_shot = ray.damage >= 90.0;
            let mut hit_enemies: Vec<usize> = Vec::new();
            let mut hit_boss_body = false;
            let mut hit_hydra_lobes = [false; 3];
            let mut cur_pos = ray.pos;
            let mut cur_dir = ray.dir;

            for step_idx in 0..ray.steps.len() {
                if total_segments_emitted >= MAX_RAY_SEGMENTS_PER_FIRE {
                    break;
                }
                let (turn_cos, turn_sin, seg_len) = ray.steps[step_idx];
                cur_dir = Vec2::new(
                    cur_dir.x * turn_cos - cur_dir.y * turn_sin,
                    cur_dir.x * turn_sin + cur_dir.y * turn_cos,
                )
                .normalize_or_zero();
                if cur_dir.length_squared() < 1e-6 || seg_len < 1e-4 {
                    continue;
                }

                let rem_polyline_len: f32 = ray.steps[step_idx..].iter().map(|s| s.2).sum();
                let next_pos_full = tangent_endpoint_on_globe(cur_pos, cur_dir * seg_len);

                // Broadphase query along full segment, then narrow to earliest optical hit.
                let a_local = nearest_globe_delta(player_origin, cur_pos);
                let b_local = nearest_globe_delta(player_origin, next_pos_full);
                let mut candidates: Vec<usize> = Vec::new();
                self.spatial.query_segment(a_local, b_local, cap_half, |idx| {
                    if idx < self.enemies.len() {
                        candidates.push(idx);
                    }
                });

                let mut opt_hit: Option<OpticalHit> = None;

                // 1. Check Crystal prism facets (entry or internal exit).
                let crystal_range: Vec<usize> = if let Some(ci) = ray.inside_crystal {
                    if ci < self.crystals.len() {
                        vec![ci]
                    } else {
                        Vec::new()
                    }
                } else {
                    (0..self.crystals.len()).collect()
                };
                for c_idx in crystal_range {
                    let c = &self.crystals[c_idx];
                    let o_c = nearest_globe_delta(c.pos, cur_pos);
                    let d_c = parallel_transport_2d(cur_pos, c.pos, cur_dir).normalize_or_zero();
                    if d_c.length_squared() < 1e-6 {
                        continue;
                    }
                    if let Some(hex_hit) = ray_hex_first_hit(
                        o_c,
                        d_c,
                        seg_len,
                        c.radius,
                        c.angle,
                        ray.inside_crystal == Some(c_idx),
                    ) {
                        if opt_hit.as_ref().is_none_or(|best| hex_hit.s < best.s()) {
                            let hit_pos = tangent_endpoint_on_globe(c.pos, hex_hit.hit_local);
                            opt_hit = Some(OpticalHit::Crystal {
                                s: hex_hit.s,
                                crystal_idx: c_idx,
                                c_pos: c.pos,
                                hit_local: hex_hit.hit_local,
                                outward_normal: hex_hit.outward_normal,
                                d_c,
                                entering: hex_hit.entering,
                                hit_pos,
                            });
                        }
                    }
                }

                // 2. Check Reflector frontal mirror shields (outside crystals).
                if ray.inside_crystal.is_none() {
                    for &idx in &candidates {
                        if Some(idx) == ray.skip_enemy || hit_enemies.contains(&idx) {
                            continue;
                        }
                        let e = &self.enemies[idx];
                        if e.hp <= 0.0
                            || e.kind != EnemyKind::Reflector
                            || e.shield_broken_timer > 0.0
                        {
                            continue;
                        }
                        let fwd = e.charge_dir.normalize_or_zero();
                        if fwd.length_squared() <= 0.1 {
                            continue;
                        }
                        let o_e = nearest_globe_delta(e.pos, cur_pos);
                        let d_e = parallel_transport_2d(cur_pos, e.pos, cur_dir).normalize_or_zero();
                        if d_e.length_squared() < 1e-6 {
                            continue;
                        }
                        if let Some((s, hit_local, normal)) = ray_circle_first_hit(
                            o_e,
                            d_e,
                            seg_len,
                            Vec2::ZERO,
                            e.radius + cap_half,
                        ) {
                            if normal.dot(fwd) > 0.42
                                && d_e.dot(normal) < 0.0
                                && opt_hit.as_ref().is_none_or(|best| s < best.s())
                            {
                                let hit_pos = tangent_endpoint_on_globe(e.pos, hit_local);
                                let d_refl_e =
                                    (d_e - 2.0 * d_e.dot(normal) * normal).normalize_or_zero();
                                let refl_dir =
                                    parallel_transport_2d(e.pos, hit_pos, d_refl_e)
                                        .normalize_or_zero();
                                opt_hit = Some(OpticalHit::ReflectorShield {
                                    s,
                                    enemy_idx: idx,
                                    hit_pos,
                                    refl_dir,
                                });
                            }
                        }
                    }

                    // 3. Check Sentinel shield satellites.
                    if let Some((s, shield_idx, hit_pos, refl_dir)) = self.sentinel_ray_shield_hit(
                        cur_pos,
                        cur_dir,
                        seg_len,
                        cap_half,
                        ray.skip_sentinel_shield,
                    ) {
                        if opt_hit.as_ref().is_none_or(|best| s < best.s()) {
                            opt_hit = Some(OpticalHit::SentinelShield {
                                s,
                                shield_idx,
                                hit_pos,
                                refl_dir,
                            });
                        }
                    }
                }

                let effective_end = opt_hit.as_ref().map_or(next_pos_full, |h| match *h {
                    OpticalHit::ReflectorShield { hit_pos, .. }
                    | OpticalHit::SentinelShield { hit_pos, .. }
                    | OpticalHit::Crystal { hit_pos, .. } => hit_pos,
                });
                let truncated_s = opt_hit.as_ref().map(|h| h.s());
                let shield_enemy_idx = match opt_hit {
                    Some(OpticalHit::ReflectorShield { enemy_idx, .. }) => Some(enemy_idx),
                    _ => None,
                };

                // Enemy damage pass along truncated [cur_pos -> effective_end].
                for &idx in &candidates {
                    if Some(idx) == ray.skip_enemy
                        || Some(idx) == shield_enemy_idx
                        || hit_enemies.contains(&idx)
                    {
                        continue;
                    }
                    let e = &mut self.enemies[idx];
                    if e.hp <= 0.0 {
                        continue;
                    }
                    if capsule_circle_intersect_globe(
                        cur_pos,
                        effective_end,
                        cap_half,
                        e.pos,
                        e.radius,
                    ) {
                        if let Some(s_max) = truncated_s {
                            if nearest_globe_delta(cur_pos, e.pos).dot(cur_dir) > s_max + 1e-2 {
                                continue;
                            }
                        }
                        let is_blizzard_crit = blizzard && e.slow_timer > 0.0;
                        let is_optical_crit = crit_chance > 0.0 && self.rng.unit() < crit_chance;
                        let mut dmg = ray.damage * global_dmg;
                        if is_blizzard_crit {
                            dmg *= 1.4;
                        }
                        if is_optical_crit {
                            dmg *= 1.85;
                        }
                        if e.prism_mark_timer > 0.0 {
                            dmg *= 1.35;
                        }
                        e.hp -= dmg;
                        let epos = e.pos;
                        if frost > 0 {
                            e.slow_timer = e.slow_timer.max(FROST_SLOW_DURATION * frost as f32);
                        }
                        self.total_damage_dealt += dmg;
                        siphon_units += ray.energy_frac;
                        self.hit_flash_positions.push(epos);
                        let pkind = if is_blizzard_crit || is_optical_crit || heavy_shot {
                            POPUP_CRIT
                        } else {
                            POPUP_NORMAL
                        };
                        self.push_popup(epos, dmg, pkind);
                        if ray.allow_diffract && diffract > 0 {
                            impacts.push(epos);
                        }
                        hit_enemies.push(idx);
                    }
                }

                // Resolve optical boundary interaction & boss damage.
                let mut hit_sentinel_shield = false;
                if let Some(hit) = opt_hit {
                    match hit {
                        OpticalHit::ReflectorShield {
                            s,
                            enemy_idx,
                            hit_pos,
                            refl_dir,
                        } => {
                            hit_enemies.push(enemy_idx);
                            let e = &mut self.enemies[enemy_idx];
                            let is_blizzard_crit = blizzard && e.slow_timer > 0.0;
                            let is_optical_crit =
                                crit_chance > 0.0 && self.rng.unit() < crit_chance;
                            let mut dmg = ray.damage * global_dmg * 0.22;
                            if is_blizzard_crit {
                                dmg *= 1.4;
                            }
                            if is_optical_crit {
                                dmg *= 1.85;
                            }
                            if e.prism_mark_timer > 0.0 {
                                dmg *= 1.35;
                            }
                            e.hp -= dmg;
                            let epos = e.pos;
                            if frost > 0 {
                                e.slow_timer = e.slow_timer.max(FROST_SLOW_DURATION * frost as f32);
                            }
                            self.total_damage_dealt += dmg;
                            siphon_units += ray.energy_frac * 0.22;
                            self.hit_flash_positions.push(epos);
                            self.push_popup(hit_pos, dmg, POPUP_NORMAL);
                            if ray.allow_diffract && diffract > 0 {
                                impacts.push(hit_pos);
                            }

                            let refl_dmg = ray.damage * 0.78;
                            if ray.depth < MAX_OPTICAL_DEPTH
                                && refl_dmg >= 0.5
                                && refl_dir.length_squared() > 1e-6
                            {
                                let refl_reach = (rem_polyline_len - s).max(180.0);
                                ray_queue.push_back(PendingRay {
                                    pos: hit_pos,
                                    dir: refl_dir,
                                    steps: vec![(1.0, 0.0, refl_reach)],
                                    thickness: (ray.thickness * 0.85).max(1.5),
                                    damage: refl_dmg,
                                    color: [0.85, 0.96, 1.0],
                                    band: ray.band,
                                    is_echo: ray.is_echo,
                                    depth: ray.depth + 1,
                                    energy_frac: ray.energy_frac * 0.78,
                                    allow_diffract: ray.allow_diffract,
                                    skip_enemy: Some(enemy_idx),
                                    skip_sentinel_shield: None,
                                    inside_crystal: None,
                                });
                            }
                        }
                        OpticalHit::SentinelShield {
                            s,
                            shield_idx,
                            hit_pos,
                            refl_dir,
                        } => {
                            hit_sentinel_shield = true;
                            let shield_dmg = ray.damage * global_dmg;
                            if let Some((shield_pos, shield_broken)) =
                                self.damage_sentinel_shield(shield_idx, shield_dmg)
                            {
                                self.push_popup(hit_pos, shield_dmg, POPUP_CRIT);
                                siphon_units += ray.energy_frac;
                                if ray.allow_diffract && diffract > 0 {
                                    impacts.push(hit_pos);
                                }
                                if shield_broken {
                                    self.fire_shield_break_burst(shield_pos);
                                }
                            }
                            let refl_dmg = ray.damage * 0.65;
                            if ray.depth < MAX_OPTICAL_DEPTH
                                && refl_dmg >= 0.5
                                && refl_dir.length_squared() > 1e-6
                            {
                                let refl_reach = (rem_polyline_len - s).max(180.0);
                                ray_queue.push_back(PendingRay {
                                    pos: hit_pos,
                                    dir: refl_dir,
                                    steps: vec![(1.0, 0.0, refl_reach)],
                                    thickness: (ray.thickness * 0.85).max(1.5),
                                    damage: refl_dmg,
                                    color: [0.68, 0.95, 1.0],
                                    band: ray.band,
                                    is_echo: ray.is_echo,
                                    depth: ray.depth + 1,
                                    energy_frac: ray.energy_frac * 0.65,
                                    allow_diffract: ray.allow_diffract,
                                    skip_enemy: None,
                                    skip_sentinel_shield: Some(shield_idx),
                                    inside_crystal: None,
                                });
                            }
                        }
                        OpticalHit::Crystal {
                            s,
                            crystal_idx,
                            c_pos,
                            hit_local,
                            outward_normal,
                            d_c,
                            entering,
                            hit_pos: _,
                        } => {
                            let rem_after = (rem_polyline_len - s).max(0.0);
                            if rem_after > 1.0 && ray.depth < MAX_OPTICAL_DEPTH {
                                let c = &self.crystals[crystal_idx];
                                let c_ior = c.ior.max(1.01);
                                let c_disp = c.dispersion.max(0.0);
                                let outside_pos = tangent_endpoint_on_globe(
                                    c_pos,
                                    hit_local + outward_normal * 0.06,
                                );
                                let inside_pos =
                                    tangent_endpoint_on_globe(c_pos, hit_local * 0.996);

                                if entering {
                                    let n2_center = cauchy_ior(c_ior, c_disp, ray.band);
                                    let opt_center =
                                        snell_fresnel(d_c, outward_normal, 1.0, n2_center);
                                    let fresnel_dmg = ray.damage * opt_center.fresnel_r;
                                    if fresnel_dmg >= 0.5
                                        && opt_center.reflect_dir.length_squared() > 1e-6
                                    {
                                        let refl_dir = parallel_transport_2d(
                                            c_pos,
                                            outside_pos,
                                            opt_center.reflect_dir,
                                        )
                                        .normalize_or_zero();
                                        ray_queue.push_back(PendingRay {
                                            pos: outside_pos,
                                            dir: refl_dir,
                                            steps: vec![(1.0, 0.0, rem_after)],
                                            thickness: (ray.thickness
                                                * (0.45 + 0.55 * opt_center.fresnel_r.sqrt()))
                                            .max(1.0),
                                            damage: fresnel_dmg,
                                            color: ray.color,
                                            band: ray.band,
                                            is_echo: ray.is_echo,
                                            depth: ray.depth + 1,
                                            energy_frac: ray.energy_frac * opt_center.fresnel_r,
                                            allow_diffract: ray.allow_diffract
                                                && opt_center.fresnel_r >= 0.25,
                                            skip_enemy: None,
                                            skip_sentinel_shield: None,
                                            inside_crystal: None,
                                        });
                                    }

                                    let should_disperse =
                                        ray.band == SpectralBand::Broadband && c_disp > 0.0;
                                    if should_disperse {
                                        for &(band, col) in &[
                                            (SpectralBand::Red, [1.0, 0.30, 0.25]),
                                            (SpectralBand::Green, [0.30, 1.0, 0.45]),
                                            (SpectralBand::Blue, [0.35, 0.60, 1.0]),
                                        ] {
                                            let n2 = cauchy_ior(c_ior, c_disp, band);
                                            let opt = snell_fresnel(d_c, outward_normal, 1.0, n2);
                                            if let Some(refr_c) = opt.refract_dir {
                                                let trans_frac = (1.0 - opt.fresnel_r) / 3.0;
                                                let child_dmg = ray.damage * trans_frac;
                                                if child_dmg >= 0.25 {
                                                    let refr_dir = parallel_transport_2d(
                                                        c_pos,
                                                        inside_pos,
                                                        refr_c,
                                                    )
                                                    .normalize_or_zero();
                                                    ray_queue.push_back(PendingRay {
                                                        pos: inside_pos,
                                                        dir: refr_dir,
                                                        steps: vec![(1.0, 0.0, rem_after)],
                                                        thickness: (ray.thickness * 0.72).max(1.2),
                                                        damage: child_dmg,
                                                        color: col,
                                                        band,
                                                        is_echo: ray.is_echo,
                                                        depth: ray.depth + 1,
                                                        energy_frac: ray.energy_frac * trans_frac,
                                                        allow_diffract: ray.allow_diffract
                                                            && band == SpectralBand::Green,
                                                        skip_enemy: None,
                                                        skip_sentinel_shield: None,
                                                        inside_crystal: Some(crystal_idx),
                                                    });
                                                }
                                            }
                                        }
                                    } else if let Some(refr_c) = opt_center.refract_dir {
                                        let trans_frac = 1.0 - opt_center.fresnel_r;
                                        let child_dmg = ray.damage * trans_frac;
                                        if child_dmg >= 0.25 {
                                            let refr_dir = parallel_transport_2d(
                                                c_pos,
                                                inside_pos,
                                                refr_c,
                                            )
                                            .normalize_or_zero();
                                            ray_queue.push_back(PendingRay {
                                                pos: inside_pos,
                                                dir: refr_dir,
                                                steps: vec![(1.0, 0.0, rem_after)],
                                                thickness: (ray.thickness * 0.95).max(1.2),
                                                damage: child_dmg,
                                                color: ray.color,
                                                band: ray.band,
                                                is_echo: ray.is_echo,
                                                depth: ray.depth + 1,
                                                energy_frac: ray.energy_frac * trans_frac,
                                                allow_diffract: ray.allow_diffract,
                                                skip_enemy: None,
                                                skip_sentinel_shield: None,
                                                inside_crystal: Some(crystal_idx),
                                            });
                                        }
                                    }
                                } else {
                                    // Exiting crystal: n1 = n(λ) -> n2 = 1.0.
                                    let n1 = cauchy_ior(c_ior, c_disp, ray.band);
                                    let n_inc = -outward_normal;
                                    let opt = snell_fresnel(d_c, n_inc, n1, 1.0);
                                    let is_tir = opt.refract_dir.is_none();

                                    if is_tir || (opt.fresnel_r >= 0.06 && ray.damage * opt.fresnel_r >= 0.5)
                                    {
                                        let refl_frac = if is_tir { 1.0 } else { opt.fresnel_r };
                                        let refl_dir = parallel_transport_2d(
                                            c_pos,
                                            inside_pos,
                                            opt.reflect_dir,
                                        )
                                        .normalize_or_zero();
                                        ray_queue.push_back(PendingRay {
                                            pos: inside_pos,
                                            dir: refl_dir,
                                            steps: vec![(1.0, 0.0, rem_after)],
                                            thickness: (ray.thickness
                                                * if is_tir { 1.0 } else { 0.65 })
                                            .max(1.0),
                                            damage: ray.damage * refl_frac,
                                            color: ray.color,
                                            band: ray.band,
                                            is_echo: ray.is_echo,
                                            depth: ray.depth + 1,
                                            energy_frac: ray.energy_frac * refl_frac,
                                            allow_diffract: ray.allow_diffract && refl_frac >= 0.25,
                                            skip_enemy: None,
                                            skip_sentinel_shield: None,
                                            inside_crystal: Some(crystal_idx),
                                        });
                                    }

                                    if let Some(refr_c) = opt.refract_dir {
                                        let trans_frac = 1.0 - opt.fresnel_r;
                                        let child_dmg = ray.damage * trans_frac;
                                        if child_dmg >= 0.25 {
                                            let exit_dir = parallel_transport_2d(
                                                c_pos,
                                                outside_pos,
                                                refr_c,
                                            )
                                            .normalize_or_zero();
                                            ray_queue.push_back(PendingRay {
                                                pos: outside_pos,
                                                dir: exit_dir,
                                                steps: vec![(1.0, 0.0, rem_after)],
                                                thickness: ray.thickness,
                                                damage: child_dmg,
                                                color: ray.color,
                                                band: ray.band,
                                                is_echo: ray.is_echo,
                                                depth: ray.depth + 1,
                                                energy_frac: ray.energy_frac * trans_frac,
                                                allow_diffract: ray.allow_diffract,
                                                skip_enemy: None,
                                                skip_sentinel_shield: None,
                                                inside_crystal: None,
                                            });
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                if !hit_sentinel_shield {
                    let boss_beam_dmg = ray.damage * global_dmg;
                    if let Some((impact, shield_broken)) = self.damage_boss_with_beam_dedup(
                        cur_pos,
                        effective_end,
                        cap_half,
                        boss_beam_dmg,
                        &mut hit_boss_body,
                        &mut hit_hydra_lobes,
                        ray.skip_sentinel_shield,
                    ) {
                        self.push_popup(impact, boss_beam_dmg, POPUP_CRIT);
                        siphon_units += ray.energy_frac;
                        if ray.allow_diffract && diffract > 0 {
                            impacts.push(impact);
                        }
                        if shield_broken {
                            self.fire_shield_break_burst(impact);
                        }
                    }
                }

                if globe_distance(cur_pos, effective_end) > 0.25 {
                    self.beams.push(Beam {
                        start: cur_pos,
                        end: effective_end,
                        life: 0.0,
                        max_life: BEAM_LIFETIME,
                        thickness: ray.thickness,
                        color: ray.color,
                        is_echo: ray.is_echo,
                    });
                    total_segments_emitted += 1;
                }

                if truncated_s.is_some() {
                    break;
                }

                cur_dir = parallel_transport_2d(cur_pos, effective_end, cur_dir).normalize_or_zero();
                cur_pos = effective_end;
                if cur_dir.length_squared() < 1e-6 {
                    break;
                }
            }
        }

        // Siphon: heal player per hit (capped per salvo to prevent god-mode).
        if siphon > 0 && siphon_units > 0.0 {
            let heal = (SIPHON_HEAL_PER_HIT * siphon as f32 * siphon_units)
                .min(SIPHON_MAX_HEAL_PER_SALVO);
            let before = self.player.hp;
            self.player.hp = (self.player.hp + heal).min(self.player.max_hp);
            let actual = self.player.hp - before;
            if actual >= 1.0 {
                self.push_popup(self.player.pos, actual, POPUP_HEAL);
            }
        }

        // Diffract: each impact spawns L radial sub-beams (damage + visual).
        // Synergy: SUPERNOVA (Mirror+Diffract 3+) — 2x burst reach and thickness.
        let supernova = self
            .inventory
            .has_synergy(ShardKind::Mirror, ShardKind::Diffract);
        let diffract_reach = if supernova {
            DIFFRACT_MINI_REACH * 2.0
        } else {
            DIFFRACT_MINI_REACH
        };
        let diffract_thick = if supernova {
            DIFFRACT_MINI_THICKNESS * 1.5
        } else {
            DIFFRACT_MINI_THICKNESS
        };
        // Synergy: SUPERNOVA (Mirror+Diffract 3+) — spokes become an evenly-spaced
        //   starburst in bright white-violet instead of random green lines.
        let diffract_color = if supernova {
            [1.0, 0.82, 1.0]
        } else {
            [0.6, 1.0, 0.7]
        };
        for impact in impacts {
            let base_a = self.rng.angle();
            for k in 0..diffract {
                let a = if supernova {
                    base_a + (k as f32 * std::f32::consts::TAU / diffract as f32)
                } else {
                    self.rng.angle()
                };
                let dir = Vec2::new(a.cos(), a.sin());
                let end = tangent_endpoint_on_globe(impact, dir * diffract_reach);

                let da_local = nearest_globe_delta(player_origin, impact);
                let db_local = nearest_globe_delta(player_origin, end);
                let mut sub_candidates: Vec<usize> = Vec::new();
                self.spatial
                    .query_segment(da_local, db_local, diffract_thick * 0.5, |idx| {
                        if idx < self.enemies.len() {
                            sub_candidates.push(idx);
                        }
                    });
                for idx in sub_candidates {
                    let e = &mut self.enemies[idx];
                    if e.hp > 0.0
                        && capsule_circle_intersect_globe(
                            impact,
                            end,
                            diffract_thick * 0.5,
                            e.pos,
                            e.radius,
                        )
                    {
                        e.hp -= DIFFRACT_MINI_DAMAGE;
                        self.total_damage_dealt += DIFFRACT_MINI_DAMAGE;
                    }
                }
                self.damage_boss_with_secondary_beam(
                    impact,
                    end,
                    diffract_thick * 0.5,
                    DIFFRACT_MINI_DAMAGE,
                );

                self.beams.push(Beam {
                    start: impact,
                    end,
                    life: 0.0,
                    max_life: DIFFRACT_MINI_LIFETIME,
                    thickness: diffract_thick,
                    color: diffract_color,
                    is_echo: false,
                });
            }
        }
    }

    pub(super) fn on_enemy_death(
        &mut self,
        pos: Vec2,
        kind: EnemyKind,
        cascade_depth: u32,
        no_xp: bool,
        was_frozen: bool,
        mini_boss: Option<MiniBossKind>,
        was_prism_marked: bool,
        link_id: u32,
    ) {
        self.kills_total += 1;
        self.artifact_kill(pos);
        let kind_idx = (kind as usize).min(ENEMY_KIND_COUNT - 1);
        self.kills_by_kind[kind_idx] = self.kills_by_kind[kind_idx].saturating_add(1);
        self.audio_kill_count += 1;
        self.kill_streak = self.kill_streak.saturating_add(1);
        self.kill_streak_timer = KILL_STREAK_WINDOW;
        if self.kill_streak > self.peak_kill_streak {
            self.peak_kill_streak = self.kill_streak;
        }
        if matches!(self.kill_streak, 10 | 25 | 50 | 100 | 250 | 500) {
            self.audio_event_bits |= AUDIO_STREAK_MILESTONE;
            self.screen_flash = self.screen_flash.max(0.32);
        }
        self.spawn_death_particles(pos, kind);

        // Chromatic Sniper Mark detonation: bursts in RGB shards on death!
        if was_prism_marked && cascade_depth < 3 {
            let burst_dmg = (110.0 + self.rank as f32 * 14.0) * self.global_damage_mult();
            self.damage_area(pos, 95.0, burst_dmg, 90.0, 0.0, 1.0);
            self.fire_cascade_beams(pos, 2, 1, [1.0, 0.45, 0.90]);
        }

        // Weaver Tether Snap: killing one linked anchor blasts its partner!
        if kind == EnemyKind::Weaver && link_id > 0 {
            for e in &mut self.enemies {
                if e.link_id == link_id && e.hp > 0.0 {
                    e.link_id = 0;
                    e.hp -= e.hp.max(200.0) * 0.55;
                }
            }
        }

        // Golden Carrier Loot Beetle: vacuums ALL gems on the globe + awards +1 Reroll + XP burst!
        if kind == EnemyKind::Carrier && !no_xp {
            self.reroll_charges += 1;
            self.audio_event_bits |= AUDIO_OBELISK_CAPTURE;
            self.screen_flash = self.screen_flash.max(0.45);
            self.drop_xp_burst(pos, 10, 3 + self.rank / 10, 32.0);
            // Vacuum all active XP gems straight into player orbit!
            for g in &mut self.gems {
                let dir = nearest_globe_delta(g.pos, self.player.pos);
                if dir.length() > 14.0 {
                    g.pos = tangent_endpoint_on_globe(self.player.pos, -dir.normalize_or_zero() * 14.0);
                }
            }
        }

        if let Some(mini_boss) = mini_boss {
            self.on_miniboss_death(pos, mini_boss);
            return;
        }

        // Blizzard leaves a slow field on frozen deaths. Whiteout upgrades
        // that field and adds a capped freezing starburst chain.
        if was_frozen {
            let whiteout = self.inventory.has_evolution(EvolutionKind::Whiteout);
            let blizzard = self
                .inventory
                .has_synergy(ShardKind::Split, ShardKind::Frost);
            if whiteout {
                self.spawn_frost_field(pos, WHITEOUT_FIELD_RADIUS, WHITEOUT_FIELD_LIFETIME, 22);
                if cascade_depth < WHITEOUT_MAX_CHAIN_DEPTH {
                    self.fire_whiteout_starburst(pos);
                }
            } else if blizzard {
                self.spawn_frost_field(pos, BLIZZARD_FIELD_RADIUS, BLIZZARD_FIELD_LIFETIME, 14);
            }
        }

        // Drop XP gem unless this is a mini-drone (Splitter offspring) or escaped Carrier.
        if !no_xp {
            let gem_value = match kind {
                EnemyKind::Drone => 1,
                EnemyKind::Brute => 5,
                EnemyKind::Dasher => 2,
                EnemyKind::Splitter => 3,
                EnemyKind::Orbiter => 2,
                EnemyKind::Emitter => 3,
                EnemyKind::Pulsar => 4,
                EnemyKind::Umbra => 4,
                EnemyKind::Weaver => 4,
                EnemyKind::Reflector => 5,
                EnemyKind::Anchor => 5,
                EnemyKind::Stalker => 4,
                EnemyKind::Carrier => 8,
            };
            self.gems.push(XpGem {
                pos,
                value: gem_value,
                life: 0.0,
            });
        }

        // Splitter: spawn 3 mini drones on death.
        if kind == EnemyKind::Splitter {
            let minute = self.time / 60.0;
            for i in 0..3 {
                let angle = (i as f32) * std::f32::consts::TAU / 3.0 + self.rng.angle() * 0.3;
                let offset = Vec2::new(angle.cos(), angle.sin()) * 20.0;
                let (_, _, _, _, color) = enemy_stats(EnemyKind::Drone, minute);
                let mut spawn_pos = pos;
                move_on_globe(&mut spawn_pos, offset);
                self.enemies.push(Enemy {
                    pos: spawn_pos,
                    radius: 6.0,
                    hp: 40.0,
                    spawn_hp: 40.0,
                    speed: 90.0,
                    kind: EnemyKind::Drone,
                    state: EnemyState::Drifting,
                    state_timer: 0.0,
                    charge_dir: Vec2::ZERO,
                    color,
                    contact_damage: 8.0,
                    slow_timer: 0.0,
                    no_xp: true,
                    spawn_grace: SPAWN_GRACE,
                    mini_boss: None,
                    prism_mark_timer: 0.0,
                    link_id: 0,
                    shield_broken_timer: 0.0,
                });
            }
            self.mark_spatial_dirty();
        }

        // Subtle screen shake on kills.
        self.shake_amount += SHAKE_DEATH_PX;

        // Cascade: short beams from the corpse.
        // Synergy: CHAIN REACTION (Split+Cascade 3+) — beams fan into 3, electric cyan.
        if cascade_depth < CASCADE_MAX_DEPTH {
            let cascade = self.inventory.level(ShardKind::Cascade);
            let chain_reaction = self
                .inventory
                .has_synergy(ShardKind::Split, ShardKind::Cascade);
            let fan_count = if chain_reaction { 3u32 } else { 1 };
            let color = if chain_reaction {
                [0.25, 1.0, 0.88]
            } else {
                [1.0, 0.5, 0.3]
            };
            self.fire_cascade_beams(pos, cascade, fan_count, color);
        }
    }

    pub(super) fn fire_cascade_beams(&mut self, origin: Vec2, count: u8, fan_count: u32, color: [f32; 3]) {
        const FAN_SPREAD: f32 = 0.3;
        for _ in 0..count {
            let base_a = self.rng.angle();
            for f in 0..fan_count {
                if !self.reserve_death_ray() {
                    return;
                }
                let offset = if fan_count > 1 {
                    (f as f32 - (fan_count - 1) as f32 * 0.5) * FAN_SPREAD
                } else {
                    0.0
                };
                let a = base_a + offset;
                let dir = Vec2::new(a.cos(), a.sin());
                let end = tangent_endpoint_on_globe(origin, dir * CASCADE_REACH);
                for e in &mut self.enemies {
                    if e.hp > 0.0
                        && capsule_circle_intersect_globe(
                            origin,
                            end,
                            CASCADE_THICKNESS * 0.5,
                            e.pos,
                            e.radius,
                        )
                    {
                        e.hp -= CASCADE_DAMAGE;
                    }
                }
                self.damage_boss_with_secondary_beam(
                    origin,
                    end,
                    CASCADE_THICKNESS * 0.5,
                    CASCADE_DAMAGE,
                );
                self.beams.push(Beam {
                    start: origin,
                    end,
                    life: 0.0,
                    max_life: CASCADE_LIFETIME,
                    thickness: CASCADE_THICKNESS,
                    color,
                    is_echo: false,
                });
            }
        }
    }

    fn spawn_frost_field(&mut self, pos: Vec2, radius: f32, lifetime: f32, particles: u32) {
        if self.frost_fields.len() < MAX_FROST_FIELDS {
            self.frost_fields.push(FrostField {
                pos,
                life: 0.0,
                max_life: lifetime,
                radius,
            });
        }

        let remaining = Self::DEATH_PARTICLE_BUDGET.saturating_sub(self.particles.len());
        for _ in 0..remaining.min(particles as usize) {
            let angle = self.rng.angle();
            let speed = self.rng.range(80.0, 240.0);
            self.particles.push(Particle {
                pos,
                vel: Vec2::new(angle.cos(), angle.sin()) * speed,
                life: 0.0,
                max_life: self.rng.range(0.5, 1.2),
                color: [0.5, 0.88, 1.0],
                size: self.rng.range(1.8, 3.8),
            });
        }
    }

    fn fire_whiteout_starburst(&mut self, origin: Vec2) {
        let base_a = self.rng.angle();
        let color = [0.72, 0.95, 1.0];
        for i in 0..WHITEOUT_STARBURST_BEAMS {
            if !self.reserve_death_ray() {
                return;
            }
            let a = base_a + i as f32 * std::f32::consts::TAU / WHITEOUT_STARBURST_BEAMS as f32;
            let dir = Vec2::new(a.cos(), a.sin());
            let end = tangent_endpoint_on_globe(origin, dir * WHITEOUT_STARBURST_REACH);
            for e in &mut self.enemies {
                if e.hp > 0.0
                    && capsule_circle_intersect_globe(
                        origin,
                        end,
                        WHITEOUT_STARBURST_THICKNESS * 0.5,
                        e.pos,
                        e.radius,
                    )
                {
                    e.hp -= WHITEOUT_STARBURST_DAMAGE;
                    e.slow_timer = e.slow_timer.max(FROST_SLOW_DURATION * 2.0);
                }
            }
            self.damage_boss_with_secondary_beam(
                origin,
                end,
                WHITEOUT_STARBURST_THICKNESS * 0.5,
                WHITEOUT_STARBURST_DAMAGE,
            );
            self.beams.push(Beam {
                start: origin,
                end,
                life: 0.0,
                max_life: WHITEOUT_STARBURST_LIFETIME,
                thickness: WHITEOUT_STARBURST_THICKNESS,
                color,
                is_echo: false,
            });
        }
    }

    fn fire_kaleidoscope_burst(&mut self, origin: Vec2) {
        let base_angle = self.rng.angle();
        // The spokes share one tangent plane. Project each target once, even
        // when an afterimage or a second prism fires from a different origin.
        let offsets: [Vec2; KALEIDOSCOPE_BEAMS] = std::array::from_fn(|i| {
            let a = base_angle + i as f32 * std::f32::consts::TAU / KALEIDOSCOPE_BEAMS as f32;
            Vec2::from_angle(a) * KALEIDOSCOPE_REACH
        });
        let frame = GlobeFrame::from_pos(origin);
        let half = KALEIDOSCOPE_THICKNESS * 0.5;
        for e in &mut self.enemies {
            if e.hp <= 0.0 { continue; }
            let local = frame.delta_to(e.pos);
            if local.length_squared() > (KALEIDOSCOPE_REACH + half + e.radius).powi(2) {
                continue;
            }
            for &end in &offsets {
                if capsule_circle_intersect(Vec2::ZERO, end, half, local, e.radius) {
                    self.total_damage_dealt += KALEIDOSCOPE_DAMAGE.min(e.hp);
                    e.hp -= KALEIDOSCOPE_DAMAGE;
                    if e.hp <= 0.0 { break; }
                }
            }
        }
        for (i, offset) in offsets.into_iter().enumerate() {
            let end = frame.endpoint(offset);
            let color: [f32; 3] = match i % 3 {
                0 => [0.5, 1.0, 0.92],
                1 => [1.0, 0.45, 0.92],
                _ => [1.0, 0.95, 0.45],
            };
            self.damage_boss_with_secondary_beam(
                origin,
                end,
                KALEIDOSCOPE_THICKNESS * 0.5,
                KALEIDOSCOPE_DAMAGE,
            );
            self.beams.push(Beam {
                start: origin,
                end,
                life: 0.0,
                max_life: KALEIDOSCOPE_LIFETIME,
                thickness: KALEIDOSCOPE_THICKNESS,
                color,
                is_echo: false,
            });
        }
    }

    pub(super) fn drop_xp_burst(&mut self, pos: Vec2, count: u32, value: u32, radius: f32) {
        for i in 0..count {
            let angle = i as f32 * std::f32::consts::TAU / count as f32;
            let mut gem_pos = pos;
            move_on_globe(&mut gem_pos, Vec2::new(angle.cos(), angle.sin()) * radius);
            self.gems.push(XpGem {
                pos: gem_pos,
                value,
                life: 0.0,
            });
        }
    }

    /// Damage the player. Barrier absorbs the full raw hit first; Armor reduces
    /// whatever leaks through. Thorns fires after HP loss.
    pub(super) fn apply_damage_to_player(&mut self, raw_damage: f32, source: DamageSource) {
        let mut remaining = raw_damage;

        // Barrier absorbs raw damage before any reduction.
        if self.player.barrier_hp > 0.0 {
            let absorbed = remaining.min(self.player.barrier_hp);
            self.player.barrier_hp -= absorbed;
            remaining -= absorbed;
            self.barrier_absorbed += absorbed;

            // Synergy: RESONANCE (Barrier+Interference 3+) — emit a pulse when barrier absorbs.
            if self
                .inventory
                .has_synergy(ShardKind::Barrier, ShardKind::Interference)
            {
                self.pulses.push(InterferencePulse {
                    pos: self.player.pos,
                    life: 0.0,
                    max_life: 0.6,
                    max_radius: 200.0,
                    kind: PulseKind::Interference,
                    damage_multiplier: 1.0,
                });
            }
            // Solar Crown: barrier absorption flares all halo orbitals.
            if self.inventory.has_evolution(EvolutionKind::SolarCrown) && !self.halos.is_empty() {
                let surge_tier_f = self.surge_tier() as f32;
                let event_horizon = self
                    .inventory
                    .has_synergy(ShardKind::Halo, ShardKind::Momentum);
                let halo_radius_mult =
                    (if event_horizon { 0.72 } else { 1.0 }) * (1.0 + surge_tier_f * 0.06);
                let halo_positions: Vec<Vec2> = self
                    .halos
                    .iter()
                    .map(|h| self.halo_world_pos(h, halo_radius_mult))
                    .collect();
                for hpos in halo_positions {
                    for _ in 0..SOLAR_CROWN_FLARE_PARTICLES {
                        let a = self.rng.angle();
                        self.particles.push(Particle {
                            pos: hpos,
                            vel: Vec2::new(a.cos(), a.sin()) * self.rng.range(80.0, 240.0),
                            life: 0.0,
                            max_life: self.rng.range(0.14, 0.32),
                            color: [1.0, 0.92, 0.42],
                            size: self.rng.range(2.0, 5.5),
                        });
                    }
                }
            }
        }

        // Armor reduces what leaks through barrier.
        if remaining > 0.0 {
            let armor = self.inventory.level(ShardKind::Armor) as f32;
            remaining *= (1.0 - armor * ARMOR_DR_PER_LEVEL).max(0.10);
            self.player.hp -= remaining;
            self.damage_taken += remaining;
            self.damage_by_source[source.as_index()] += remaining;
            if self.player.hp <= 0.0 && self.death_cause.is_none() {
                self.death_cause = Some(source);
            }
            self.damage_flash = self.damage_flash.max(0.95);
            self.audio_event_bits |= AUDIO_PLAYER_HIT;
        }

        // Thorns: fire retaliatory beams.
        let thorns = self.inventory.level(ShardKind::Thorns);
        if thorns > 0 {
            self.fire_thorns(thorns);
        }
    }

    /// Fire retaliatory beams in random directions (Thorns shard).
    fn fire_thorns(&mut self, level: u8) {
        let beam_count = THORNS_BEAMS_PER_LEVEL as u32 * level as u32;
        let siphon_heal = if self
            .inventory
            .has_synergy(ShardKind::Siphon, ShardKind::Thorns)
        {
            SIPHON_HEAL_PER_HIT * self.inventory.level(ShardKind::Siphon) as f32
        } else {
            0.0
        };
        // Synergy: MARTYRDOM (Thorns+Cascade 3+) — thorns kills trigger cascade.
        let martyrdom = self
            .inventory
            .has_synergy(ShardKind::Thorns, ShardKind::Cascade);

        for _ in 0..beam_count {
            let a = self.rng.angle();
            let dir = Vec2::new(a.cos(), a.sin());
            let start = self.player.pos;
            let end = tangent_endpoint_on_globe(start, dir * THORNS_BEAM_REACH);

            for e in &mut self.enemies {
                if e.hp > 0.0
                    && capsule_circle_intersect_globe(
                        start,
                        end,
                        THORNS_BEAM_THICKNESS * 0.5,
                        e.pos,
                        e.radius,
                    )
                {
                    e.hp -= THORNS_BEAM_DAMAGE;
                    if siphon_heal > 0.0
                        && globe_distance(e.pos, self.player.pos) < BLOOD_PACT_RANGE
                    {
                        self.player.hp = (self.player.hp + siphon_heal).min(self.player.max_hp);
                    }
                }
            }
            if let Some((impact, shield_broken)) = self.damage_boss_with_beam(
                start,
                end,
                THORNS_BEAM_THICKNESS * 0.5,
                THORNS_BEAM_DAMAGE,
            ) {
                if siphon_heal > 0.0 {
                    self.player.hp = (self.player.hp + siphon_heal).min(self.player.max_hp);
                }
                if shield_broken {
                    self.fire_shield_break_burst(impact);
                }
            }

            self.beams.push(Beam {
                start,
                end,
                life: 0.0,
                max_life: THORNS_BEAM_LIFETIME,
                thickness: THORNS_BEAM_THICKNESS,
                color: [1.0, 0.3, 0.3],
                is_echo: false,
            });
        }

        // Martyrdom: kills during thorns trigger cascade from their position.
        if martyrdom {
            let cascade_level = self.inventory.level(ShardKind::Cascade);
            let chain_reaction = self
                .inventory
                .has_synergy(ShardKind::Split, ShardKind::Cascade);
            let fan_count = if chain_reaction { 3u32 } else { 1 };
            let color = if chain_reaction {
                [0.25, 1.0, 0.88]
            } else {
                [1.0, 0.5, 0.3]
            };
            let kills: Vec<Vec2> = self
                .enemies
                .iter()
                .filter(|e| e.hp <= 0.0)
                .map(|e| e.pos)
                .collect();
            for pos in kills {
                self.fire_cascade_beams(pos, cascade_level, fan_count, color);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frozen_swarm_shares_death_budgets_without_losing_rewards() {
        let mut g = Game::new(1280.0, 720.0, 42);
        g.inventory.unlock_evolution(EvolutionKind::Whiteout);
        g.inventory.upgrade(ShardKind::Cascade);
        g.fire_cascade_beams(Vec2::ZERO, 1, 1, [1.0; 3]);
        for _ in 0..200 {
            g.on_enemy_death(Vec2::ZERO, EnemyKind::Drone, 0, false, true, None, false, 0);
        }
        assert_eq!(g.kills_total, 200);
        assert_eq!(g.gems.len(), 200);
        assert_eq!(g.beams.len(), Game::DEATH_RAY_BUDGET);
        assert_eq!(g.particles.len(), Game::DEATH_PARTICLE_BUDGET);
        assert_eq!(g.frost_fields.len(), MAX_FROST_FIELDS);
    }
}
