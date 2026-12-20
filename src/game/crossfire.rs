//! Long-range fire from the approaching fleet. A fixed set of lanes is painted
//! on the surface before the volley. All lanes resolve as a single hit.
use super::*;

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
    planes: [glam::Vec3; 3],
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
        if self.boss_trial_phase() != 0
            || self
                .boss
                .as_ref()
                .is_some_and(|b| b.state != BossState::Active)
        {
            self.crossfire.count = 0;
            self.crossfire.next = self.time + 1.5;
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
            self.crossfire.next = self.time + 1.65 + 14. * (1. - pressure).powi(2);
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
        }
    }
}
