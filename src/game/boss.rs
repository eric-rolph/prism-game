//! Boss encounters: spawning, phase state machines, attacks, weakpoints, and boss damage.

use super::*;
pub(super) mod challenge;

fn make_boss_shell(kind: BossKind, pos: Vec2, radius: f32, hp: f32, speed: f32, contact_damage: f32) -> Boss {
    Boss {
        kind,
        pos,
        radius,
        hp,
        max_hp: hp,
        speed,
        contact_damage,
        state: BossState::Telegraphing,
        state_timer: BOSS_TELEGRAPH_TIME,
        active_time: 0.0,
        phase: 0,
        shield_angle: 0.0,
        shield_hp: [0.0; 3],
        lobe_hp: [0.0; 3],
        lobe_alive: [false; 3],
        lobe_orbit: 0.0,
        fire_timer: 1.4,
        spoke_angle: 0.0,
        spoke_disabled: [0.0; 6],
        aux_timer: 4.5,
        stun_timer: 0.0,
        weakpoint_angle: 0.0,
        weakpoint_cooldown: 0.0,
        aim_dir: Vec2::X,
        aim_charge: 0.0,
        decoy_angles: [2.094, 4.188],
        lunar_prisms: [(pos, false); 6],
    }
}

impl Game {
    /// Clears excess crowd density when a major boss materializes so the boss arena
    /// stays readable and beams aren't body-blocked by 1,000+ standing enemies.
    fn clear_boss_entrance_crowd(&mut self, boss_pos: Vec2) {
        // Keep the boss's own telegraph clear without erasing the late
        // fronts. The push below also moves squads out of the spawn circle.
        let preserve_fronts = self.swarm_pressure() >= 0.40;
        let target_regular = BOSS_SPAWN_SOFT_CAP / 2;
        if self.enemies.len() > BOSS_SPAWN_SOFT_CAP {
            let player_pos = self.player.pos;
            let mut regular_indices: Vec<(usize, f32)> = self
                .enemies
                .iter()
                .enumerate()
                .filter(|(_, e)| e.mini_boss.is_none()
                    && !(preserve_fronts && matches!(e.state, EnemyState::Formation { .. })))
                .map(|(i, e)| (i, globe_distance(player_pos, e.pos)))
                .collect();
            if regular_indices.len() > target_regular {
                // Keep closest `target_regular` regular enemies (deterministic tie-break by index).
                regular_indices.sort_by(|a, b| {
                    a.1.total_cmp(&b.1).then_with(|| a.0.cmp(&b.0))
                });
                let mut keep = vec![true; self.enemies.len()];
                let mut dissolved_particles = 0usize;
                for &(idx, _) in &regular_indices[target_regular..] {
                    keep[idx] = false;
                    if dissolved_particles < 36 {
                        let pos = self.enemies[idx].pos;
                        let a = self.rng.angle();
                        self.particles.push(Particle {
                            pos,
                            vel: Vec2::new(a.cos(), a.sin()) * self.rng.range(60.0, 180.0),
                            life: 0.0,
                            max_life: self.rng.range(0.25, 0.55),
                            color: [0.75, 0.55, 1.0],
                            size: self.rng.range(2.0, 4.5),
                        });
                        dissolved_particles += 1;
                    }
                }
                let mut i = 0usize;
                self.enemies.retain(|_| {
                    let k = keep[i];
                    i += 1;
                    k
                });
            }
        }

        // Radially push remaining non-miniboss enemies out of the boss telegraph zone.
        for e in &mut self.enemies {
            if e.mini_boss.is_some() {
                continue;
            }
            let delta = nearest_globe_delta(boss_pos, e.pos);
            let dist = delta.length();
            if dist < BOSS_CLEAR_RADIUS {
                let dir = if dist > 1e-3 {
                    delta / dist
                } else {
                    Vec2::X
                };
                move_on_globe(&mut e.pos, dir * (BOSS_CLEAR_RADIUS - dist + 24.0));
            }
        }

        // Dramatic visual arrival pulse + flash.
        self.pulses.push(InterferencePulse {
            pos: boss_pos,
            life: 0.0,
            max_life: 0.75,
            max_radius: BOSS_CLEAR_RADIUS * 1.15,
            kind: PulseKind::DashBlast,
            damage_multiplier: 0.0,
        });
        self.screen_flash = self.screen_flash.max(0.65);
        self.hit_stop_pulse = self.hit_stop_pulse.max(0.50);
        self.mark_spatial_dirty();
    }

    pub(super) fn maybe_spawn_endless_boss(&mut self) {
        if !self.endless_mode {
            return;
        }
        let (kind, hp_scale, distance) = if self.in_finale_window() {
            let Some(encounter) = self.next_finale_encounter() else { return };
            encounter
        } else {
            if self.boss.is_some() || self.time < self.next_endless_boss_time {
                return;
            }
            let cycle = self.endless_boss_cycle;
            self.endless_boss_cycle += 1;
            self.next_endless_boss_time = self.time + 150.0;
            (cycle % 6, 1.35_f32.powi((cycle + 1) as i32), self.screen_size.length() * 0.48)
        };
        let hp = [LATTICE_HP * 10.0, SENTINEL_HP * 4.5, SOVEREIGN_HP * 3.0,
            HYDRA_HP_PER_LOBE * 2.2 * 3.0, ECLIPSE_HP * 1.6, VOID_PRISM_HP * 1.15][kind as usize];
        self.spawn_duel_boss(kind, distance, hp * hp_scale);
    }

    pub(super) fn spawn_duel_boss(&mut self, kind: u32, distance: f32, hp: f32) {
        let angle = self.rng.angle();
        let dir = Vec2::new(angle.cos(), angle.sin());
        let mut pos = self.player.pos;
        move_on_globe(&mut pos, dir * distance);

        match kind {
            0 => {
                let mut b = make_boss_shell(BossKind::PrismLattice, pos, LATTICE_RADIUS, hp, 0.0, 0.0);
                b.spoke_angle = self.rng.angle();
                self.boss = Some(b);
            }
            1 => {
                let mut b = make_boss_shell(BossKind::Sentinel, pos, SENTINEL_RADIUS, hp, 0.0, 0.0);
                b.shield_angle = self.rng.angle();
                b.shield_hp = [SENTINEL_SHIELD_HP * 2.5 * (hp / (SENTINEL_HP * 4.5)); 3];
                self.boss = Some(b);
            }
            2 => {
                let b = make_boss_shell(BossKind::MirrorSovereign, pos, SOVEREIGN_RADIUS, hp, 0.0, 0.0);
                self.boss = Some(b);
            }
            3 => {
                let lobe = hp / 3.0;
                let total_hp = lobe * 3.0;
                let mut b = make_boss_shell(
                    BossKind::Hydra,
                    pos,
                    HYDRA_ORBIT_RADIUS + HYDRA_LOBE_RADIUS,
                    total_hp,
                    HYDRA_BODY_SPEED * 1.15,
                    HYDRA_CONTACT_DAMAGE * 1.25,
                );
                b.lobe_hp = [lobe; 3];
                b.lobe_alive = [true; 3];
                b.lobe_orbit = self.rng.angle();
                b.fire_timer = HYDRA_FIRE_INTERVAL * 0.5;
                self.boss = Some(b);
            }
            4 => {
                let b = make_boss_shell(BossKind::ChronoEclipse, pos, ECLIPSE_RADIUS, hp, 0.0, 0.0);
                self.boss = Some(b);
            }
            _ => {
                let mut b = make_boss_shell(BossKind::VoidPrism, pos, VOID_PRISM_RADIUS, hp, 0.0, 0.0);
                b.fire_timer = VOID_PRISM_SHOCKWAVE_INTERVAL_P1;
                self.boss = Some(b);
            }
        }
        self.projectiles.clear();
        self.boss_breather_timer = BOSS_TELEGRAPH_TIME;
        self.shake_amount += 10.0;
        self.audio_event_bits |= AUDIO_BOSS_SPAWN;
        self.clear_boss_entrance_crowd(pos);
    }

    // --- Boss milestones (6 multi-phase bosses across 15 minutes) ------

    // Each Rush boss occupies the back half of a minute. A retreat forfeits
    // the chest, but never prevents the next encounter from starting on time.
    pub(super) fn update_rush_boss_window(&mut self) {
        if self.time >= RUSH_LENGTH {
            return;
        }
        if self.time % 60.0 < 30.0 {
            if self.boss.as_ref().is_some_and(|b| b.state != BossState::Dying) {
                self.boss = None;
                self.projectiles.clear();
            }
            return;
        }
        if self.boss.is_some() {
            return;
        }
        let distance = (self.screen_size.min_element() * 0.37).clamp(140.0, 310.0);
        match (self.time / 60.0) as u32 {
            0 if !self.sentinel_spawned => self.spawn_sentinel(distance, 14_000.0, RUSH_SHIELD_HP),
            1 if !self.hydra_spawned => self.spawn_hydra(distance, 13_000.0),
            2 if !self.void_prism_spawned => self.spawn_void_prism(distance, 105_000.0),
            _ => {}
        }
    }

    pub(super) fn maybe_spawn_lattice(&mut self) {
        if self.lattice_spawned || self.time < LATTICE_SPAWN_TIME || self.boss.is_some() {
            return;
        }
        self.lattice_spawned = true;
        let angle = self.rng.angle();
        let dir = Vec2::new(angle.cos(), angle.sin());
        let mut pos = self.player.pos;
        move_on_globe(&mut pos, dir * self.screen_size.length() * 0.45);
        let mut b = make_boss_shell(BossKind::PrismLattice, pos, LATTICE_RADIUS, LATTICE_HP, 0.0, 0.0);
        b.spoke_angle = self.rng.angle();
        self.boss = Some(b);
        self.projectiles.clear();
        self.boss_breather_timer = BOSS_TELEGRAPH_TIME;
        self.shake_amount += 8.0;
        self.audio_event_bits |= AUDIO_BOSS_SPAWN;
        self.clear_boss_entrance_crowd(pos);
    }

    pub(super) fn maybe_spawn_sentinel(&mut self) {
        if self.sentinel_spawned || self.time < SENTINEL_SPAWN_TIME || self.boss.is_some() {
            return;
        }
        self.spawn_sentinel(self.screen_size.length() * 0.48, SENTINEL_HP, SENTINEL_SHIELD_HP);
    }

    fn spawn_sentinel(&mut self, distance: f32, hp: f32, shield_hp: f32) {
        self.sentinel_spawned = true;
        let angle = self.rng.angle();
        let dir = Vec2::new(angle.cos(), angle.sin());
        let mut pos = self.player.pos;
        move_on_globe(&mut pos, dir * distance);

        let mut b = make_boss_shell(BossKind::Sentinel, pos, SENTINEL_RADIUS, hp, 0.0, 0.0);
        b.shield_angle = self.rng.angle();
        b.shield_hp = [shield_hp; 3];
        b.fire_timer = 0.0;
        self.boss = Some(b);
        self.projectiles.clear();
        self.boss_breather_timer = BOSS_TELEGRAPH_TIME;
        self.shake_amount += 8.0;
        self.audio_event_bits |= AUDIO_BOSS_SPAWN;
        self.clear_boss_entrance_crowd(pos);
    }

    pub(super) fn maybe_spawn_sovereign(&mut self) {
        if self.sovereign_spawned || self.time < SOVEREIGN_SPAWN_TIME || self.boss.is_some() {
            return;
        }
        self.sovereign_spawned = true;
        let angle = self.rng.angle();
        let dir = Vec2::new(angle.cos(), angle.sin());
        let mut pos = self.player.pos;
        move_on_globe(&mut pos, dir * self.screen_size.length() * 0.46);
        let mut b = make_boss_shell(BossKind::MirrorSovereign, pos, SOVEREIGN_RADIUS, SOVEREIGN_HP, 0.0, 0.0);
        b.aux_timer = 2.6;
        b.fire_timer = 2.0;
        self.boss = Some(b);
        self.projectiles.clear();
        self.boss_breather_timer = BOSS_TELEGRAPH_TIME;
        self.shake_amount += 9.0;
        self.audio_event_bits |= AUDIO_BOSS_SPAWN;
        self.clear_boss_entrance_crowd(pos);
    }

    pub(super) fn maybe_spawn_hydra(&mut self) {
        if self.hydra_spawned || self.time < HYDRA_SPAWN_TIME || self.boss.is_some() {
            return;
        }
        self.spawn_hydra(self.screen_size.length() * 0.48, HYDRA_HP_PER_LOBE);
    }

    fn spawn_hydra(&mut self, distance: f32, lobe_hp: f32) {
        self.hydra_spawned = true;
        let angle = self.rng.angle();
        let dir = Vec2::new(angle.cos(), angle.sin());
        let mut pos = self.player.pos;
        move_on_globe(&mut pos, dir * distance);
        let total_hp = lobe_hp * 3.0;
        let mut b = make_boss_shell(
            BossKind::Hydra,
            pos,
            HYDRA_ORBIT_RADIUS + HYDRA_LOBE_RADIUS,
            total_hp,
            HYDRA_BODY_SPEED,
            HYDRA_CONTACT_DAMAGE,
        );
        b.lobe_hp = [lobe_hp; 3];
        b.lobe_alive = [true; 3];
        b.lobe_orbit = self.rng.angle();
        b.fire_timer = HYDRA_FIRE_INTERVAL * 0.5;
        self.boss = Some(b);
        self.projectiles.clear();
        self.boss_breather_timer = BOSS_TELEGRAPH_TIME;
        self.shake_amount += 8.0;
        self.audio_event_bits |= AUDIO_BOSS_SPAWN;
        self.clear_boss_entrance_crowd(pos);
    }

    pub(super) fn maybe_spawn_eclipse(&mut self) {
        if self.eclipse_spawned || self.time < ECLIPSE_SPAWN_TIME || self.boss.is_some() {
            return;
        }
        self.eclipse_spawned = true;
        let angle = self.rng.angle();
        let dir = Vec2::new(angle.cos(), angle.sin());
        let mut pos = self.player.pos;
        move_on_globe(&mut pos, dir * self.screen_size.length() * 0.46);
        let mut b = make_boss_shell(BossKind::ChronoEclipse, pos, ECLIPSE_RADIUS, ECLIPSE_HP, 0.0, 0.0);
        b.aux_timer = 6.0;
        b.fire_timer = 1.6;
        self.boss = Some(b);
        self.projectiles.clear();
        self.boss_breather_timer = BOSS_TELEGRAPH_TIME;
        self.shake_amount += 10.0;
        self.audio_event_bits |= AUDIO_BOSS_SPAWN;
        self.clear_boss_entrance_crowd(pos);
    }

    pub(super) fn maybe_spawn_void_prism(&mut self) {
        if self.void_prism_spawned || self.time < VOID_PRISM_SPAWN_TIME || self.boss.is_some() {
            return;
        }
        self.spawn_void_prism(self.screen_size.length() * 0.48, VOID_PRISM_HP);
    }

    fn spawn_void_prism(&mut self, distance: f32, hp: f32) {
        self.void_prism_spawned = true;
        let angle = self.rng.angle();
        let dir = Vec2::new(angle.cos(), angle.sin());
        let mut pos = self.player.pos;
        move_on_globe(&mut pos, dir * distance);
        let mut b = make_boss_shell(BossKind::VoidPrism, pos, VOID_PRISM_RADIUS, hp, 0.0, 0.0);
        b.fire_timer = VOID_PRISM_SHOCKWAVE_INTERVAL_P1;
        self.boss = Some(b);
        self.projectiles.clear();
        self.boss_breather_timer = BOSS_TELEGRAPH_TIME;
        self.shake_amount += 10.0;
        self.audio_event_bits |= AUDIO_BOSS_SPAWN;
        self.clear_boss_entrance_crowd(pos);
    }

    pub(super) fn lattice_spoke_count(boss: &Boss) -> usize {
        if boss.phase >= 1 { 6 } else { 4 }
    }

    pub(super) fn lattice_relay_pos(boss: &Boss, idx: usize) -> Vec2 {
        let count = Self::lattice_spoke_count(boss);
        let a = boss.spoke_angle + (idx as f32) * std::f32::consts::TAU / count as f32;
        tangent_endpoint_on_globe(boss.pos, Vec2::new(a.cos(), a.sin()) * LATTICE_RELAY_DIST)
    }

    pub(super) fn boss_weakpoint_pos(boss: &Boss) -> Vec2 {
        let r = boss.radius + 28.0;
        tangent_endpoint_on_globe(
            boss.pos,
            Vec2::new(boss.weakpoint_angle.cos(), boss.weakpoint_angle.sin()) * r,
        )
    }

    pub(super) fn hydra_lobe_pos(boss: &Boss, i: usize) -> Vec2 {
        let a = boss.lobe_orbit + (i as f32) * std::f32::consts::TAU / 3.0;
        let mut pos = boss.pos;
        move_on_globe(&mut pos, Vec2::new(a.cos(), a.sin()) * HYDRA_ORBIT_RADIUS);
        pos
    }

    fn boss_escalation_tier(active_time: f32) -> u32 {
        ((active_time / BOSS_ESCALATION_INTERVAL).floor() as u32).min(BOSS_ESCALATION_MAX_TIER)
    }

    pub(super) fn update_boss(&mut self, dt: f32) {
        let finale = self.finale_boss() > 0;
        let mut activated = false;
        let mut phase_changed = false;
        let mut add_spawn: Option<(Vec2, EnemyKind, u32)> = None;
        let mut sentinel_fire_positions: Vec<(Vec2, f32)> = Vec::new();
        let mut hydra_fire_positions: Vec<(Vec2, u32, f32)> = Vec::new();
        let mut lobes_died: Vec<(Vec2, usize)> = Vec::new();
        let mut finish_death = false;
        let mut void_shockwave_origins: Vec<(Vec2, f32)> = Vec::new();
        let mut boss_beam_damage = 0.0_f32;
        let mut boss_sniper_shot: Option<(Vec2, Vec2, f32)> = None;
        let mut boss_warp_trail: Option<(Vec2, Vec2)> = None;
        let mut trigger_void_ghost = false;
        let rank_weapon_scale = 1.0 + self.rank_pressure() * BOSS_WEAPON_DAMAGE_RANK_MULT;
        let player_pos_snap = self.player.pos;
        let player_alt = self.player.altitude;
        let player_r = self.player.radius;

        if let Some(boss) = &mut self.boss {
            boss.weakpoint_angle += 1.25 * dt;
            if boss.weakpoint_cooldown > 0.0 {
                boss.weakpoint_cooldown = (boss.weakpoint_cooldown - dt).max(0.0);
            }
            if boss.stun_timer > 0.0 {
                boss.stun_timer = (boss.stun_timer - dt).max(0.0);
            }
            match boss.state {
                BossState::Telegraphing => {
                    boss.state_timer -= dt;
                    let init_radius = match boss.kind {
                        BossKind::PrismLattice => LATTICE_RADIUS,
                        BossKind::Sentinel => SENTINEL_RADIUS,
                        BossKind::MirrorSovereign => SOVEREIGN_RADIUS,
                        BossKind::Hydra => HYDRA_ORBIT_RADIUS + HYDRA_LOBE_RADIUS,
                        BossKind::ChronoEclipse => ECLIPSE_RADIUS,
                        BossKind::VoidPrism => VOID_PRISM_RADIUS,
                    };
                    let t = (1.0 - boss.state_timer / BOSS_TELEGRAPH_TIME).clamp(0.0, 1.0);
                    boss.radius = init_radius * (0.35 + t * 0.65);
                    if boss.state_timer <= 0.0 {
                        boss.state = BossState::Active;
                        boss.state_timer = 2.4;
                        boss.active_time = 0.0;
                        boss.radius = init_radius;
                        activated = true;
                        match boss.kind {
                            BossKind::PrismLattice => {
                                boss.speed = 36.0;
                                boss.contact_damage = 28.0;
                            }
                            BossKind::Sentinel => {
                                boss.speed = SENTINEL_BASE_SPEED;
                                boss.contact_damage = 35.0;
                            }
                            BossKind::MirrorSovereign => {
                                boss.speed = 76.0;
                                boss.contact_damage = 40.0;
                            }
                            BossKind::Hydra => {
                                boss.speed = HYDRA_BODY_SPEED;
                                boss.contact_damage = HYDRA_CONTACT_DAMAGE;
                            }
                            BossKind::ChronoEclipse => {
                                boss.speed = 42.0;
                                boss.contact_damage = 50.0;
                            }
                            BossKind::VoidPrism => {
                                boss.speed = VOID_PRISM_BASE_SPEED;
                                boss.contact_damage = VOID_PRISM_CONTACT_DAMAGE;
                            }
                        }
                    }
                }
                BossState::Active => {
                    boss.active_time += dt;
                    let escalation = Self::boss_escalation_tier(boss.active_time);
                    let weapon_scale =
                        rank_weapon_scale + escalation as f32 * BOSS_WEAPON_DAMAGE_ESCALATION_MULT;
                    let stunned = boss.stun_timer > 0.0;
                    let delta = nearest_globe_delta(boss.pos, player_pos_snap);
                    let dir = delta.normalize_or_zero();
                    if !stunned {
                        let old_bpos = boss.pos;
                        // Close the gap against fast builds without accelerating into contact.
                        let pursuit = if finale {
                            ((delta.length() - 225.0) * 2.4).clamp(0.0, PLAYER_SPEED * 1.75)
                        } else { 0.0 };
                        move_on_globe(&mut boss.pos, dir * (boss.speed + pursuit) * dt);
                        if boss.kind == BossKind::MirrorSovereign && boss.aim_charge > 0.0 {
                            boss.aim_dir =
                                parallel_transport_2d(old_bpos, boss.pos, boss.aim_dir)
                                    .normalize_or_zero();
                        }
                    }

                    match boss.kind {
                        BossKind::PrismLattice => {
                            let hp_pct = (boss.hp / boss.max_hp).clamp(0.0, 1.0);
                            let next_phase = if hp_pct > 0.50 { 0 } else { 1 };
                            if next_phase != boss.phase {
                                boss.phase = next_phase;
                                phase_changed = true;
                            }
                            let spin_dir = if boss.phase == 1 && ((boss.active_time / 5.0) as u32 % 2 == 1) {
                                -1.0
                            } else {
                                1.0
                            };
                            let spin_speed = (0.48 + boss.phase as f32 * 0.22 + escalation as f32 * 0.03) * spin_dir;
                            if !stunned {
                                boss.spoke_angle += spin_speed * dt;
                            }
                            let count = Self::lattice_spoke_count(boss);
                            for i in 0..count {
                                if boss.spoke_disabled[i] > 0.0 {
                                    boss.spoke_disabled[i] = (boss.spoke_disabled[i] - dt).max(0.0);
                                } else if !stunned && player_alt < 0.14 {
                                    let a = boss.spoke_angle + (i as f32) * std::f32::consts::TAU / count as f32;
                                    let end = tangent_endpoint_on_globe(
                                        boss.pos,
                                        Vec2::new(a.cos(), a.sin()) * LATTICE_SPOKE_LENGTH,
                                    );
                                    if capsule_circle_intersect_globe(boss.pos, end, 5.5, player_pos_snap, player_r) {
                                        boss_beam_damage = boss_beam_damage.max(22.0 * weapon_scale);
                                    }
                                }
                            }
                            boss.state_timer -= dt;
                            if boss.state_timer <= 0.0 {
                                boss.state_timer = (3.4 - boss.phase as f32 * 0.5).max(1.8);
                                add_spawn = Some((boss.pos, EnemyKind::Weaver, 2));
                            }
                        }
                        BossKind::MirrorSovereign => {
                            let hp_pct = (boss.hp / boss.max_hp).clamp(0.0, 1.0);
                            let next_phase = if hp_pct > 0.50 { 0 } else { 1 };
                            if next_phase != boss.phase {
                                boss.phase = next_phase;
                                phase_changed = true;
                            }
                            boss.decoy_angles[0] += (1.1 + boss.phase as f32 * 0.45) * dt;
                            boss.decoy_angles[1] -= (0.95 + boss.phase as f32 * 0.35) * dt;
                            if !stunned {
                                // Periodic aggressive dash-blink across the arena!
                                boss.aux_timer -= dt;
                                if boss.aux_timer <= 0.0 {
                                    boss.aux_timer = if boss.phase == 1 { 2.8 } else { 3.8 };
                                    let old_pos = boss.pos;
                                    let perp = Vec2::new(-dir.y, dir.x);
                                    let side = if ((boss.active_time * 3.0) as u32 % 2) == 0 { 1.0 } else { -1.0 };
                                    let jump = (dir * 0.4 + perp * side * 0.9).normalize_or_zero() * 195.0;
                                    move_on_globe(&mut boss.pos, jump);
                                    boss_warp_trail = Some((old_pos, boss.pos));
                                    // Immediately begin charging a sniper rail from the new flank!
                                    boss.aim_charge = 0.01;
                                    boss.aim_dir = nearest_globe_delta(boss.pos, player_pos_snap).normalize_or_zero();
                                }
                                // Sniper rail charge & release!
                                if boss.aim_charge > 0.0 {
                                    // Tracks player smoothly during first 72% of lock, then locks line so player can Dash!
                                    if boss.aim_charge < 0.72 {
                                        let to_p = nearest_globe_delta(boss.pos, player_pos_snap).normalize_or_zero();
                                        boss.aim_dir = (boss.aim_dir * 0.88 + to_p * 0.12).normalize_or_zero();
                                    }
                                    let lock_rate = if boss.phase == 1 { 0.68 } else { 0.54 };
                                    boss.aim_charge += dt * lock_rate;
                                    if boss.aim_charge >= 1.0 {
                                        boss.aim_charge = 0.0;
                                        boss_sniper_shot = Some((boss.pos, boss.aim_dir, 32.0 * weapon_scale));
                                    }
                                }
                            } else {
                                boss.aim_charge = 0.0;
                            }
                        }
                        BossKind::ChronoEclipse => {
                            // Alternates every 6.5s between Phase 0 (SOLAR FLARE) and Phase 1 (LUNAR ECLIPSE).
                            boss.aux_timer -= dt;
                            if boss.aux_timer <= 0.0 {
                                boss.aux_timer = 6.5;
                                boss.phase = 1 - boss.phase;
                                phase_changed = true;
                                if boss.phase == 1 {
                                    // Spawn 6 dark collapsing Lunar Prisms around the player!
                                    let base = boss.spoke_angle;
                                    for i in 0..6 {
                                        let a = base + (i as f32) * std::f32::consts::TAU / 6.0;
                                        let lp = tangent_endpoint_on_globe(
                                            player_pos_snap,
                                            Vec2::new(a.cos(), a.sin()) * 240.0,
                                        );
                                        boss.lunar_prisms[i] = (lp, true);
                                    }
                                } else {
                                    for i in 0..6 {
                                        boss.lunar_prisms[i].1 = false;
                                    }
                                }
                            }
                            boss.spoke_angle += (0.55 + escalation as f32 * 0.04) * dt;
                            if boss.phase == 0 && !stunned {
                                // Solar Flare: 3 blazing flare corridors (Dash over!).
                                if player_alt < 0.14 {
                                    for i in 0..3 {
                                        let a = boss.spoke_angle + (i as f32) * std::f32::consts::TAU / 3.0;
                                        let end = tangent_endpoint_on_globe(
                                            boss.pos,
                                            Vec2::new(a.cos(), a.sin()) * 290.0,
                                        );
                                        if capsule_circle_intersect_globe(boss.pos, end, 7.5, player_pos_snap, player_r) {
                                            boss_beam_damage = boss_beam_damage.max(28.0 * weapon_scale);
                                        }
                                    }
                                }
                                boss.fire_timer -= dt;
                                if boss.fire_timer <= 0.0 {
                                    boss.fire_timer = 1.45;
                                    void_shockwave_origins.push((boss.pos, weapon_scale * 0.85));
                                }
                            } else if boss.phase == 1 {
                                // Lunar Curtain: 6 dark prisms converge slowly inward — mouse-clicking them detonates safe pockets!
                                for i in 0..6 {
                                    if !boss.lunar_prisms[i].1 {
                                        continue;
                                    }
                                    let to_p = nearest_globe_delta(boss.lunar_prisms[i].0, player_pos_snap);
                                    let dist = to_p.length();
                                    move_on_globe(&mut boss.lunar_prisms[i].0, to_p.normalize_or_zero() * 58.0 * dt);
                                    if dist < 24.0 + player_r {
                                        boss.lunar_prisms[i].1 = false;
                                        boss_beam_damage = boss_beam_damage.max(26.0 * weapon_scale);
                                    }
                                }
                            }
                        }
                        BossKind::Sentinel => {
                            let hp_pct = (boss.hp / boss.max_hp).clamp(0.0, 1.0);
                            let next_phase = if hp_pct > 0.60 {
                                0
                            } else if hp_pct > 0.30 {
                                1
                            } else {
                                2
                            };
                            if next_phase != boss.phase {
                                boss.phase = next_phase;
                                phase_changed = true;
                            }
                            let phase_scale = boss.phase as f32;
                            boss.radius = SENTINEL_RADIUS + phase_scale * 5.0;
                            boss.speed = SENTINEL_BASE_SPEED + phase_scale * 12.0;
                            boss.contact_damage = 35.0 + phase_scale * 7.0;
                            boss.shield_angle +=
                                SENTINEL_SHIELD_SPIN * (1.0 + phase_scale * 0.25) * dt;
                            boss.state_timer -= dt;
                            if boss.state_timer <= 0.0 {
                                let base_interval = match boss.phase {
                                    0 => 3.0,
                                    1 => 2.4,
                                    _ => 1.8,
                                };
                                boss.state_timer =
                                    (base_interval - escalation as f32 * 0.10).max(0.75);
                                let kind = match boss.phase {
                                    0 => EnemyKind::Drone,
                                    1 => EnemyKind::Dasher,
                                    _ => EnemyKind::Emitter,
                                };
                                let count = match boss.phase {
                                    0 => 2,
                                    1 => 1,
                                    _ => 3,
                                } + escalation;
                                for i in 0..boss.shield_hp.len() {
                                    if boss.shield_hp[i] > 0.0 {
                                        sentinel_fire_positions.push((
                                            Self::sentinel_shield_pos(boss, i),
                                            weapon_scale,
                                        ));
                                    }
                                }
                                add_spawn = Some((boss.pos, kind, count));
                            }
                        }
                        BossKind::Hydra => {
                            boss.lobe_orbit += HYDRA_ORBIT_SPEED * dt;
                            boss.hp = boss.lobe_hp[0] + boss.lobe_hp[1] + boss.lobe_hp[2];
                            let dead_count =
                                boss.lobe_hp.iter().filter(|&&h| h <= 0.0).count() as u8;
                            if dead_count != boss.phase {
                                boss.phase = dead_count;
                                phase_changed = true;
                            }
                            boss.speed = HYDRA_BODY_SPEED + dead_count as f32 * 18.0;
                            // Detect first-death per lobe.
                            for i in 0..3usize {
                                if boss.lobe_alive[i] && boss.lobe_hp[i] <= 0.0 {
                                    boss.lobe_alive[i] = false;
                                    lobes_died.push((Self::hydra_lobe_pos(boss, i), i));
                                }
                            }
                            // Periodic projectile volley from surviving lobes.
                            boss.fire_timer -= dt;
                            if boss.fire_timer <= 0.0 {
                                boss.fire_timer = (HYDRA_FIRE_INTERVAL
                                    - dead_count as f32 * 0.28
                                    - escalation as f32 * 0.04)
                                    .max(0.45);
                                let shot_count = 1 + escalation.min(5);
                                for i in 0..3usize {
                                    if boss.lobe_hp[i] > 0.0 {
                                        hydra_fire_positions.push((
                                            Self::hydra_lobe_pos(boss, i),
                                            shot_count,
                                            weapon_scale,
                                        ));
                                    }
                                }
                            }
                        }
                        BossKind::VoidPrism => {
                            let hp_pct = (boss.hp / boss.max_hp).clamp(0.0, 1.0);
                            let next_phase: u8 = if hp_pct > 0.50 { 0 } else { 1 };
                            if next_phase != boss.phase {
                                boss.phase = next_phase;
                                phase_changed = true;
                                trigger_void_ghost = true;
                            }
                            if boss.phase == 1 {
                                boss.speed = VOID_PRISM_P2_SPEED;
                                boss.contact_damage = VOID_PRISM_P2_CONTACT_DAMAGE;
                            }
                            boss.fire_timer -= dt;
                            if boss.fire_timer <= 0.0 {
                                let base_interval = if boss.phase == 0 {
                                    VOID_PRISM_SHOCKWAVE_INTERVAL_P1
                                } else {
                                    VOID_PRISM_SHOCKWAVE_INTERVAL_P2
                                };
                                boss.fire_timer =
                                    (base_interval - escalation as f32 * 0.05).max(0.55);
                                let wave_count = 1 + (escalation / 2).min(4);
                                void_shockwave_origins.push((boss.pos, weapon_scale));
                                let base_angle = boss.active_time * 0.7;
                                for i in 1..wave_count {
                                    let angle = base_angle
                                        + i as f32 * std::f32::consts::TAU / wave_count as f32;
                                    let mut origin = boss.pos;
                                    move_on_globe(
                                        &mut origin,
                                        Vec2::new(angle.cos(), angle.sin())
                                            * (VOID_PRISM_RADIUS + 46.0),
                                    );
                                    void_shockwave_origins.push((origin, weapon_scale));
                                }
                            }
                        }
                    }
                }
                BossState::Dying => {
                    boss.state_timer -= dt;
                    let init_radius = match boss.kind {
                        BossKind::PrismLattice => LATTICE_RADIUS,
                        BossKind::Sentinel => SENTINEL_RADIUS,
                        BossKind::MirrorSovereign => SOVEREIGN_RADIUS,
                        BossKind::Hydra => HYDRA_ORBIT_RADIUS + HYDRA_LOBE_RADIUS,
                        BossKind::ChronoEclipse => ECLIPSE_RADIUS,
                        BossKind::VoidPrism => VOID_PRISM_RADIUS,
                    };
                    let t = (boss.state_timer / BOSS_DEATH_TIME).clamp(0.0, 1.0);
                    boss.radius = init_radius * t;
                    if boss.state_timer <= 0.0 {
                        finish_death = true;
                    }
                }
            }
        }

        if let Some((a, b)) = boss_warp_trail {
            self.beams.push(Beam {
                start: a,
                end: b,
                life: 0.0,
                max_life: 0.35,
                thickness: 6.5,
                color: [1.0, 0.32, 0.84],
                is_echo: false,
            });
        }
        if let Some((origin, dir, dmg)) = boss_sniper_shot {
            let end = tangent_endpoint_on_globe(origin, dir * 560.0);
            self.beams.push(Beam {
                start: origin,
                end,
                life: 0.0,
                max_life: 0.28,
                thickness: 7.5,
                color: [1.0, 0.22, 0.68],
                is_echo: false,
            });
            self.audio_event_bits |= AUDIO_GHOST_SHOT;
            self.shake_amount = (self.shake_amount + 6.0).min(16.0);
            if self.player.iframe_timer <= 0.0
                && self.player.altitude < 0.15
                && capsule_circle_intersect_globe(origin, end, 9.0, self.player.pos, self.player.radius)
            {
                boss_beam_damage = boss_beam_damage.max(dmg);
            }
        }
        if boss_beam_damage > 0.0 && self.player.iframe_timer <= 0.0 {
            self.apply_damage_to_player(boss_beam_damage, DamageSource::BossContact);
            self.player.iframe_timer = IFRAME_DURATION;
            self.shake_amount += SHAKE_HIT_PX * 1.4;
        }
        if trigger_void_ghost && self.aim_active && self.aim_targets.is_empty() {
            self.aim_drill_cooldown = 0.0;
        }

        if activated {
            self.begin_boss_trial();
            self.shake_amount += 12.0;
        }
        if phase_changed {
            self.shake_amount += 6.0;
            self.audio_event_bits |= AUDIO_BOSS_PHASE;
        }
        if let Some((origin, kind, count)) = add_spawn {
            self.spawn_boss_adds(origin, kind, count, SENTINEL_RADIUS);
        }
        // Hydra: lobe death — spawn adds and particle burst for each dead lobe.
        for (lobe_pos, lobe_idx) in lobes_died {
            let add_kind = HYDRA_LOBE_ADDS[lobe_idx];
            self.spawn_boss_adds(lobe_pos, add_kind, 3, HYDRA_LOBE_RADIUS);
            self.shake_amount += 7.0;
            self.audio_event_bits |= AUDIO_BOSS_PHASE;
            let color = HYDRA_LOBE_COLORS[lobe_idx];
            for _ in 0..24 {
                let a = self.rng.angle();
                let speed = self.rng.range(100.0, 280.0);
                self.particles.push(Particle {
                    pos: lobe_pos,
                    vel: Vec2::new(a.cos(), a.sin()) * speed,
                    life: 0.0,
                    max_life: self.rng.range(0.5, 1.1),
                    color,
                    size: self.rng.range(2.0, 4.5),
                });
            }
        }
        // Sentinel: living shield satellites now fire targeted shots while summoning adds.
        let player_pos = self.player.pos;
        for (shield_pos, damage_scale) in sentinel_fire_positions {
            let dir = nearest_globe_delta(shield_pos, player_pos).normalize_or_zero();
            self.projectiles.push(Projectile {
                pos: shield_pos,
                vel: dir * BOSS_PROJ_SPEED * 1.08,
                radius: PROJ_RADIUS * 1.12,
                damage: BOSS_PROJ_DAMAGE * 0.75 * damage_scale,
                life: 0.0,
            });
        }
        // Hydra: fire a projectile from each surviving lobe toward the player.
        for (lobe_pos, shot_count, damage_scale) in hydra_fire_positions {
            let dir = nearest_globe_delta(lobe_pos, player_pos).normalize_or_zero();
            let base_angle = dir.y.atan2(dir.x);
            let half_spread = (shot_count.saturating_sub(1)) as f32 * 0.5;
            for shot in 0..shot_count {
                let angle = base_angle + (shot as f32 - half_spread) * 0.16;
                let shot_dir = Vec2::new(angle.cos(), angle.sin());
                self.projectiles.push(Projectile {
                    pos: lobe_pos,
                    vel: shot_dir * BOSS_PROJ_SPEED,
                    radius: PROJ_RADIUS,
                    damage: BOSS_PROJ_DAMAGE * damage_scale,
                    life: 0.0,
                });
            }
        }
        // Void Prism: emit a player-damaging shockwave ring.
        for (origin, damage_scale) in void_shockwave_origins {
            let phase = self.boss.as_ref().map(|b| b.phase).unwrap_or(0);
            let max_radius = VOID_PRISM_SHOCKWAVE_MAX_RADIUS * if phase == 1 { 1.25 } else { 1.0 };
            let duration = max_radius / 180.0;
            self.void_shockwaves.push(VoidShockwave {
                pos: origin,
                life: 0.0,
                max_life: duration,
                max_radius,
                damage: VOID_PRISM_SHOCKWAVE_DAMAGE * damage_scale,
                hit_player: false,
            });
            self.shake_amount += 3.0;
        }
        if finish_death {
            self.finish_boss_death();
        }

        // Hydra: check if all lobes dead → trigger dying state.
        if let Some(boss) = &mut self.boss {
            if boss.kind == BossKind::Hydra
                && boss.state == BossState::Active
                && boss.lobe_hp.iter().all(|&h| h <= 0.0)
            {
                self.start_boss_death();
            }
        }
    }

    pub(super) fn spawn_boss_adds(&mut self, origin: Vec2, kind: EnemyKind, count: u32, boss_radius: f32) {
        let base = self.rng.angle();
        for i in 0..count {
            let angle = base + i as f32 * std::f32::consts::TAU / count as f32;
            let dir = Vec2::new(angle.cos(), angle.sin());
            let mut pos = origin;
            move_on_globe(&mut pos, dir * (boss_radius + 26.0));
            self.spawn_enemy_near_pos(kind, pos);
        }
    }

    pub(super) fn start_boss_death(&mut self) {
        if let Some(boss) = &mut self.boss {
            boss.state = BossState::Dying;
            boss.state_timer = BOSS_DEATH_TIME;
            boss.hp = 0.0;
            boss.contact_damage = 0.0;
            boss.shield_hp = [0.0; 3];
            boss.lobe_hp = [0.0; 3];
            self.projectiles.clear();
            self.shake_amount += 16.0;
        }
    }

    pub(super) fn finish_boss_death(&mut self) {
        let Some(boss) = self.boss.take() else {
            return;
        };
        self.boss_trial = None;

        self.record_finale_kill();
        self.boss_kills += 1;
        self.blitz_clear();
        self.boss_breather_timer = BOSS_POST_BREATHER;
        self.shake_amount += 18.0;
        self.screen_flash = self.screen_flash.max(0.90);
        self.hit_stop_pulse = self.hit_stop_pulse.max(0.85);
        self.push_popup(boss.pos, boss.max_hp.min(99999.0), POPUP_BREAK);

        // Breaking the Void Prism pays a bonus and a relic, but the
        // final minute is still a survival challenge.
        if boss.kind == BossKind::VoidPrism && !self.endless_mode && !self.is_rush() && !self.is_blitz() {
            self.void_cleared = true;
        }
        if !self.dead {
            self.pending_relic_chests += 1;
            self.check_for_level_up();
        }

        for _ in 0..44 {
            let angle = self.rng.angle();
            let speed = self.rng.range(120.0, 360.0);
            self.particles.push(Particle {
                pos: boss.pos,
                vel: Vec2::new(angle.cos(), angle.sin()) * speed,
                life: 0.0,
                max_life: self.rng.range(0.65, 1.35),
                color: [1.0, self.rng.range(0.45, 0.95), self.rng.range(0.25, 0.9)],
                size: self.rng.range(2.0, 5.0),
            });
        }

        let reward_gem_count = if self.is_rush() || self.is_blitz() {
            BOSS_REWARD_GEM_BASE_COUNT
        } else {
            BOSS_REWARD_GEM_BASE_COUNT * BOSS_REWARD_MULTIPLIER
        };
        for i in 0..reward_gem_count {
            let angle = i as f32 * std::f32::consts::TAU / reward_gem_count as f32;
            let ring = i / BOSS_REWARD_GEM_BASE_COUNT;
            let mut pos = boss.pos;
            move_on_globe(
                &mut pos,
                Vec2::new(angle.cos(), angle.sin()) * (38.0 + ring as f32 * 14.0),
            );
            self.gems.push(XpGem {
                pos,
                value: 3,
                life: 0.0,
            });
        }
    }

    pub(super) fn update_void_shockwaves(&mut self, dt: f32) {
        let player_pos = self.player.pos;
        let player_r = self.player.radius;
        let player_alt = self.player.altitude;
        let iframe = self.player.iframe_timer;
        let mut hit_damage = 0.0f32;
        for sw in &mut self.void_shockwaves {
            let prev_r = sw.current_radius();
            sw.life += dt;
            let curr_r = sw.current_radius();
            if !sw.hit_player && iframe <= 0.0 && player_alt < 0.14 {
                let dist = nearest_globe_delta(sw.pos, player_pos).length();
                if dist >= prev_r - player_r && dist <= curr_r + player_r {
                    sw.hit_player = true;
                    hit_damage += sw.damage;
                }
            }
        }
        self.void_shockwaves.retain(|sw| sw.life < sw.max_life);
        if hit_damage > 0.0 {
            self.apply_damage_to_player(hit_damage, DamageSource::VoidShockwave);
            self.player.iframe_timer = VOID_SHOCKWAVE_IFRAME_DURATION;
            self.shake_amount += 4.0;
        }
    }

    pub(super) fn sentinel_shield_pos(boss: &Boss, idx: usize) -> Vec2 {
        let angle = boss.shield_angle + idx as f32 * std::f32::consts::TAU / 3.0;
        let mut pos = boss.pos;
        move_on_globe(
            &mut pos,
            Vec2::new(angle.cos(), angle.sin()) * SENTINEL_SHIELD_ORBIT,
        );
        pos
    }

    pub(super) fn sentinel_ray_shield_hit(
        &self,
        cur_pos: Vec2,
        cur_dir: Vec2,
        max_dist: f32,
        cap_half: f32,
        skip_shield: Option<usize>,
    ) -> Option<(f32, usize, Vec2, Vec2)> {
        let boss = self.boss.as_ref()?;
        if boss.state != BossState::Active || boss.kind != BossKind::Sentinel || boss.hp <= 0.0 {
            return None;
        }
        let o_b = nearest_globe_delta(boss.pos, cur_pos);
        let d_b = parallel_transport_2d(cur_pos, boss.pos, cur_dir).normalize_or_zero();
        let s_boss = ray_circle_first_hit(o_b, d_b, max_dist, Vec2::ZERO, boss.radius + cap_half)
            .map(|(s, _, _)| s);

        let mut best: Option<(f32, usize, Vec2, Vec2)> = None;
        for i in 0..boss.shield_hp.len() {
            if boss.shield_hp[i] <= 0.0 || Some(i) == skip_shield {
                continue;
            }
            let shield_pos = Self::sentinel_shield_pos(boss, i);
            let o_s = nearest_globe_delta(shield_pos, cur_pos);
            let d_s = parallel_transport_2d(cur_pos, shield_pos, cur_dir).normalize_or_zero();
            if d_s.length_squared() < 1e-6 {
                continue;
            }
            if let Some((s_shield, hit_local, normal)) = ray_circle_first_hit(
                o_s,
                d_s,
                max_dist,
                Vec2::ZERO,
                SENTINEL_SHIELD_RADIUS + cap_half,
            ) {
                if s_boss.is_none_or(|sb| s_shield <= sb)
                    && best.as_ref().is_none_or(|(bs, _, _, _)| s_shield < *bs)
                {
                    let hit_pos = tangent_endpoint_on_globe(shield_pos, hit_local);
                    let d_refl_s = (d_s - 2.0 * d_s.dot(normal) * normal).normalize_or_zero();
                    let refl_dir =
                        parallel_transport_2d(shield_pos, hit_pos, d_refl_s).normalize_or_zero();
                    best = Some((s_shield, i, hit_pos, refl_dir));
                }
            }
        }
        best
    }

    pub(super) fn damage_sentinel_shield(&mut self, shield_idx: usize, damage: f32) -> Option<(Vec2, bool)> {
        let boss = self.boss.as_mut()?;
        if boss.state != BossState::Active || boss.kind != BossKind::Sentinel {
            return None;
        }
        if shield_idx >= boss.shield_hp.len() || boss.shield_hp[shield_idx] <= 0.0 {
            return None;
        }
        let shield_pos = Self::sentinel_shield_pos(boss, shield_idx);
        let before = boss.shield_hp[shield_idx];
        boss.shield_hp[shield_idx] = (before - damage).max(0.0);
        self.total_damage_dealt += before - boss.shield_hp[shield_idx];
        let just_broken = boss.shield_hp[shield_idx] <= 0.0;
        self.hit_flash_positions.push(shield_pos);
        Some((shield_pos, just_broken))
    }

    /// Returns Some((impact_pos, shield_broken)) on hit, None on miss.
    /// Deduplicates hits across segments of one logical ray via `hit_boss_body` / `hit_hydra_lobes`.
    pub(super) fn damage_boss_with_beam_dedup(
        &mut self,
        start: Vec2,
        end: Vec2,
        cap_half: f32,
        damage: f32,
        hit_boss_body: &mut bool,
        hit_hydra_lobes: &mut [bool; 3],
        skip_sentinel_shield: Option<usize>,
    ) -> Option<(Vec2, bool)> {
        let locked = self.boss_core_locked();
        let boss = self.boss.as_mut()?;
        if boss.state != BossState::Active || boss.hp <= 0.0 {
            return None;
        }
        // While sealed the core cannot take damage, but Sentinel's orbiting
        // shields are still valid targets for stripping before the burn.
        if locked && boss.kind != BossKind::Sentinel {
            return None;
        }
        let core_damage = damage * if boss.stun_timer > 0.0 { 1.75 } else { 1.0 };

        let ray_delta = nearest_globe_delta(start, end);
        let ray_len = ray_delta.length();
        let ray_dir = if ray_len > 1e-4 {
            ray_delta / ray_len
        } else {
            Vec2::X
        };

        match boss.kind {
            BossKind::Sentinel => {
                let mut best_shield: Option<(f32, usize, Vec2)> = None;
                for i in 0..boss.shield_hp.len() {
                    if boss.shield_hp[i] <= 0.0 || Some(i) == skip_sentinel_shield {
                        continue;
                    }
                    let shield_pos = Self::sentinel_shield_pos(boss, i);
                    let o_s = nearest_globe_delta(shield_pos, start);
                    let d_s = parallel_transport_2d(start, shield_pos, ray_dir).normalize_or_zero();
                    if let Some((s, _, _)) = ray_circle_first_hit(
                        o_s,
                        d_s,
                        ray_len,
                        Vec2::ZERO,
                        SENTINEL_SHIELD_RADIUS + cap_half,
                    ) {
                        if best_shield.is_none_or(|(bs, _, _)| s < bs) {
                            best_shield = Some((s, i, shield_pos));
                        }
                    }
                }
                let o_b = nearest_globe_delta(boss.pos, start);
                let d_b = parallel_transport_2d(start, boss.pos, ray_dir).normalize_or_zero();
                let s_boss = if *hit_boss_body {
                    None
                } else {
                    ray_circle_first_hit(o_b, d_b, ray_len, Vec2::ZERO, boss.radius + cap_half)
                        .map(|(s, _, _)| s)
                };

                if let Some((s_shield, idx, shield_pos)) = best_shield {
                    if s_boss.is_none_or(|sb| s_shield <= sb) {
                        let before = boss.shield_hp[idx];
                        boss.shield_hp[idx] = (before - damage).max(0.0);
                        self.total_damage_dealt += before - boss.shield_hp[idx];
                        let just_broken = boss.shield_hp[idx] <= 0.0;
                        self.hit_flash_positions.push(shield_pos);
                        return Some((shield_pos, just_broken));
                    }
                }
            }
            BossKind::Hydra => {
                let mut best_lobe: Option<(f32, usize, Vec2)> = None;
                for i in 0..3usize {
                    if boss.lobe_hp[i] <= 0.0 || hit_hydra_lobes[i] {
                        continue;
                    }
                    let lobe_pos = Self::hydra_lobe_pos(boss, i);
                    if capsule_circle_intersect_globe(
                        start,
                        end,
                        cap_half,
                        lobe_pos,
                        HYDRA_LOBE_RADIUS,
                    ) {
                        let o_l = nearest_globe_delta(lobe_pos, start);
                        let d_l =
                            parallel_transport_2d(start, lobe_pos, ray_dir).normalize_or_zero();
                        let s = ray_circle_first_hit(
                            o_l,
                            d_l,
                            ray_len,
                            Vec2::ZERO,
                            HYDRA_LOBE_RADIUS + cap_half,
                        )
                        .map(|(s, _, _)| s)
                        .unwrap_or(0.0);
                        if best_lobe.is_none_or(|(bl, _, _)| s < bl) {
                            best_lobe = Some((s, i, lobe_pos));
                        }
                    }
                }
                if let Some((_, i, lobe_pos)) = best_lobe {
                    hit_hydra_lobes[i] = true;
                    let before = boss.lobe_hp[i];
                    boss.lobe_hp[i] = (before - core_damage).max(0.0);
                    let applied = before - boss.lobe_hp[i];
                    boss.hp = boss.lobe_hp.iter().sum();
                    self.credit_boss_damage(applied);
                    self.hit_flash_positions.push(lobe_pos);
                    return Some((lobe_pos, false));
                }
                return None;
            }
            BossKind::VoidPrism
            | BossKind::PrismLattice
            | BossKind::MirrorSovereign
            | BossKind::ChronoEclipse => {}
        }
        if !locked && !*hit_boss_body
            && capsule_circle_intersect_globe(start, end, cap_half, boss.pos, boss.radius)
        {
            *hit_boss_body = true;
            let pos = boss.pos;
            let before = boss.hp;
            boss.hp = (before - core_damage).max(0.0);
            let applied = before - boss.hp;
            self.credit_boss_damage(applied);
            self.hit_flash_positions.push(pos);
            return Some((pos, false));
        }
        None
    }

    /// Returns Some((impact_pos, lobe_just_died)) on hit, None on miss.
    pub(super) fn damage_boss_with_beam(
        &mut self,
        start: Vec2,
        end: Vec2,
        cap_half: f32,
        damage: f32,
    ) -> Option<(Vec2, bool)> {
        let mut hit_boss = false;
        let mut hit_lobes = [false; 3];
        self.damage_boss_with_beam_dedup(
            start,
            end,
            cap_half,
            damage,
            &mut hit_boss,
            &mut hit_lobes,
            None,
        )
    }

    pub(super) fn fire_shield_break_burst(&mut self, shield_pos: Vec2) {
        self.audio_event_bits |= AUDIO_SHIELD_BREAK;
        self.screen_flash = self.screen_flash.max(0.55);
        self.hit_stop_pulse = self.hit_stop_pulse.max(0.60);
        self.push_popup(shield_pos, SENTINEL_SHIELD_HP, POPUP_BREAK);
        let damage_scale = 1.0 + self.rank_pressure() * BOSS_WEAPON_DAMAGE_RANK_MULT;
        for i in 0..BOSS_SHIELD_BURST_COUNT {
            let angle = (i as f32 / BOSS_SHIELD_BURST_COUNT as f32) * std::f32::consts::TAU;
            let dir = Vec2::new(angle.cos(), angle.sin());
            self.projectiles.push(Projectile {
                pos: shield_pos,
                vel: dir * BOSS_PROJ_SPEED,
                radius: PROJ_RADIUS,
                damage: BOSS_PROJ_DAMAGE * 0.6 * damage_scale,
                life: 0.0,
            });
        }
        self.shake_amount += 4.0;
        for _ in 0..20 {
            let a = self.rng.angle();
            let speed = self.rng.range(90.0, 240.0);
            self.particles.push(Particle {
                pos: shield_pos,
                vel: Vec2::new(a.cos(), a.sin()) * speed,
                life: 0.0,
                max_life: self.rng.range(0.4, 0.9),
                color: [1.0, 0.75, 0.3],
                size: self.rng.range(2.0, 4.5),
            });
        }
    }

    pub(super) fn damage_boss_with_secondary_beam(
        &mut self,
        start: Vec2,
        end: Vec2,
        cap_half: f32,
        damage: f32,
    ) -> bool {
        if let Some((impact, shield_broken)) =
            self.damage_boss_with_beam(start, end, cap_half, damage)
        {
            if shield_broken {
                self.fire_shield_break_burst(impact);
            }
            return true;
        }
        false
    }

    pub(super) fn damage_boss_area(&mut self, origin: Vec2, radius: f32, damage: f32, boss_mult: f32) -> u32 {
        if self.boss_core_locked() {
            return 0;
        }
        let Some(boss) = &mut self.boss else {
            return 0;
        };
        if boss.state != BossState::Active {
            return 0;
        }

        let mut hits = 0;
        let mut applied = 0.0;
        let stun_mult = if boss.stun_timer > 0.0 { 1.75 } else { 1.0 };
        match boss.kind {
            BossKind::Hydra => {
                for i in 0..3usize {
                    if boss.lobe_hp[i] <= 0.0 {
                        continue;
                    }
                    let lp = Self::hydra_lobe_pos(boss, i);
                    let d = globe_distance(lp, origin);
                    if d <= radius + HYDRA_LOBE_RADIUS {
                        let falloff = (1.0 - d / radius.max(1.0)).clamp(0.0, 1.0);
                        let before = boss.lobe_hp[i];
                        boss.lobe_hp[i] = (before
                            - damage * boss_mult * stun_mult * (0.45 + 0.55 * falloff))
                            .max(0.0);
                        applied += before - boss.lobe_hp[i];
                        self.hit_flash_positions.push(lp);
                        hits += 1;
                    }
                }
                boss.hp = boss.lobe_hp.iter().sum();
            }
            BossKind::Sentinel
            | BossKind::VoidPrism
            | BossKind::PrismLattice
            | BossKind::MirrorSovereign
            | BossKind::ChronoEclipse => {
                let d = globe_distance(boss.pos, origin);
                if d <= radius + boss.radius {
                    let falloff = (1.0 - d / radius.max(1.0)).clamp(0.0, 1.0);
                    let before = boss.hp.max(0.0);
                    boss.hp -= damage * boss_mult * stun_mult * (0.45 + 0.55 * falloff);
                    applied += before - boss.hp.max(0.0);
                    self.hit_flash_positions.push(boss.pos);
                    hits += 1;
                }
            }
        }
        self.credit_boss_damage(applied);
        hits
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn area_damage_counts_stun_and_caps_overkill() {
        let mut g = Game::new(1280.0, 720.0, 42);
        let mut boss = make_boss_shell(BossKind::Sentinel, Vec2::ZERO, 30.0, 100.0, 0.0, 0.0);
        boss.state = BossState::Active;
        boss.stun_timer = 1.0;
        g.boss = Some(boss);
        assert_eq!(g.damage_area(Vec2::ZERO, 64.0, 40.0, 0.0, 0.0, 0.5), 1);
        assert_eq!(g.total_damage_dealt(), 35.0);
        g.damage_area(Vec2::ZERO, 64.0, 1000.0, 0.0, 0.0, 0.5);
        assert_eq!(g.total_damage_dealt(), 100.0);
    }

    #[test]
    fn area_damage_counts_only_remaining_hydra_lobe_health() {
        let mut g = Game::new(1280.0, 720.0, 42);
        let mut boss = make_boss_shell(BossKind::Hydra, Vec2::ZERO, 78.0, 300.0, 0.0, 0.0);
        boss.state = BossState::Active;
        boss.lobe_hp = [0.0, 31.0, 77.0];
        g.boss = Some(boss);
        assert_eq!(g.damage_boss_area(Vec2::ZERO, 128.0, 1000.0, 1.0), 2);
        assert_eq!(g.total_damage_dealt(), 108.0);
    }
}
