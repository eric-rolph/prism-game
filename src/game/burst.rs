//! Player-triggered core powers. Timers use world time, including Dead-Eye.
//! Damage is committed on beats, never by rendering a persistent effect.
use super::*;

#[cfg(test)]
mod tests;

const COOLDOWN: f32 = 12.0;
const STORM_RADIUS: f32 = 216.0;
const NOVA_RADIUS: f32 = 290.0;
const DASH_INTERVAL: f32 = 0.55;
const PARRY_RADIUS: f32 = 18.0;

#[derive(Default)]
pub(super) struct Burst {
    trigger: bool,
    ready_at: f32,
    end: f32,
    next: f32,
    remaining: u8,
    origin: Vec2,
    casts: u32,
    parries: u32,
    parried: bool,
    // Each new shot replaces the previous afterglow. Storage is bounded
    // independently of frame rate and of the number of targets hit.
    cuts: Option<([Vec2; 4], f32)>,
    nova: Option<(Vec2, f32)>,
}

impl Game {
    pub fn set_burst_input(&mut self, pressed: bool) {
        self.burst.trigger = pressed && !self.dead && !self.leveling_up;
    }

    pub fn burst_cooldown(&self) -> f32 {
        (self.burst.ready_at.max(self.burst.end) - self.time).max(0.0)
    }

    pub fn burst_active(&self) -> f32 {
        (self.burst.end - self.time).max(0.0)
    }

    pub fn burst_casts(&self) -> u32 {
        self.burst.casts
    }

    pub fn parries(&self) -> u32 {
        self.burst.parries
    }

    pub(super) fn start_parry_window(&mut self) {
        self.burst.parried = false;
    }

    // One award per dash, even when multiple bullets and a lane coincide.
    // The gauntlet already pays its own surge and dash refund.
    pub(super) fn parry(&mut self, finale: bool) {
        if self.burst.parried {
            return;
        }
        self.burst.parried = true;
        self.burst.parries += 1;
        self.blitz_parry();
        self.burst.ready_at = (self.burst.ready_at - COOLDOWN * 0.5).max(self.time);
        if !finale {
            self.add_surge_energy(0.75, SURGE_HOLD_COMPLETE);
        }
        self.audio_event_bits |= AUDIO_PARRY;
        self.hit_stop_pulse = self.hit_stop_pulse.max(0.36);
    }

    pub(super) fn catch_projectiles(&mut self, previous: GlobeFrame, starts: &[Vec2]) {
        let mut intercepted = false;
        for (p, &from) in self.projectiles.iter_mut().zip(starts) {
            if p.life < PROJ_LIFETIME
                && capsule_circle_intersect(
                    previous.delta_to(from),
                    self.player_frame.delta_to(p.pos),
                    p.radius,
                    Vec2::ZERO,
                    PARRY_RADIUS,
                )
            {
                p.life = PROJ_LIFETIME;
                intercepted = true;
            }
        }
        if intercepted {
            self.parry(false);
        }
    }

    pub(super) fn blade_dance(&self) -> bool {
        self.prism_core == PrismCore::PhaseBlade && self.burst_active() > 0.0
    }

    pub(super) fn update_burst(&mut self) {
        let pressed = std::mem::take(&mut self.burst.trigger);
        if pressed && self.burst_cooldown() == 0.0 {
            self.burst.casts += 1;
            self.burst.ready_at = self.time + COOLDOWN;
            self.burst.next = self.time;
            self.burst.origin = self.player.pos;
            self.audio_event_bits |= AUDIO_BURST;
            let (duration, beats) = match self.prism_core {
                PrismCore::SniperLens => (1.2, 3),
                PrismCore::PhaseBlade => (3.0, 0),
                PrismCore::RefractionNova => (1.8, 3),
                PrismCore::ResonanceConduit => (4.5, 9),
            };
            self.burst.end = self.time + duration;
            self.burst.remaining = beats;
            if self.blade_dance() {
                self.player.dash_cooldown = 0.0;
                if !self.dash_input || self.player.dash_timer > 0.0 {
                    self.crosscut(self.input);
                }
            }
        }
        while self.burst.remaining > 0 && self.time >= self.burst.next {
            self.burst.remaining -= 1;
            self.burst.next += match self.prism_core {
                PrismCore::SniperLens => {
                    self.rail_shot();
                    0.4
                }
                PrismCore::PhaseBlade => break,
                PrismCore::RefractionNova => {
                    let pos = self.player.pos;
                    self.projectiles
                        .retain(|p| globe_distance(pos, p.pos) > NOVA_RADIUS + p.radius);
                    self.damage_area(
                        pos,
                        NOVA_RADIUS,
                        330.0 * self.fusion_power(),
                        110.0,
                        0.45,
                        0.38,
                    );
                    self.burst.nova = Some((pos, self.time));
                    0.6
                }
                PrismCore::ResonanceConduit => {
                    self.damage_area(
                        self.burst.origin,
                        STORM_RADIUS,
                        155.0 * self.fusion_power(),
                        0.0,
                        1.1,
                        0.45,
                    );
                    0.5
                }
            };
        }
    }

    // Seek a live boss lobe first. Otherwise shoot through a dense pack,
    // falling back to the movement direction when the arena is empty.
    fn rail_shot(&mut self) {
        let dir = self
            .local_boss_targets(self.player_frame)
            .into_iter()
            .flatten()
            .filter(|d| d.length_squared() <= 900.0 * 900.0)
            .min_by(|a, b| a.length_squared().total_cmp(&b.length_squared()))
            .or_else(|| {
                self.fusion_target(self.player.pos, true, 0.0)
                    .map(|p| self.player_frame.delta_to(p))
            })
            .unwrap_or(self.input)
            .try_normalize()
            .unwrap_or(Vec2::X);
        let start = self.player.pos;
        let end = self.player_frame.endpoint(dir * 960.0);
        self.piercing_link(start, end, 33.0, 810.0 * self.fusion_power(), 0.0);
        self.burst.cuts = Some(([start, end, start, start], self.time));
    }

    pub(super) fn dance_dash(&mut self, dir: Vec2) {
        if self.blade_dance() {
            self.player.dash_cooldown = self.player.dash_cooldown.min(DASH_INTERVAL);
            self.crosscut(dir);
        }
    }

    fn crosscut(&mut self, dir: Vec2) {
        let axis = dir.try_normalize().unwrap_or(Vec2::X);
        let arm = (axis + axis.perp()) * (240.0 * std::f32::consts::FRAC_1_SQRT_2);
        let cuts = [arm, -arm, arm.perp(), -arm.perp()].map(|v| self.player_frame.endpoint(v));
        for pair in cuts.chunks_exact(2) {
            self.piercing_link(pair[0], pair[1], 25.0, 310.0 * self.fusion_power(), 0.0);
        }
        self.burst.cuts = Some((cuts, self.time));
    }

    pub(super) fn draw_burst(&mut self) {
        if let Some((cuts, at)) = self.burst.cuts {
            let fade = 1.0 - (self.time - at) / 0.34;
            if fade > 0.0 {
                for pair in cuts.chunks_exact(2) {
                    if pair[0] == pair[1] {
                        continue;
                    }
                    let a = self.camera_project(pair[0]);
                    let b = self.camera_project(pair[1]);
                    let rail = self.prism_core == PrismCore::SniperLens;
                    self.beam_buf.push(BeamInstance {
                        x0: a.x,
                        y0: a.y,
                        x1: b.x,
                        y1: b.y,
                        thickness: if rail { 66.0 } else { 50.0 },
                        r: 1.0,
                        g: 1.0,
                        b: 1.0,
                        a: fade,
                        glow: if rail { -3.0 } else { -4.0 },
                    });
                }
            }
        }
        let (pos, radius, shape, fade) = match self.prism_core {
            PrismCore::RefractionNova => {
                let Some((pos, at)) = self.burst.nova else {
                    return;
                };
                let age = (self.time - at) / 0.6;
                if age >= 1.0 {
                    return;
                }
                (pos, NOVA_RADIUS, 30.0 + age.min(0.999), (1.0 - age).sqrt())
            }
            PrismCore::ResonanceConduit if self.burst_active() > 0.0 => {
                let pulse = (1.0 - (self.burst.next - self.time) * 2.0).clamp(0.0, 0.999);
                (self.burst.origin, STORM_RADIUS, 31.0 + pulse, 1.0)
            }
            _ => return,
        };
        let p = self.camera_project(pos);
        self.circle_buf.push(CircleInstance {
            x: p.x,
            y: p.y,
            radius,
            r: 1.0,
            g: 1.0,
            b: 1.0,
            a: fade,
            glow: 1.5,
            shape,
        });
    }
}
