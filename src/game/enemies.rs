//! Enemy stats, wave pacing & composition, spawning, minibosses, spatial separation,
//! target queries, and death particles.

use super::*;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(super) enum WaveShape {
    Steady,
    Surge,
    Swarm,
    Elite,
    Crescendo,
}

// Per-type enemy stats: (radius, hp, speed, contact_damage, color)
pub(super) fn enemy_stats(kind: EnemyKind, minute: f32) -> (f32, f32, f32, f32, [f32; 3]) {
    let overdrive = (minute - OVERDRIVE_START / 60.0).max(0.0);
    let hp_scale = (1.32_f32).powf(minute) * (1.0 + overdrive * overdrive * 0.015);
    let dmg_scale = 1.0 + minute * 0.10 + overdrive * 0.04;
    let spd_scale = 1.0 + minute * 0.035 + overdrive * 0.015;

    match kind {
        EnemyKind::Drone => (
            9.0,
            150.0 * hp_scale,
            100.0 * spd_scale,
            14.0 * dmg_scale,
            [1.00, 0.37, 0.48], // design: Grunt — hot pink-red
        ),
        EnemyKind::Brute => (
            22.0,
            1100.0 * hp_scale,
            52.0 * spd_scale,
            28.0 * dmg_scale,
            [1.00, 0.67, 0.33], // design: Bruiser — bright orange
        ),
        EnemyKind::Dasher => (
            7.0,
            110.0 * hp_scale,
            76.0 * spd_scale,
            20.0 * dmg_scale,
            [0.67, 0.40, 1.00], // design: Darter — bright violet
        ),
        EnemyKind::Splitter => (
            14.0,
            370.0 * hp_scale,
            82.0 * spd_scale,
            16.0 * dmg_scale,
            [0.40, 0.87, 1.00], // design: Tank — ice blue
        ),
        EnemyKind::Orbiter => (
            10.0,
            280.0 * hp_scale,
            124.0 * spd_scale,
            14.0 * dmg_scale,
            [0.95, 0.55, 0.15], // amber-orange (distinct from Brute)
        ),
        EnemyKind::Emitter => (
            11.0,
            230.0 * hp_scale,
            64.0 * spd_scale,
            10.0 * dmg_scale,
            [0.60, 0.35, 1.00], // bright purple (lighter than Dasher)
        ),
        EnemyKind::Pulsar => (
            PULSAR_IDLE_RADIUS,
            420.0 * hp_scale,
            46.0 * spd_scale,
            11.0 * dmg_scale,
            [0.97, 0.88, 0.22], // bright gold-yellow
        ),
        EnemyKind::Umbra => (
            8.0,
            190.0 * hp_scale,
            118.0 * spd_scale,
            20.0 * dmg_scale,
            [0.45, 0.15, 0.70], // dark violet (stealth)
        ),
        EnemyKind::Weaver => (
            10.5,
            290.0 * hp_scale,
            78.0 * spd_scale,
            16.0 * dmg_scale,
            [1.00, 0.36, 0.18], // blazing laser-tether coral-orange
        ),
        EnemyKind::Reflector => (
            15.5,
            640.0 * hp_scale,
            62.0 * spd_scale,
            22.0 * dmg_scale,
            [0.74, 0.94, 1.00], // chrome-mirror silver-cyan
        ),
        EnemyKind::Anchor => (
            14.0,
            520.0 * hp_scale,
            44.0 * spd_scale,
            14.0 * dmg_scale,
            [0.48, 0.32, 1.00], // deep gravity indigo
        ),
        EnemyKind::Stalker => (
            9.5,
            245.0 * hp_scale,
            112.0 * spd_scale,
            22.0 * dmg_scale,
            [0.92, 0.24, 0.92], // phase-blink neon magenta-violet
        ),
        EnemyKind::Carrier => (
            13.0,
            410.0 * hp_scale,
            138.0 * spd_scale,
            4.0 * dmg_scale,
            [1.00, 0.86, 0.24], // shimmering golden loot beetle
        ),
    }
}

impl Game {
    pub(super) fn rebuild_spatial_grid(&mut self) {
        let origin = self.player.pos;
        let enemies = &self.enemies;
        let frame = GlobeFrame::from_pos(origin);
        self.spatial
            .rebuild(enemies.len(), |i| frame.delta_to(enemies[i].pos));
        self.spatial_origin = origin;
        self.spatial_count = enemies.len();
        self.spatial_dirty = false;
    }

    pub(super) fn separate_enemies(&mut self, dt: f32) {
        let count = self.enemies.len();
        if count < 2 {
            return;
        }
        // Soft separation keeps swarms flowing organically instead of collapsing to 1 pixel.
        // Bounded neighborhood work even at the tip of a closing formation.
        let pushes = &mut self.swarms.pushes;
        pushes.clear();
        pushes.resize(count, Vec2::ZERO);
        for i in 0..count {
            let e = &self.enemies[i];
            if e.spawn_grace > 0.0 || e.state == EnemyState::Charging {
                continue;
            }
            let pi = self.spatial.local_pos(i);
            let ri = e.radius;
            let mut acc = Vec2::ZERO;
            self.spatial.visit_neighbors(i, 16, |j| {
                let pj = self.spatial.local_pos(j);
                let delta = pi - pj;
                let min_dist = (ri + self.enemies[j].radius) * 0.90;
                let dist_sq = delta.length_squared();
                if dist_sq < min_dist * min_dist {
                    let dir = if dist_sq > 1e-4 {
                        delta / dist_sq.sqrt()
                    } else if i > j {
                        Vec2::X
                    } else {
                        -Vec2::X
                    };
                    let overlap = (min_dist - dist_sq.sqrt()) / min_dist.max(1.0);
                    acc += dir * overlap;
                }
            });
            if acc.length_squared() > 1e-5 {
                let len = acc.length().min(1.5);
                pushes[i] = acc.normalize_or_zero() * (ENEMY_SEPARATION_SPEED * len * dt);
            }
        }
        let mut moved = false;
        for (i, &push) in pushes.iter().enumerate() {
            if push.length_squared() > 1e-6 {
                let e = &mut self.enemies[i];
                let local = parallel_transport_2d(self.player.pos, e.pos, push);
                if matches!(e.state, EnemyState::Formation { .. }) {
                    // Shed closing velocity on the collision normal. Retain
                    // tangential momentum so squads slide around heavy units.
                    let normal = local.normalize_or_zero();
                    let closing = normal.dot(e.charge_dir).min(0.0);
                    e.charge_dir -= normal * closing * (dt * 14.0).min(1.0);
                    move_on_globe_transport(&mut e.pos, &mut e.charge_dir, local);
                } else {
                    move_on_globe(&mut e.pos, local);
                }
                moved = true;
            }
        }
        if moved {
            self.spatial_dirty = true;
        }
    }

    pub(super) fn spawn_enemy_near_pos(&mut self, kind: EnemyKind, pos: Vec2) {
        let minute = self.time / 60.0;
        let (radius, hp, speed, contact_damage, color) = enemy_stats(kind, minute);
        self.enemies.push(Enemy {
            pos,
            radius,
            hp,
            spawn_hp: hp,
            speed: speed * self.rng.range(0.9, 1.1),
            kind,
            state: EnemyState::Drifting,
            state_timer: 0.0,
            charge_dir: Vec2::ZERO,
            color,
            contact_damage,
            slow_timer: 0.0,
            no_xp: false,
            spawn_grace: SPAWN_GRACE,
            mini_boss: None,
            prism_mark_timer: 0.0,
            link_id: 0,
            shield_broken_timer: 0.0,
        });
        self.spatial_dirty = true;
    }

    fn mini_boss_active_count(&self) -> usize {
        self.enemies
            .iter()
            .filter(|e| e.mini_boss.is_some())
            .count()
    }

    pub(super) fn update_rank_minibosses(&mut self, dt: f32, enemy_cap: usize) {
        if self.rank <= RANK_PRESSURE_START || self.boss.is_some() {
            return;
        }
        let active_cap = if self.rank >= 24 {
            MINI_BOSS_ACTIVE_CAP_LATE
        } else {
            1
        };
        if self.mini_boss_active_count() >= active_cap {
            return;
        }

        self.mini_boss_timer -= dt;
        if self.mini_boss_timer > 0.0 {
            return;
        }

        let interval = MINI_BOSS_BASE_INTERVAL
            - (MINI_BOSS_BASE_INTERVAL - MINI_BOSS_MIN_INTERVAL) * self.rank_pressure();
        self.mini_boss_timer = interval;

        if self.enemies.len() >= enemy_cap {
            return;
        }
        let Some(kind) = self.pick_rank_miniboss_kind() else {
            return;
        };
        self.spawn_rank_miniboss(kind);
    }

    fn pick_rank_miniboss_kind(&mut self) -> Option<MiniBossKind> {
        let rank_after_10 = self.rank.saturating_sub(RANK_PRESSURE_START);
        let pool = [
            (MiniBossKind::Bulwark, 5u32),
            (MiniBossKind::Riftcaller, 4),
            (
                MiniBossKind::MirrorWraith,
                if rank_after_10 >= 5 { 4 } else { 0 },
            ),
            (
                MiniBossKind::SplitCore,
                if rank_after_10 >= 10 { 3 } else { 0 },
            ),
        ];
        weighted_pick(&pool, &mut self.rng)
    }

    fn spawn_rank_miniboss(&mut self, kind: MiniBossKind) {
        let angle = self.rng.angle();
        let dir = Vec2::new(angle.cos(), angle.sin());
        let mut pos = self.player.pos;
        move_on_globe(&mut pos, dir * self.screen_size.length() * 0.46);
        self.spawn_miniboss_at(kind, pos);
    }

    fn spawn_miniboss_at(&mut self, mini_kind: MiniBossKind, pos: Vec2) {
        let rank_scale = 1.0 + self.rank.saturating_sub(RANK_PRESSURE_START) as f32 * 0.12;
        let pressure = self.rank_pressure();
        let (kind, radius, hp, speed, contact_damage, color) = match mini_kind {
            MiniBossKind::Bulwark => (
                EnemyKind::Brute,
                30.0,
                5200.0 * rank_scale,
                44.0 + pressure * 18.0,
                34.0,
                [1.0, 0.34, 0.18],
            ),
            MiniBossKind::Riftcaller => (
                EnemyKind::Emitter,
                18.0,
                3600.0 * rank_scale,
                62.0 + pressure * 20.0,
                18.0,
                [0.82, 0.22, 1.0],
            ),
            MiniBossKind::MirrorWraith => (
                EnemyKind::Umbra,
                15.0,
                3300.0 * rank_scale,
                122.0 + pressure * 26.0,
                26.0,
                [0.62, 0.22, 1.0],
            ),
            MiniBossKind::SplitCore => (
                EnemyKind::Splitter,
                21.0,
                4300.0 * rank_scale,
                78.0 + pressure * 22.0,
                24.0,
                [0.28, 1.0, 0.48],
            ),
        };

        self.shake_amount += 5.0;
        self.enemies.push(Enemy {
            pos,
            radius,
            hp,
            spawn_hp: hp,
            speed,
            kind,
            state: EnemyState::Drifting,
            state_timer: 0.0,
            charge_dir: Vec2::ZERO,
            color,
            contact_damage,
            slow_timer: 0.0,
            no_xp: true,
            spawn_grace: 0.6,
            mini_boss: Some(mini_kind),
            prism_mark_timer: 0.0,
            link_id: 0,
            shield_broken_timer: 0.0,
        });
        self.spatial_dirty = true;
    }

    pub(super) fn on_miniboss_death(&mut self, pos: Vec2, mini_boss: MiniBossKind) {
        let (color, particle_count) = match mini_boss {
            MiniBossKind::Bulwark => ([1.0, 0.46, 0.22], 28),
            MiniBossKind::Riftcaller => ([0.92, 0.35, 1.0], 24),
            MiniBossKind::MirrorWraith => ([0.65, 0.72, 1.0], 24),
            MiniBossKind::SplitCore => ([0.35, 1.0, 0.58], 26),
        };

        let reward_value = (MINI_BOSS_XP_BASE / 4) + self.rank / 10;
        self.drop_xp_burst(pos, 7, reward_value.max(4), 28.0);

        match mini_boss {
            MiniBossKind::Bulwark => {
                self.pulses.push(InterferencePulse {
                    pos,
                    life: 0.0,
                    max_life: 0.55,
                    max_radius: 240.0,
                    kind: PulseKind::Interference,
                    damage_multiplier: 1.25,
                });
            }
            MiniBossKind::Riftcaller => {
                self.spawn_boss_adds(pos, EnemyKind::Emitter, 3, 18.0);
            }
            MiniBossKind::MirrorWraith => {
                self.fire_cascade_beams(pos, 2, 5, [0.64, 0.72, 1.0]);
            }
            MiniBossKind::SplitCore => {
                for i in 0..6 {
                    let angle = i as f32 * std::f32::consts::TAU / 6.0;
                    let mut spawn_pos = pos;
                    move_on_globe(&mut spawn_pos, Vec2::new(angle.cos(), angle.sin()) * 24.0);
                    self.spawn_enemy_near_pos(EnemyKind::Dasher, spawn_pos);
                }
            }
        }

        self.shake_amount += 7.0;
        for _ in 0..particle_count {
            let a = self.rng.angle();
            self.particles.push(Particle {
                pos,
                vel: Vec2::new(a.cos(), a.sin()) * self.rng.range(70.0, 190.0),
                life: 0.0,
                max_life: self.rng.range(0.3, 0.8),
                color,
                size: self.rng.range(2.2, 5.8),
            });
        }
    }

    pub(super) fn rank_pressure(&self) -> f32 {
        let span = (RANK_PRESSURE_END - RANK_PRESSURE_START) as f32;
        let t = self.rank.saturating_sub(RANK_PRESSURE_START) as f32 / span;
        smoothstep01(t)
    }

    pub(super) fn max_spawns_per_frame(&self) -> u32 {
        let extra = (MAX_SPAWNS_PER_FRAME - BASE_SPAWNS_PER_FRAME) as f32 * self.rank_pressure();
        BASE_SPAWNS_PER_FRAME + extra.round() as u32
    }

    pub(super) fn enemy_cap_for_wave(&self) -> usize {
        if self.is_rush() {
            return 80 + 27 * self.wave as usize;
        }
        let overdrive_minutes = ((self.time - OVERDRIVE_START) / 60.0).max(0.0);
        let overdrive_bonus = (overdrive_minutes * 18.0) as usize;
        let wave_cap = (BASE_ENEMY_CAP + self.wave as usize * ENEMY_CAP_PER_WAVE + overdrive_bonus)
            .min(MAX_ENEMIES);
        let rank_cap = BASE_ENEMY_CAP
            + ((MAX_ENEMIES - BASE_ENEMY_CAP) as f32 * self.rank_pressure()) as usize;
        let post_wave5_multiplier =
            1.0 + self.wave.saturating_sub(5) as f32 * ENEMY_CAP_MULT_PER_WAVE_AFTER_5;
        let cap = (((wave_cap.max(rank_cap) as f32) * post_wave5_multiplier).round() as usize)
            .min(MAX_ENEMIES);
        // Opening on-ramp: small cap for the first waves; no effect from wave 3 on.
        if self.wave < 3 {
            cap.min(ONRAMP_CAP_BASE + self.wave as usize * ONRAMP_CAP_PER_WAVE)
        } else {
            cap
        }
    }

    pub(super) fn spawn_rate_for_wave(&self) -> f32 {
        let minute = self.time / 60.0;
        let overdrive_minutes = ((self.time - OVERDRIVE_START) / 60.0).max(0.0);
        let rank_pressure = self.rank_pressure();
        // Opening on-ramp: the first ~100 seconds ease from a trickle to full
        // pressure so a fresh run teaches movement before it tests it.
        // Identical to the steady-state formula once time >= ONRAMP_DURATION.
        let onramp = 1.0 + (ONRAMP_INTERVAL_BOOST - 1.0)
            * (1.0 - (self.time / ONRAMP_DURATION).clamp(0.0, 1.0));
        let base = (0.34 - self.wave as f32 * 0.018 - minute * 0.006) * onramp;
        let overdrive_mult = (1.0 - overdrive_minutes * 0.05).max(0.80);
        let rank_mult = 1.0 - rank_pressure * 0.45;
        let min_interval = (0.050 - overdrive_minutes * 0.004 - rank_pressure * 0.024).max(0.018);
        // Shape multiplier: Surge/Swarm spawn faster, Steady is normal.
        let shape_mult = match self.wave_shape() {
            WaveShape::Surge => 0.6,
            WaveShape::Swarm => 0.5,
            WaveShape::Crescendo => {
                // Accelerates within the wave.
                let t = self.wave_timer / if self.is_rush() { RUSH_WAVE } else { WAVE_DURATION };
                0.85 - t * 0.35
            }
            _ => 1.0,
        };
        if self.is_rush() {
            ((0.270 - self.wave as f32 * 0.013) * shape_mult).max(0.075)
        } else {
            (base * shape_mult * overdrive_mult * rank_mult).max(min_interval)
        }
    }

    pub(super) fn spawn_wave_enemy(&mut self) {
        let kind = self.pick_enemy_kind();
        let angle = self.rng.angle();
        self.spawn_enemy_at(kind, angle);
    }

    pub(super) fn spawn_enemy_at(&mut self, kind: EnemyKind, angle: f32) {
        let minute = self.time / 60.0;
        let (radius, hp, speed, contact_damage, color) = enemy_stats(kind, minute);
        let spawn_radius = if self.is_rush() {
            (self.screen_size.min_element() * 0.65).clamp(430.0, 565.0)
        } else {
            self.screen_size.length() * 0.55
        };
        let dir = Vec2::new(angle.cos(), angle.sin());
        let mut pos = self.player.pos;
        move_on_globe(&mut pos, dir * spawn_radius);
        let speed = speed * self.rng.range(0.85, 1.15);
        // Orbiters store orbit radius in charge_dir.x and spin direction in charge_dir.y.
        let charge_dir = if kind == EnemyKind::Orbiter {
            let spin = if self.rng.next_u32() % 2 == 0 {
                1.0
            } else {
                -1.0
            };
            Vec2::new(self.rng.range(150.0, 220.0), spin)
        } else {
            Vec2::ZERO
        };
        // Weaver spawns as a linked laser-tether pair separated by ~130 px!
        let link_id = if kind == EnemyKind::Weaver {
            let id = self.next_weaver_link_id;
            self.next_weaver_link_id = self.next_weaver_link_id.wrapping_add(1).max(1);
            id
        } else {
            0
        };
        self.enemies.push(Enemy {
            pos,
            radius,
            hp,
            spawn_hp: hp,
            speed,
            kind,
            state: EnemyState::Drifting,
            state_timer: 0.0,
            charge_dir,
            color,
            contact_damage,
            slow_timer: 0.0,
            no_xp: false,
            spawn_grace: SPAWN_GRACE,
            mini_boss: None,
            prism_mark_timer: 0.0,
            link_id,
            shield_broken_timer: 0.0,
        });
        if kind == EnemyKind::Weaver {
            let perp = Vec2::new(-dir.y, dir.x);
            let partner_pos = tangent_endpoint_on_globe(pos, perp * 128.0);
            self.enemies.push(Enemy {
                pos: partner_pos,
                radius,
                hp,
                spawn_hp: hp,
                speed,
                kind,
                state: EnemyState::Drifting,
                state_timer: 0.5,
                charge_dir: Vec2::ZERO,
                color,
                contact_damage,
                slow_timer: 0.0,
                no_xp: false,
                spawn_grace: SPAWN_GRACE,
                mini_boss: None,
                prism_mark_timer: 0.0,
                link_id,
                shield_broken_timer: 0.0,
            });
        }
        self.spatial_dirty = true;
    }

    pub(super) fn maybe_fire_wave_event(&mut self) {
        if self.wave_event_fired {
            return;
        }
        self.wave_event_fired = true;
        match self.wave {
            12 => {
                // Siege: 4 Emitters from cardinal directions + 2 flanking Brutes.
                for i in 0..4 {
                    let angle = i as f32 * std::f32::consts::TAU / 4.0;
                    self.spawn_enemy_at(EnemyKind::Emitter, angle);
                }
                let a = self.rng.angle();
                self.spawn_enemy_at(EnemyKind::Brute, a);
                self.spawn_enemy_at(EnemyKind::Brute, a + std::f32::consts::PI);
            }
            15 => {
                // Veil: 5 Umbras phase in from random angles simultaneously.
                for _ in 0..5 {
                    let angle = self.rng.angle();
                    self.spawn_enemy_at(EnemyKind::Umbra, angle);
                }
            }
            18 => {
                // Cluster: 4 Splitters in two tight pairs (each splits into 3 on death).
                let base = self.rng.angle();
                for i in 0..4 {
                    let spread = (i as f32 - 1.5) * 0.2;
                    self.spawn_enemy_at(EnemyKind::Splitter, base + spread);
                }
            }
            21 => {
                // Iron Ring: 4 Brutes from cardinal directions + 2 Pulsars.
                for i in 0..4 {
                    let angle = i as f32 * std::f32::consts::TAU / 4.0;
                    self.spawn_enemy_at(EnemyKind::Brute, angle);
                }
                let a = self.rng.angle();
                self.spawn_enemy_at(EnemyKind::Pulsar, a);
                self.spawn_enemy_at(EnemyKind::Pulsar, a + std::f32::consts::PI);
            }
            24 => {
                // Orbit Cage: 6 Orbiters from evenly distributed angles.
                for i in 0..6 {
                    let angle = i as f32 * std::f32::consts::TAU / 6.0;
                    self.spawn_enemy_at(EnemyKind::Orbiter, angle);
                }
            }
            27 => {
                // Final Storm: Umbra vanguard + Dasher flanks + Splitter cluster.
                for i in 0..3 {
                    let angle = i as f32 * std::f32::consts::TAU / 3.0;
                    self.spawn_enemy_at(EnemyKind::Umbra, angle);
                    self.spawn_enemy_at(EnemyKind::Dasher, angle + 0.4);
                }
                let base = self.rng.angle();
                for i in 0..3 {
                    self.spawn_enemy_at(EnemyKind::Splitter, base + i as f32 * 0.3);
                }
            }
            _ => {}
        }
    }

    fn pick_enemy_kind(&mut self) -> EnemyKind {
        // Reveal the full roster in three minutes without multiplying enemy stats.
        let minute = self.time / if self.is_rush() { 15.0 } else { 60.0 };

        // Threat cocktail: guaranteed compositions for key waves.
        match (self.wave, self.wave_shape()) {
            (6, _) => {
                // Orbiter + Dasher mix.
                return if self.rng.next_u32() % 2 == 0 {
                    EnemyKind::Orbiter
                } else {
                    EnemyKind::Dasher
                };
            }
            (9, _) => {
                // Splitter swarm.
                if self.rng.next_u32() % 3 != 0 {
                    return EnemyKind::Splitter;
                }
            }
            _ => {}
        }

        // Rare Golden Prism Carrier loot beetle (~1.2% chance from wave 2+, max 1 active).
        if self.wave >= 2
            && self.rng.next_u32() % 85 == 0
            && !self.enemies.iter().any(|e| e.kind == EnemyKind::Carrier)
        {
            return EnemyKind::Carrier;
        }
        // Tactical specialist injection starting from wave 2+: Weaver, Reflector, Anchor, Stalker!
        if self.wave >= 2 && self.rng.next_u32() % 7 == 0 {
            let pool = [
                (EnemyKind::Weaver, 4u32),
                (EnemyKind::Reflector, if self.wave >= 3 { 4 } else { 1 }),
                (EnemyKind::Anchor, if self.wave >= 4 { 3 } else { 0 }),
                (EnemyKind::Stalker, if self.wave >= 5 { 4 } else { 0 }),
            ];
            if let Some(k) = weighted_pick(&pool, &mut self.rng) {
                return k;
            }
        }

        if self.wave >= 20 && self.rng.next_u32() % 4 == 0 {
            let pool = [
                (EnemyKind::Brute, 3u32),
                (EnemyKind::Dasher, 4),
                (EnemyKind::Splitter, 4),
                (EnemyKind::Orbiter, 3),
                (EnemyKind::Emitter, 4),
                (EnemyKind::Pulsar, 3),
                (EnemyKind::Umbra, 3),
                (EnemyKind::Weaver, 3),
                (EnemyKind::Reflector, 3),
                (EnemyKind::Anchor, 2),
                (EnemyKind::Stalker, 3),
            ];
            if let Some(kind) = weighted_pick(&pool, &mut self.rng) {
                return kind;
            }
        }

        let rank_after_10 = self.rank.saturating_sub(RANK_PRESSURE_START);
        if rank_after_10 > 0 {
            let diversity_chance = (22 + rank_after_10 * 3).min(78);
            if self.rng.next_u32() % 100 < diversity_chance {
                let pool = [
                    (EnemyKind::Drone, 3u32),
                    (EnemyKind::Brute, 4 + rank_after_10.min(8)),
                    (EnemyKind::Dasher, 5 + rank_after_10.min(10)),
                    (EnemyKind::Splitter, 4 + rank_after_10.min(8)),
                    (EnemyKind::Orbiter, 4 + rank_after_10.min(8)),
                    (EnemyKind::Emitter, 4 + rank_after_10.min(10)),
                    (EnemyKind::Pulsar, 3 + rank_after_10.min(8)),
                    (EnemyKind::Umbra, 2 + rank_after_10.min(8)),
                ];
                if let Some(kind) = weighted_pick(&pool, &mut self.rng) {
                    return kind;
                }
            }
        }

        // Wave shape overrides.
        match self.wave_shape() {
            WaveShape::Elite => {
                let pool = [
                    (EnemyKind::Brute, 5u32),
                    (EnemyKind::Splitter, 3),
                    (EnemyKind::Emitter, 2),
                    (EnemyKind::Pulsar, if self.wave >= 12 { 2 } else { 0 }),
                    (EnemyKind::Umbra, if self.wave >= 18 { 2 } else { 0 }),
                ];
                return weighted_pick(&pool, &mut self.rng).unwrap_or(EnemyKind::Brute);
            }
            WaveShape::Crescendo if self.wave >= 14 => {
                // Late crescendos mix ranged pressure into the density spike.
                return match self.rng.next_u32() % 4 {
                    0 => EnemyKind::Emitter,
                    1 => EnemyKind::Orbiter,
                    2 => EnemyKind::Pulsar,
                    _ if self.wave >= 18 => EnemyKind::Umbra,
                    _ => EnemyKind::Emitter,
                };
            }
            WaveShape::Swarm => {
                // Lots of drones + dashers.
                if self.wave >= 17 && self.rng.next_u32() % 5 == 0 {
                    return EnemyKind::Splitter;
                }
                return if self.rng.next_u32() % 3 == 0 {
                    EnemyKind::Dasher
                } else {
                    EnemyKind::Drone
                };
            }
            _ => {}
        }

        // Normal weighted pool.
        let mut pool: Vec<(EnemyKind, u32)> = vec![(EnemyKind::Drone, 10)];
        if minute >= 0.5 {
            pool.push((EnemyKind::Brute, 3)); // earlier unlock (was 1.5 min)
        }
        if minute >= 2.0 {
            pool.push((EnemyKind::Dasher, 4));
        }
        if minute >= 3.0 {
            pool.push((EnemyKind::Splitter, 3));
        }
        if minute >= 4.0 {
            pool.push((EnemyKind::Orbiter, 3));
        }
        if minute >= 5.0 {
            pool.push((EnemyKind::Emitter, 3));
            pool[0].1 = 6;
        }
        if minute >= 6.5 {
            pool.push((EnemyKind::Pulsar, 2));
        }
        if minute >= 8.0 {
            pool[0].1 = 4;
            pool.push((EnemyKind::Brute, 2));
            pool.push((EnemyKind::Dasher, 3));
            pool.push((EnemyKind::Splitter, 2));
            pool.push((EnemyKind::Orbiter, 2));
            pool.push((EnemyKind::Emitter, 2));
            pool.push((EnemyKind::Pulsar, 2));
        }
        if minute >= 9.5 {
            pool.push((EnemyKind::Umbra, 2));
        }
        if minute >= 10.0 {
            pool[0].1 = 3;
            pool.push((EnemyKind::Dasher, 4));
            pool.push((EnemyKind::Splitter, 3));
            pool.push((EnemyKind::Orbiter, 3));
            pool.push((EnemyKind::Emitter, 4));
            pool.push((EnemyKind::Pulsar, 3));
            pool.push((EnemyKind::Umbra, 3));
        }

        weighted_pick(&pool, &mut self.rng).unwrap_or(EnemyKind::Drone)
    }

    pub(super) fn find_nearest_enemy_pos_from(&self, origin: Vec2) -> Option<Vec2> {
        let nearest_enemy = self
            .enemies
            .iter()
            .filter(|e| e.hp > 0.0)
            .map(|e| {
                let delta = nearest_globe_delta(origin, e.pos);
                (origin + delta, delta.length_squared())
            })
            .min_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
            .map(|(p, d)| (p, d));

        let nearest_boss = self.boss.as_ref().and_then(|b| {
            if b.state != BossState::Active || b.hp <= 0.0 {
                return None;
            }
            match b.kind {
                BossKind::Hydra => (0..3usize)
                    .filter(|&i| b.lobe_hp[i] > 0.0)
                    .map(|i| {
                        let lp = Game::hydra_lobe_pos(b, i);
                        let delta = nearest_globe_delta(origin, lp);
                        (origin + delta, delta.length_squared())
                    })
                    .min_by(|a, c| a.1.partial_cmp(&c.1).unwrap_or(std::cmp::Ordering::Equal)),
                _ => {
                    let delta = nearest_globe_delta(origin, b.pos);
                    Some((origin + delta, delta.length_squared()))
                }
            }
        });

        match (nearest_enemy, nearest_boss) {
            (Some(enemy), Some(boss)) => {
                if boss.1 < enemy.1 {
                    Some(boss.0)
                } else {
                    Some(enemy.0)
                }
            }
            (Some(enemy), None) => Some(enemy.0),
            (None, Some(boss)) => Some(boss.0),
            (None, None) => None,
        }
    }

    pub(super) fn find_secondary_target(&self) -> Option<Vec2> {
        let mut by_dist: Vec<(Vec2, f32)> = self
            .enemies
            .iter()
            .filter(|e| e.hp > 0.0)
            .map(|e| {
                let delta = nearest_globe_delta(self.player.pos, e.pos);
                (self.player.pos + delta, delta.length_squared())
            })
            .collect();
        by_dist.sort_unstable_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
        by_dist.get(1).map(|(p, _)| *p)
    }

    pub(super) fn wave_shape(&self) -> WaveShape {
        // The first cycle is all Steady: the opening teaches movement before
        // the Surge/Swarm/Elite/Crescendo rotation begins at wave 5. Wave 5
        // maps to Steady in the modulo cycle, so shapes for wave >= 5 are
        // exactly what they were without this gate.
        if self.wave < 5 {
            return WaveShape::Steady;
        }
        match self.wave % 5 {
            0 => WaveShape::Steady,
            1 => WaveShape::Surge,
            2 => WaveShape::Swarm,
            3 => WaveShape::Elite,
            4 => WaveShape::Crescendo,
            _ => WaveShape::Steady,
        }
    }

    pub(super) fn breather_for_shape(&self, shape: WaveShape) -> f32 {
        match shape {
            WaveShape::Surge | WaveShape::Swarm => 3.5,
            _ => 2.0,
        }
    }

    pub(super) fn spawn_death_particles(&mut self, pos: Vec2, kind: EnemyKind) {
        // A screen-wide discharge should not leave thousands of particles
        // competing with the next wave for visibility and CPU time.
        if self.particles.len() >= Self::DEATH_PARTICLE_BUDGET {
            return;
        }
        let (_, _, _, _, color) = enemy_stats(kind, self.time / 60.0);
        let count = match kind {
            EnemyKind::Brute => 18,
            EnemyKind::Splitter => 14,
            EnemyKind::Emitter => 12,
            EnemyKind::Pulsar => 20,
            EnemyKind::Umbra => 16,
            _ => PARTICLE_COUNT_PER_DEATH,
        };
        let count = if self.particles.len() > 200 { count.min(3) } else { count };
        for _ in 0..count.min(Self::DEATH_PARTICLE_BUDGET - self.particles.len()) {
            let angle = self.rng.angle();
            let speed = self.rng.range(120.0, 280.0);
            self.particles.push(Particle {
                pos,
                vel: Vec2::new(angle.cos(), angle.sin()) * speed,
                life: 0.0,
                max_life: self.rng.range(0.45, 0.85),
                color,
                size: self.rng.range(1.5, 3.0),
            });
        }
    }
}
