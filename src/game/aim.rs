//! FPS Aim-Trainer ("Prism Focus"), Ghost Sniper Phantom duels, Precision Lance,
//! Resonance Surge power-ups, and Dead-Eye Overdrive.

use super::*;

// Keep the target, not just its center, inside the aimable area.
const GHOST_MARGIN: f32 = 38.0;

enum BossShot {
    Interrupt,
    Critical,
}

impl Game {
    pub(super) fn update_aim_trainer(&mut self, dt: f32, raw_dt: f32, deadeye_was_active: bool) {
        let clicked = self.aim_clicked;
        self.aim_clicked = false;
        self.aim_tracking_active = false;
        self.aim_track_progress = 0.0;
        self.aim_hovering_target = false;

        // Resolve queued Echo shard delayed precision sniper strikes!
        let now = self.time;
        let mut echo_idx = 0;
        while echo_idx < self.pending_sniper_echoes.len() {
            if self.pending_sniper_echoes[echo_idx].0 <= now {
                let (_, pos, mult) = self.pending_sniper_echoes.swap_remove(echo_idx);
                self.fire_precision_lance(pos, [1.0, 0.62, 0.36], mult, false);
            } else {
                echo_idx += 1;
            }
        }

        if !self.aim_active {
            return;
        }

        if self.aim_fire_cooldown > 0.0 {
            self.aim_fire_cooldown = (self.aim_fire_cooldown - raw_dt).max(0.0);
        }

        let aim_tangent = unproject_globe_offset(self.aim_screen_offset);
        let aim_world = self.player_frame.endpoint(aim_tangent);
        let tier = self.aim_tier.clamp(1, 10) as f32;
        let lens_lvl = self.inventory.level(ShardKind::Lens) as f32;
        let frost_lvl = self.inventory.level(ShardKind::Frost) as f32;
        // Lens shard expands target hitboxes generously (+6%/lvl)!
        let hitbox_mult = 1.28 + lens_lvl * 0.06;

        // 0. PRISMATIC DEAD-EYE OVERDRIVE: sweep cursor to paint up to 6 golden orbital locks!
        if deadeye_was_active {
            let mut candidate: Option<Vec2> = None;
            // Prioritize Ghost Snipers, then Boss, then nearest enemy under cursor!
            for t in &self.aim_targets {
                if globe_distance(aim_world, t.pos) <= t.radius * 1.9 {
                    candidate = Some(t.pos);
                    break;
                }
            }
            if candidate.is_none() {
                if let Some(boss) = &self.boss {
                    if boss.state == BossState::Active
                        && !self.boss_core_locked()
                        && globe_distance(aim_world, boss.pos) <= boss.radius + 42.0
                    {
                        candidate = Some(boss.pos);
                    }
                }
            }
            if candidate.is_none() {
                self.ensure_spatial_grid();
                let local_aim = nearest_globe_delta(self.player.pos, aim_world);
                let mut best: Option<(Vec2, f32)> = None;
                self.spatial.query_circle(local_aim, 48.0, |idx| {
                    if idx < self.enemies.len() && self.enemies[idx].hp > 0.0 {
                        let d = globe_distance(aim_world, self.enemies[idx].pos);
                        if d <= self.enemies[idx].radius + 26.0
                            && best.map_or(true, |(_, bd)| d < bd)
                        {
                            best = Some((self.enemies[idx].pos, d));
                        }
                    }
                });
                candidate = best.map(|(p, _)| p);
            }
            if clicked && candidate.is_none() {
                candidate = Some(aim_world);
            }
            if let Some(lock_pos) = candidate {
                let far_enough = self
                    .deadeye_locks
                    .iter()
                    .all(|&p| globe_distance(p, lock_pos) > 26.0);
                if far_enough && self.deadeye_locks.len() < DEADEYE_MAX_LOCKS {
                    self.deadeye_locks.push(lock_pos);
                    self.audio_event_bits |= AUDIO_AIM_HIT;
                }
            }
            // Execute orbital rail volley when Dead-Eye timer finishes or all 6 locks are painted!
            if self.deadeye_timer <= 0.0 || self.deadeye_locks.len() >= DEADEYE_MAX_LOCKS {
                self.deadeye_timer = 0.0;
                self.execute_deadeye_volley();
            }
            return;
        }

        // 1. Spawn next Pink Ghost Sniper Phantom duel when none active.
        if self.aim_targets.is_empty() {
            self.active_ghost_id = -1;
            self.active_ghost_golden = false;
            self.aim_drill_cooldown -= dt;
            if self.aim_drill_cooldown <= 0.0 && !self.is_blitz() {
                self.spawn_next_aim_drill();
            }
        }

        // 2. Update active Ghost Sniper Phantoms (lock-on warning + hostile firing if ignored!).
        let frost_time_scale = if frost_lvl > 0.0 { 0.78 } else { 1.0 };
        let frost_strafe_scale = (1.0 - frost_lvl * 0.06).max(0.58);
        let max_orbit = (self.screen_size.min_element() * 0.5 - GHOST_MARGIN).max(1.0);
        let mut fired_ghosts: Vec<(Vec2, AimDrillKind, bool)> = Vec::new();
        for t in &mut self.aim_targets {
            t.life += dt * frost_time_scale;
            if t.kind == AimDrillKind::Track {
                t.strafe_phase += dt * (1.25 + tier * 0.20) * frost_strafe_scale;
                let angular_speed = (0.76 + tier * 0.13)
                    * frost_strafe_scale
                    * (0.65 + 0.55 * t.strafe_phase.sin().abs())
                    * t.strafe_sign;
                if (t.strafe_phase * 0.72).sin() > 0.96 {
                    t.strafe_sign = -t.strafe_sign;
                }
                t.orbit_angle += angular_speed * dt;
                let r_mod = (t.orbit_radius + (t.strafe_phase * 1.4).cos() * (22.0 + tier * 3.2))
                    .min(max_orbit);
                let offset = Vec2::new(t.orbit_angle.cos(), t.orbit_angle.sin()) * r_mod;
                t.pos = self.player_frame.endpoint(offset);
            }
            // Sniper lock warning ping when < 30% lock time remains!
            if !t.warned && t.life >= t.max_life * 0.70 {
                t.warned = true;
                self.audio_event_bits |= AUDIO_GHOST_LOCK;
            }
            if t.life >= t.max_life {
                fired_ghosts.push((t.pos, t.kind, t.golden));
            }
        }

        // Hostile Ghost Sniper fires back if the player failed to counter-snipe in time!
        if !fired_ghosts.is_empty() {
            self.aim_targets.clear();
            self.aim_last_hit_pos = None;
            self.active_ghost_id = -1;
            self.active_ghost_golden = false;
            self.aim_drill_cooldown = if self.is_rush() { 8.0 } else { 2.0 };
            self.aim_combo = 0;
            self.aim_tier_progress -= 1;
            if self.aim_tier_progress <= -2 && self.aim_tier > 1 {
                self.aim_tier -= 1;
                self.aim_tier_progress = 0;
            }
            self.audio_event_bits |= AUDIO_GHOST_SHOT;
            for (gpos, kind, golden) in fired_ghosts {
                let to_p = nearest_globe_delta(gpos, self.player.pos).normalize_or_zero();
                let rail_end = tangent_endpoint_on_globe(gpos, to_p * 540.0);
                self.beams.push(Beam {
                    start: gpos,
                    end: rail_end,
                    life: 0.0,
                    max_life: 0.28,
                    thickness: if golden { 6.5 } else { 5.2 },
                    color: [1.0, 0.20, 0.68],
                    is_echo: false,
                });
                // Sniper shot hits unless player dashed / airborne / i-framed!
                let sniper_dmg = match kind {
                    AimDrillKind::Flick => 18.0 + tier * 1.2,
                    AimDrillKind::Track => 15.0 + tier * 1.0,
                    AimDrillKind::Micro => 11.0 + tier * 0.8,
                };
                if self.player.iframe_timer <= 0.0
                    && self.player.altitude < 0.14
                    && capsule_circle_intersect_globe(
                        gpos,
                        rail_end,
                        8.0,
                        self.player.pos,
                        self.player.radius,
                    )
                {
                    self.apply_damage_to_player(sniper_dmg, DamageSource::Projectile);
                    self.player.iframe_timer = IFRAME_DURATION;
                    self.ghost_snipes_taken += 1;
                    self.shake_amount = (self.shake_amount + 6.0).min(14.0);
                }
                // Spawn a fast trailing pink bolt on Track/Micro escape for extra duel tension.
                if kind != AimDrillKind::Flick {
                    self.projectiles.push(Projectile {
                        pos: gpos,
                        vel: to_p * (PROJ_SPEED * 1.35),
                        life: 0.0,
                        damage: sniper_dmg * 0.7,
                        radius: PROJ_RADIUS * 1.15,
                    });
                }
            }
        }

        // Check hover state (Ghost Phantoms, Boss Weakpoints, Lunar Prisms, Lattice Relays, Enemies).
        for t in &self.aim_targets {
            if globe_distance(aim_world, t.pos) <= t.radius * hitbox_mult {
                self.aim_hovering_target = true;
                break;
            }
        }
        if !self.aim_hovering_target {
            if let Some(boss) = &self.boss {
                if boss.state == BossState::Active {
                    if (self.optical_stacks >= 3 || matches!(boss.kind, BossKind::Sentinel | BossKind::VoidPrism))
                        && !self.boss_core_locked()
                        && boss.weakpoint_cooldown <= 0.0
                        && globe_distance(aim_world, Self::boss_weakpoint_pos(boss)) <= 24.0 * (hitbox_mult / 1.28)
                    {
                        self.aim_hovering_target = true;
                    } else if boss.kind == BossKind::PrismLattice {
                        let count = Self::lattice_spoke_count(boss);
                        for i in 0..count {
                            if boss.spoke_disabled[i] <= 0.0
                                && globe_distance(aim_world, Self::lattice_relay_pos(boss, i)) <= 24.0
                            {
                                self.aim_hovering_target = true;
                                break;
                            }
                        }
                    } else if boss.kind == BossKind::ChronoEclipse && boss.phase == 1 {
                        for &(lp, alive) in &boss.lunar_prisms {
                            if alive && globe_distance(aim_world, lp) <= 26.0 {
                                self.aim_hovering_target = true;
                                break;
                            }
                        }
                    }
                }
            }
        }
        if !self.aim_hovering_target {
            self.ensure_spatial_grid();
            let local_aim = nearest_globe_delta(self.player.pos, aim_world);
            self.spatial.query_circle(local_aim, 28.0, |idx| {
                if idx < self.enemies.len()
                    && self.enemies[idx].hp > 0.0
                    && globe_distance(aim_world, self.enemies[idx].pos)
                        <= self.enemies[idx].radius + 14.0
                {
                    self.aim_hovering_target = true;
                }
            });
        }

        // 3. Smooth Tracking Ghost Hunter (hold LMB / RT on its orbital shield core).
        let mut track_completed: Option<(Vec2, bool)> = None;
        for t in &mut self.aim_targets {
            if t.kind != AimDrillKind::Track {
                continue;
            }
            let dist = globe_distance(aim_world, t.pos);
            let on_target = self.aim_held && dist <= t.radius * (hitbox_mult + 0.08);
            if on_target {
                let charge_time = (1.35 - tier * 0.032).max(0.88);
                t.progress = (t.progress + dt / charge_time).min(1.0);
                // Tracking breaks the Ghost's lock-on progress steadily!
                t.life = (t.life - dt * 0.72).max(0.0);
                self.aim_tracking_active = true;
                self.aim_track_progress = t.progress;

                self.beams.push(Beam {
                    start: self.player.pos,
                    end: t.pos,
                    life: 0.0,
                    max_life: 0.06,
                    thickness: 2.8 + t.progress * 3.4 + lens_lvl * 0.35,
                    color: [1.0, 0.42 + t.progress * 0.55, 0.88],
                    is_echo: false,
                });

                if t.progress >= 1.0 {
                    track_completed = Some((t.pos, t.golden));
                }
            } else if t.progress > 0.0 {
                t.progress = (t.progress - dt * 0.40).max(0.0);
            }
        }

        // Continuous burn around Track Hunter while locked — immediately charges Resonance Surge!
        if self.aim_tracking_active {
            self.add_surge_energy(dt * 1.15, SURGE_HOLD_HIT);
            if let Some(orb_pos) = self.aim_targets.first().map(|t| t.pos) {
                let burn_dps = (135.0 + self.rank as f32 * 22.0 + tier * 26.0)
                    * self.build_power_scale()
                    * self.global_damage_mult()
                    * dt;
                self.damage_area(orb_pos, 96.0 + lens_lvl * 10.0, burn_dps, 0.0, 0.0, 1.8);
            }
        }

        if let Some((pos, golden)) = track_completed {
            self.aim_targets.clear();
            self.aim_hits += 1;
            self.aim_shots += 1;
            self.aim_combo += 1;
            self.peak_aim_combo = self.peak_aim_combo.max(self.aim_combo);
            self.on_aim_drill_completed(AimDrillKind::Track, pos, golden);
            return;
        }

        // 4. Precision Click / Counter-Snipe Shot (LMB / RT rising edge).
        if clicked && self.aim_fire_cooldown <= 0.0 {
            // 4a. Check Ghost Sniper Phantom hit first!
            let mut hit_idx: Option<usize> = None;
            let mut best_d = f32::MAX;
            for (i, t) in self.aim_targets.iter().enumerate() {
                if t.kind == AimDrillKind::Track {
                    continue;
                }
                let d = globe_distance(aim_world, t.pos);
                if d <= t.radius * hitbox_mult && d < best_d {
                    best_d = d;
                    hit_idx = Some(i);
                }
            }

            if let Some(idx) = hit_idx {
                self.aim_shots += 1;
                self.aim_hits += 1;
                self.aim_combo += 1;
                self.peak_aim_combo = self.peak_aim_combo.max(self.aim_combo);
                self.aim_fire_cooldown = 0.055;
                self.audio_event_bits |= AUDIO_AIM_HIT;
                self.add_overdrive_charge(0.11);

                let hit = self.aim_targets.remove(idx);
                self.aim_last_hit_pos = Some(hit.pos);
                // Immediately ignite/escalate Resonance Surge Power-Up & trigger equipped shard procs!
                self.add_surge_energy(if hit.golden { 0.90 } else { 0.65 }, SURGE_HOLD_HIT);
                let lance_col = if hit.golden {
                    [1.0, 0.90, 0.30]
                } else {
                    [1.0, 0.42, 0.86]
                };
                self.fire_precision_lance(hit.pos, lance_col, 1.35, true);
                self.apply_aim_ability_procs(hit.pos, false);

                // PhaseStep / 12-stack Phase Refund cuts Dash cooldown immediately on Ghost counter-snipe!
                let phase_lvl = self.inventory.level(ShardKind::PhaseStep) as f32;
                if phase_lvl > 0.0 || self.optical_stacks >= 12 {
                    let refund = (0.45 + phase_lvl * 0.12
                        + if self.optical_stacks >= 12 { 0.25 } else { 0.0 })
                    .min(1.0);
                    self.player.dash_cooldown =
                        (self.player.dash_cooldown - self.dash_cooldown_duration() * refund).max(0.0);
                }

                match hit.kind {
                    AimDrillKind::Flick => {
                        if hit.step < hit.total {
                            self.spawn_flick_step(hit.pos, hit.step + 1, hit.total, hit.ghost_id, hit.golden);
                        } else {
                            self.on_aim_drill_completed(AimDrillKind::Flick, hit.pos, hit.golden);
                        }
                    }
                    AimDrillKind::Micro => {
                        if self.aim_targets.is_empty() {
                            self.on_aim_drill_completed(AimDrillKind::Micro, hit.pos, hit.golden);
                        }
                    }
                    AimDrillKind::Track => {}
                }
                return;
            }

            // 4b. Check interactive Boss Weakpoint / Lattice Relay / Mirror Sovereign Counter / Lunar Prism clicks!
            if let Some(shot) = self.try_snipe_boss_mechanic(aim_world, hitbox_mult) {
                self.aim_fire_cooldown = 0.07;
                if matches!(shot, BossShot::Interrupt) {
                    return;
                }
                self.aim_shots += 1;
                self.aim_hits += 1;
                self.aim_combo += 1;
                self.peak_aim_combo = self.peak_aim_combo.max(self.aim_combo);
                self.audio_event_bits |= AUDIO_WEAKPOINT_CRIT;
                self.add_overdrive_charge(0.18);
                self.add_surge_energy(1.15, SURGE_HOLD_COMPLETE);
                self.apply_aim_ability_procs(aim_world, false);
                return;
            }

            // If clicking a Track Hunter to start holding, don't penalize!
            let clicking_track = self.aim_targets.iter().any(|t| {
                t.kind == AimDrillKind::Track && globe_distance(aim_world, t.pos) <= t.radius * (hitbox_mult + 0.08)
            });
            if clicking_track {
                return;
            }

            // 4c. Direct Precision Sniper Lance at cursor (rewards direct enemy/carrier/reflector flicking!).
            self.aim_shots += 1;
            let hit_enemy = self.fire_precision_lance(aim_world, [0.55, 0.96, 1.0], 1.0, true);
            if hit_enemy {
                self.aim_hits += 1;
                self.aim_combo += 1;
                self.peak_aim_combo = self.peak_aim_combo.max(self.aim_combo);
                self.aim_fire_cooldown = 0.085;
                self.audio_event_bits |= AUDIO_AIM_HIT;
                self.add_overdrive_charge(0.08);
                self.add_surge_energy(0.38, SURGE_HOLD_HIT);
                self.apply_aim_ability_procs(aim_world, false);
            } else {
                // Miss resets active Focus streak (NEVER removes permanent Optical Precision stacks or Surge!).
                self.aim_combo = 0;
                self.aim_fire_cooldown = 0.20;
                self.audio_event_bits |= AUDIO_AIM_MISS;
            }
        }
    }

    /// Fuels the active Resonance Surge Power-Up immediately as the player engages aim targets.
    pub(super) fn add_surge_energy(&mut self, base_amount: f32, hold_sec: f32) {
        let prev_tier = self.surge_tier();
        let luck_bonus = 1.0 + self.inventory.level(ShardKind::Luck) as f32 * 0.05;
        let core_bonus = if self.prism_core == PrismCore::ResonanceConduit {
            1.20
        } else {
            1.0
        };
        self.surge_energy =
            (self.surge_energy + base_amount * luck_bonus * core_bonus).min(SURGE_MAX_ENERGY);
        self.surge_hold_timer = self.surge_hold_timer.max(hold_sec);
        let new_tier = self.surge_tier();
        if new_tier > self.surge_peak_tier {
            self.surge_peak_tier = new_tier;
        }
        if new_tier > prev_tier {
            self.audio_event_bits |= AUDIO_SURGE_TIER_UP;
            self.screen_flash = self.screen_flash.max(0.18 + new_tier as f32 * 0.08);
            for i in 0..(8 + new_tier * 3) {
                let a = (i as f32) * std::f32::consts::TAU / (8 + new_tier * 3) as f32;
                let col = match new_tier {
                    1 => [0.42, 0.96, 1.0],
                    2 => [0.80, 0.56, 1.0],
                    3 => [1.0, 0.86, 0.32],
                    _ => [1.0, 0.52, 0.92],
                };
                self.particles.push(Particle {
                    pos: self.player.pos,
                    vel: Vec2::new(a.cos(), a.sin()) * self.rng.range(90.0, 210.0),
                    life: 0.0,
                    max_life: 0.34,
                    color: col,
                    size: 2.8 + new_tier as f32 * 0.45,
                });
            }
        }
    }

    /// Scales every aim-trainer engagement with ALL selected shards & evolutions so engaging
    /// the aim trainer fires tangible build-wide power-ups from Rank 1 through Rank 50+!
    fn apply_aim_ability_procs(&mut self, pos: Vec2, is_completion: bool) {
        let surge_tier = self.surge_tier();
        let build_scale = self.build_power_scale();
        let global_dmg = self.global_damage_mult();

        // 1. Siphon / PrismHeart / Surge II+ instant Hull restoration!
        let siphon_lvl = self.inventory.level(ShardKind::Siphon) as f32;
        let heart_lvl = self.inventory.level(ShardKind::PrismHeart) as f32;
        if siphon_lvl > 0.0 || is_completion || surge_tier >= 2 {
            let base_heal = if is_completion { 4.0 } else { 1.4 };
            let heal = (base_heal + siphon_lvl * 1.6 + heart_lvl * 0.55)
                * if is_completion { 1.45 } else { 1.0 };
            let before = self.player.hp;
            self.player.hp = (self.player.hp + heal).min(self.player.max_hp);
            let actual = self.player.hp - before;
            if actual >= 1.0 {
                self.push_popup(self.player.pos, actual, POPUP_HEAL);
            }
        }

        // 2. Barrier instant Shield recharge!
        let barrier_lvl = self.inventory.level(ShardKind::Barrier) as f32;
        if barrier_lvl > 0.0 && self.player.barrier_max > 0.0 {
            let pct = (0.10 + barrier_lvl * 0.03) * if is_completion { 2.0 } else { 1.0 };
            self.player.barrier_hp =
                (self.player.barrier_hp + self.player.barrier_max * pct).min(self.player.barrier_max);
        }

        // 3. Lance cooldown acceleration (shaves timer on every precision hit!).
        let lance_lvl = self.inventory.level(ShardKind::Lance);
        if lance_lvl > 0 {
            self.lance_timer =
                (self.lance_timer - if is_completion { 0.90 } else { 0.40 }).max(0.0);
        }

        // 4. Frost (+ Whiteout) cryo nova & frost field right at target!
        let frost_lvl = self.inventory.level(ShardKind::Frost);
        if frost_lvl > 0 {
            let cryo_r = 105.0 + frost_lvl as f32 * 18.0 + if is_completion { 45.0 } else { 0.0 };
            let cryo_dmg = (55.0 + frost_lvl as f32 * 22.0) * build_scale * global_dmg;
            self.damage_area(pos, cryo_r, cryo_dmg, 40.0, 0.0, 1.0);
            for e in &mut self.enemies {
                if globe_distance(pos, e.pos) <= cryo_r + e.radius {
                    e.slow_timer = e.slow_timer.max(FROST_SLOW_DURATION * frost_lvl as f32);
                }
            }
            if self.frost_fields.len() < MAX_FROST_FIELDS {
                self.frost_fields.push(FrostField {
                    pos,
                    life: 0.0,
                    max_life: if is_completion { 3.5 } else { 1.8 },
                    radius: cryo_r * 0.72,
                });
            }
        }

        // 5. Diffract (+ Supernova) radial crystal starburst from impact!
        let diff_lvl = self.inventory.level(ShardKind::Diffract);
        if diff_lvl > 0 {
            let supernova = self.inventory.has_synergy(ShardKind::Mirror, ShardKind::Diffract);
            let spokes = (2 + diff_lvl as usize + if is_completion { 3 } else { 0 }).min(10);
            let reach = (95.0 + diff_lvl as f32 * 16.0) * if supernova { 1.75 } else { 1.0 };
            let spoke_dmg = (72.0 + diff_lvl as f32 * 24.0) * build_scale * global_dmg;
            let col = if supernova { [1.0, 0.82, 1.0] } else { [0.58, 1.0, 0.84] };
            for i in 0..spokes {
                let a = self.time * 1.7 + (i as f32) * std::f32::consts::TAU / spokes as f32;
                let end = tangent_endpoint_on_globe(pos, Vec2::new(a.cos(), a.sin()) * reach);
                self.gpu_swarm.cut(pos, end, 6.0, spoke_dmg);
                self.beams.push(Beam {
                    start: pos,
                    end,
                    life: 0.0,
                    max_life: 0.16,
                    thickness: if supernova { 3.4 } else { 2.4 },
                    color: col,
                    is_echo: true,
                });
                self.ensure_spatial_grid();
                let local_a = nearest_globe_delta(self.player.pos, pos);
                let local_b = nearest_globe_delta(self.player.pos, end);
                let mut hits = Vec::new();
                self.spatial.query_segment(local_a, local_b, 8.0, |idx| {
                    if idx < self.enemies.len() {
                        hits.push(idx);
                    }
                });
                for idx in hits {
                    let e = &mut self.enemies[idx];
                    if e.hp > 0.0 && capsule_circle_intersect_globe(pos, end, 6.0, e.pos, e.radius) {
                        e.hp -= spoke_dmg;
                        self.total_damage_dealt += spoke_dmg;
                        self.hit_flash_positions.push(e.pos);
                    }
                }
            }
        }

        // 6. Arc lightning jump burst from hit target on completion or Surge III+!
        let arc_lvl = self.inventory.level(ShardKind::Arc);
        if arc_lvl > 0 && (is_completion || surge_tier >= 3) {
            let hops = (2 + arc_lvl as usize + if is_completion { 3 } else { 0 }).min(10);
            let arc_dmg = (ARC_BASE_DAMAGE + ARC_DAMAGE_PER_LEVEL * arc_lvl as f32)
                * build_scale
                * global_dmg;
            let mut cur = pos;
            let mut used = Vec::with_capacity(hops);
            for _ in 0..hops {
                let mut best: Option<(usize, f32)> = None;
                for (i, e) in self.enemies.iter().enumerate() {
                    if e.hp <= 0.0 || used.contains(&i) {
                        continue;
                    }
                    let d = globe_distance(cur, e.pos);
                    if d < 250.0 && best.map_or(true, |(_, bd)| d < bd) {
                        best = Some((i, d));
                    }
                }
                let Some((idx, _)) = best else { break };
                used.push(idx);
                let epos = self.enemies[idx].pos;
                self.enemies[idx].hp -= arc_dmg;
                self.total_damage_dealt += arc_dmg;
                self.hit_flash_positions.push(epos);
                self.push_popup(epos, arc_dmg, POPUP_CRIT);
                self.gpu_swarm.cut(cur, epos, 1.5, arc_dmg);
                self.beams.push(Beam {
                    start: cur,
                    end: epos,
                    life: 0.0,
                    max_life: 0.20,
                    thickness: 3.0,
                    color: [0.76, 0.60, 1.0],
                    is_echo: true,
                });
                cur = epos;
            }
        }

        // 7. Minefield seeds supercharged mines right at target on completion or Surge III+!
        let mine_lvl = self.inventory.level(ShardKind::Minefield);
        if mine_lvl > 0 && (is_completion || surge_tier >= 3) {
            let r = self.mine_radius(mine_lvl) * 1.12;
            let dmg = self.mine_damage(mine_lvl) * global_dmg;
            self.emit_mine(pos, r, dmg, mine_lvl, 1.15);
        }

        // 8. Interference emits an expanding standing-wave ring from target on completion!
        let interf_lvl = self.inventory.level(ShardKind::Interference);
        if interf_lvl > 0 && is_completion {
            self.pulses.push(InterferencePulse {
                pos,
                life: 0.0,
                max_life: 0.78,
                max_radius: 260.0 + interf_lvl as f32 * 36.0,
                kind: PulseKind::Interference,
                damage_multiplier: 1.35,
            });
        }

        // 9. Thorns emits retaliatory crystal darts on completion!
        let thorns_lvl = self.inventory.level(ShardKind::Thorns);
        if thorns_lvl > 0 && is_completion {
            let count = (4 + thorns_lvl as usize).min(10);
            let tdmg = (75.0 + thorns_lvl as f32 * 25.0) * build_scale * global_dmg;
            for i in 0..count {
                let a = (i as f32) * std::f32::consts::TAU / count as f32;
                let end = tangent_endpoint_on_globe(pos, Vec2::new(a.cos(), a.sin()) * 210.0);
                self.beams.push(Beam {
                    start: pos,
                    end,
                    life: 0.0,
                    max_life: 0.16,
                    thickness: 2.6,
                    color: [1.0, 0.36, 0.42],
                    is_echo: true,
                });
                self.damage_area(end, 42.0, tdmg * 0.55, 60.0, 0.0, 0.6);
            }
        }

        // 10. Magnet + Surge Vacuum Pull on completion: yank gems across a wide radius toward player!
        if is_completion {
            let pull_r = 420.0 + self.inventory.level(ShardKind::Magnet) as f32 * 70.0;
            for g in &mut self.gems {
                let to_p = nearest_globe_delta(g.pos, self.player.pos);
                let dist = to_p.length();
                if dist > 14.0 && dist < pull_r {
                    move_on_globe(&mut g.pos, to_p * 0.58);
                }
            }
        }
    }

    fn add_overdrive_charge(&mut self, base: f32) {
        let core_mult = if self.prism_core == PrismCore::SniperLens {
            1.35
        } else {
            1.0
        };
        let stack_mult = 1.0 + self.optical_stacks as f32 * 0.015;
        self.overdrive_charge = (self.overdrive_charge + base * core_mult * stack_mult).min(1.0);
    }

    fn execute_deadeye_volley(&mut self) {
        if self.deadeye_locks.is_empty() {
            // If player didn't paint specific locks, auto-snap up to 4 nearest threats!
            let mut nearest: Vec<(Vec2, f32)> = self
                .enemies
                .iter()
                .filter(|e| e.hp > 0.0)
                .map(|e| (e.pos, globe_distance(self.player.pos, e.pos)))
                .collect();
            nearest.sort_unstable_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
            for (p, _) in nearest.into_iter().take(4) {
                self.deadeye_locks.push(p);
            }
            if let Some(boss) = &self.boss {
                if boss.state == BossState::Active && !self.boss_core_locked() {
                    self.deadeye_locks.push(boss.pos);
                }
            }
        }
        let locks = std::mem::take(&mut self.deadeye_locks);
        if locks.is_empty() {
            return;
        }
        self.audio_event_bits |= AUDIO_DEADEYE_VOLLEY;
        self.screen_flash = self.screen_flash.max(0.85);
        self.hit_stop_pulse = self.hit_stop_pulse.max(0.75);
        self.shake_amount = (self.shake_amount + 14.0).min(20.0);

        let cols = [
            [1.0, 0.88, 0.30],
            [0.35, 1.0, 0.92],
            [1.0, 0.36, 0.82],
            [0.62, 0.78, 1.0],
            [0.52, 1.0, 0.56],
            [1.0, 0.58, 0.28],
        ];
        let build_scale = self.build_power_scale();
        self.add_surge_energy(2.0, SURGE_HOLD_COMPLETE);
        for (i, pos) in locks.into_iter().enumerate() {
            let col = cols[i % cols.len()];
            self.fire_precision_lance(pos, col, 3.8, false);
            self.damage_area(
                pos,
                160.0,
                (380.0 + self.rank as f32 * 45.0) * build_scale * self.global_damage_mult(),
                220.0,
                0.0,
                2.5,
            );
            self.apply_aim_ability_procs(pos, false);
            // Also obliterate any Ghost Phantom caught near a Dead-Eye lock!
            let mut ghost_done: Option<(AimDrillKind, Vec2, bool)> = None;
            let mut idx_rm: Option<usize> = None;
            for (ti, t) in self.aim_targets.iter().enumerate() {
                if globe_distance(pos, t.pos) <= t.radius * 2.2 {
                    idx_rm = Some(ti);
                    break;
                }
            }
            if let Some(ti) = idx_rm {
                let hit = self.aim_targets.remove(ti);
                ghost_done = Some((hit.kind, hit.pos, hit.golden));
            }
            if let Some((kind, gpos, golden)) = ghost_done {
                self.aim_targets.clear();
                self.on_aim_drill_completed(kind, gpos, golden);
            }
        }
    }

    fn try_snipe_boss_mechanic(&mut self, aim_world: Vec2, hitbox_mult: f32) -> Option<BossShot> {
        let locked = self.boss_core_locked();
        let dmg_base = (220.0 + self.rank as f32 * 30.0 + self.aim_tier as f32 * 38.0)
            * self.build_power_scale()
            * self.global_damage_mult()
            * (1.0
                + self.inventory.level(ShardKind::Lens) as f32 * 0.20
                + self.inventory.level(ShardKind::Lance) as f32 * 0.18);
        let reach_pad = 24.0 * (hitbox_mult / 1.28);

        let mut hit_pos: Option<Vec2> = None;
        let mut dealt_val = 0.0_f32;
        let mut boss_burst_pos: Option<Vec2> = None;

        if let Some(boss) = &mut self.boss {
            if boss.state != BossState::Active || boss.hp <= 0.0 {
                return None;
            }
            // 1. PrismLattice spoke Relay Node click -> shorts out that laser spoke & staggers!
            if boss.kind == BossKind::PrismLattice {
                let count = Self::lattice_spoke_count(boss);
                for i in 0..count {
                    if boss.spoke_disabled[i] <= 0.0 {
                        let rp = Self::lattice_relay_pos(boss, i);
                        if globe_distance(aim_world, rp) <= reach_pad {
                            boss.spoke_disabled[i] = 5.5;
                            hit_pos = Some(rp);
                            dealt_val = dmg_base * 3.0;
                            boss_burst_pos = Some(rp);
                            break;
                        }
                    }
                }
            }
            // 2. MirrorSovereign counter-snipe while charging -> shatters clones & STAGGERS 3.0s!
            if hit_pos.is_none()
                && boss.kind == BossKind::MirrorSovereign
                && (!locked || boss.aim_charge > 0.05)
                && globe_distance(aim_world, boss.pos) <= boss.radius + 16.0
            {
                let bonus = if boss.aim_charge > 0.05 { 3.5 } else { 2.0 };
                if boss.aim_charge > 0.05 {
                    boss.aim_charge = 0.0;
                    boss.stun_timer = 3.0;
                    boss_burst_pos = Some(boss.pos);
                }
                hit_pos = Some(boss.pos);
                dealt_val = dmg_base * bonus;
            }
            // 3. ChronoEclipse Lunar Curtain prism detonation -> carves safe pocket & reflects 4% max HP!
            if hit_pos.is_none() && boss.kind == BossKind::ChronoEclipse && boss.phase == 1 {
                for i in 0..6 {
                    if boss.lunar_prisms[i].1
                        && globe_distance(aim_world, boss.lunar_prisms[i].0) <= reach_pad + 4.0
                    {
                        let lp = boss.lunar_prisms[i].0;
                        boss.lunar_prisms[i].1 = false;
                        hit_pos = Some(lp);
                        dealt_val = (boss.max_hp * 0.04).max(dmg_base * 3.2);
                        boss_burst_pos = Some(lp);
                        break;
                    }
                }
            }
            // 4. Universal Orbiting Boss Weakpoint Core (Weakpoint Sight @ 3 stacks, or Sentinel/VoidPrism)!
            if hit_pos.is_none()
                && !locked
                && (self.optical_stacks >= 3
                    || matches!(boss.kind, BossKind::Sentinel | BossKind::VoidPrism))
                && boss.weakpoint_cooldown <= 0.0
            {
                let wp = Self::boss_weakpoint_pos(boss);
                if globe_distance(aim_world, wp) <= reach_pad {
                    boss.weakpoint_cooldown = 1.6;
                    hit_pos = Some(wp);
                    dealt_val = dmg_base * 3.2;
                    boss_burst_pos = Some(wp);
                }
            }
            // Relays, lunar prisms and charged countershots retain their
            // defensive effects during a seal. Only an exposed core takes
            // damage or grants the crit, charge, Surge and shard procs.
            if hit_pos.is_some() && !locked {
                let before = boss.hp;
                if boss.kind == BossKind::Hydra {
                    for hp in &mut boss.lobe_hp {
                        *hp = (*hp - dealt_val * 0.5).max(0.0);
                    }
                    boss.hp = boss.lobe_hp.iter().sum();
                } else {
                    boss.hp = (boss.hp - dealt_val).max(0.0);
                }
                dealt_val = (before - boss.hp).max(0.0);
            }
        }

        if let Some(pos) = hit_pos {
            self.hit_flash_positions.push(pos);
            self.beams.push(Beam {
                start: self.player.pos,
                end: pos,
                life: 0.0,
                max_life: 0.20,
                thickness: 5.5,
                color: if locked { [0.42, 1.0, 0.84] } else { [1.0, 0.90, 0.34] },
                is_echo: false,
            });
            if locked {
                return Some(BossShot::Interrupt);
            }
            self.credit_boss_damage(dealt_val);
            self.push_popup(pos, dealt_val, POPUP_BREAK);
            if let Some(bp) = boss_burst_pos {
                self.screen_flash = self.screen_flash.max(0.45);
                self.hit_stop_pulse = self.hit_stop_pulse.max(0.42);
                self.shake_amount = (self.shake_amount + 6.0).min(15.0);
                self.pulses.push(InterferencePulse {
                    pos: bp,
                    life: 0.0,
                    max_life: 0.36,
                    max_radius: 130.0,
                    kind: PulseKind::DashBlast,
                    damage_multiplier: 0.8,
                });
            }
            return Some(BossShot::Critical);
        }
        None
    }

    fn pick_aim_viewport_pos(&mut self, avoid: Option<Vec2>, min_jump: f32, spacing: f32) -> Vec2 {
        // Micro duels spawn three satellites around this point. Reserve room
        // for the entire cluster, including on narrow landscape screens.
        let safe = (self.screen_size * 0.5 - Vec2::splat(GHOST_MARGIN + spacing)).max(Vec2::ONE);
        let max_x = (self.screen_size.x * 0.36).clamp(160.0, 380.0).min(safe.x);
        let max_y = (self.screen_size.y * 0.32).clamp(110.0, 230.0).min(safe.y);
        for _ in 0..14 {
            let ox = self.rng.range(-max_x, max_x);
            let oy = self.rng.range(-max_y, max_y);
            let offset = Vec2::new(ox, oy);
            if offset.length() < 92.0 {
                continue;
            }
            let world = self.player_frame.endpoint(offset);
            if let Some(prev) = avoid {
                if globe_distance(prev, world) < min_jump {
                    continue;
                }
            }
            return world;
        }
        let a = self.rng.angle();
        let fallback = Vec2::new(a.cos(), a.sin()) * 175.0;
        self.player_frame.endpoint(fallback.clamp(-safe, safe))
    }

    fn spawn_next_aim_drill(&mut self) {
        let kind = match self.aim_next_drill % 3 {
            0 => AimDrillKind::Flick,
            1 => AimDrillKind::Track,
            _ => AimDrillKind::Micro,
        };
        self.aim_next_drill += 1;
        self.aim_last_hit_pos = None;
        let tier = self.aim_tier.clamp(1, 10) as f32;

        // Pick a real/seeded Ghost Player Phantom from the live Ghost Roster!
        let ghost_id = if self.ghost_profiles.is_empty() {
            0
        } else {
            let idx = (self.rng.next_u32() as usize) % self.ghost_profiles.len();
            self.ghost_profiles[idx].id as i32
        };
        // Luck shard scales Golden Ace Phantom spawn chance (12% + 5%/lvl)!
        let luck_lvl = self.inventory.level(ShardKind::Luck) as u32;
        let golden_chance = (12 + luck_lvl * 5).min(55);
        let golden = (self.rng.next_u32() % 100) < golden_chance;
        self.active_ghost_id = ghost_id;
        self.active_ghost_golden = golden;

        match kind {
            AimDrillKind::Flick => {
                let total = if self.aim_tier >= 8 {
                    5
                } else if self.aim_tier >= 4 {
                    4
                } else {
                    3
                };
                self.spawn_flick_step(self.player.pos, 1, total, ghost_id, golden);
            }
            AimDrillKind::Track => {
                let angle = self.rng.angle();
                let orbit_radius = (155.0 + tier * 6.0)
                    .min(self.screen_size.y * 0.30)
                    .max(115.0)
                    .min((self.screen_size.min_element() * 0.5 - GHOST_MARGIN).max(1.0));
                let pos = self
                    .player_frame
                    .endpoint(Vec2::new(angle.cos(), angle.sin()) * orbit_radius);
                self.aim_targets.push(AimTarget {
                    pos,
                    radius: (29.0 - tier * 1.0).max(18.0),
                    kind: AimDrillKind::Track,
                    life: 0.0,
                    max_life: (6.4 - tier * 0.16).max(4.5),
                    progress: 0.0,
                    step: 1,
                    total: 1,
                    orbit_angle: angle,
                    orbit_radius,
                    strafe_phase: self.rng.angle(),
                    strafe_sign: if self.rng.next_u32() % 2 == 0 { 1.0 } else { -1.0 },
                    ghost_id,
                    golden,
                    warned: false,
                });
            }
            AimDrillKind::Micro => {
                let radius = (20.5 - tier * 0.70).max(13.0);
                let spacing = (56.0 - tier * 1.8).max(36.0);
                let center = self.pick_aim_viewport_pos(None, 0.0, spacing);
                let base_ang = self.rng.angle();
                let max_life = (5.2 - tier * 0.20).max(2.8);
                for i in 0..3u32 {
                    let a = base_ang + (i as f32) * std::f32::consts::TAU / 3.0;
                    let pos =
                        tangent_endpoint_on_globe(center, Vec2::new(a.cos(), a.sin()) * spacing);
                    self.aim_targets.push(AimTarget {
                        pos,
                        radius,
                        kind: AimDrillKind::Micro,
                        life: 0.0,
                        max_life,
                        progress: 0.0,
                        step: i + 1,
                        total: 3,
                        orbit_angle: 0.0,
                        orbit_radius: 0.0,
                        strafe_phase: 0.0,
                        strafe_sign: 1.0,
                        ghost_id,
                        golden,
                        warned: false,
                    });
                }
            }
        }
    }

    fn spawn_flick_step(
        &mut self,
        prev_pos: Vec2,
        step: u32,
        total: u32,
        ghost_id: i32,
        golden: bool,
    ) {
        let tier = self.aim_tier.clamp(1, 10) as f32;
        let min_jump = (135.0 + tier * 14.0).min(265.0);
        let pos = self.pick_aim_viewport_pos(Some(prev_pos), min_jump, 0.0);
        self.aim_targets.push(AimTarget {
            pos,
            radius: (25.5 - tier * 1.05).max(15.0),
            kind: AimDrillKind::Flick,
            life: 0.0,
            max_life: (4.6 - tier * 0.20).max(2.3),
            progress: (step.saturating_sub(1)) as f32 / total.max(1) as f32,
            step,
            total,
            orbit_angle: 0.0,
            orbit_radius: 0.0,
            strafe_phase: 0.0,
            strafe_sign: 1.0,
            ghost_id,
            golden,
            warned: false,
        });
    }

    /// Fires a Shard-Augmented Precision Prism Lance from the player through `target_world`.
    /// Wired directly into Lens, Split, Chromatic, Refract, Echo, and SniperLens core!
    pub(super) fn fire_precision_lance(
        &mut self,
        target_world: Vec2,
        color: [f32; 3],
        mult: f32,
        allow_shard_procs: bool,
    ) -> bool {
        let delta = nearest_globe_delta(self.player.pos, target_world);
        let dist = delta.length();
        let dir = if dist > 1.0 {
            delta / dist
        } else {
            Vec2::X
        };
        let lens_lvl = self.inventory.level(ShardKind::Lens) as f32;
        let lance_lvl = self.inventory.level(ShardKind::Lance) as f32;
        let split_lvl = self.inventory.level(ShardKind::Split);
        let mirror_lvl = self.inventory.level(ShardKind::Mirror);
        let chrom_lvl = self.inventory.level(ShardKind::Chromatic);
        let refract_lvl = self.inventory.level(ShardKind::Refract);
        let echo_lvl = self.inventory.level(ShardKind::Echo);
        let core_mult = if self.prism_core == PrismCore::SniperLens {
            1.25
        } else {
            1.0
        };

        let reach = dist.max(255.0) + 145.0 + lens_lvl * 22.0 + lance_lvl * 28.0;
        let tier = self.aim_tier.clamp(1, 10) as f32;
        let combo_mult = 1.0 + (self.aim_combo.min(20) as f32) * 0.06;
        let damage = (140.0 + self.rank as f32 * 22.0 + tier * 26.0)
            * self.build_power_scale()
            * (1.0 + lens_lvl * 0.20 + lance_lvl * 0.18)
            * mult
            * combo_mult
            * core_mult
            * self.global_damage_mult();
        let thickness = 4.5 + tier * 0.25 + lens_lvl * 0.95 + lance_lvl * 0.55;

        // Split shard adds precision flanking wing-lances (±6°), and Mirror adds opposite / quad-cross lances!
        let mut dirs = vec![dir];
        if allow_shard_procs && split_lvl >= 2 {
            let pairs = (split_lvl / 2).min(2);
            let base_a = dir.y.atan2(dir.x);
            for p in 1..=pairs {
                let off = (p as f32) * 0.105;
                dirs.push(Vec2::new((base_a + off).cos(), (base_a + off).sin()));
                dirs.push(Vec2::new((base_a - off).cos(), (base_a - off).sin()));
            }
        }
        if allow_shard_procs && mirror_lvl >= 1 {
            dirs.push(-dir);
            if mirror_lvl >= 4 {
                let perp = Vec2::new(-dir.y, dir.x);
                dirs.push(perp);
                dirs.push(-perp);
            }
        }

        let mut hit_any = false;
        let mut first_hit_pos: Option<Vec2> = None;

        for (beam_i, &bdir) in dirs.iter().enumerate() {
            let end = tangent_endpoint_on_globe(self.player.pos, bdir * reach);
            let b_dmg = if beam_i == 0 { damage } else { damage * 0.65 };
            self.gpu_swarm.cut(self.player.pos, end, 9.0 + lens_lvl * 1.4, b_dmg);
            self.beams.push(Beam {
                start: self.player.pos,
                end,
                life: 0.0,
                max_life: 0.17,
                thickness: if beam_i == 0 { thickness } else { thickness * 0.68 },
                color,
                is_echo: !allow_shard_procs,
            });

            self.ensure_spatial_grid();
            let a_local = Vec2::ZERO;
            let b_local = nearest_globe_delta(self.player.pos, end);
            let mut candidates = Vec::new();
            self.spatial.query_segment(a_local, b_local, 14.0 + lens_lvl * 2.0, |idx| {
                if idx < self.enemies.len() {
                    candidates.push(idx);
                }
            });
            for idx in candidates {
                let e = &mut self.enemies[idx];
                if e.hp <= 0.0 {
                    continue;
                }
                let direct_click = globe_distance(target_world, e.pos) <= e.radius + 16.0 + lens_lvl * 2.0;
                let on_ray = capsule_circle_intersect_globe(
                    self.player.pos,
                    end,
                    9.0 + lens_lvl * 1.4,
                    e.pos,
                    e.radius,
                );
                if direct_click || on_ray {
                    let dealt = if direct_click { b_dmg * 1.45 } else { b_dmg };
                    e.hp -= dealt;
                    // Precision sniper hits shatter Reflector shields & apply Chromatic Prism Mark!
                    if e.kind == EnemyKind::Reflector {
                        e.shield_broken_timer = 5.0;
                    }
                    if chrom_lvl > 0 {
                        e.prism_mark_timer = 5.0;
                    }
                    let epos = e.pos;
                    self.total_damage_dealt += dealt;
                    self.hit_flash_positions.push(epos);
                    self.push_popup(epos, dealt, POPUP_CRIT);
                    if first_hit_pos.is_none() {
                        first_hit_pos = Some(epos);
                    }
                    hit_any = true;
                }
            }
            if let Some((impact, shield_broken)) =
                self.damage_boss_with_beam(self.player.pos, end, 10.0 + lens_lvl, b_dmg * 1.55)
            {
                self.push_popup(impact, b_dmg * 1.55, POPUP_CRIT);
                if shield_broken {
                    self.fire_shield_break_burst(impact);
                }
                if first_hit_pos.is_none() {
                    first_hit_pos = Some(impact);
                }
                hit_any = true;
            }
        }

        // Refract shard / 7-Stack Prism Ricochet perk / SniperLens core: bounce sniper shot into nearby threats!
        let ricochet_hops = (refract_lvl as usize)
            + if self.optical_stacks >= 7 { 1 } else { 0 }
            + if self.prism_core == PrismCore::SniperLens { 1 } else { 0 };
        if allow_shard_procs && ricochet_hops > 0 {
            let mut cur = first_hit_pos.unwrap_or(target_world);
            let mut visited: Vec<usize> = Vec::with_capacity(ricochet_hops);
            let r_dmg = damage * 0.85;
            for _ in 0..ricochet_hops.min(6) {
                let mut best: Option<(usize, f32)> = None;
                for (i, e) in self.enemies.iter().enumerate() {
                    if e.hp <= 0.0 || visited.contains(&i) {
                        continue;
                    }
                    let d = globe_distance(cur, e.pos);
                    if d > 10.0 && d < 280.0 && best.map_or(true, |(_, bd)| d < bd) {
                        best = Some((i, d));
                    }
                }
                if let Some((idx, _)) = best {
                    visited.push(idx);
                    let epos = self.enemies[idx].pos;
                    self.enemies[idx].hp -= r_dmg;
                    if chrom_lvl > 0 {
                        self.enemies[idx].prism_mark_timer = 5.0;
                    }
                    self.total_damage_dealt += r_dmg;
                    self.hit_flash_positions.push(epos);
                    self.push_popup(epos, r_dmg, POPUP_CRIT);
                    self.gpu_swarm.cut(cur, epos, 1.7, r_dmg);
                    self.beams.push(Beam {
                        start: cur,
                        end: epos,
                        life: 0.0,
                        max_life: 0.18,
                        thickness: 3.4,
                        color: [0.55, 0.92, 1.0],
                        is_echo: true,
                    });
                    cur = epos;
                    hit_any = true;
                } else if let Some(bpos) = self.boss.as_ref().filter(|b| b.state == BossState::Active).map(|b| b.pos) {
                    if globe_distance(cur, bpos) < 340.0
                        && self.damage_boss_with_secondary_beam(cur, bpos, 10.0, r_dmg * 1.4)
                    {
                        self.beams.push(Beam {
                            start: cur,
                            end: bpos,
                            life: 0.0,
                            max_life: 0.20,
                            thickness: 3.8,
                            color: [1.0, 0.86, 0.36],
                            is_echo: true,
                        });
                        hit_any = true;
                    }
                    break;
                } else {
                    break;
                }
            }
        }

        // Echo shard queues a delayed 0.12s Ghost-Echo second sniper strike!
        if allow_shard_procs && echo_lvl > 0 && hit_any {
            self.pending_sniper_echoes.push((
                self.time + 0.12,
                first_hit_pos.unwrap_or(target_world),
                0.65 + echo_lvl as f32 * 0.06,
            ));
        }

        // Crisp spark burst at impact point.
        for _ in 0..10 {
            let a = self.rng.angle();
            self.particles.push(Particle {
                pos: target_world,
                vel: Vec2::new(a.cos(), a.sin()) * self.rng.range(60.0, 195.0),
                life: 0.0,
                max_life: self.rng.range(0.16, 0.34),
                color,
                size: self.rng.range(2.0, 4.4),
            });
        }

        // Refraction splash on direct hit (widened by Split/Lens).
        if hit_any {
            self.damage_area(
                target_world,
                60.0 + split_lvl as f32 * 8.0 + lens_lvl * 6.0,
                damage * 0.48,
                75.0,
                0.0,
                0.7,
            );
            self.shake_amount = (self.shake_amount + 2.5).min(12.0);
        }
        hit_any
    }

    fn on_aim_drill_completed(&mut self, kind: AimDrillKind, pos: Vec2, golden: bool) {
        self.aim_drills_completed += 1;
        self.ghost_duels_won += 1;
        self.aim_drill_cooldown = 1.75;
        self.aim_last_hit_pos = None;
        self.active_ghost_id = -1;
        self.active_ghost_golden = false;

        // Permanent Cumulative Optical Precision Stacks (NEVER lost on miss!) + Major Resonance Surge Power-Up!
        let base_stacks = if self.prism_core == PrismCore::ResonanceConduit { 2 } else { 1 };
        let gained_stacks = if golden { base_stacks + 1 } else { base_stacks };
        self.optical_stacks += gained_stacks;
        self.add_overdrive_charge(if golden { 0.45 } else { 0.28 });
        self.add_surge_energy(if golden { 2.30 } else { 1.65 }, SURGE_HOLD_COMPLETE);

        // Golden Ace Phantom OR every 3rd Ghost Duel awards Reroll + Banish economy!
        if golden {
            self.reroll_charges += 1;
            self.banish_charges += 1;
            self.player.hp = (self.player.hp + 20.0).min(self.player.max_hp);
            self.drop_xp_burst(pos, 8, 4 + (self.aim_tier / 2), 38.0);
        } else if self.ghost_duels_won % 3 == 0 {
            self.reroll_charges += 1;
            if self.prism_core == PrismCore::ResonanceConduit {
                self.banish_charges += 1;
            }
        }

        // Fire a FULL PHANTOM BUILD SALVO directly from the shattered Ghost's position!
        // Every Split, Mirror, Refract, Chromatic, Lens, Diffract, Kaleidoscope & Prism Cannon you drafted erupts here!
        let ghost_target = self.find_nearest_enemy_pos_from(pos);
        self.fire_primary_inner(false, false, ghost_target, Some(pos));
        self.apply_aim_ability_procs(pos, true);

        // Cascade shard triggers bonus chain detonation on Ghost Phantom defeat!
        let cascade_lvl = self.inventory.level(ShardKind::Cascade);
        if cascade_lvl > 0 {
            self.fire_cascade_beams(pos, cascade_lvl + 2, 2, [1.0, 0.38, 0.82]);
        }

        self.aim_tier_progress += 1;
        if self.aim_tier_progress >= 2 && self.aim_tier < 10 {
            self.aim_tier += 1;
            self.aim_tier_progress = 0;
        }

        let tier = self.aim_tier as f32;
        let blast_dmg = (260.0 + self.rank as f32 * 38.0 + tier * 64.0)
            * self.build_power_scale()
            * self.global_damage_mult();
        let blast_r = 210.0 + tier * 16.0 + self.inventory.level(ShardKind::Lens) as f32 * 14.0;

        self.audio_event_bits |= AUDIO_AIM_COMPLETE;
        self.screen_flash = self.screen_flash.max(0.55);
        self.hit_stop_pulse = self.hit_stop_pulse.max(0.45);
        self.shake_amount = (self.shake_amount + 6.5).min(16.0);
        self.push_popup(pos, blast_dmg, POPUP_BREAK);

        // Reward XP gems proportional to Aim Tier!
        self.drop_xp_burst(pos, 4 + (self.aim_tier / 2), 2 + (self.aim_tier / 3), 26.0);

        match kind {
            AimDrillKind::Flick => {
                // PRISMATIC SUPERNOVA: expanding optical ring + 8-spoke rainbow starburst!
                self.pulses.push(InterferencePulse {
                    pos,
                    life: 0.0,
                    max_life: 0.52,
                    max_radius: blast_r,
                    kind: PulseKind::DashBlast,
                    damage_multiplier: 1.35,
                });
                self.damage_area(pos, blast_r, blast_dmg, 210.0, 0.0, 2.2);
                for i in 0..8 {
                    let a = (i as f32) * std::f32::consts::TAU / 8.0;
                    let end =
                        tangent_endpoint_on_globe(pos, Vec2::new(a.cos(), a.sin()) * blast_r);
                    let hue = i as f32 / 8.0;
                    let col = [
                        0.5 + 0.5 * (hue * std::f32::consts::TAU).cos(),
                        0.5 + 0.5 * (hue * std::f32::consts::TAU + 2.094).cos(),
                        0.5 + 0.5 * (hue * std::f32::consts::TAU + 4.189).cos(),
                    ];
                    self.beams.push(Beam {
                        start: pos,
                        end,
                        life: 0.0,
                        max_life: 0.24,
                        thickness: 3.4,
                        color: col,
                        is_echo: false,
                    });
                }
            }
            AimDrillKind::Track => {
                // ARC OVERLOAD: chain lightning sweeps across nearby enemies!
                self.damage_area(pos, blast_r * 0.9, blast_dmg * 0.85, 140.0, 1.4, 2.2);
                let mut cur = pos;
                let max_hops = (6 + self.aim_tier as usize).min(14);
                let mut visited: Vec<usize> = Vec::with_capacity(max_hops);
                for _ in 0..max_hops {
                    let mut best: Option<(usize, f32)> = None;
                    for (idx, e) in self.enemies.iter().enumerate() {
                        if e.hp <= 0.0 || visited.contains(&idx) {
                            continue;
                        }
                        let d = globe_distance(cur, e.pos);
                        if d < 260.0 && best.map_or(true, |(_, bd)| d < bd) {
                            best = Some((idx, d));
                        }
                    }
                    let Some((idx, _)) = best else { break };
                    visited.push(idx);
                    let epos = self.enemies[idx].pos;
                    self.enemies[idx].hp -= blast_dmg * 0.95;
                    self.total_damage_dealt += blast_dmg * 0.95;
                    self.hit_flash_positions.push(epos);
                    self.push_popup(epos, blast_dmg * 0.95, POPUP_CRIT);
                    self.gpu_swarm.cut(cur, epos, 1.6, blast_dmg * 0.95);
                    self.beams.push(Beam {
                        start: cur,
                        end: epos,
                        life: 0.0,
                        max_life: 0.22,
                        thickness: 3.2,
                        color: [0.68, 0.48, 1.0],
                        is_echo: false,
                    });
                    cur = epos;
                }
            }
            AimDrillKind::Micro => {
                // TRIPLE PRISM CONVERGENCE: 3 heavy cross-slicing chromatic rail beams!
                self.damage_area(pos, blast_r * 0.95, blast_dmg, 180.0, 0.0, 2.4);
                let cols = [[1.0, 0.32, 0.52], [0.35, 1.0, 0.72], [0.42, 0.72, 1.0]];
                for (i, col) in cols.into_iter().enumerate() {
                    let a = self.time + (i as f32) * std::f32::consts::PI / 3.0;
                    let v = Vec2::new(a.cos(), a.sin()) * (blast_r * 1.25);
                    let p0 = tangent_endpoint_on_globe(pos, -v);
                    let p1 = tangent_endpoint_on_globe(pos, v);
                    self.beams.push(Beam {
                        start: p0,
                        end: p1,
                        life: 0.0,
                        max_life: 0.25,
                        thickness: 4.5,
                        color: col,
                        is_echo: false,
                    });
                }
            }
        }

        for _ in 0..24 {
            let a = self.rng.angle();
            self.particles.push(Particle {
                pos,
                vel: Vec2::new(a.cos(), a.sin()) * self.rng.range(90.0, 280.0),
                life: 0.0,
                max_life: self.rng.range(0.32, 0.68),
                color: [1.0, 0.88, 0.42],
                size: self.rng.range(2.5, 5.8),
            });
        }
    }
}
