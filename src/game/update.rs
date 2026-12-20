//! Main per-frame simulation loop and Prism Obelisk globe objective updates.

use super::*;

impl Game {
    fn finish_player_death(&mut self) {
        self.player.hp = 0.0;
        self.dead = true;
        self.leveling_up = false;
        self.score = self.compute_score();
        self.build_draw_buffers();
    }

    pub fn update(&mut self, raw_dt: f32) {
        self.audio_beam_count = 0;
        self.audio_kill_count = 0;
        self.audio_gem_count = 0;
        self.audio_event_bits = 0;
        self.cascade_rays = 0;
        self.hit_stop_pulse = 0.0;

        if self.leveling_up || self.dead {
            self.raw_popups.clear();
            self.popup_buf.clear();
            return;
        }

        self.sync_player_frame_from_pos();

        // RMB / Q Dead-Eye Overdrive trigger (when 100% charged; falls back cleanly to Dash otherwise).
        if self.overdrive_input {
            self.overdrive_input = false;
            if self.overdrive_charge >= 0.999 && self.deadeye_timer <= 0.0 {
                self.overdrive_charge = 0.0;
                self.deadeye_timer = DEADEYE_DURATION;
                self.deadeye_locks.clear();
                self.audio_event_bits |= AUDIO_DEADEYE_START;
                self.screen_flash = self.screen_flash.max(0.45);
                self.shake_amount = (self.shake_amount + 4.0).min(14.0);
            } else if self.player.dash_cooldown <= 0.0 {
                self.dash_input = true;
            }
        }

        let deadeye_was_active = self.deadeye_timer > 0.0;
        if self.deadeye_timer > 0.0 {
            self.deadeye_timer = (self.deadeye_timer - raw_dt).max(0.0);
        }
        // World time dilates smoothly during Prismatic Dead-Eye while aim cursor moves at full speed!
        let dt = if deadeye_was_active {
            raw_dt * DEADEYE_TIME_SCALE
        } else {
            raw_dt
        };

        let rush = self.is_rush();
        let session_length = if rush { RUSH_LENGTH } else { SESSION_LENGTH };
        self.time += dt;
        if rush {
            self.time = self.time.min(session_length);
        }
        self.record_rank_timeline();
        self.hit_flash_positions.clear();
        self.raw_popups.clear();

        // Decay visual flashes & kill streak combo timer.
        self.screen_flash = (self.screen_flash - raw_dt * 2.6).max(0.0);
        self.damage_flash = (self.damage_flash - raw_dt * 3.2).max(0.0);
        if self.kill_streak_timer > 0.0 {
            self.kill_streak_timer = (self.kill_streak_timer - dt).max(0.0);
            if self.kill_streak_timer <= 0.0 {
                self.kill_streak = 0;
            }
        }

        // i-frame cooldown.
        if self.player.iframe_timer > 0.0 {
            self.player.iframe_timer -= dt;
        }

        // Decay Resonance Surge hold window & energy smoothly when not engaging aim targets.
        if self.surge_hold_timer > 0.0 {
            self.surge_hold_timer = (self.surge_hold_timer - dt).max(0.0);
        } else if self.surge_energy > 0.0 {
            self.surge_energy = (self.surge_energy - SURGE_DECAY_RATE * dt).max(0.0);
        }

        // Dash cooldown (ticks faster while Resonance Surge is active!).
        if self.player.dash_cooldown > 0.0 {
            let surge_dash_rate = 1.0 + self.surge_tier() as f32 * 0.25;
            self.player.dash_cooldown =
                (self.player.dash_cooldown - dt * surge_dash_rate).max(0.0);
        }

        // Dash active — distance scales strongly with PhaseStep + Momentum + PhaseBlade core,
        // carving a luminous chromatic warp ribbon that slices enemies crossed!
        let prev_player_pos = self.player.pos;
        let prev_player_frame = self.player_frame;
        if self.player.dash_timer > 0.0 {
            self.player.dash_timer -= dt;
            let seg_start = self.player.pos;
            let dur = self.player.dash_duration_active.max(0.05);
            let speed = self.player.dash_distance_active / dur;
            self.move_player_frame(self.player.dash_dir * speed * dt);
            let seg_end = self.player.pos;

            // Chromatic Warp Ribbon beam + dash-through slicing damage!
            let phase_lvl = self.inventory.level(ShardKind::PhaseStep) as f32;
            let core_slice_mult = if self.prism_core == PrismCore::PhaseBlade {
                2.0
            } else {
                1.0
            };
            let slice_dmg = (95.0 + self.rank as f32 * 14.0 + phase_lvl * 38.0)
                * core_slice_mult
                * self.global_damage_mult();
            let slice_thick = 10.0 + phase_lvl * 2.2;
            self.beams.push(Beam {
                start: seg_start,
                end: seg_end,
                life: 0.0,
                max_life: 0.24 + phase_lvl * 0.03,
                thickness: slice_thick * 0.45,
                color: if self.prism_core == PrismCore::PhaseBlade {
                    [0.36, 1.0, 0.88]
                } else {
                    [0.52, 0.94, 1.0]
                },
                is_echo: false,
            });
            for e in &mut self.enemies {
                if e.hp > 0.0
                    && capsule_circle_intersect_globe(
                        seg_start,
                        seg_end,
                        slice_thick,
                        e.pos,
                        e.radius,
                    )
                {
                    e.hp -= slice_dmg;
                    self.total_damage_dealt += slice_dmg;
                    if e.kind == EnemyKind::Reflector {
                        e.shield_broken_timer = e.shield_broken_timer.max(3.5);
                    }
                    self.hit_flash_positions.push(e.pos);
                }
            }
        } else if self.dash_input && self.player.dash_cooldown <= 0.0 {
            // Start dash if there's a movement direction.
            let dir = if self.input.length_squared() > 0.01 {
                self.input.normalize()
            } else {
                Vec2::new(1.0, 0.0) // default right
            };
            let phase_step = self.inventory.level(ShardKind::PhaseStep);
            let dash_start_pos = self.player.pos;
            let dash_dist = self.dash_distance_px();
            let dash_dur = self.dash_duration_sec();
            self.player.dash_dir = dir;
            self.player.dash_distance_active = dash_dist;
            self.player.dash_duration_active = dash_dur;
            self.player.dash_timer = dash_dur;
            self.player.dash_cooldown = self.dash_cooldown_duration();
            self.player.iframe_timer =
                dash_dur + phase_step as f32 * PHASE_STEP_IFRAME_PER_LEVEL;
            // Every dash launches a jump arc; Phase Step extends hang time.
            let phase_step_lvl = self.inventory.level(ShardKind::PhaseStep) as f32;
            self.jump_timer = JUMP_DURATION * (1.0 + phase_step_lvl * 0.35);
            self.emit_dash_blast(dash_start_pos, dir);
            self.artifact_dash(dash_start_pos);
            // Phase Step L3+: leave a brief particle afterimage at the start position.
            if phase_step >= 3 {
                for _ in 0..8 {
                    let a = self.rng.angle();
                    self.particles.push(Particle {
                        pos: dash_start_pos,
                        vel: Vec2::new(a.cos(), a.sin()) * self.rng.range(30.0, 90.0),
                        life: 0.0,
                        max_life: 0.32,
                        color: [0.55, 1.0, 0.85],
                        size: self.rng.range(2.5, 5.0),
                    });
                }
            }
            if self
                .inventory
                .has_evolution(EvolutionKind::AfterimageEngine)
            {
                for delay in AFTERIMAGE_ENGINE_DELAYS {
                    self.pending_afterimages
                        .push((self.time + delay, dash_start_pos));
                }
                for _ in 0..AFTERIMAGE_ENGINE_PARTICLES {
                    let a = self.rng.angle();
                    self.particles.push(Particle {
                        pos: dash_start_pos,
                        vel: Vec2::new(a.cos(), a.sin()) * self.rng.range(45.0, 150.0),
                        life: 0.0,
                        max_life: 0.42,
                        color: [1.0, 0.72, 0.36],
                        size: self.rng.range(3.0, 6.5),
                    });
                }
            }
        }
        self.dash_input = false; // consume

        // Screen shake decay.
        self.shake_amount *= (1.0 - SHAKE_DECAY * dt).max(0.0);
        if self.shake_amount > 0.1 {
            let ax = self.rng.range(-1.0, 1.0) * self.shake_amount;
            let ay = self.rng.range(-1.0, 1.0) * self.shake_amount;
            self.shake_offset = Vec2::new(ax, ay);
        } else {
            self.shake_amount = 0.0;
            self.shake_offset = Vec2::ZERO;
        }

        // Movement (suppressed during dash).
        if self.player.dash_timer <= 0.0 {
            let player_step = self.input * self.effective_player_speed() * dt;
            self.move_player_frame(player_step);
        }
        if dt > 1e-4 {
            self.player_vel = parallel_transport_2d(prev_player_pos, self.player.pos, self.player_vel);
            let inst_vel = -nearest_globe_delta(self.player.pos, prev_player_pos) / dt;
            self.player_vel = self.player_vel * 0.8 + inst_vel * 0.2;
        }
        self.camera = self.player.pos;

        // --- Jump arc (triggered by dash) ---
        let was_airborne = self.player.altitude > 0.1;
        if self.jump_timer > 0.0 {
            self.jump_timer = (self.jump_timer - dt).max(0.0);
            let phase_step_lvl = self.inventory.level(ShardKind::PhaseStep) as f32;
            let arc_duration = JUMP_DURATION * (1.0 + phase_step_lvl * 0.35);
            let t = self.jump_timer / arc_duration;
            self.player.altitude = (t * std::f32::consts::PI).sin();
        } else {
            self.player.altitude = 0.0;
        }
        // Landing: brief dust ring when touching back down.
        if was_airborne && self.player.altitude <= 0.05 {
            for _ in 0..7 {
                let a = self.rng.angle();
                self.particles.push(Particle {
                    pos: self.player.pos,
                    vel: Vec2::new(a.cos(), a.sin()) * self.rng.range(35.0, 100.0),
                    life: 0.0,
                    max_life: self.rng.range(0.10, 0.20),
                    color: [0.65, 0.82, 1.0],
                    size: self.rng.range(1.2, 3.0),
                });
            }
        }

        // Wave clear banner timer.
        if self.wave_clear_timer > 0.0 {
            self.wave_clear_timer -= dt;
        }

        // Wave system with adaptive breather.
        let last_wave = self.wave;
        let in_breather = if rush {
            // Derive the route and wave clocks from run time, so frame-rate
            // differences don't move the course windows relative to bosses.
            self.wave = ((self.time / RUSH_WAVE) as u32).min((RUSH_LENGTH / RUSH_WAVE) as u32 - 1);
            self.wave_timer = self.time - self.wave as f32 * RUSH_WAVE;
            self.wave_timer > RUSH_WAVE - 1.0
        } else {
            self.wave_timer += dt;
            let breather = self.breather_for_shape(self.wave_shape());
            if self.wave_timer >= WAVE_DURATION + breather {
                self.wave_timer = 0.0;
                self.wave += 1;
            }
            self.wave_timer > WAVE_DURATION
        };
        if self.wave != last_wave {
            self.wave_clear_timer = WAVE_CLEAR_BANNER_DURATION;
            self.wave_event_fired = false;
            self.maybe_fire_wave_event();
        }

        if self.boss_breather_timer > 0.0 {
            self.boss_breather_timer = (self.boss_breather_timer - dt).max(0.0);
        }
        if rush {
            self.update_rush_boss_window();
            self.update_rifts(prev_player_pos);
        } else {
            self.maybe_spawn_lattice();
            self.maybe_spawn_sentinel();
            self.maybe_spawn_sovereign();
            self.maybe_spawn_hydra();
            self.maybe_spawn_eclipse();
            self.maybe_spawn_void_prism();
            self.maybe_spawn_endless_boss();
        }
        // A dash, rift burst or precision shot can hit before the boss AI
        // checks for destroyed Hydra lobes. Commit the same seal floors here.
        self.reconcile_boss_trial();
        self.update_boss(dt);
        self.advance_boss_trial(dt);
        self.update_void_shockwaves(dt);
        if !rush {
            self.update_obelisk(dt);
        }

        self.spawn_directed_wave(dt, in_breather);

        // Enemy AI.
        let player_pos = self.player.pos;
        let minute = self.time / 60.0;
        let void_pull_pos: Option<Vec2> = self.boss.as_ref().and_then(|b| {
            (b.kind == BossKind::VoidPrism && b.state == BossState::Active && b.phase >= 1)
                .then_some(b.pos)
        });
        let mut new_void_shells: Vec<VoidShell> = Vec::new();
        let mut gravity_wells: Vec<Vec2> = Vec::new();
        let mut weaver_links: Vec<(u32, Vec2)> = Vec::new();
        let player_vel_snap = self.player_vel;
        // One predicted position per tick. Cap the lead during a phase dash.
        let intercept = tangent_endpoint_on_globe(
            player_pos,
            (player_vel_snap * 0.30).clamp_length_max(125.0),
        );
        for e in &mut self.enemies {
            if e.spawn_grace > 0.0 {
                e.spawn_grace = (e.spawn_grace - dt).max(0.0);
            }
            // Frost slow, Chromatic Prism Mark, and Reflector broken-shield decay.
            if e.slow_timer > 0.0 {
                e.slow_timer -= dt;
            }
            if e.prism_mark_timer > 0.0 {
                e.prism_mark_timer = (e.prism_mark_timer - dt).max(0.0);
            }
            if e.shield_broken_timer > 0.0 {
                e.shield_broken_timer = (e.shield_broken_timer - dt).max(0.0);
            }
            let speed_mult = if e.slow_timer > 0.0 {
                FROST_SLOW_FACTOR
            } else {
                1.0
            };
            match e.state {
                EnemyState::Formation { bank } => swarms::steer(e, bank, intercept, dt * speed_mult),
                EnemyState::Drifting => {
                    let to_player = nearest_globe_delta(e.pos, player_pos);
                    let dir = to_player.normalize_or_zero();

                    match e.kind {
                        EnemyKind::Orbiter => {
                            let catch_radius = if e.charge_dir.x > 10.0 {
                                e.charge_dir.x + 18.0
                            } else {
                                150.0
                            };
                            if to_player.length() < catch_radius {
                                e.state = EnemyState::Orbiting;
                                e.state_timer = 0.0;
                            } else {
                                move_on_globe(&mut e.pos, dir * e.speed * speed_mult * dt);
                            }
                        }
                        EnemyKind::Dasher => {
                            move_on_globe(&mut e.pos, dir * e.speed * speed_mult * dt);
                            if to_player.length() < 250.0 {
                                e.state = EnemyState::Telegraphing;
                                // Telegraph shortens late-game: 0.45s base, 0.35s after wave 10.
                                let telegraph = if self.wave >= 10 { 0.35 } else { 0.45 };
                                e.state_timer = telegraph;
                                e.charge_dir = dir;
                            }
                        }
                        EnemyKind::Emitter => {
                            move_on_globe(&mut e.pos, dir * e.speed * speed_mult * dt);
                            if to_player.length() < EMITTER_RANGE {
                                e.state = EnemyState::Shooting;
                                e.state_timer = EMITTER_FIRE_INTERVAL;
                            }
                        }
                        EnemyKind::Pulsar => {
                            e.state_timer += dt;
                            move_on_globe(&mut e.pos, dir * e.speed * speed_mult * dt);
                            if e.state_timer >= PULSAR_DRIFT_TIME {
                                e.state = EnemyState::Pulsing;
                                e.state_timer = PULSAR_PULSE_TIME;
                                e.radius = PULSAR_IDLE_RADIUS;
                            }
                        }
                        EnemyKind::Umbra => {
                            e.state_timer += dt;
                            let perp = Vec2::new(-dir.y, dir.x);
                            let weave =
                                perp * (e.state_timer * UMBRA_WEAVE_FREQ).sin() * UMBRA_WEAVE_SPEED;
                            move_on_globe(&mut e.pos, (dir * e.speed + weave) * speed_mult * dt);
                        }
                        EnemyKind::Reflector => {
                            // Tracks player with frontal mirror shield facing dir (stored in charge_dir).
                            e.charge_dir = dir;
                            move_on_globe(&mut e.pos, dir * e.speed * speed_mult * dt);
                        }
                        EnemyKind::Anchor => {
                            move_on_globe(&mut e.pos, dir * e.speed * speed_mult * dt);
                            if to_player.length() < 210.0 {
                                e.state = EnemyState::Anchored;
                                e.state_timer = 0.0;
                            }
                        }
                        EnemyKind::Stalker => {
                            e.state_timer += dt;
                            move_on_globe(&mut e.pos, dir * e.speed * speed_mult * dt);
                            if e.state_timer >= 2.6 && to_player.length() < 340.0 && to_player.length() > 80.0 {
                                e.state = EnemyState::Blinking;
                                e.state_timer = 0.65;
                                // Predict 135 px ahead of the player's current movement vector!
                                let lead = if player_vel_snap.length_squared() > 900.0 {
                                    player_vel_snap.normalize() * 135.0
                                } else {
                                    -dir * 110.0
                                };
                                e.charge_dir = tangent_endpoint_on_globe(player_pos, lead);
                            }
                        }
                        EnemyKind::Carrier => {
                            e.state = EnemyState::Fleeing;
                            e.state_timer = 10.5;
                            let perp = Vec2::new(-dir.y, dir.x);
                            e.charge_dir = (perp * 0.85 - dir * 0.5).normalize_or_zero();
                        }
                        EnemyKind::Weaver => {
                            // Gently sweeps across the arena while holding its laser tether partner.
                            e.state_timer += dt;
                            let perp = Vec2::new(-dir.y, dir.x);
                            let sweep = perp * (e.state_timer * 1.1).sin() * 34.0;
                            move_on_globe(&mut e.pos, (dir * e.speed + sweep) * speed_mult * dt);
                            if e.link_id > 0 {
                                weaver_links.push((e.link_id, e.pos));
                            }
                        }
                        _ => {
                            move_on_globe(&mut e.pos, dir * e.speed * speed_mult * dt);
                        }
                    }
                }
                EnemyState::Blinking => {
                    e.state_timer -= dt;
                    if e.state_timer <= 0.0 {
                        e.pos = e.charge_dir;
                        e.state = EnemyState::Charging;
                        e.state_timer = 0.34;
                        e.charge_dir = nearest_globe_delta(e.pos, player_pos).normalize_or_zero();
                    }
                }
                EnemyState::Anchored => {
                    e.state_timer += dt;
                    gravity_wells.push(e.pos);
                    if globe_distance(e.pos, player_pos) > 300.0 {
                        e.state = EnemyState::Drifting;
                    }
                }
                EnemyState::Fleeing => {
                    e.state_timer -= dt;
                    let from_player = nearest_globe_delta(player_pos, e.pos).normalize_or_zero();
                    let tang = Vec2::new(-from_player.y, from_player.x);
                    let flee_dir = (e.charge_dir * 0.55 + from_player * 0.45 + tang * 0.35).normalize_or_zero();
                    let step = flee_dir * e.speed * speed_mult * dt;
                    move_on_globe_transport(&mut e.pos, &mut e.charge_dir, step);
                    if e.state_timer <= 0.0 {
                        e.no_xp = true;
                        e.hp = 0.0; // Escaped!
                    }
                }
                EnemyState::Telegraphing => {
                    e.state_timer -= dt;
                    if e.state_timer <= 0.0 {
                        e.state = EnemyState::Charging;
                        e.state_timer = 0.4;
                    }
                }
                EnemyState::Charging => {
                    let step = e.charge_dir * 320.0 * speed_mult * dt;
                    move_on_globe_transport(&mut e.pos, &mut e.charge_dir, step);
                    e.state_timer -= dt;
                    if e.state_timer <= 0.0 {
                        e.state = EnemyState::Drifting;
                    }
                }
                EnemyState::Orbiting => {
                    e.state_timer += dt;
                    // Orbit radius stored in charge_dir.x (set at spawn).
                    let min_radius = (ORBITER_MIN_RADIUS - self.wave as f32 * 0.20)
                        .max(self.player.radius + 22.0);
                    let collapse_speed = ORBITER_INWARD_SPEED_BASE
                        + self.wave as f32 * ORBITER_INWARD_SPEED_PER_WAVE;
                    if e.charge_dir.x > min_radius {
                        e.charge_dir.x =
                            (e.charge_dir.x - collapse_speed * speed_mult * dt).max(min_radius);
                    }
                    let orbit_radius = if e.charge_dir.x > 10.0 {
                        e.charge_dir.x
                    } else {
                        100.0
                    };
                    let spin_sign = if e.charge_dir.y < 0.0 { -1.0 } else { 1.0 };
                    let angle_speed =
                        (1.45 + (160.0 - orbit_radius).max(0.0) * 0.010) * speed_mult * spin_sign;
                    let from_player = nearest_globe_delta(player_pos, e.pos);
                    let base_angle = from_player.y.atan2(from_player.x);
                    let angle = base_angle + angle_speed * dt;
                    e.pos = player_pos;
                    move_on_globe(
                        &mut e.pos,
                        Vec2::new(angle.cos(), angle.sin()) * orbit_radius,
                    );
                }
                EnemyState::Shooting => {
                    let to_player = nearest_globe_delta(e.pos, player_pos);
                    // Drift away if player gets too close.
                    if to_player.length() < EMITTER_RANGE * 0.5 {
                        let away = -to_player.normalize_or_zero();
                        move_on_globe(&mut e.pos, away * e.speed * 0.5 * dt);
                    }
                    // Fire projectiles on timer.
                    e.state_timer -= dt;
                    if e.state_timer <= 0.0 {
                        e.state_timer = EMITTER_FIRE_INTERVAL;
                        // Mark for projectile spawn (charge_dir as aim).
                        e.charge_dir = to_player.normalize_or_zero();
                    }
                    // If player moves out of range, go back to drifting.
                    if to_player.length() > EMITTER_RANGE * 1.5 {
                        e.state = EnemyState::Drifting;
                    }
                }
                EnemyState::Pulsing => {
                    e.state_timer -= dt;
                    let t = (1.0 - e.state_timer / PULSAR_PULSE_TIME).clamp(0.0, 1.0);
                    let pulse = if t < 0.55 { t / 0.55 } else { (1.0 - t) / 0.45 }.clamp(0.0, 1.0);
                    let (_, _, _, base_damage, _) = enemy_stats(EnemyKind::Pulsar, minute);
                    e.radius =
                        PULSAR_IDLE_RADIUS + (PULSAR_PULSE_RADIUS - PULSAR_IDLE_RADIUS) * pulse;
                    e.contact_damage = base_damage * (1.0 + pulse * 1.4);
                    if e.state_timer <= 0.0 {
                        e.state = EnemyState::Drifting;
                        e.state_timer = 0.0;
                        e.radius = PULSAR_IDLE_RADIUS;
                        e.contact_damage = base_damage;
                        // Spawn a VoidShell targeting the player (or near-polar redirect).
                        let shell_target = if !is_polar_zone(player_pos) {
                            player_pos
                        } else {
                            Vec2::new(player_pos.x, player_pos.y.signum() * POLAR_BOUNDARY_Y * 0.9)
                        };
                        new_void_shells.push(VoidShell {
                            pos: e.pos,
                            target: shell_target,
                            altitude: 1.0,
                            radius: VOID_SHELL_RADIUS,
                            descent_speed: 1.0 / VOID_SHELL_DESCENT_TIME,
                        });
                    }
                }
            }
            // Void Prism gravitational pull — all enemies drawn toward boss center.
            if let Some(vp_pos) = void_pull_pos {
                let delta = nearest_globe_delta(e.pos, vp_pos);
                if delta.length() > VOID_PRISM_RADIUS + e.radius {
                    let pull_dir = delta.normalize_or_zero();
                    move_on_globe(&mut e.pos, pull_dir * VOID_PRISM_PULL_STRENGTH * dt);
                }
            }
        }

        // Anchor Gravity Wells: gently pull player & nearby XP gems inward!
        for well_pos in &gravity_wells {
            let to_well = nearest_globe_delta(self.player.pos, *well_pos);
            let dist = to_well.length();
            if dist > 18.0 && dist < 155.0 && self.player.dash_timer <= 0.0 {
                let pull = (1.0 - dist / 155.0) * 115.0;
                self.shift_player_world(to_well.normalize_or_zero() * pull * dt);
            }
            for g in &mut self.gems {
                let gd = nearest_globe_delta(g.pos, *well_pos);
                let l = gd.length();
                if l > 12.0 && l < 155.0 {
                    move_on_globe(&mut g.pos, gd.normalize_or_zero() * 90.0 * dt);
                }
            }
        }

        // Weaver Laser Tether Wire check (can be cleanly jumped/dashed over!).
        if weaver_links.len() >= 2 && self.player.iframe_timer <= 0.0 && self.player.altitude < 0.14 {
            let mut wire_hit = false;
            for i in 0..weaver_links.len() {
                for j in (i + 1)..weaver_links.len() {
                    if weaver_links[i].0 == weaver_links[j].0 {
                        let a = weaver_links[i].1;
                        let b = weaver_links[j].1;
                        if globe_distance(a, b) < 280.0
                            && capsule_circle_intersect_globe(a, b, 3.5, self.player.pos, self.player.radius)
                        {
                            wire_hit = true;
                            break;
                        }
                    }
                }
                if wire_hit {
                    break;
                }
            }
            if wire_hit {
                self.apply_damage_to_player(16.0, DamageSource::Projectile);
                self.player.iframe_timer = IFRAME_DURATION;
                self.shake_amount += SHAKE_HIT_PX;
            }
        }

        // Spatial-grid O(N) soft separation so swarms flow like liquid geometry.
        self.rebuild_spatial_grid();
        self.separate_enemies(dt);
        self.ensure_spatial_grid();

        // Cap simultaneous VoidShell mortar zones so late-game Pulsar swarms stay readable.
        const MAX_VOID_SHELLS: usize = 12;
        for shell in new_void_shells {
            if self.void_shells.len() < MAX_VOID_SHELLS {
                self.void_shells.push(shell);
            }
        }

        // --- VoidShell update ---
        for s in &mut self.void_shells {
            s.altitude -= s.descent_speed * dt;
        }
        let (landed, active): (Vec<VoidShell>, Vec<VoidShell>) =
            self.void_shells.drain(..).partition(|s| s.altitude <= 0.0);
        self.void_shells = active;

        for s in landed {
            // Area damage to player.
            if self.player.iframe_timer <= 0.0
                && globe_distance(self.player.pos, s.target) < VOID_SHELL_LAND_RADIUS_DAMAGE
            {
                let armor = self.inventory.level(ShardKind::Armor) as f32;
                let dmg = VOID_SHELL_LAND_DAMAGE * (1.0 - armor * ARMOR_DR_PER_LEVEL).max(0.0);
                self.player.hp -= dmg;
                self.player.iframe_timer = IFRAME_DURATION;
                self.shake_amount = SHAKE_HIT_PX;
                self.damage_taken += dmg;
                self.damage_by_source[DamageSource::Projectile.as_index()] += dmg;
                if self.player.hp <= 0.0 && self.death_cause.is_none() {
                    self.death_cause = Some(DamageSource::Projectile);
                }
            }
            // Spawn landing particles.
            for _ in 0..12 {
                let a = self.rng.angle();
                self.particles.push(Particle {
                    pos: s.target,
                    vel: Vec2::new(a.cos(), a.sin()) * self.rng.range(80.0, 220.0),
                    life: 0.0,
                    max_life: self.rng.range(0.3, 0.7),
                    color: [0.3, 0.05, 0.6],
                    size: self.rng.range(2.0, 5.0),
                });
            }
            self.shake_amount = (self.shake_amount + 3.0).min(10.0);
        }

        // VoidShell beam interception (player must be at altitude).
        if self.player.altitude >= VOID_SHELL_INTERCEPT_ALTITUDE && !self.void_shells.is_empty() {
            let beam_segments: Vec<(Vec2, Vec2, f32)> = self
                .beams
                .iter()
                .map(|b| (b.start, b.end, b.thickness))
                .collect();
            let mut intercepted: Vec<usize> = Vec::new();
            for (si, shell) in self.void_shells.iter().enumerate() {
                let hit = beam_segments.iter().any(|(bstart, bend, bthick)| {
                    capsule_circle_intersect_globe(
                        *bstart,
                        *bend,
                        bthick * 0.5,
                        shell.pos,
                        shell.radius * (2.0 - shell.altitude),
                    )
                });
                if hit {
                    intercepted.push(si);
                }
            }
            for si in intercepted.iter().rev() {
                let shell = self.void_shells.remove(*si);
                for _ in 0..16 {
                    let a = self.rng.angle();
                    self.particles.push(Particle {
                        pos: shell.pos,
                        vel: Vec2::new(a.cos(), a.sin()) * self.rng.range(100.0, 300.0),
                        life: 0.0,
                        max_life: self.rng.range(0.25, 0.55),
                        color: [0.9, 0.7, 1.0],
                        size: self.rng.range(3.0, 7.0),
                    });
                }
                self.shake_amount = (self.shake_amount + 2.5).min(8.0);
                self.audio_kill_count += 1;
            }
        }

        // Spawn emitter projectiles (separate pass to avoid borrow conflict).
        let mut new_projectiles: Vec<Projectile> = Vec::new();
        for e in &self.enemies {
            if e.kind == EnemyKind::Emitter && e.state == EnemyState::Shooting {
                // Fire when timer just reset (within dt tolerance).
                if e.state_timer >= EMITTER_FIRE_INTERVAL - dt * 1.1 {
                    let shots = if e.mini_boss == Some(MiniBossKind::Riftcaller) {
                        3
                    } else {
                        1
                    };
                    let base_angle = e.charge_dir.y.atan2(e.charge_dir.x);
                    let half_spread = (shots - 1) as f32 * 0.5;
                    for shot in 0..shots {
                        let angle = base_angle + (shot as f32 - half_spread) * 0.20;
                        let dir = Vec2::new(angle.cos(), angle.sin());
                        let mini_mult = if e.mini_boss == Some(MiniBossKind::Riftcaller) {
                            1.45
                        } else {
                            1.0
                        };
                        new_projectiles.push(Projectile {
                            pos: e.pos,
                            vel: dir * PROJ_SPEED,
                            life: 0.0,
                            damage: PROJ_DAMAGE * mini_mult,
                            radius: PROJ_RADIUS * mini_mult.sqrt(),
                        });
                    }
                }
            }
        }
        self.projectiles.extend(new_projectiles);

        // Update projectiles on the wrapped globe with geodesic velocity transport.
        let mut prev_proj_pos: Vec<Vec2> = Vec::with_capacity(self.projectiles.len());
        for p in &mut self.projectiles {
            prev_proj_pos.push(p.pos);
            let step = p.vel * dt;
            move_on_globe_transport(&mut p.pos, &mut p.vel, step);
            p.life += dt;
        }
        // Swept projectile-player collision.
        if self.player.iframe_timer <= 0.0 {
            let mut proj_damage = 0.0_f32;
            for (p, &prev_p) in self.projectiles.iter_mut().zip(&prev_proj_pos) {
                if p.life < PROJ_LIFETIME {
                    let rel_start = prev_player_frame.delta_to(prev_p);
                    let rel_end = self.player_frame.delta_to(p.pos);
                    if capsule_circle_intersect(
                        rel_start,
                        rel_end,
                        p.radius,
                        Vec2::ZERO,
                        self.player.radius,
                    ) {
                        proj_damage = p.damage;
                        p.life = PROJ_LIFETIME; // mark for removal
                        break;
                    }
                }
            }
            if proj_damage > 0.0 {
                self.apply_damage_to_player(proj_damage, DamageSource::Projectile);
                self.player.iframe_timer = IFRAME_DURATION;
                self.shake_amount += SHAKE_HIT_PX;
            }
        }
        // Swept projectile-crystal collision (projectiles die on crystals, using p.radius).
        for (p, &prev_p) in self.projectiles.iter_mut().zip(&prev_proj_pos) {
            if p.life >= PROJ_LIFETIME {
                continue;
            }
            for c in &self.crystals {
                if capsule_circle_intersect_globe(prev_p, p.pos, p.radius, c.pos, c.radius) {
                    p.life = PROJ_LIFETIME;
                    break;
                }
            }
        }
        self.projectiles.retain(|p| p.life < PROJ_LIFETIME);

        // Crystal obstacles.
        if self.wave >= CRYSTAL_FIRST_WAVE && self.crystals.len() < MAX_CRYSTALS {
            self.crystal_spawn_timer -= dt;
            if self.crystal_spawn_timer <= 0.0 {
                self.crystal_spawn_timer = CRYSTAL_SPAWN_INTERVAL;
                let spawn_radius = self.screen_size.length() * 0.6;
                let angle = self.rng.angle();
                let mut pos = self.player.pos;
                move_on_globe(&mut pos, Vec2::new(angle.cos(), angle.sin()) * spawn_radius);
                let radius = self.rng.range(35.0, 70.0);
                let drift_angle = self.rng.angle();
                let drift_speed = self.rng.range(15.0, 25.0);
                self.crystals.push(Crystal {
                    pos,
                    radius,
                    drift_vel: Vec2::new(drift_angle.cos(), drift_angle.sin()) * drift_speed,
                    ior: 1.5,
                    dispersion: 0.025,
                    angle: self.rng.angle(),
                    spin: 0.45,
                });
            }
        }
        for c in &mut self.crystals {
            let step = c.drift_vel * dt;
            move_on_globe_transport(&mut c.pos, &mut c.drift_vel, step);
            c.angle += c.spin * dt;
        }
        // Crystal-player collision (push player out).
        for ci in 0..self.crystals.len() {
            let (c_pos, c_radius) = (self.crystals[ci].pos, self.crystals[ci].radius);
            let from_player = nearest_globe_delta(self.player.pos, c_pos);
            let dist = from_player.length();
            if dist < c_radius + self.player.radius {
                let away = if dist > 1e-4 {
                    -from_player / dist
                } else {
                    Vec2::X
                };
                self.shift_player_world(away * (c_radius + self.player.radius - dist));
            }
        }
        // Crystal-enemy collision (Dashers crash and take damage, others push away).
        let mut crystal_pushed_enemy = false;
        for c in &self.crystals {
            for e in &mut self.enemies {
                let to_enemy = nearest_globe_delta(c.pos, e.pos);
                let dist = to_enemy.length();
                if dist < c.radius + e.radius {
                    if e.kind == EnemyKind::Dasher && e.state == EnemyState::Charging {
                        e.hp -= 50.0;
                        e.state = EnemyState::Drifting;
                    }
                    let push = to_enemy.normalize_or_zero() * (c.radius + e.radius - dist);
                    move_on_globe(&mut e.pos, push);
                    crystal_pushed_enemy = true;
                }
            }
        }
        if crystal_pushed_enemy {
            self.mark_spatial_dirty();
        }

        // Enemy contact damage to player (checked BEFORE beams fire so enemies that
        // reach the player aren't killed before they can deal damage).
        if self.player.iframe_timer <= 0.0 {
            let mut contact_dmg = 0.0_f32;
            for e in &self.enemies {
                if e.hp <= 0.0 || e.spawn_grace > 0.0 {
                    continue;
                }
                let dist = globe_distance(e.pos, self.player.pos);
                if dist < e.radius + self.player.radius {
                    contact_dmg = e.contact_damage;
                    break;
                }
            }
            if contact_dmg > 0.0 {
                self.apply_damage_to_player(contact_dmg, DamageSource::EnemyContact);
                self.player.iframe_timer = IFRAME_DURATION;
                self.shake_amount += SHAKE_HIT_PX;
            }
        }
        if self.player.iframe_timer <= 0.0 {
            if let Some(boss) = &self.boss {
                if boss.state == BossState::Active {
                    let hit = match boss.kind {
                        BossKind::Sentinel
                        | BossKind::VoidPrism
                        | BossKind::PrismLattice
                        | BossKind::MirrorSovereign
                        | BossKind::ChronoEclipse => {
                            globe_distance(boss.pos, self.player.pos)
                                < boss.radius + self.player.radius
                        }
                        BossKind::Hydra => (0..3usize).any(|i| {
                            boss.lobe_hp[i] > 0.0
                                && globe_distance(Self::hydra_lobe_pos(boss, i), self.player.pos)
                                    < HYDRA_LOBE_RADIUS + self.player.radius
                        }),
                    };
                    if hit {
                        let dmg = boss.contact_damage;
                        self.apply_damage_to_player(dmg, DamageSource::BossContact);
                        self.player.iframe_timer = IFRAME_DURATION;
                        self.shake_amount += SHAKE_HIT_PX * 1.6;
                    }
                }
            }
        }

        // Player death check (early, before beams fire).
        if self.player.hp <= 0.0 && !self.phoenix_rescue() {
            self.finish_player_death();
            return;
        }

        // Fire (cadence boosted by live Focus Streak, RefractionNova core, and Cadence Overclocks).
        self.prism_cannon_timer -= dt;
        self.fire_timer -= dt;
        if self.fire_timer <= 0.0 {
            if self.fire_primary() {
                self.fire_timer += self.effective_beam_cooldown();
                self.artifact_salvo();
                // 20-Stack Optical Milestone: SPECTRAL OVERCLOCK fires a synchronized precision lance every 4th salvo!
                if self.optical_stacks >= 20 && self.aim_active {
                    self.spectral_salvo_counter += 1;
                    if self.spectral_salvo_counter % 4 == 0 {
                        let aim_tangent = unproject_globe_offset(self.aim_screen_offset);
                        let aim_world = self.player_frame.endpoint(aim_tangent);
                        self.fire_precision_lance(aim_world, [1.0, 0.72, 1.0], 0.85, false);
                    }
                }
            } else {
                self.fire_timer = 0.1;
            }
        }

        // Echo: scheduled re-fires.
        // Synergy: TRACKING ECHO (Refract+Echo 3+) — salvos target the second-nearest enemy.
        let tracking_echo = self
            .inventory
            .has_synergy(ShardKind::Refract, ShardKind::Echo);
        let now = self.time;
        let mut i = 0;
        while i < self.pending_echoes.len() {
            if self.pending_echoes[i] <= now {
                self.pending_echoes.swap_remove(i);
                let echo_target = if tracking_echo {
                    self.find_secondary_target()
                } else {
                    None
                };
                self.fire_primary_inner(false, true, echo_target, None);
            } else {
                i += 1;
            }
        }

        let mut i = 0;
        while i < self.pending_afterimages.len() {
            if self.pending_afterimages[i].0 <= now {
                let (_, origin) = self.pending_afterimages.swap_remove(i);
                let target = self.find_nearest_enemy_pos_from(origin);
                self.fire_primary_inner(false, true, target, Some(origin));
            } else {
                i += 1;
            }
        }

        self.update_extra_weapons(dt);
        self.update_artifacts(dt);
        self.update_anomaly(dt);
        self.update_fusions(dt);
        self.update_aim_trainer(dt, raw_dt, deadeye_was_active);
        // Resolve sniper fatalities before gem or rank healing in every mode.
        if self.player.hp <= 0.0 && !self.phoenix_rescue() {
            self.finish_player_death();
            return;
        }

        // Beam visual ageing.
        for b in &mut self.beams {
            b.life += dt;
        }
        self.beams.retain(|b| b.life < b.max_life);

        // Halos: orbit + contact damage (accelerated & expanded by Resonance Surge!).
        // Synergy: FROZEN ORBIT (Halo+Frost 3+) — halo beads slow enemies.
        let surge_tier_f = self.surge_tier() as f32;
        let global_aura_dmg = self.global_damage_mult();
        let frozen_orbit = self
            .inventory
            .has_synergy(ShardKind::Halo, ShardKind::Frost);
        let event_horizon = self
            .inventory
            .has_synergy(ShardKind::Halo, ShardKind::Momentum);
        let solar_crown = self.inventory.has_evolution(EvolutionKind::SolarCrown);
        let halo_speed_mult = (if event_horizon { 1.65 } else { 1.0 }) * (1.0 + surge_tier_f * 0.35);
        let halo_radius_mult = (if event_horizon { 0.72 } else { 1.0 }) * (1.0 + surge_tier_f * 0.06);
        for h in &mut self.halos {
            h.angle += h.angular_speed * halo_speed_mult * dt;
        }
        let halo_snapshots: Vec<(Vec2, f32)> = self
            .halos
            .iter()
            .map(|h| {
                let p = self.halo_world_pos(h, halo_radius_mult);
                (p, h.size * (1.0 + surge_tier_f * 0.08))
            })
            .collect();
        // Project once for all auras. The 3D chord is a lower bound on arc
        // length, even across a pole or seam. Reject distant pairs cheaply.
        self.aura_normals.clear();
        if !halo_snapshots.is_empty() || !self.frost_fields.is_empty() ||
            !self.pulses.is_empty() || self.inventory.level(ShardKind::Interference) > 0 {
            self.aura_normals.extend(self.enemies.iter().map(|e| globe_normal(e.pos)));
        }
        let halo_dps = HALO_DPS * global_aura_dmg;
        for (hpos, hsize) in &halo_snapshots {
            let normal = globe_normal(*hpos);
            for (e, n) in self.enemies.iter_mut().zip(&self.aura_normals) {
                if n.distance_squared(normal) * GLOBE_RADIUS.powi(2) < (hsize + e.radius).powi(2)
                    && globe_distance(e.pos, *hpos) < hsize + e.radius {
                    e.hp -= halo_dps * dt;
                    if frozen_orbit {
                        e.slow_timer = e.slow_timer.max(FROST_SLOW_DURATION);
                    }
                    // Solar Crown: halo contacts feed barrier HP.
                    if solar_crown {
                        self.player.barrier_hp = (self.player.barrier_hp
                            + SOLAR_CROWN_BARRIER_REGEN_PER_CONTACT * dt)
                            .min(self.player.barrier_max);
                    }
                }
            }
        }
        if let Some(boss) = &mut self.boss {
            if boss.state == BossState::Active {
                // Auras are intentionally unblockable: Sentinel shields teach
                // beam positioning, while close-range orbitals reward risky
                // movement into the boss space.
                for (hpos, hsize) in &halo_snapshots {
                    match boss.kind {
                        BossKind::Hydra => {
                            for i in 0..3usize {
                                if boss.lobe_hp[i] > 0.0 {
                                    let lp = Game::hydra_lobe_pos(boss, i);
                                    if globe_distance(lp, *hpos) < HYDRA_LOBE_RADIUS + hsize {
                                        boss.lobe_hp[i] -=
                                            halo_dps * AURA_BOSS_DAMAGE_MULT * dt;
                                    }
                                }
                            }
                        }
                        _ => {
                            if globe_distance(boss.pos, *hpos) < boss.radius + hsize {
                                boss.hp -= halo_dps * AURA_BOSS_DAMAGE_MULT * dt;
                            }
                        }
                    }
                }
            }
        }
        // Frozen Orbit: halo beads leave brief frost fields as they orbit.
        if frozen_orbit && !self.halos.is_empty() {
            self.halo_trail_timer -= dt;
            if self.halo_trail_timer <= 0.0 {
                self.halo_trail_timer = FROZEN_ORBIT_TRAIL_INTERVAL;
                for &(hpos, _) in &halo_snapshots {
                    if self.frost_fields.len() < MAX_FROST_FIELDS {
                        self.frost_fields.push(FrostField {
                            pos: hpos,
                            life: 0.0,
                            max_life: FROZEN_ORBIT_TRAIL_LIFETIME,
                            radius: FROZEN_ORBIT_TRAIL_RADIUS,
                        });
                    }
                }
            }
        }

        // Barrier: shield regen + contact damage to nearby enemies (supercharged by Resonance Surge!).
        let barrier_level = self.inventory.level(ShardKind::Barrier);
        if barrier_level > 0 {
            self.player.barrier_max = BARRIER_HP_PER_LEVEL * barrier_level as f32;
            let barrier_regen = BARRIER_REGEN_PER_SEC * (1.0 + surge_tier_f * 0.35);
            let barrier_dps = BARRIER_CONTACT_DPS * global_aura_dmg;
            self.player.barrier_hp =
                (self.player.barrier_hp + barrier_regen * dt).min(self.player.barrier_max);
            // Contact damage to enemies within barrier radius.
            for e in &mut self.enemies {
                let dist = globe_distance(e.pos, self.player.pos);
                if dist < BARRIER_RADIUS + e.radius {
                    e.hp -= barrier_dps * dt;
                }
            }
            if let Some(boss) = &mut self.boss {
                if boss.state == BossState::Active {
                    // Barrier contact is aura damage, not a beam, so it bypasses
                    // Sentinel shields by design.
                    match boss.kind {
                        BossKind::Sentinel
                        | BossKind::VoidPrism
                        | BossKind::PrismLattice
                        | BossKind::MirrorSovereign
                        | BossKind::ChronoEclipse => {
                            if globe_distance(boss.pos, self.player.pos)
                                < BARRIER_RADIUS + boss.radius
                            {
                                boss.hp -= barrier_dps * AURA_BOSS_DAMAGE_MULT * dt;
                            }
                        }
                        BossKind::Hydra => {
                            for i in 0..3usize {
                                if boss.lobe_hp[i] > 0.0 {
                                    let lp = Self::hydra_lobe_pos(boss, i);
                                    if globe_distance(lp, self.player.pos)
                                        < BARRIER_RADIUS + HYDRA_LOBE_RADIUS
                                    {
                                        boss.lobe_hp[i] -=
                                            barrier_dps * AURA_BOSS_DAMAGE_MULT * dt;
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        // Interference: emit + expand + damage (accelerated & widened by Resonance Surge!).
        let interf_level = self.inventory.level(ShardKind::Interference);
        if interf_level > 0 {
            self.interference_timer -= dt * (1.0 + surge_tier_f * 0.25);
            if self.interference_timer <= 0.0 {
                self.pulses.push(InterferencePulse {
                    pos: self.player.pos,
                    life: 0.0,
                    max_life: 0.9,
                    max_radius: (320.0 + 40.0 * interf_level as f32) * (1.0 + surge_tier_f * 0.06),
                    kind: PulseKind::Interference,
                    damage_multiplier: 1.0,
                });
                let resonance = self
                    .inventory
                    .has_synergy(ShardKind::Barrier, ShardKind::Interference);
                self.interference_timer = if resonance { 1.0 } else { 2.0 } / interf_level as f32;
            }
        }
        let mut pulse_snapshots: Vec<(Vec2, f32, f32, PulseKind, f32)> =
            Vec::with_capacity(self.pulses.len());
        for p in &mut self.pulses {
            let prev_r = p.current_radius();
            p.life += dt;
            let curr_r = p.current_radius();
            pulse_snapshots.push((p.pos, prev_r, curr_r, p.kind, p.damage_multiplier));
        }
        let singularity = self.inventory.has_evolution(EvolutionKind::Singularity);
        let gravity_pull: Option<f32> = if self
            .inventory
            .has_synergy(ShardKind::Magnet, ShardKind::Interference)
            || self
                .inventory
                .has_synergy(ShardKind::Minefield, ShardKind::Magnet)
            || singularity
        {
            let base = 70.0
                + self.inventory.level(ShardKind::Magnet) as f32 * MAGNET_SPEED_PER_LEVEL * 0.45;
            Some(if singularity {
                base * SINGULARITY_PULL_MULT
            } else {
                base
            })
        } else {
            None
        };
        let pull_range_bonus = if singularity {
            SINGULARITY_PULL_RANGE_BONUS
        } else {
            110.0
        };
        let seismic_field = self
            .inventory
            .has_synergy(ShardKind::Minefield, ShardKind::Interference);
        let interference_dmg_mult = if singularity {
            SINGULARITY_DAMAGE_MULT
        } else if seismic_field {
            1.35
        } else {
            1.0
        };
        let mut pulse_pulled_enemy = false;
        for &(ppos, prev_r, curr_r, kind, damage_multiplier) in &pulse_snapshots {
            let ring_thickness = match kind {
                PulseKind::Interference => INTERFERENCE_RING_THICKNESS,
                PulseKind::Mine => INTERFERENCE_RING_THICKNESS * 1.6,
                PulseKind::DashBlast => INTERFERENCE_RING_THICKNESS * 1.35,
            };
            let kind_damage_mult = match kind {
                PulseKind::Interference => 1.0,
                PulseKind::Mine => 1.45,
                PulseKind::DashBlast => 0.95,
            };
            let pulse_damage = INTERFERENCE_DPS
                * interference_dmg_mult
                * kind_damage_mult
                * damage_multiplier
                * global_aura_dmg;
            let pulse_pull = match kind {
                PulseKind::Interference => gravity_pull,
                PulseKind::Mine => gravity_pull.map(|pull| pull * 1.35),
                PulseKind::DashBlast => None,
            };
            let normal = globe_normal(ppos);
            let pull_reach = if pulse_pull.is_some() { curr_r + pull_range_bonus } else { 0.0 };
            for (e, n) in self.enemies.iter_mut().zip(&mut self.aura_normals) {
                let limit = pull_reach.max(curr_r + ring_thickness + e.radius);
                if n.distance_squared(normal) * GLOBE_RADIUS.powi(2) > limit.powi(2) { continue; }
                let delta = nearest_globe_delta(e.pos, ppos);
                let d = delta.length();
                if let Some(pull) = pulse_pull {
                    if d > 1.0 && d < curr_r + pull_range_bonus {
                        let falloff = (1.0 - d / (curr_r + pull_range_bonus)).clamp(0.0, 1.0);
                        move_on_globe(&mut e.pos, delta * (pull * falloff * dt / d));
                        *n = globe_normal(e.pos);
                        pulse_pulled_enemy = true;
                    }
                }
                let r_pad = ring_thickness + e.radius;
                if d >= prev_r - r_pad && d <= curr_r + r_pad {
                    e.hp -= pulse_damage * dt;
                }
            }
            if let Some(boss) = &mut self.boss {
                if boss.state == BossState::Active {
                    // Interference is a radial field effect, intentionally not
                    // blocked by Sentinel shields.
                    match boss.kind {
                        BossKind::Hydra => {
                            let r_pad = ring_thickness + HYDRA_LOBE_RADIUS;
                            for i in 0..3usize {
                                if boss.lobe_hp[i] > 0.0 {
                                    let lp = Game::hydra_lobe_pos(boss, i);
                                    let d = globe_distance(lp, ppos);
                                    if d >= prev_r - r_pad && d <= curr_r + r_pad {
                                        boss.lobe_hp[i] -=
                                            pulse_damage * AURA_BOSS_DAMAGE_MULT * dt;
                                    }
                                }
                            }
                        }
                        _ => {
                            let r_pad = ring_thickness + boss.radius;
                            let d = globe_distance(boss.pos, ppos);
                            if d >= prev_r - r_pad && d <= curr_r + r_pad {
                                boss.hp -= pulse_damage * AURA_BOSS_DAMAGE_MULT * dt;
                            }
                        }
                    }
                }
            }
        }
        if pulse_pulled_enemy {
            self.mark_spatial_dirty();
        }
        self.pulses.retain(|p| p.life < p.max_life);

        // Blizzard frost fields: slow enemies inside them.
        for f in &mut self.frost_fields {
            f.life += dt;
        }
        for f in &self.frost_fields {
            let normal = globe_normal(f.pos);
            for (e, n) in self.enemies.iter_mut().zip(&self.aura_normals) {
                if n.distance_squared(normal) * GLOBE_RADIUS.powi(2) < (f.radius + e.radius).powi(2)
                    && globe_distance(e.pos, f.pos) < f.radius + e.radius {
                    e.slow_timer = e.slow_timer.max(FROST_SLOW_DURATION);
                }
            }
        }
        self.frost_fields.retain(|f| f.life < f.max_life);

        // XP gem collection — magnetize nearby gems, swept-collect touching ones.
        let magnet_radius = self.gem_magnet_radius();
        let magnet_speed = self.gem_magnet_speed();
        let mut prev_gem_pos: Vec<Vec2> = Vec::with_capacity(self.gems.len());
        for g in &mut self.gems {
            prev_gem_pos.push(g.pos);
            g.life += dt;
            let to_player = nearest_globe_delta(g.pos, self.player.pos);
            let dist = to_player.length();
            if dist < magnet_radius {
                let dir = to_player.normalize_or_zero();
                move_on_globe(&mut g.pos, dir * magnet_speed * dt);
            }
        }
        // Collect gems along relative swept capsule between player & gem motion.
        let mut collected_xp: u32 = 0;
        let mut collected_count: u32 = 0;
        let mut gem_idx = 0usize;
        self.gems.retain(|g| {
            let prev_g = prev_gem_pos[gem_idx];
            gem_idx += 1;
            let rel_start = prev_player_frame.delta_to(prev_g);
            let rel_end = self.player_frame.delta_to(g.pos);
            if capsule_circle_intersect(
                rel_start,
                rel_end,
                GEM_COLLECT_RADIUS,
                Vec2::ZERO,
                self.player.radius,
            ) {
                collected_xp += g.value;
                collected_count += 1;
                false
            } else if g.life >= GEM_LIFETIME {
                false // expired
            } else {
                true
            }
        });
        if collected_xp > 0 {
            let xp_mult = 1.0 + self.optical_stacks as f32 * 0.02;
            let gained = ((collected_xp as f32) * xp_mult).round().max(collected_xp as f32) as u32;
            self.xp += gained;
            self.gems_collected += collected_count;
            self.artifact_gems(collected_count);
            self.audio_gem_count += collected_count;
            self.check_for_level_up();
        }

        // Death resolution — loop so that Cascade chain-kills propagate.
        let kills_before_frame = self.kills_total;
        let mut cascade_depth: u32 = 0;
        loop {
            let mut dying: Vec<usize> = (0..self.enemies.len())
                .filter(|&i| self.enemies[i].hp <= 0.0)
                .collect();
            if dying.is_empty() {
                break;
            }
            dying.sort_unstable_by(|a, b| b.cmp(a));
            let mut dead_enemies = Vec::with_capacity(dying.len());
            for i in dying {
                let dead = self.enemies.swap_remove(i);
                dead_enemies.push(dead);
            }
            self.mark_spatial_dirty();
            for dead in &dead_enemies {
                self.on_enemy_death(
                    dead.pos,
                    dead.kind,
                    cascade_depth,
                    dead.no_xp,
                    dead.slow_timer > 0.0,
                    dead.mini_boss,
                    dead.prism_mark_timer > 0.0,
                    dead.link_id,
                );
            }
            cascade_depth += 1;
            // Resolve the last generation for XP and kill credit. At the
            // depth limit on_enemy_death no longer emits cascade rays.
        }
        let kills_this_frame = self.kills_total.saturating_sub(kills_before_frame);
        if kills_this_frame >= 6 {
            self.hit_stop_pulse = self.hit_stop_pulse.max(0.42);
            self.screen_flash = self.screen_flash.max(0.24);
        }
        self.reconcile_boss_trial();
        if self
            .boss
            .as_ref()
            .is_some_and(|b| b.state == BossState::Active && b.hp <= 0.0)
        {
            self.start_boss_death();
        }

        // Hundreds of simultaneous kills must leave the next target readable.
        self.shake_amount = self.shake_amount.min(9.0);
        // Survival bonus (skipped once player chooses Endless Mode).
        if !self.endless_mode && self.time >= session_length && !self.dead {
            self.dead = true;
            if rush {
                // Credit a last-second kill even if its death animation hasn't finished.
                if self.boss.as_ref().is_some_and(|b| b.state == BossState::Dying) {
                    self.finish_boss_death();
                }
                self.leveling_up = false;
            }
            self.score = self.compute_score() + 500; // survival bonus
            self.build_draw_buffers();
            return;
        }

        // Particles.
        for p in &mut self.particles {
            p.life += dt;
            let step = p.vel * dt;
            move_on_globe_transport(&mut p.pos, &mut p.vel, step);
            p.vel *= (1.0 - 2.2 * dt).max(0.0);
        }
        self.particles.retain(|p| p.life < p.max_life);

        // Keep live HUD score current during the run.
        self.score = self.compute_score();

        self.build_draw_buffers();
    }

    // --- Capturable Prism Obelisk Globe Objectives ---------------------

    fn update_obelisk(&mut self, dt: f32) {
        if self.obelisk.is_none() {
            if self.boss.is_none() {
                self.obelisk_timer -= dt;
                if self.obelisk_timer <= 0.0 {
                    let angle = self.rng.angle();
                    let dist = self.rng.range(260.0, 380.0);
                    let mut pos = self.player.pos;
                    move_on_globe(&mut pos, Vec2::new(angle.cos(), angle.sin()) * dist);
                    self.obelisk = Some(PrismObelisk {
                        pos,
                        radius: OBELISK_RADIUS,
                        progress: 0.0,
                        life: 0.0,
                        max_life: OBELISK_MAX_LIFE,
                        ambush_spawned: false,
                    });
                    self.obelisk_timer = OBELISK_INTERVAL;
                }
            }
            return;
        }

        let mut captured_pos: Option<Vec2> = None;
        let mut spawn_ambush_at: Option<Vec2> = None;
        let mut expired = false;
        let player_pos = self.player.pos;

        if let Some(ob) = &mut self.obelisk {
            let inside = globe_distance(ob.pos, player_pos) <= ob.radius;
            if inside {
                ob.progress = (ob.progress + dt / OBELISK_CAPTURE_TIME).min(1.0);
                // Pause despawn timer while player is actively capturing!
                if ob.progress >= 0.25 && !ob.ambush_spawned {
                    ob.ambush_spawned = true;
                    spawn_ambush_at = Some(ob.pos);
                }
                if ob.progress >= 1.0 {
                    captured_pos = Some(ob.pos);
                }
            } else {
                ob.life += dt;
                ob.progress = (ob.progress - dt * 0.05).max(0.0);
                if ob.life >= ob.max_life {
                    expired = true;
                }
            }
        }

        if let Some(amb_pos) = spawn_ambush_at {
            // Spawn an elite flank squad + immediately trigger a Ghost Sniper ambush!
            self.spawn_boss_adds(amb_pos, EnemyKind::Dasher, 3, 95.0);
            self.spawn_boss_adds(amb_pos, EnemyKind::Reflector, 1, 110.0);
            if self.aim_active && self.aim_targets.is_empty() {
                self.aim_drill_cooldown = 0.0;
            }
            self.shake_amount = (self.shake_amount + 4.0).min(12.0);
        }

        if let Some(pos) = captured_pos {
            self.obelisk = None;
            self.obelisks_captured += 1;
            self.audio_event_bits |= AUDIO_OBELISK_CAPTURE;
            self.screen_flash = self.screen_flash.max(0.75);
            self.hit_stop_pulse = self.hit_stop_pulse.max(0.55);
            self.shake_amount = (self.shake_amount + 12.0).min(18.0);
            self.pulses.push(InterferencePulse {
                pos,
                life: 0.0,
                max_life: 0.65,
                max_radius: 360.0,
                kind: PulseKind::DashBlast,
                damage_multiplier: 1.8,
            });
            self.damage_area(pos, 320.0, 420.0 + self.rank as f32 * 40.0, 320.0, 0.0, 1.5);
            self.drop_xp_burst(pos, 10, 3 + self.rank / 8, 42.0);
            self.pending_relic_chests += 1;
            self.check_for_level_up();
        } else if expired {
            self.obelisk = None;
        }
    }
}
