//! Core optics combat: primary salvo beams, beam collisions, death cascades,
//! frost/whiteout/kaleidoscope procs, dash blasts, and player damage/thorns.

use super::*;

impl Game {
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
        let mut hits = 0;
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
            self.beams.push(Beam {
                start: pos,
                end: tangent_endpoint_on_globe(pos, beam_dir * radius * 0.78),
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
            .cloned()
            .map(|mut e| {
                e.pos = nearest_globe_pos(origin, e.pos);
                e
            })
            .collect();
        if let Some(boss) = &self.boss {
            if boss.state == BossState::Active {
                match boss.kind {
                    BossKind::Hydra => {
                        for i in 0..3usize {
                            if boss.lobe_alive[i] {
                                let lp = Self::hydra_lobe_pos(boss, i);
                                local_enemies.push(Enemy {
                                    pos: nearest_globe_pos(origin, lp),
                                    radius: HYDRA_LOBE_RADIUS,
                                    hp: boss.lobe_hp[i],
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
            let dir = (base.end - base.start).normalize_or_zero();
            let reach = (base.end - base.start).length();
            let core = BeamRequest {
                start: base.start,
                end: base.start + dir * reach,
                thickness: base.thickness * PRISM_CANNON_THICKNESS_MULT,
                damage: base.damage * PRISM_CANNON_DAMAGE_MULT,
                color: [1.0, 1.0, 1.0],
            };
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
                    aim_t.normalize()
                } else {
                    (base.end - base.start).normalize_or_zero()
                }
            } else {
                (base.end - base.start).normalize_or_zero()
            };
            let reach = (base.end - base.start).length() * 1.15;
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
                BeamRequest {
                    start: base.start,
                    end: base.start + dir * reach,
                    thickness: base.thickness * 1.45,
                    damage: base.damage * 1.35,
                    color: surge_col,
                },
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
        let diffract = self.inventory.level(ShardKind::Diffract);
        let siphon = self.inventory.level(ShardKind::Siphon);
        let frost = self.inventory.level(ShardKind::Frost);
        let mut impacts: Vec<Vec2> = Vec::new();
        let mut hit_count: u32 = 0;
        let (start, end) = tangent_segment_on_globe(origin, req.start, req.end);

        // Synergy: BLIZZARD (Split+Frost 3+) — frozen enemies take +40% damage.
        let blizzard = self
            .inventory
            .has_synergy(ShardKind::Split, ShardKind::Frost);

        // Primary damage pass (spatial-grid accelerated broadphase).
        let player_origin = self.player.pos;
        let a_local = nearest_globe_delta(player_origin, start);
        let b_local = nearest_globe_delta(player_origin, end);
        let mut candidates: Vec<usize> = Vec::new();
        self.spatial
            .query_segment(a_local, b_local, req.thickness * 0.5, |idx| {
                if idx < self.enemies.len() {
                    candidates.push(idx);
                }
            });
        let heavy_shot = req.damage >= 90.0;
        let global_dmg = self.global_damage_mult();
        let crit_chance = self.global_crit_chance();
        let beam_dir = nearest_globe_delta(start, end).normalize_or_zero();
        let mut reflected_rays: Vec<(Vec2, Vec2)> = Vec::new();
        for idx in candidates {
            let e = &mut self.enemies[idx];
            if capsule_circle_intersect_globe(start, end, req.thickness * 0.5, e.pos, e.radius) {
                let is_blizzard_crit = blizzard && e.slow_timer > 0.0;
                let is_optical_crit = crit_chance > 0.0 && self.rng.unit() < crit_chance;
                let mut dmg = req.damage * global_dmg;
                if is_blizzard_crit {
                    dmg *= 1.4;
                }
                if is_optical_crit {
                    dmg *= 1.85;
                }
                if e.prism_mark_timer > 0.0 {
                    dmg *= 1.35;
                }
                // Reflector: frontal mirror shield deflects auto-beams coming straight from the front!
                if e.kind == EnemyKind::Reflector && e.shield_broken_timer <= 0.0 {
                    let shield_fwd = e.charge_dir.normalize_or_zero();
                    // Beam travels along beam_dir; incoming hits front when (-beam_dir) aligns with shield_fwd.
                    if shield_fwd.length_squared() > 0.1 && (-beam_dir).dot(shield_fwd) > 0.42 {
                        dmg *= 0.22;
                        if reflected_rays.len() < 4 {
                            let refl = beam_dir - 2.0 * beam_dir.dot(shield_fwd) * shield_fwd;
                            reflected_rays.push((e.pos, refl.normalize_or_zero()));
                        }
                    }
                }
                e.hp -= dmg;
                let epos = e.pos;
                // Frost: slow enemies on hit.
                if frost > 0 {
                    e.slow_timer = FROST_SLOW_DURATION * frost as f32;
                }
                self.total_damage_dealt += dmg;
                hit_count += 1;
                self.hit_flash_positions.push(epos);
                let pkind = if is_blizzard_crit || is_optical_crit || heavy_shot {
                    POPUP_CRIT
                } else {
                    POPUP_NORMAL
                };
                self.push_popup(epos, dmg, pkind);
                if diffract > 0 {
                    impacts.push(epos);
                }
            }
        }
        for (rpos, rdir) in reflected_rays {
            self.beams.push(Beam {
                start: rpos,
                end: tangent_endpoint_on_globe(rpos, rdir * 52.0),
                life: 0.0,
                max_life: 0.10,
                thickness: 2.2,
                color: [0.85, 0.96, 1.0],
                is_echo: true,
            });
        }
        let boss_beam_dmg = req.damage * global_dmg;
        if let Some((impact, shield_broken)) =
            self.damage_boss_with_beam(start, end, req.thickness * 0.5, boss_beam_dmg)
        {
            self.total_damage_dealt += boss_beam_dmg;
            self.push_popup(impact, boss_beam_dmg, POPUP_CRIT);
            hit_count += 1;
            if diffract > 0 {
                impacts.push(impact);
            }
            if shield_broken {
                self.fire_shield_break_burst(impact);
            }
        }

        // Siphon: heal player per hit (capped per salvo to prevent god-mode).
        if siphon > 0 && hit_count > 0 {
            let heal = (SIPHON_HEAL_PER_HIT * siphon as f32 * hit_count as f32)
                .min(SIPHON_MAX_HEAL_PER_SALVO);
            let before = self.player.hp;
            self.player.hp = (self.player.hp + heal).min(self.player.max_hp);
            let actual = self.player.hp - before;
            if actual >= 1.0 {
                self.push_popup(self.player.pos, actual, POPUP_HEAL);
            }
        }

        // Primary visual.
        self.beams.push(Beam {
            start,
            end,
            life: 0.0,
            max_life: BEAM_LIFETIME,
            thickness: req.thickness,
            color: req.color,
            is_echo,
        });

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
                    if capsule_circle_intersect_globe(
                        impact,
                        end,
                        diffract_thick * 0.5,
                        e.pos,
                        e.radius,
                    ) {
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
                let offset = if fan_count > 1 {
                    (f as f32 - (fan_count - 1) as f32 * 0.5) * FAN_SPREAD
                } else {
                    0.0
                };
                let a = base_a + offset;
                let dir = Vec2::new(a.cos(), a.sin());
                let end = tangent_endpoint_on_globe(origin, dir * CASCADE_REACH);
                for e in &mut self.enemies {
                    if capsule_circle_intersect_globe(
                        origin,
                        end,
                        CASCADE_THICKNESS * 0.5,
                        e.pos,
                        e.radius,
                    ) {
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

        for _ in 0..particles {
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
            let a = base_a + i as f32 * std::f32::consts::TAU / WHITEOUT_STARBURST_BEAMS as f32;
            let dir = Vec2::new(a.cos(), a.sin());
            let end = tangent_endpoint_on_globe(origin, dir * WHITEOUT_STARBURST_REACH);
            for e in &mut self.enemies {
                if capsule_circle_intersect_globe(
                    origin,
                    end,
                    WHITEOUT_STARBURST_THICKNESS * 0.5,
                    e.pos,
                    e.radius,
                ) {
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
        for i in 0..KALEIDOSCOPE_BEAMS {
            let a = base_angle + i as f32 * std::f32::consts::TAU / KALEIDOSCOPE_BEAMS as f32;
            let dir = Vec2::new(a.cos(), a.sin());
            let end = tangent_endpoint_on_globe(origin, dir * KALEIDOSCOPE_REACH);
            let color: [f32; 3] = match i % 3 {
                0 => [0.5, 1.0, 0.92],
                1 => [1.0, 0.45, 0.92],
                _ => [1.0, 0.95, 0.45],
            };
            for e in &mut self.enemies {
                if capsule_circle_intersect_globe(
                    origin,
                    end,
                    KALEIDOSCOPE_THICKNESS * 0.5,
                    e.pos,
                    e.radius,
                ) {
                    e.hp -= KALEIDOSCOPE_DAMAGE;
                }
            }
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
                let halo_positions: Vec<Vec2> = self
                    .halos
                    .iter()
                    .map(|h| {
                        let mut p = self.player.pos;
                        move_on_globe(&mut p, Vec2::new(h.angle.cos(), h.angle.sin()) * h.radius);
                        p
                    })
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
                if capsule_circle_intersect_globe(
                    start,
                    end,
                    THORNS_BEAM_THICKNESS * 0.5,
                    e.pos,
                    e.radius,
                ) {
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
