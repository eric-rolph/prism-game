//! Long-range fire from the approaching fleet. A fixed set of lanes is painted
//! on the surface before the volley. All lanes resolve as a single hit.
use super::*;
use std::f32::consts::{FRAC_PI_2, PI};

#[derive(Default)]
pub(super) struct Crossfire {
    next: f32,
    sequence: u32,
    start: f32,
    fired: bool,
    duration: f32,
    width: f32,
    count: usize,
    // Each plane cuts a great circle through the globe. Normals remain fixed
    // in world space, including when a player crosses the longitude seam.
    planes: [glam::Vec3; 5],
}

impl Game {
    pub fn salvo_count(&self) -> usize {
        self.crossfire.count
    }
    pub fn salvo_width(&self) -> f32 {
        self.crossfire.width
    }
    pub fn salvo_progress(&self) -> f32 {
        (self.time - self.crossfire.start) / self.crossfire.duration.max(0.001)
    }

    /// Signed distance and local normal for both damage and the HUD.
    pub fn salvo_lane(&self, lane: usize) -> (f32, f32) {
        let Some(&plane) = self.crossfire.planes.get(lane) else {
            return (0., 0.);
        };
        let d = self.player_frame.normal.dot(plane).clamp(-1., 1.).asin() * GLOBE_RADIUS;
        let angle = self
            .player_frame
            .north
            .dot(plane)
            .atan2(self.player_frame.east.dot(plane));
        (-d, angle)
    }

    pub(super) fn advance_crossfire(&mut self) {
        let pressure = self.swarm_pressure();
        if pressure < 0.34 {
            return;
        }
        // Never compete with the seal's positioning test. Re-arm from scratch
        // after it resolves, including for a player who just missed.
        let slot = self.finale_boss();
        let phase = self.boss_trial_phase();
        let barrage = slot > 0 && matches!(phase, 2 | 4);
        if (phase != 0 && !barrage)
            || self
                .boss
                .as_ref()
                .is_some_and(|b| b.state != BossState::Active)
        {
            self.crossfire.count = 0;
            self.crossfire.next = self.time + if slot > 0 { 0.38 } else { 1.5 };
            return;
        }
        let progress = self.salvo_progress();
        if self.crossfire.count > 0 {
            if progress < 1. {
                return;
            }
            if progress >= 1. + 0.16 / self.crossfire.duration {
                self.crossfire.count = 0;
            }
            if self.crossfire.fired {
                return;
            }
            self.crossfire.fired = true;
            if slot > 0 {
                self.crossfire.next = self.time + 0.42;
                if self.player.dash_timer > 0.0 {
                    self.parry(true);
                    self.reflect_barrage();
                    return;
                }
            } else {
                self.crossfire.next = self.time + 1.65 + 14. * (1. - pressure).powi(2);
                if self.player.dash_timer > 0.0 {
                    self.parry(false);
                    self.crossfire.count = 0;
                    return;
                }
            }
            if self.player.iframe_timer <= 0.
                && self.player.altitude < 0.14
                && self.player.dash_timer <= 0.
                && (0..self.crossfire.count)
                    .any(|i| self.salvo_lane(i).0.abs() <= self.crossfire.width)
            {
                self.apply_damage_to_player(
                    16. + 42. * pressure * pressure,
                    DamageSource::Projectile,
                );
                self.player.iframe_timer = IFRAME_DURATION;
                self.shake_amount += SHAKE_HIT_PX;
            }
            return;
        }
        if self.time < self.crossfire.next {
            return;
        }
        if slot > 0 {
            self.arm_barrage(slot, barrage);
            return;
        }
        let s = &mut self.crossfire;
        let compact = self.screen_size.min_element() < 500.;
        let mut rng = Rng::new(self.seed ^ s.sequence.wrapping_mul(0x937e_12ad) ^ 0x48ad_31d2);
        s.sequence += 1;
        s.start = self.time;
        s.fired = false;
        s.duration = 1.82 - 0.92 * pressure + if compact { 0.20 } else { 0. };
        s.width = (22. + 22. * pressure) * if compact { 0.77 } else { 1. };
        s.count = 1 + usize::from(pressure >= 0.57) + usize::from(pressure >= 0.80);
        let frame = self.player_frame;
        // One shot on the pilot, another across their line of travel. The last
        // one leads the current heading. All three have a common dodge window.
        let heading = self.input.normalize_or_zero();
        let across = if heading == Vec2::ZERO {
            rng.angle()
        } else {
            heading.to_angle() + std::f32::consts::FRAC_PI_2
        };
        let lead = if heading == Vec2::ZERO {
            Vec2::from_angle(across)
        } else {
            heading
        };
        for i in 0..s.count {
            let (angle, pos) = match i {
                0 => (across + rng.range(-0.28, 0.28), frame.normal),
                1 => (across + 1.57, frame.normal),
                _ => (
                    across + 1.57 + rng.range(-0.5, 0.5),
                    globe_normal(frame.endpoint(lead * PLAYER_SPEED * s.duration)),
                ),
            };
            let n = frame.east * angle.cos() + frame.north * angle.sin();
            s.planes[i] = parallel_transport_vec3(frame.normal, pos, n).normalize_or_zero();
        }
    }

    /// A new orientation on each beat, fixed for the entire dodge window.
    /// Plane offsets are geodesic distances from the pilot at lock-on.
    fn arm_barrage(&mut self, slot: u8, between_seals: bool) {
        let compact = self.screen_size.min_element() < 500.0;
        let duration = 1.03 - slot as f32 * 0.05 + if compact { 0.12 } else { 0.0 };
        if between_seals && self.boss_trial_left() < duration + 0.18 {
            return;
        }
        let round = self.boss_trial_round();
        let form = finale::form(slot, round);
        let frame = self.player_frame;
        let s = &mut self.crossfire;
        s.start = self.time;
        s.fired = false;
        s.duration = duration;
        s.width = if compact { 20.0 } else { 27.0 };
        let spacing = s.width * 4.8;
        let axis = (self.seed % 1024) as f32 * PI / 1024.0
            + round as f32 * 0.39
            + (s.sequence % 24) as f32 * PI / 4.0;
        s.sequence += 1;
        let mut i = 0;
        let mut lane = |angle: f32, offset: f32| {
            let n = frame.east * angle.cos() + frame.north * angle.sin();
            let (sin, cos) = (offset / GLOBE_RADIUS).sin_cos();
            s.planes[i] = n * cos - frame.normal * sin;
            i += 1;
        };
        match form {
            1 => {
                // A rotating portcullis of three parallel blades.
                for d in [0.0, -spacing, spacing] {
                    lane(axis, d);
                }
            }
            2 => {
                // Crossed pairs close one quadrant, then mirror it.
                let outer = if s.sequence % 2 == 0 {
                    spacing
                } else {
                    -spacing
                };
                for side in [-1.0, 1.0] {
                    let normal = axis + side * PI / 4.0;
                    lane(normal, 0.0);
                    lane(normal, outer);
                }
            }
            4 => {
                // Split the box in half with a diagonal.
                lane(axis + PI / 4.0, 0.0);
                for d in [-spacing, spacing] {
                    lane(axis, d);
                    lane(axis + FRAC_PI_2, d);
                }
            }
            _ => {
                // Trinity's six rays return as a ten-point star.
                for ray in 0..form {
                    lane(axis + ray as f32 * PI / form as f32, 0.0);
                }
            }
        }
        s.count = i;
    }

    fn reflect_barrage(&mut self) {
        // A timed dash catches the whole volley. Removing its red flash and
        // replacing it with a mint beam keeps the parry distinct from a miss.
        self.crossfire.count = 0;
        self.player.dash_cooldown = 0.0;
        self.add_surge_energy(1.25, SURGE_HOLD_COMPLETE);
        let pos = self.player.pos;
        let radius = 550.0;
        self.pulses.push(InterferencePulse {
            pos,
            life: 0.0,
            max_life: 0.48,
            max_radius: radius,
            kind: PulseKind::DashBlast,
            damage_multiplier: 0.0,
        });
        self.damage_area(pos, radius, 25_000.0, 65.0, 0.65, 0.0);
        if let Some(boss) = &self.boss {
            let end = boss.pos;
            let damage = 0.28 * boss.max_hp / self.boss_trial_rounds().max(1) as f32;
            self.beams.push(Beam {
                start: pos,
                end,
                life: 0.0,
                max_life: 0.38,
                thickness: 12.0,
                color: [0.45, 1.0, 0.84],
                is_echo: false,
            });
            self.damage_boss_area(end, 240.0, damage, 1.0);
        }
        self.shake_amount += 3.0;
        self.audio_event_bits |= AUDIO_BOSS_PHASE;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn warning() -> Game {
        let mut g = Game::new(1280., 720., 11);
        g.enable_rush();
        g.time = 156.;
        g.player.iframe_timer = 0.;
        g.set_input(1., 0.);
        g.advance_crossfire();
        assert_eq!(g.salvo_count(), 3);
        g
    }

    #[test]
    fn lanes_are_committed_and_a_volley_hits_only_once() {
        let mut g = warning();
        assert!(g.salvo_lane(0).0.abs() < 0.01);
        g.time += g.crossfire.duration + 0.01;
        g.advance_crossfire();
        let hp = g.hp();
        assert!(hp > 40. && hp < 70.);
        g.player.iframe_timer = 0.;
        g.advance_crossfire();
        assert_eq!(g.hp(), hp);
    }

    #[test]
    fn turn_or_dash_at_impact_to_dodge() {
        for dash in [false, true] {
            let mut g = warning();
            if dash {
                g.player.dash_timer = 0.03;
            } else {
                g.player_frame.move_by(Vec2::new(-150., 150.));
                g.player.pos = g.player_frame.pos();
                assert!((0..3).all(|i| g.salvo_lane(i).0.abs() > g.salvo_width()));
            }
            let hp = g.hp();
            g.time += g.crossfire.duration + 0.01;
            g.advance_crossfire();
            assert_eq!(hp, g.hp());
            assert_eq!(g.parries(), u32::from(dash));
            assert_eq!(g.audio_event_bits() & AUDIO_PARRY != 0, dash);
        }
    }

    fn finale_barrage(slot: u8, width: f32) -> Game {
        let mut g = Game::new(width, 768.0, 19);
        g.endless_mode = true;
        g.time = 1500.0 + 60.0 * (slot - 1) as f32;
        g.maybe_spawn_endless_boss();
        g.update_boss(BOSS_TELEGRAPH_TIME);
        let rounds = if slot == 5 { 5 } else { 1 };
        for round in 1..=rounds {
            g.advance_crossfire();
            assert_eq!(g.salvo_count(), 0);
            g.player.altitude = 1.0;
            g.advance_boss_trial(g.boss_trial_left());
            g.player.altitude = 0.0;
            if round < rounds {
                let pos = g.boss.as_ref().unwrap().pos;
                g.damage_boss_area(pos, 500.0, 1e9, 1.0);
                g.reconcile_boss_trial();
                g.advance_boss_trial(g.boss_trial_left());
                g.reconcile_boss_trial();
            }
        }
        g.time += 0.4;
        g.player.iframe_timer = 0.0;
        g.advance_crossfire();
        assert!(g.salvo_count() >= 3);
        g
    }

    #[test]
    fn finale_barrages_leave_a_walkable_escape_with_reaction_time() {
        for width in [360.0, 1366.0] {
            for slot in 1..=5 {
                let mut g = finale_barrage(slot, width);
                assert!(g.salvo_lane(0).0.abs() < 0.01);
                let frame = g.player_frame;
                // Leave 0.32 s to react, then pick an ordinary walking line.
                let reach = PLAYER_SPEED * (g.crossfire.duration - 0.32);
                let can_escape = (0..64).any(|i| {
                    g.player_frame = frame;
                    g.player_frame
                        .move_by(Vec2::from_angle(i as f32 * PI / 32.0) * reach);
                    (0..g.salvo_count()).all(|j| g.salvo_lane(j).0.abs() > g.salvo_width() + 8.0)
                });
                assert!(can_escape, "slot {slot} at width {width}");
                let hp = g.hp();
                g.time += g.crossfire.duration + 0.01;
                g.advance_crossfire();
                assert_eq!(g.hp(), hp);
            }
        }
    }

    #[test]
    fn finale_star_intersection_hits_once_or_reflects_on_a_timed_dash() {
        for dash in [false, true] {
            let mut g = finale_barrage(5, 1366.0);
            assert_eq!(g.salvo_count(), 5);
            let hp = g.hp();
            let hull = g.boss_hp_pct();
            g.player.dash_cooldown = 2.0;
            if dash {
                g.player.dash_timer = 0.04;
            }
            g.time += g.crossfire.duration + 0.01;
            g.advance_crossfire();
            if dash {
                assert_eq!(g.hp(), hp);
                assert!(g.boss_hp_pct() < hull);
                assert_eq!(g.player.dash_cooldown, 0.0);
                assert!(g.surge_energy > 0.0);
                assert_eq!(g.salvo_count(), 0);
            } else {
                assert!(g.hp() < hp);
                assert!(g.hp() > 0.0);
                assert_eq!(g.boss_hp_pct(), hull);
            }
            let after = g.hp();
            g.player.iframe_timer = 0.0;
            g.advance_crossfire();
            assert_eq!(g.hp(), after);
        }
    }
}
