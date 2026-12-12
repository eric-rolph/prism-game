//! GPU draw-buffer generation: SDF circles, glowing beams, aim targets, and damage popups.

use super::*;

impl Game {
    pub(super) fn build_draw_buffers(&mut self) {
        self.circle_buf.clear();
        self.beam_buf.clear();
        self.popup_buf.clear();
        self.aim_target_buf.clear();
        let camera = self.camera;

        // Pack Pink Ghost Player Snipers + Aim-Trainer Targets for WebGL2 bloom & 2D sniper gauges!
        let player_screen = nearest_globe_pos(camera, self.player.pos);
        for t in &self.aim_targets {
            let pos = nearest_globe_pos(camera, t.pos);
            let life_frac = (1.0 - t.life / t.max_life).clamp(0.0, 1.0);
            let mut flags = 0u32;
            if t.golden {
                flags |= 1 << 0;
            }
            if self.deadeye_locks.iter().any(|&p| globe_distance(p, t.pos) < t.radius * 2.0) {
                flags |= 1 << 1;
            }
            if life_frac < 0.30 {
                flags |= 1 << 2;
            }
            self.aim_target_buf.push(AimTargetInstance {
                x: pos.x,
                y: pos.y,
                radius: t.radius,
                kind: t.kind as u32 as f32,
                progress: t.progress,
                life_frac,
                step: t.step as f32,
                total: t.total as f32,
                ghost_id: t.ghost_id as f32,
                flags: flags as f32,
            });
            // Pink/Magenta Ghost Sniper aesthetic (Golden-Rose for Ace Phantoms!).
            let (r, g, b, core_shape) = if t.golden {
                (1.0_f32, 0.86, 0.28, SHAPE_PRISM)
            } else {
                match t.kind {
                    AimDrillKind::Flick => (1.0, 0.28, 0.78, SHAPE_PRISM),
                    AimDrillKind::Track => (0.96, 0.32, 0.94, SHAPE_STAR),
                    AimDrillKind::Micro => (1.0, 0.22, 0.62, SHAPE_HEX),
                }
            };
            // Hostile narrowing sniper laser sightline painted onto the player!
            let threat = (1.0 - life_frac).clamp(0.0, 1.0);
            let pulse = if life_frac < 0.30 {
                0.65 + 0.35 * (self.time * 28.0).sin().abs()
            } else {
                1.0
            };
            self.beam_buf.push(BeamInstance {
                x0: pos.x,
                y0: pos.y,
                x1: player_screen.x,
                y1: player_screen.y,
                thickness: (0.8 + threat * 2.1) * pulse,
                r: 1.0,
                g: if t.golden { 0.82 } else { 0.22 + (1.0 - threat) * 0.28 },
                b: if t.golden { 0.32 } else { 0.72 },
                a: (0.16 + threat * 0.56) * pulse,
                glow: (0.8 + threat * 2.2) * pulse,
            });
            // Outer glowing optical ring (shrinks smoothly as the Ghost locks on!).
            self.circle_buf.push(CircleInstance {
                x: pos.x,
                y: pos.y,
                radius: t.radius * (1.0 + life_frac * 0.45),
                r,
                g,
                b,
                a: 0.76,
                glow: 2.3 + threat * 1.4,
                shape: SHAPE_RING,
            });
            // Luminous crystalline Ghost Prism silhouette.
            self.circle_buf.push(CircleInstance {
                x: pos.x,
                y: pos.y,
                radius: t.radius * 0.58,
                r,
                g,
                b,
                a: 0.94,
                glow: 2.6 + t.progress * 2.0 + threat * 1.2,
                shape: core_shape,
            });
        }

        // Dead-Eye Overdrive locked-on orbital target reticles!
        for &lp in &self.deadeye_locks {
            let pos = nearest_globe_pos(camera, lp);
            self.circle_buf.push(CircleInstance {
                x: pos.x,
                y: pos.y,
                radius: 26.0,
                r: 1.0,
                g: 0.90,
                b: 0.32,
                a: 0.92,
                glow: 3.4,
                shape: SHAPE_DIAMOND,
            });
            self.circle_buf.push(CircleInstance {
                x: pos.x,
                y: pos.y,
                radius: 34.0,
                r: 1.0,
                g: 0.72,
                b: 0.22,
                a: 0.65,
                glow: 2.2,
                shape: SHAPE_RING,
            });
        }

        // Capturable Prism Obelisk monolith + filling capture ring!
        if let Some(ob) = &self.obelisk {
            let opos = nearest_globe_pos(camera, ob.pos);
            let pulse = 0.8 + 0.2 * (self.time * 4.5).sin();
            self.circle_buf.push(CircleInstance {
                x: opos.x,
                y: opos.y,
                radius: ob.radius,
                r: 1.0,
                g: 0.84,
                b: 0.34,
                a: 0.34 + ob.progress * 0.38,
                glow: 1.5 + ob.progress * 2.4,
                shape: SHAPE_RING,
            });
            if ob.progress > 0.01 {
                self.circle_buf.push(CircleInstance {
                    x: opos.x,
                    y: opos.y,
                    radius: ob.radius * ob.progress,
                    r: 0.42,
                    g: 1.0,
                    b: 0.88,
                    a: 0.38,
                    glow: 2.2,
                    shape: SHAPE_RING,
                });
            }
            self.circle_buf.push(CircleInstance {
                x: opos.x,
                y: opos.y,
                radius: 20.0 * pulse,
                r: 1.0,
                g: 0.88,
                b: 0.42,
                a: 0.95,
                glow: 3.4,
                shape: SHAPE_PRISM,
            });
        }

        for &(world_pos, value, kind) in &self.raw_popups {
            let pos = nearest_globe_pos(camera, world_pos);
            self.popup_buf.push(DamagePopup {
                x: pos.x,
                y: pos.y,
                value,
                kind,
            });
        }

        // Blizzard frost fields — icy blue slow zones with crystalline hex core.
        for f in &self.frost_fields {
            let t = f.life / f.max_life;
            let fade = (1.0 - t).powf(0.6); // linger bright, then fade
            let pos = nearest_globe_pos(camera, f.pos);
            self.circle_buf.push(CircleInstance {
                x: pos.x,
                y: pos.y,
                radius: f.radius,
                r: 0.35,
                g: 0.78,
                b: 1.0,
                a: 0.24 * fade,
                glow: 0.8 * fade,
                shape: SHAPE_RING,
            });
            self.circle_buf.push(CircleInstance {
                x: pos.x,
                y: pos.y,
                radius: f.radius * 0.32,
                r: 0.6,
                g: 0.94,
                b: 1.0,
                a: 0.45 * fade,
                glow: 1.8 * fade,
                shape: SHAPE_HEX,
            });
        }

        // Ground pulses underneath everything else — crisp optical wave rings!
        let singularity_visual = self.inventory.has_evolution(EvolutionKind::Singularity);
        for p in &self.pulses {
            let t = p.life / p.max_life;
            let r = p.current_radius();
            let pos = nearest_globe_pos(camera, p.pos);
            let fade = (1.0 - t).clamp(0.0, 1.0);
            match p.kind {
                PulseKind::Interference => {
                    self.circle_buf.push(CircleInstance {
                        x: pos.x,
                        y: pos.y,
                        radius: r,
                        r: if singularity_visual { 0.36 } else { 0.42 },
                        g: if singularity_visual { 0.22 } else { 0.72 },
                        b: 1.0,
                        a: if singularity_visual { 0.72 } else { 0.56 } * fade,
                        glow: (if singularity_visual { 1.8 } else { 1.3 }) * fade,
                        shape: SHAPE_RING,
                    });
                    // Singularity: dark absorption core grows as the ring expands.
                    if singularity_visual {
                        self.circle_buf.push(CircleInstance {
                            x: pos.x,
                            y: pos.y,
                            radius: (r * 0.34).max(6.0),
                            r: 0.14,
                            g: 0.08,
                            b: 0.42,
                            a: 0.78 * fade,
                            glow: 0.2,
                            shape: SHAPE_HEX,
                        });
                    }
                }
                PulseKind::Mine => {
                    let pulse = 0.85 + (self.time * 7.0 + p.pos.x * 0.01).sin() * 0.15;
                    self.circle_buf.push(CircleInstance {
                        x: pos.x,
                        y: pos.y,
                        radius: r,
                        r: 0.22,
                        g: 1.0 * pulse,
                        b: 0.62,
                        a: 0.52 * fade,
                        glow: 1.55 * fade,
                        shape: SHAPE_RING,
                    });
                    self.circle_buf.push(CircleInstance {
                        x: pos.x,
                        y: pos.y,
                        radius: (r * 0.18).max(7.0),
                        r: 1.0,
                        g: 0.76,
                        b: 0.26,
                        a: 0.78 * fade,
                        glow: 2.4 * fade,
                        shape: SHAPE_HEX,
                    });
                    let glyph_r = (r * 0.43).max(12.0);
                    let spin = self.time * 3.2 + p.pos.x * 0.002 + p.pos.y * 0.003;
                    for i in 0..3 {
                        let a = spin + i as f32 * std::f32::consts::TAU / 3.0;
                        let node = pos + Vec2::new(a.cos(), a.sin()) * glyph_r;
                        self.beam_buf.push(BeamInstance {
                            x0: pos.x,
                            y0: pos.y,
                            x1: node.x,
                            y1: node.y,
                            thickness: 1.4 + fade,
                            r: 0.86,
                            g: 1.0,
                            b: 0.42,
                            a: 0.34 * fade,
                            glow: 1.2 * fade,
                        });
                        self.circle_buf.push(CircleInstance {
                            x: node.x,
                            y: node.y,
                            radius: 4.8 + 2.0 * fade,
                            r: 0.5,
                            g: 1.0,
                            b: 0.72,
                            a: 0.84 * fade,
                            glow: 2.0 * fade,
                            shape: SHAPE_DIAMOND,
                        });
                    }
                }
                PulseKind::DashBlast => {
                    self.circle_buf.push(CircleInstance {
                        x: pos.x,
                        y: pos.y,
                        radius: r,
                        r: 0.52,
                        g: 1.0,
                        b: 0.96,
                        a: 0.74 * fade,
                        glow: 2.2 * fade,
                        shape: SHAPE_RING,
                    });
                    self.circle_buf.push(CircleInstance {
                        x: pos.x,
                        y: pos.y,
                        radius: (r * 0.62).max(10.0),
                        r: 0.85,
                        g: 0.96,
                        b: 1.0,
                        a: 0.44 * fade,
                        glow: 1.1 * fade,
                        shape: SHAPE_RING,
                    });
                }
            }
        }

        // Jump shadow — offset from the player so the hop reads as height.
        if self.player.altitude > 0.02 {
            let mut shadow_pos = self.player.pos;
            let alt = self.player.altitude;
            move_on_globe(&mut shadow_pos, Vec2::new(-18.0, 24.0) * alt);
            let pos = nearest_globe_pos(camera, shadow_pos);
            self.circle_buf.push(CircleInstance {
                x: pos.x,
                y: pos.y,
                radius: self.player.radius * (1.45 + alt * 3.1),
                r: 0.0,
                g: 0.0,
                b: 0.04,
                a: alt * 0.26,
                glow: 0.0,
                shape: SHAPE_ORB,
            });
            self.circle_buf.push(CircleInstance {
                x: pos.x,
                y: pos.y,
                radius: self.player.radius * (0.78 + alt * 0.28),
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: alt * 0.62,
                glow: 0.0,
                shape: SHAPE_ORB,
            });
        }

        // Player (blink during i-frames, grows slightly at jump peak to sell height).
        let visible =
            self.player.iframe_timer <= 0.0 || ((self.player.iframe_timer * 16.0) as u32 % 2 == 0);
        if visible {
            let pos = nearest_globe_pos(camera, self.player.pos);
            let visual_r =
                self.player.radius * PLAYER_VISUAL_SCALE * (1.0 + self.player.altitude * 0.45);

            // ── Inventory-driven body evolution visuals ──────────────────
            // Precompute aggregated stats from inventory.
            let total_levels: u32 = {
                let mut s = 0u32;
                for i in 0..crate::shards::SHARD_COUNT {
                    s += self.inventory.levels[i] as u32;
                }
                s
            };
            let intensity = ((1.0 + total_levels as f32).ln() / (7.0_f32).ln()).min(1.0);

            // Beam-modifying shard total (for emitter node count).
            let beam_mod_levels = self.inventory.level(ShardKind::Split) as u32
                + self.inventory.level(ShardKind::Mirror) as u32
                + self.inventory.level(ShardKind::Chromatic) as u32
                + self.inventory.level(ShardKind::Lens) as u32
                + self.inventory.level(ShardKind::Refract) as u32
                + self.inventory.level(ShardKind::Echo) as u32;
            let emitter_count = (beam_mod_levels as usize).min(6);

            let barrier_lvl = self.inventory.level(ShardKind::Barrier);
            let thorns_lvl = self.inventory.level(ShardKind::Thorns);
            let halo_lvl = self.inventory.level(ShardKind::Halo);
            let evolution_active = self.inventory.active_evolution_bits() != 0;
            let kaleidoscope_active =
                self.inventory.has_evolution(EvolutionKind::Kaleidoscope);

            // 1a. Faint outer ring when 1-3 shards collected (shard count check).
            let owned_shards = (0..crate::shards::SHARD_COUNT)
                .filter(|&i| self.inventory.levels[i] > 0)
                .count();
            if owned_shards >= 1 && owned_shards <= 3 {
                self.circle_buf.push(CircleInstance {
                    x: pos.x,
                    y: pos.y,
                    radius: visual_r + 10.0,
                    r: 0.5,
                    g: 0.92,
                    b: 1.0,
                    a: 0.36,
                    glow: 0.7,
                    shape: SHAPE_RING,
                });
            }

            // 1a-surge. Live Resonance Surge Power-Up Aura around the player prism!
            let active_surge = self.surge_tier();
            if active_surge >= 1 {
                let pulse = 0.84 + 0.16 * (self.time * (5.0 + active_surge as f32 * 2.0)).sin();
                let hue = (self.time * 1.8) % 1.0;
                let (sr, sg, sb) = match active_surge {
                    1 => (0.38_f32, 0.96, 1.0),
                    2 => (0.82, 0.54, 1.0),
                    3 => (1.0, 0.86, 0.32),
                    _ => (
                        0.58 + 0.42 * (hue * std::f32::consts::TAU).cos(),
                        0.58 + 0.42 * (hue * std::f32::consts::TAU + 2.094).cos(),
                        0.58 + 0.42 * (hue * std::f32::consts::TAU + 4.189).cos(),
                    ),
                };
                let aura_r = visual_r + 15.0 + active_surge as f32 * 4.5;
                self.circle_buf.push(CircleInstance {
                    x: pos.x,
                    y: pos.y,
                    radius: aura_r * pulse,
                    r: sr,
                    g: sg,
                    b: sb,
                    a: 0.48 + active_surge as f32 * 0.09,
                    glow: 1.6 + active_surge as f32 * 0.55,
                    shape: SHAPE_RING,
                });
                // Orbiting Resonance Surge crystal pips visually showing Surge Tier I..IV!
                for si in 0..active_surge {
                    let ang = self.time * (2.6 + active_surge as f32 * 0.65)
                        + (si as f32) * std::f32::consts::TAU / active_surge as f32;
                    self.circle_buf.push(CircleInstance {
                        x: pos.x + ang.cos() * (aura_r + 3.0),
                        y: pos.y + ang.sin() * (aura_r + 3.0),
                        radius: 4.0 + active_surge as f32 * 0.5,
                        r: sr,
                        g: sg,
                        b: sb,
                        a: 0.92,
                        glow: 2.6,
                        shape: SHAPE_DIAMOND,
                    });
                }
            }

            // 1b. Defensive shield ring (Barrier or Thorns owned).
            if barrier_lvl > 0 || thorns_lvl > 0 {
                let pulse = 0.7 + 0.3 * (self.time * 3.5).sin();
                self.circle_buf.push(CircleInstance {
                    x: pos.x,
                    y: pos.y,
                    radius: visual_r + 14.0,
                    r: 0.25,
                    g: 0.82,
                    b: 1.0,
                    a: 0.42 * pulse,
                    glow: (0.8 + (barrier_lvl + thorns_lvl) as f32 * 0.14) * pulse,
                    shape: SHAPE_RING,
                });
            }

            // 1c. Orbiting emitter nodes for beam-modifying shards.
            if emitter_count > 0 {
                let orbit_speed = 1.2 + total_levels as f32 * 0.04;
                let orbit_r = 19.0;
                let chrom = self.inventory.level(ShardKind::Chromatic) as f32 / 6.0;
                let node_r = 0.5 + chrom * 0.5;
                let node_g = 0.9 - chrom * 0.4;
                let node_b = 1.0;
                for i in 0..emitter_count {
                    let angle = self.time * orbit_speed
                        + i as f32 * (std::f32::consts::TAU / emitter_count as f32);
                    let offset = Vec2::new(angle.cos(), angle.sin()) * orbit_r;
                    let mut node_world = self.player.pos;
                    move_on_globe(&mut node_world, offset);
                    let np = nearest_globe_pos(camera, node_world);
                    self.circle_buf.push(CircleInstance {
                        x: np.x,
                        y: np.y,
                        radius: 4.2 + intensity * 1.6,
                        r: node_r,
                        g: node_g,
                        b: node_b,
                        a: 0.92,
                        glow: 1.9 + intensity * 1.0,
                        shape: SHAPE_DIAMOND,
                    });
                }
            }

            // 1d. Second inner orbit ring when total shards > 10.
            if total_levels > 10 {
                let inner_count = 6usize;
                let inner_speed = 2.5 + total_levels as f32 * 0.05;
                let inner_r = 12.0;
                for i in 0..inner_count {
                    let angle = -self.time * inner_speed
                        + i as f32 * (std::f32::consts::TAU / inner_count as f32);
                    let offset = Vec2::new(angle.cos(), angle.sin()) * inner_r;
                    let mut node_world = self.player.pos;
                    move_on_globe(&mut node_world, offset);
                    let np = nearest_globe_pos(camera, node_world);
                    self.circle_buf.push(CircleInstance {
                        x: np.x,
                        y: np.y,
                        radius: 2.6 + intensity * 0.9,
                        r: 0.8,
                        g: 1.0,
                        b: 0.95,
                        a: 0.72,
                        glow: 1.3,
                        shape: SHAPE_DIAMOND,
                    });
                }
            }

            // 1e. 12-point geometric ring when any evolution active.
            if evolution_active {
                let geo_r = 31.0 + (if kaleidoscope_active { 5.0 } else { 0.0 });
                let geo_count = 12usize;
                let spin = self.time * 0.35;
                for i in 0..geo_count {
                    let angle =
                        spin + i as f32 * (std::f32::consts::TAU / geo_count as f32);
                    let offset = Vec2::new(angle.cos(), angle.sin()) * geo_r;
                    let mut node_world = self.player.pos;
                    move_on_globe(&mut node_world, offset);
                    let np = nearest_globe_pos(camera, node_world);
                    let hue_shift = i as f32 / geo_count as f32;
                    let cr = 0.5 + 0.5 * (hue_shift * std::f32::consts::TAU).cos();
                    let cg = 0.5 + 0.5 * (hue_shift * std::f32::consts::TAU + 2.094).cos();
                    let cb = 0.5 + 0.5 * (hue_shift * std::f32::consts::TAU + 4.189).cos();
                    self.circle_buf.push(CircleInstance {
                        x: np.x,
                        y: np.y,
                        radius: 3.6,
                        r: cr,
                        g: cg,
                        b: cb,
                        a: 0.82 + 0.18 * intensity,
                        glow: 1.7 + intensity,
                        shape: SHAPE_DIAMOND,
                    });
                }
            }

            // Targeting ring — dotted circle showing attack intent, design-spec dashed orbit.
            {
                let ring_r = 28.0;
                let dot_count = 12usize;
                let ring_alpha = (0.18 + intensity * 0.12).min(0.32);
                let spin = self.time * 0.12;
                for i in 0..dot_count {
                    let angle = spin + i as f32 * std::f32::consts::TAU / dot_count as f32;
                    let offset = Vec2::new(angle.cos(), angle.sin()) * ring_r;
                    let mut dot_world = self.player.pos;
                    move_on_globe(&mut dot_world, offset);
                    let dp = nearest_globe_pos(camera, dot_world);
                    self.circle_buf.push(CircleInstance {
                        x: dp.x,
                        y: dp.y,
                        radius: 1.4,
                        r: 0.66,
                        g: 0.94,
                        b: 1.0,
                        a: ring_alpha,
                        glow: 0.15,
                        shape: SHAPE_DIAMOND,
                    });
                }
            }

            // Soft lantern aura — restrained so faceted prism crystal reads cleanly.
            self.circle_buf.push(CircleInstance {
                x: pos.x,
                y: pos.y,
                radius: visual_r * 2.6,
                r: 0.45,
                g: 0.88,
                b: 1.0,
                a: 0.07,
                glow: 0.95 + intensity * 0.4,
                shape: SHAPE_ORB,
            });

            // Core player body — spinning faceted prismatic crystal!
            self.circle_buf.push(CircleInstance {
                x: pos.x,
                y: pos.y,
                radius: visual_r * 1.65,
                r: 0.72,
                g: 0.96,
                b: 1.0,
                a: 1.0,
                glow: 1.45 + self.player.altitude * 0.8 + intensity * 0.45,
                shape: SHAPE_PRISM,
            });

            // Halo enhancement: bright crystalline center when Halo is owned.
            if halo_lvl > 0 {
                self.circle_buf.push(CircleInstance {
                    x: pos.x,
                    y: pos.y,
                    radius: visual_r * 0.62,
                    r: 1.0,
                    g: 0.98,
                    b: 0.85,
                    a: 0.92,
                    glow: 2.0 + halo_lvl as f32 * 0.45,
                    shape: SHAPE_DIAMOND,
                });
            }
        }

        // Altitude ring — crisp horizon ring at jump peak.
        if self.player.altitude > 0.05 {
            let pos = nearest_globe_pos(camera, self.player.pos);
            let ring_r =
                self.player.radius * PLAYER_VISUAL_SCALE * (1.0 + self.player.altitude * 0.45) + 9.0;
            self.circle_buf.push(CircleInstance {
                x: pos.x,
                y: pos.y,
                radius: ring_r,
                r: 0.58,
                g: 0.92,
                b: 1.0,
                a: self.player.altitude * 0.65,
                glow: 0.9,
                shape: SHAPE_RING,
            });
        }

        // HP ring around player.
        let hp_frac = self.player.hp / self.player.max_hp;
        if hp_frac < 1.0 {
            let pos = nearest_globe_pos(camera, self.player.pos);
            self.circle_buf.push(CircleInstance {
                x: pos.x,
                y: pos.y,
                radius: self.player.radius * PLAYER_VISUAL_SCALE + 6.0,
                r: 1.0 - hp_frac * 0.45,
                g: hp_frac * 0.8,
                b: hp_frac * 0.5,
                a: 0.45 + (1.0 - hp_frac) * 0.4,
                glow: 1.2 + (1.0 - hp_frac) * 1.4,
                shape: SHAPE_RING,
            });
        }

        // Halos — luminous golden crystal diamonds.
        for h in &self.halos {
            let mut p = self.player.pos;
            move_on_globe(&mut p, Vec2::new(h.angle.cos(), h.angle.sin()) * h.radius);
            let p = nearest_globe_pos(camera, p);
            self.circle_buf.push(CircleInstance {
                x: p.x,
                y: p.y,
                radius: h.size * 1.25,
                r: 1.0,
                g: 0.94,
                b: 0.62,
                a: 1.0,
                glow: 2.2,
                shape: SHAPE_DIAMOND,
            });
        }

        // Barrier shield ring — crisp glowing optical bubble rim!
        if self.player.barrier_max > 0.0 {
            let fill = self.player.barrier_hp / self.player.barrier_max;
            let pos = nearest_globe_pos(camera, self.player.pos);
            self.circle_buf.push(CircleInstance {
                x: pos.x,
                y: pos.y,
                radius: BARRIER_RADIUS,
                r: 0.34,
                g: 0.78,
                b: 1.0,
                a: 0.36 * fill,
                glow: 1.2 * fill,
                shape: SHAPE_RING,
            });
        }

        // Boss rendering — dispatches by kind.
        if let Some(boss) = &self.boss {
            let pos = nearest_globe_pos(camera, boss.pos);
            let dying_alpha = if boss.state == BossState::Dying {
                (boss.state_timer / BOSS_DEATH_TIME).clamp(0.0, 1.0)
            } else {
                1.0
            };

            match boss.kind {
                BossKind::Sentinel => match boss.state {
                    BossState::Telegraphing => {
                        let t = (1.0 - boss.state_timer / BOSS_TELEGRAPH_TIME).clamp(0.0, 1.0);
                        self.circle_buf.push(CircleInstance {
                            x: pos.x,
                            y: pos.y,
                            radius: SENTINEL_RADIUS * (1.0 + t * 1.6),
                            r: 1.0,
                            g: 0.95,
                            b: 0.75,
                            a: 0.40 + t * 0.35,
                            glow: 2.4 + t * 3.5,
                            shape: SHAPE_RING,
                        });
                        self.circle_buf.push(CircleInstance {
                            x: pos.x,
                            y: pos.y,
                            radius: boss.radius,
                            r: 1.0,
                            g: 1.0,
                            b: 1.0,
                            a: 0.72,
                            glow: 3.8,
                            shape: SHAPE_STAR,
                        });
                    }
                    BossState::Active | BossState::Dying => {
                        let hp_pct = (boss.hp / boss.max_hp).clamp(0.0, 1.0);
                        let (r, g, b, glow) = match boss.phase {
                            0 => (1.0_f32, 0.96, 0.88, 3.6_f32),
                            1 => (1.0, 0.48, 0.18, 4.4),
                            _ => (1.0, 0.14, 0.14, 5.0),
                        };
                        self.circle_buf.push(CircleInstance {
                            x: pos.x,
                            y: pos.y,
                            radius: boss.radius + 10.0,
                            r,
                            g,
                            b,
                            a: 0.50 * dying_alpha,
                            glow: glow * 1.1 * dying_alpha,
                            shape: SHAPE_RING,
                        });
                        self.circle_buf.push(CircleInstance {
                            x: pos.x,
                            y: pos.y,
                            radius: boss.radius * 1.08,
                            r,
                            g,
                            b,
                            a: (0.78 + hp_pct * 0.18) * dying_alpha,
                            glow: glow * dying_alpha,
                            shape: SHAPE_STAR,
                        });
                        if boss.state == BossState::Active {
                            for i in 0..boss.shield_hp.len() {
                                if boss.shield_hp[i] <= 0.0 {
                                    continue;
                                }
                                let shield_fill = boss.shield_hp[i] / SENTINEL_SHIELD_HP;
                                let sp =
                                    nearest_globe_pos(camera, Self::sentinel_shield_pos(boss, i));
                                self.circle_buf.push(CircleInstance {
                                    x: sp.x,
                                    y: sp.y,
                                    radius: SENTINEL_SHIELD_RADIUS + 4.0 * shield_fill,
                                    r: 0.55,
                                    g: 0.92,
                                    b: 1.0,
                                    a: 0.70 + shield_fill * 0.25,
                                    glow: 3.0 + shield_fill * 1.8,
                                    shape: SHAPE_HEX,
                                });
                            }
                        }
                    }
                },
                BossKind::Hydra => match boss.state {
                    BossState::Telegraphing => {
                        let t = (1.0 - boss.state_timer / BOSS_TELEGRAPH_TIME).clamp(0.0, 1.0);
                        for i in 0..3usize {
                            let lp = nearest_globe_pos(camera, Self::hydra_lobe_pos(boss, i));
                            let [r, g, b] = HYDRA_LOBE_COLORS[i];
                            self.circle_buf.push(CircleInstance {
                                x: lp.x,
                                y: lp.y,
                                radius: HYDRA_LOBE_RADIUS * (0.4 + t * 0.7),
                                r,
                                g,
                                b,
                                a: 0.36 + t * 0.45,
                                glow: 2.0 + t * 3.2,
                                shape: SHAPE_HEX,
                            });
                        }
                    }
                    BossState::Active | BossState::Dying => {
                        self.circle_buf.push(CircleInstance {
                            x: pos.x,
                            y: pos.y,
                            radius: HYDRA_LOBE_RADIUS * 0.7,
                            r: 0.65,
                            g: 0.65,
                            b: 0.75,
                            a: 0.34 * dying_alpha,
                            glow: 1.4 * dying_alpha,
                            shape: SHAPE_STAR,
                        });
                        for i in 0..3usize {
                            if boss.lobe_hp[i] <= 0.0 && boss.state != BossState::Dying {
                                continue;
                            }
                            let lobe_fill = (boss.lobe_hp[i] / HYDRA_HP_PER_LOBE).clamp(0.0, 1.0);
                            let lp = nearest_globe_pos(camera, Self::hydra_lobe_pos(boss, i));
                            let [r, g, b] = HYDRA_LOBE_COLORS[i];
                            self.circle_buf.push(CircleInstance {
                                x: lp.x,
                                y: lp.y,
                                radius: HYDRA_LOBE_RADIUS + 5.0 * lobe_fill,
                                r,
                                g,
                                b,
                                a: (0.68 + lobe_fill * 0.28) * dying_alpha,
                                glow: (3.2 + lobe_fill * 2.2) * dying_alpha,
                                shape: SHAPE_HEX,
                            });
                        }
                    }
                },
                BossKind::VoidPrism => {
                    let hp_pct = (boss.hp / boss.max_hp).clamp(0.0, 1.0);
                    match boss.state {
                        BossState::Telegraphing => {
                            let t = (1.0 - boss.state_timer / BOSS_TELEGRAPH_TIME).clamp(0.0, 1.0);
                            self.circle_buf.push(CircleInstance {
                                x: pos.x,
                                y: pos.y,
                                radius: VOID_PRISM_RADIUS * (0.3 + t * 1.7),
                                r: 0.65,
                                g: 0.32,
                                b: 1.0,
                                a: 0.30 + t * 0.40,
                                glow: 2.0 + t * 4.5,
                                shape: SHAPE_RING,
                            });
                            self.circle_buf.push(CircleInstance {
                                x: pos.x,
                                y: pos.y,
                                radius: VOID_PRISM_RADIUS * (0.4 + t * 0.65),
                                r: 0.25,
                                g: 0.08,
                                b: 0.55,
                                a: 0.62 + t * 0.32,
                                glow: 2.2 + t * 2.8,
                                shape: SHAPE_PRISM,
                            });
                        }
                        BossState::Active | BossState::Dying => {
                            let glow_base = if boss.phase == 1 { 5.2 } else { 4.0 };
                            self.circle_buf.push(CircleInstance {
                                x: pos.x,
                                y: pos.y,
                                radius: boss.radius + 14.0,
                                r: 0.72,
                                g: 0.35,
                                b: 1.0,
                                a: (0.45 + hp_pct * 0.25) * dying_alpha,
                                glow: glow_base * 1.15 * dying_alpha,
                                shape: SHAPE_RING,
                            });
                            self.circle_buf.push(CircleInstance {
                                x: pos.x,
                                y: pos.y,
                                radius: boss.radius * 1.05,
                                r: 0.24,
                                g: 0.06,
                                b: 0.52,
                                a: (0.86 + hp_pct * 0.14) * dying_alpha,
                                glow: glow_base * dying_alpha,
                                shape: SHAPE_PRISM,
                            });
                            self.circle_buf.push(CircleInstance {
                                x: pos.x,
                                y: pos.y,
                                radius: boss.radius * 0.66,
                                r: 0.85,
                                g: 0.55,
                                b: 1.0,
                                a: (0.55 + hp_pct * 0.25) * dying_alpha,
                                glow: (glow_base * 0.85) * dying_alpha,
                                shape: SHAPE_STAR,
                            });
                        }
                    }
                }
                BossKind::PrismLattice => {
                    let hp_pct = (boss.hp / boss.max_hp).clamp(0.0, 1.0);
                    let count = Self::lattice_spoke_count(boss);
                    self.circle_buf.push(CircleInstance {
                        x: pos.x,
                        y: pos.y,
                        radius: boss.radius + 12.0,
                        r: 0.35,
                        g: 0.95,
                        b: 1.0,
                        a: 0.52 * dying_alpha,
                        glow: 3.4 * dying_alpha,
                        shape: SHAPE_RING,
                    });
                    self.circle_buf.push(CircleInstance {
                        x: pos.x,
                        y: pos.y,
                        radius: boss.radius,
                        r: 0.25,
                        g: 0.78,
                        b: 1.0,
                        a: (0.78 + hp_pct * 0.2) * dying_alpha,
                        glow: 3.6 * dying_alpha,
                        shape: SHAPE_HEX,
                    });
                    if boss.state == BossState::Active {
                        for i in 0..count {
                            let a = boss.spoke_angle
                                + (i as f32) * std::f32::consts::TAU / count as f32;
                            let end_w = tangent_endpoint_on_globe(
                                boss.pos,
                                Vec2::new(a.cos(), a.sin()) * LATTICE_SPOKE_LENGTH,
                            );
                            let end_s = nearest_globe_pos(camera, end_w);
                            let disabled = boss.spoke_disabled[i] > 0.0;
                            self.beam_buf.push(BeamInstance {
                                x0: pos.x,
                                y0: pos.y,
                                x1: end_s.x,
                                y1: end_s.y,
                                thickness: if disabled { 1.2 } else { 5.2 },
                                r: if disabled { 0.35 } else { 1.0 },
                                g: if disabled { 0.55 } else { 0.34 },
                                b: if disabled { 0.7 } else { 0.22 },
                                a: if disabled { 0.22 } else { 0.85 },
                                glow: if disabled { 0.4 } else { 2.8 },
                            });
                            if !disabled {
                                let rp = nearest_globe_pos(camera, Self::lattice_relay_pos(boss, i));
                                self.circle_buf.push(CircleInstance {
                                    x: rp.x,
                                    y: rp.y,
                                    radius: 13.0,
                                    r: 1.0,
                                    g: 0.86,
                                    b: 0.28,
                                    a: 0.92,
                                    glow: 3.0,
                                    shape: SHAPE_DIAMOND,
                                });
                                self.aim_target_buf.push(AimTargetInstance {
                                    x: rp.x,
                                    y: rp.y,
                                    radius: 17.0,
                                    kind: 3.0,
                                    progress: 0.0,
                                    life_frac: 1.0,
                                    step: (i + 1) as f32,
                                    total: count as f32,
                                    ghost_id: -1.0,
                                    flags: 1.0,
                                });
                            }
                        }
                    }
                }
                BossKind::MirrorSovereign => {
                    let stunned = boss.stun_timer > 0.0;
                    self.circle_buf.push(CircleInstance {
                        x: pos.x,
                        y: pos.y,
                        radius: boss.radius + 10.0,
                        r: if stunned { 1.0 } else { 1.0 },
                        g: if stunned { 0.92 } else { 0.26 },
                        b: if stunned { 0.36 } else { 0.84 },
                        a: 0.62 * dying_alpha,
                        glow: (if stunned { 4.4 } else { 3.2 }) * dying_alpha,
                        shape: SHAPE_RING,
                    });
                    self.circle_buf.push(CircleInstance {
                        x: pos.x,
                        y: pos.y,
                        radius: boss.radius,
                        r: 1.0,
                        g: if stunned { 0.94 } else { 0.36 },
                        b: if stunned { 0.48 } else { 0.88 },
                        a: 0.92 * dying_alpha,
                        glow: 3.8 * dying_alpha,
                        shape: SHAPE_PRISM,
                    });
                    if boss.state == BossState::Active && !stunned {
                        // 2 translucent Mirror Decoys orbiting the Sovereign!
                        for &da in &boss.decoy_angles {
                            let dp = nearest_globe_pos(
                                camera,
                                tangent_endpoint_on_globe(
                                    boss.pos,
                                    Vec2::new(da.cos(), da.sin()) * SOVEREIGN_DECOY_ORBIT,
                                ),
                            );
                            self.circle_buf.push(CircleInstance {
                                x: dp.x,
                                y: dp.y,
                                radius: boss.radius * 0.82,
                                r: 0.92,
                                g: 0.38,
                                b: 0.96,
                                a: 0.44,
                                glow: 2.0,
                                shape: SHAPE_PRISM,
                            });
                        }
                        // Visible boss sniper lock sightline while charging!
                        if boss.aim_charge > 0.01 {
                            let aim_end = nearest_globe_pos(
                                camera,
                                tangent_endpoint_on_globe(boss.pos, boss.aim_dir * 520.0),
                            );
                            self.beam_buf.push(BeamInstance {
                                x0: pos.x,
                                y0: pos.y,
                                x1: aim_end.x,
                                y1: aim_end.y,
                                thickness: 1.4 + boss.aim_charge * 3.2,
                                r: 1.0,
                                g: 0.22 + (1.0 - boss.aim_charge) * 0.5,
                                b: 0.72,
                                a: 0.35 + boss.aim_charge * 0.55,
                                glow: 2.4 + boss.aim_charge * 2.2,
                            });
                            self.aim_target_buf.push(AimTargetInstance {
                                x: pos.x,
                                y: pos.y,
                                radius: boss.radius + 8.0,
                                kind: 3.0,
                                progress: boss.aim_charge,
                                life_frac: (1.0 - boss.aim_charge).clamp(0.0, 1.0),
                                step: 1.0,
                                total: 1.0,
                                ghost_id: -1.0,
                                flags: 5.0,
                            });
                        }
                    }
                }
                BossKind::ChronoEclipse => {
                    let is_lunar = boss.phase == 1;
                    self.circle_buf.push(CircleInstance {
                        x: pos.x,
                        y: pos.y,
                        radius: boss.radius + 14.0,
                        r: if is_lunar { 0.56 } else { 1.0 },
                        g: if is_lunar { 0.42 } else { 0.76 },
                        b: if is_lunar { 1.0 } else { 0.22 },
                        a: 0.60 * dying_alpha,
                        glow: 3.8 * dying_alpha,
                        shape: SHAPE_RING,
                    });
                    self.circle_buf.push(CircleInstance {
                        x: pos.x,
                        y: pos.y,
                        radius: boss.radius,
                        r: if is_lunar { 0.28 } else { 1.0 },
                        g: if is_lunar { 0.16 } else { 0.56 },
                        b: if is_lunar { 0.72 } else { 0.14 },
                        a: 0.90 * dying_alpha,
                        glow: 4.0 * dying_alpha,
                        shape: SHAPE_STAR,
                    });
                    if boss.state == BossState::Active {
                        if !is_lunar {
                            // Solar Flare scorching corridors!
                            for i in 0..3 {
                                let a = boss.spoke_angle + (i as f32) * std::f32::consts::TAU / 3.0;
                                let end_s = nearest_globe_pos(
                                    camera,
                                    tangent_endpoint_on_globe(boss.pos, Vec2::new(a.cos(), a.sin()) * 290.0),
                                );
                                self.beam_buf.push(BeamInstance {
                                    x0: pos.x,
                                    y0: pos.y,
                                    x1: end_s.x,
                                    y1: end_s.y,
                                    thickness: 8.5,
                                    r: 1.0,
                                    g: 0.68,
                                    b: 0.18,
                                    a: 0.80,
                                    glow: 3.4,
                                });
                            }
                        } else {
                            // Click-to-detonate converging Lunar Prisms!
                            for (i, &(lp_w, alive)) in boss.lunar_prisms.iter().enumerate() {
                                if !alive {
                                    continue;
                                }
                                let lp = nearest_globe_pos(camera, lp_w);
                                self.circle_buf.push(CircleInstance {
                                    x: lp.x,
                                    y: lp.y,
                                    radius: 17.0,
                                    r: 0.76,
                                    g: 0.42,
                                    b: 1.0,
                                    a: 0.92,
                                    glow: 3.2,
                                    shape: SHAPE_DIAMOND,
                                });
                                self.aim_target_buf.push(AimTargetInstance {
                                    x: lp.x,
                                    y: lp.y,
                                    radius: 20.0,
                                    kind: 3.0,
                                    progress: 0.0,
                                    life_frac: 1.0,
                                    step: (i + 1) as f32,
                                    total: 6.0,
                                    ghost_id: -1.0,
                                    flags: 1.0,
                                });
                            }
                        }
                    }
                }
            }

            // Universal Orbiting Boss Weakpoint Core (Weakpoint Sight @3+ Optical Stacks, or Sentinel/VoidPrism)!
            if boss.state == BossState::Active
                && boss.weakpoint_cooldown <= 0.0
                && (self.optical_stacks >= 3
                    || matches!(boss.kind, BossKind::Sentinel | BossKind::VoidPrism))
            {
                let wp = nearest_globe_pos(camera, Self::boss_weakpoint_pos(boss));
                self.circle_buf.push(CircleInstance {
                    x: wp.x,
                    y: wp.y,
                    radius: 13.0,
                    r: 1.0,
                    g: 0.92,
                    b: 0.30,
                    a: 0.95,
                    glow: 3.8,
                    shape: SHAPE_DIAMOND,
                });
                self.aim_target_buf.push(AimTargetInstance {
                    x: wp.x,
                    y: wp.y,
                    radius: 18.0,
                    kind: 3.0,
                    progress: 0.0,
                    life_frac: 1.0,
                    step: 1.0,
                    total: 1.0,
                    ghost_id: -1.0,
                    flags: 1.0,
                });
            }
        }

        // Void shockwaves — crisp expanding violet wave rings.
        for sw in &self.void_shockwaves {
            let sw_pos = nearest_globe_pos(camera, sw.pos);
            let r = sw.current_radius();
            let fade = (1.0 - sw.life / sw.max_life).clamp(0.0, 1.0);
            self.circle_buf.push(CircleInstance {
                x: sw_pos.x,
                y: sw_pos.y,
                radius: r,
                r: 0.68,
                g: 0.24,
                b: 1.0,
                a: fade * 0.72,
                glow: 2.8 * fade,
                shape: SHAPE_RING,
            });
            if r > 12.0 {
                self.circle_buf.push(CircleInstance {
                    x: sw_pos.x,
                    y: sw_pos.y,
                    radius: r - 8.0,
                    r: 0.28,
                    g: 0.06,
                    b: 0.62,
                    a: fade * 0.36,
                    glow: 1.1,
                    shape: SHAPE_RING,
                });
            }
        }

        // VoidShells — descending dark crystalline orbs with crisp telegraph rings.
        for s in &self.void_shells {
            let pos = nearest_globe_pos(camera, s.target);
            let t = 1.0 - s.altitude;
            let visual_r = s.radius * (3.5 - t * 2.5);
            self.circle_buf.push(CircleInstance {
                x: pos.x,
                y: pos.y,
                radius: visual_r,
                r: 0.52,
                g: 0.12,
                b: 1.0,
                a: 0.62 + t * 0.3,
                glow: 2.5 - t * 0.9,
                shape: SHAPE_STAR,
            });
            self.circle_buf.push(CircleInstance {
                x: pos.x,
                y: pos.y,
                radius: VOID_SHELL_LAND_RADIUS_DAMAGE,
                r: 0.72,
                g: 0.12,
                b: 0.92,
                a: 0.22 + t * 0.45,
                glow: 0.6 + t * 1.2,
                shape: SHAPE_RING,
            });
        }

        // Weaver laser-tether beams drawn cleanly between linked pairs!
        let mut drawn_weavers: Vec<(u32, Vec2)> = Vec::new();
        for e in &self.enemies {
            if e.kind == EnemyKind::Weaver && e.link_id > 0 {
                let p = nearest_globe_pos(camera, e.pos);
                if let Some((_, other)) = drawn_weavers.iter().find(|(id, _)| *id == e.link_id) {
                    if (*other - p).length() < 320.0 {
                        self.beam_buf.push(BeamInstance {
                            x0: other.x,
                            y0: other.y,
                            x1: p.x,
                            y1: p.y,
                            thickness: 4.0,
                            r: 1.0,
                            g: 0.34,
                            b: 0.16,
                            a: 0.86,
                            glow: 2.6,
                        });
                    }
                } else {
                    drawn_weavers.push((e.link_id, p));
                }
            }
        }

        // Enemies — distinct geometric SDF silhouettes by combat role.
        let hit_set: Vec<Vec2> = self.hit_flash_positions.clone();
        for e in &self.enemies {
            let pos = nearest_globe_pos(camera, e.pos);
            let is_hit = hit_set.iter().any(|h| globe_distance(*h, e.pos) < 1.0);
            let body_shape = if e.mini_boss.is_some() {
                SHAPE_STAR
            } else {
                match e.kind {
                    EnemyKind::Drone | EnemyKind::Dasher | EnemyKind::Umbra | EnemyKind::Stalker => {
                        SHAPE_CHEVRON
                    }
                    EnemyKind::Brute | EnemyKind::Splitter | EnemyKind::Reflector => SHAPE_HEX,
                    EnemyKind::Carrier => SHAPE_DIAMOND,
                    EnemyKind::Orbiter
                    | EnemyKind::Emitter
                    | EnemyKind::Pulsar
                    | EnemyKind::Weaver
                    | EnemyKind::Anchor => SHAPE_STAR,
                }
            };
            // Role-specific tactical telegraphs & auras!
            if e.kind == EnemyKind::Anchor && e.state == EnemyState::Anchored {
                self.circle_buf.push(CircleInstance {
                    x: pos.x,
                    y: pos.y,
                    radius: 135.0,
                    r: 0.45,
                    g: 0.28,
                    b: 1.0,
                    a: 0.22,
                    glow: 1.1,
                    shape: SHAPE_RING,
                });
            } else if e.kind == EnemyKind::Stalker && e.state == EnemyState::Blinking {
                let dest = nearest_globe_pos(camera, e.charge_dir);
                self.circle_buf.push(CircleInstance {
                    x: dest.x,
                    y: dest.y,
                    radius: 18.0 * (0.5 + e.state_timer),
                    r: 1.0,
                    g: 0.28,
                    b: 0.96,
                    a: 0.72,
                    glow: 2.4,
                    shape: SHAPE_RING,
                });
            } else if e.kind == EnemyKind::Reflector && e.shield_broken_timer <= 0.0 {
                // Gleaming front mirror shield arc + glowing amber dorsal weakpoint!
                let fwd = e.charge_dir.normalize_or_zero();
                let sp = pos + fwd * (e.radius * 0.92);
                self.circle_buf.push(CircleInstance {
                    x: sp.x,
                    y: sp.y,
                    radius: e.radius * 0.72,
                    r: 0.85,
                    g: 0.97,
                    b: 1.0,
                    a: 0.82,
                    glow: 2.4,
                    shape: SHAPE_RING,
                });
                let weak = pos - fwd * (e.radius * 0.78);
                self.circle_buf.push(CircleInstance {
                    x: weak.x,
                    y: weak.y,
                    radius: 5.5,
                    r: 1.0,
                    g: 0.82,
                    b: 0.22,
                    a: 0.92,
                    glow: 2.8,
                    shape: SHAPE_DIAMOND,
                });
            } else if e.kind == EnemyKind::Carrier {
                self.circle_buf.push(CircleInstance {
                    x: pos.x,
                    y: pos.y,
                    radius: e.radius * 1.9,
                    r: 1.0,
                    g: 0.88,
                    b: 0.28,
                    a: 0.55,
                    glow: 2.6,
                    shape: SHAPE_RING,
                });
            }
            if e.prism_mark_timer > 0.0 {
                self.circle_buf.push(CircleInstance {
                    x: pos.x,
                    y: pos.y,
                    radius: e.radius + 7.0,
                    r: 1.0,
                    g: 0.42,
                    b: 0.92,
                    a: 0.65,
                    glow: 2.2,
                    shape: SHAPE_RING,
                });
            }

            if is_hit {
                self.circle_buf.push(CircleInstance {
                    x: pos.x,
                    y: pos.y,
                    radius: e.radius * 1.55,
                    r: 1.0,
                    g: 1.0,
                    b: 1.0,
                    a: 1.0,
                    glow: 3.6,
                    shape: body_shape,
                });
            } else {
                let (er, eg, eb, base_alpha, glow_mult) = match e.state {
                    EnemyState::Telegraphing => {
                        let flash = if (e.state_timer * 12.0) as u32 % 2 == 0 {
                            1.9
                        } else {
                            0.7
                        };
                        (e.color[0], e.color[1], e.color[2], 1.0_f32, flash)
                    }
                    EnemyState::Pulsing => {
                        let pulse = (1.0 - e.state_timer / PULSAR_PULSE_TIME).clamp(0.0, 1.0);
                        (
                            1.0_f32,
                            0.95 + pulse * 0.05,
                            0.35 + pulse * 0.35,
                            0.76 + pulse * 0.20,
                            1.8 + pulse * 3.0,
                        )
                    }
                    _ if e.kind == EnemyKind::Umbra => {
                        let phase = (self.time * 2.7 + e.state_timer).sin() * 0.5 + 0.5;
                        (
                            e.color[0],
                            e.color[1],
                            e.color[2],
                            0.22 + phase * 0.62,
                            0.4 + phase * 2.0,
                        )
                    }
                    _ if e.kind == EnemyKind::Orbiter && e.state == EnemyState::Orbiting => {
                        let collapse =
                            (1.0 - (e.charge_dir.x - ORBITER_MIN_RADIUS) / 160.0).clamp(0.0, 1.0);
                        (
                            e.color[0],
                            e.color[1],
                            e.color[2],
                            1.0,
                            1.0 + collapse * 2.0,
                        )
                    }
                    _ if e.mini_boss.is_some() => {
                        let pulse = (self.time * 4.5).sin() * 0.5 + 0.5;
                        (
                            e.color[0],
                            e.color[1],
                            e.color[2],
                            1.0,
                            1.6 + pulse * 2.2,
                        )
                    }
                    _ => (e.color[0], e.color[1], e.color[2], 1.0_f32, 1.0_f32),
                };

                // Layer 1: Subtle tight atmospheric halo (pure soft glow, never a flat disc!).
                self.circle_buf.push(CircleInstance {
                    x: pos.x,
                    y: pos.y,
                    radius: e.radius * 1.55,
                    r: er,
                    g: eg,
                    b: eb,
                    a: base_alpha * 0.14,
                    glow: glow_mult * 0.45,
                    shape: SHAPE_ORB,
                });

                // Layer 2: Crisp faceted geometric threat body.
                self.circle_buf.push(CircleInstance {
                    x: pos.x,
                    y: pos.y,
                    radius: e.radius * 1.12,
                    r: er,
                    g: eg,
                    b: eb,
                    a: base_alpha * 0.94,
                    glow: 0.14 * glow_mult,
                    shape: body_shape,
                });

                // Layer 3: Crisp luminous inner core (tinted instead of pure white blowout).
                if e.kind != EnemyKind::Umbra {
                    let core_alpha = if e.mini_boss.is_some() { 0.80 } else { 0.52 };
                    self.circle_buf.push(CircleInstance {
                        x: pos.x,
                        y: pos.y,
                        radius: e.radius * 0.36,
                        r: 0.65 + er * 0.35,
                        g: 0.65 + eg * 0.35,
                        b: 0.68 + eb * 0.32,
                        a: core_alpha * base_alpha,
                        glow: 0.25 * glow_mult,
                        shape: SHAPE_DIAMOND,
                    });
                }

                // Frost slow overlay: icy crystalline ring when slowed.
                if e.slow_timer > 0.0 {
                    let ice_t = (e.slow_timer / FROST_SLOW_DURATION).clamp(0.0, 1.0);
                    self.circle_buf.push(CircleInstance {
                        x: pos.x,
                        y: pos.y,
                        radius: e.radius * 1.32,
                        r: 0.42,
                        g: 0.88,
                        b: 1.0,
                        a: ice_t * 0.55,
                        glow: 0.7,
                        shape: SHAPE_RING,
                    });
                }
            }
        }

        // Radiance gems — unmistakable rotating faceted emerald/sapphire/gold crystals!
        for g in &self.gems {
            let pos = nearest_globe_pos(camera, g.pos);
            let pulse = 1.0 + (g.life * 7.5).sin() * 0.22;
            let fade = if g.life > GEM_LIFETIME - 2.0 {
                (GEM_LIFETIME - g.life) / 2.0
            } else {
                1.0
            };
            let (r, g_col, b, tier_glow) = if g.value >= 5 {
                (1.0, 0.84, 0.26, 2.2)
            } else if g.value >= 3 {
                (0.30, 0.78, 1.0, 1.9)
            } else {
                (0.22, 1.0, 0.72, 1.7)
            };
            let radius = GEM_VISUAL_RADIUS * 1.15;
            let core_radius = radius * 0.54;

            self.circle_buf.push(CircleInstance {
                x: pos.x,
                y: pos.y,
                radius,
                r,
                g: g_col,
                b,
                a: 0.72 * fade,
                glow: tier_glow * pulse * fade,
                shape: SHAPE_DIAMOND,
            });

            self.circle_buf.push(CircleInstance {
                x: pos.x,
                y: pos.y,
                radius: core_radius,
                r: 0.94,
                g: 1.0,
                b: 0.96,
                a: 0.88 * fade,
                glow: tier_glow * 1.35 * pulse * fade,
                shape: SHAPE_DIAMOND,
            });
        }

        // Particles.
        for p in &self.particles {
            let pos = nearest_globe_pos(camera, p.pos);
            let t = 1.0 - (p.life / p.max_life);
            self.circle_buf.push(CircleInstance {
                x: pos.x,
                y: pos.y,
                radius: p.size * t.max(0.15),
                r: p.color[0],
                g: p.color[1],
                b: p.color[2],
                a: t,
                glow: 2.0 * t,
                shape: SHAPE_ORB,
            });
        }

        // Beams — enhanced visuals: glow varies with remaining life, chromatic split,
        // lens thickness, echo tint, inner core overlay.
        let chromatic_lvl = self.inventory.level(ShardKind::Chromatic);
        let lens_lvl = self.inventory.level(ShardKind::Lens);
        let cascade_lvl = self.inventory.level(ShardKind::Cascade);
        let diffract_lvl = self.inventory.level(ShardKind::Diffract);
        let interference_lvl = self.inventory.level(ShardKind::Interference);
        // Dramatic shards boost glow intensity across all beams.
        let drama_glow = 1.0
            + cascade_lvl as f32 * 0.18
            + diffract_lvl as f32 * 0.13
            + interference_lvl as f32 * 0.22;
        for b in &self.beams {
            let life_frac = b.life / b.max_life; // 0 = just spawned, 1 = expired
            let t = 1.0 - life_frac;
            let start = nearest_globe_pos(camera, b.start);
            let end = nearest_globe_pos(camera, b.end);

            // Echo: orange tint. Otherwise apply shard-specific color accents.
            let (mut beam_r, mut beam_g, mut beam_b, alpha_scale) = if b.is_echo {
                (
                    b.color[0] * 0.9 + 0.1,
                    b.color[1] * 0.7 + 0.3 * 0.6,
                    b.color[2] * 0.5 + 0.3,
                    0.7_f32,
                )
            } else {
                (b.color[0], b.color[1], b.color[2], 1.0_f32)
            };
            // Cascade L3+: emerald shimmer (chain potential reads as green energy).
            if cascade_lvl >= 3 && !b.is_echo {
                let t = (cascade_lvl as f32 - 2.0) / 4.0 * 0.22;
                beam_r = beam_r * (1.0 - t) + 0.1 * t;
                beam_g = (beam_g + t * 0.35).min(1.0);
                beam_b = beam_b * (1.0 - t) + 0.3 * t;
            }
            // Interference L3+: teal/aqua resonance accent.
            if interference_lvl >= 3 && !b.is_echo {
                let t = (interference_lvl as f32 - 2.0) / 4.0 * 0.18;
                beam_r = beam_r * (1.0 - t) + 0.15 * t;
                beam_g = (beam_g + t * 0.10).min(1.0);
                beam_b = (beam_b + t * 0.35).min(1.0);
            }

            // Glow varies with remaining lifetime + drama-shard boost.
            let glow = (2.5 + life_frac * 1.5) * t * drama_glow;

            // Lens shard: visual thickness scales with level.
            let vis_thick = if lens_lvl > 0 {
                b.thickness * (1.0 + lens_lvl as f32 * 0.25)
            } else {
                b.thickness
            };

            // Chromatic shard: split into 3 sub-beams (R/G/B offsets).
            if chromatic_lvl > 0 && !b.is_echo {
                let delta = end - start;
                let len = delta.length();
                if len > 1.0 {
                    let beam_perp = Vec2::new(-delta.y, delta.x) / len;
                    let sub_colors: [[f32; 3]; 3] = [
                        [1.0, 0.2, 0.15],
                        [0.2, 1.0, 0.25],
                        [0.15, 0.4, 1.0],
                    ];
                    let offsets = [-0.06_f32, 0.0, 0.06];
                    for ci in 0..3 {
                        let ang_off = offsets[ci];
                        let rot_cos = ang_off.cos();
                        let rot_sin = ang_off.sin();
                        let rotated = Vec2::new(
                            delta.x * rot_cos - delta.y * rot_sin,
                            delta.x * rot_sin + delta.y * rot_cos,
                        );
                        let sub_end = start + rotated;
                        let lateral = beam_perp * (ci as f32 - 1.0) * vis_thick * 0.3;
                        self.beam_buf.push(BeamInstance {
                            x0: start.x + lateral.x,
                            y0: start.y + lateral.y,
                            x1: sub_end.x + lateral.x,
                            y1: sub_end.y + lateral.y,
                            thickness: vis_thick * 0.7,
                            r: sub_colors[ci][0],
                            g: sub_colors[ci][1],
                            b: sub_colors[ci][2],
                            a: t * alpha_scale * 0.85,
                            glow: glow * 0.9,
                        });
                    }
                }
            } else {
                // Standard beam.
                self.beam_buf.push(BeamInstance {
                    x0: start.x,
                    y0: start.y,
                    x1: end.x,
                    y1: end.y,
                    thickness: vis_thick,
                    r: beam_r,
                    g: beam_g,
                    b: beam_b,
                    a: t * alpha_scale,
                    glow,
                });
            }

            // Inner luminous filament — carries shard hue instead of flat pure white blowout.
            self.beam_buf.push(BeamInstance {
                x0: start.x,
                y0: start.y,
                x1: end.x,
                y1: end.y,
                thickness: 1.0,
                r: 0.45 + beam_r * 0.55,
                g: 0.45 + beam_g * 0.55,
                b: 0.45 + beam_b * 0.55,
                a: t * 0.62 * alpha_scale,
                glow: 0.55 * t,
            });
        }

        // Projectiles — bright magenta energy shards.
        for p in &self.projectiles {
            let pos = nearest_globe_pos(camera, p.pos);
            self.circle_buf.push(CircleInstance {
                x: pos.x,
                y: pos.y,
                radius: p.radius * 1.25,
                r: 1.0,
                g: 0.25,
                b: 0.78,
                a: 1.0,
                glow: 2.2,
                shape: SHAPE_DIAMOND,
            });
        }

        // Crystals — beveled translucent teal prism obstacles.
        for c in &self.crystals {
            let pos = nearest_globe_pos(camera, c.pos);
            self.circle_buf.push(CircleInstance {
                x: pos.x,
                y: pos.y,
                radius: c.radius,
                r: 0.28,
                g: 0.78,
                b: 0.92,
                a: 0.44,
                glow: 0.75,
                shape: SHAPE_HEX,
            });
            self.circle_buf.push(CircleInstance {
                x: pos.x,
                y: pos.y,
                radius: c.radius * 0.34,
                r: 0.58,
                g: 0.95,
                b: 1.0,
                a: 0.72,
                glow: 1.6,
                shape: SHAPE_DIAMOND,
            });
        }

        self.max_enemies_observed = self.max_enemies_observed.max(self.enemies.len() as u32);
        self.max_circles_observed = self.max_circles_observed.max(self.circle_buf.len() as u32);
        self.max_beams_observed = self.max_beams_observed.max(self.beam_buf.len() as u32);
    }
}
