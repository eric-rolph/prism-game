//! Late Endless attacks. Lock aim in a transported frame on release so dashing
//! changes the next charge without dragging an already fired salvo.
use super::*;

#[cfg(test)]
#[path = "convergence_tests.rs"]
mod tests;

const START: f32 = 25.0 * 60.0;
const FINALE: f32 = 29.0 * 60.0;
const BEAT: f32 = 0.10;
const TRAIL: f32 = 0.18;

// Stable indices for the HUD's charging / firing readout.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
enum Combo {
    ArcSaw,
    SolarTempest,
    IonVortex,
    HelixFlare,
    TidalShear,
    TotalEclipse,
    PrismCollapse,
}

const PAIRS: [(Combo, usize, usize); 6] = [
    (Combo::ArcSaw, THUNDER, RAZOR),
    (Combo::SolarTempest, THUNDER, SUN),
    (Combo::IonVortex, THUNDER, TIDE),
    (Combo::HelixFlare, RAZOR, SUN),
    (Combo::TidalShear, RAZOR, TIDE),
    (Combo::TotalEclipse, SUN, TIDE),
];

#[derive(Default)]
pub(super) struct Convergence {
    charge: f32,
    was_dashing: bool,
    casts: u32,
    last_collapse: Option<u32>,
    cursor: usize,
    ready: Option<Combo>,
    active: Option<Cast>,
    trails: Vec<Trail>,
}

impl Convergence {
    fn select(&self, time: f32, tiers: [u8; 4]) -> Option<Combo> {
        if time >= FINALE
            && tiers == [3; 4]
            && self.last_collapse.is_none_or(|n| self.casts - n >= 3)
        {
            return Some(Combo::PrismCollapse);
        }
        (0..PAIRS.len()).find_map(|i| {
            let (kind, a, b) = PAIRS[(self.cursor + i) % PAIRS.len()];
            (tiers[a] >= 2 && tiers[b] >= 2).then_some(kind)
        })
    }
}

struct Trail {
    start: Vec2,
    end: Vec2,
    radius: f32,
    family: usize,
    age: f32,
}

#[derive(Clone, Copy)]
struct Cast {
    kind: Combo,
    boosted: bool,
    frame: GlobeFrame,
    focus: Vec2,
    axis: Vec2,
    step: u8,
    delay: f32,
}

impl Cast {
    fn beats(self) -> u8 {
        if self.kind == Combo::PrismCollapse {
            10
        } else {
            7
        }
    }

    fn well_radius(self) -> Option<f32> {
        match self.kind {
            Combo::IonVortex | Combo::TidalShear | Combo::TotalEclipse => Some(410.0),
            Combo::PrismCollapse => Some(670.0),
            _ => None,
        }
    }
}

impl Game {
    pub fn convergence_id(&self) -> i32 {
        let c = &self.fusion.attacks.convergence;
        c.active
            .map(|a| a.kind)
            .or(c.ready)
            .map_or(-1, |kind| kind as i32)
    }

    pub fn convergence_charge(&self) -> f32 {
        let c = &self.fusion.attacks.convergence;
        if c.active.is_some() {
            1.0
        } else {
            c.charge
        }
    }

    pub fn convergence_casts(&self) -> u32 {
        self.fusion.attacks.convergence.casts
    }

    pub(super) fn update_convergence(&mut self, dt: f32, tiers: [u8; 4], haste: f32) {
        if self.time < START || !self.endless_mode || self.is_rush() {
            return;
        }
        let c = &mut self.fusion.attacks.convergence;
        c.trails.retain_mut(|v| {
            v.age += dt;
            v.age < TRAIL
        });
        let dashing = self.player.dash_timer > 0.0;
        let boost = dashing && !c.was_dashing;
        c.was_dashing = dashing;
        if c.active.is_none() {
            c.ready = c.select(self.time, tiers);
            if c.ready.is_none() {
                return;
            }
            let ramp = ((self.time - START) / 300.0).min(1.0);
            c.charge += dt * haste / (4.8 - 2.85 * ramp);
        }
        if boost {
            c.charge += 0.2;
        }
        if c.active.is_none() && c.charge >= 1.0 {
            let kind = c.ready.take().unwrap();
            c.charge -= 1.0;
            c.casts += 1;
            let boosted = if kind == Combo::PrismCollapse {
                c.last_collapse = Some(c.casts);
                true
            } else {
                let (_, a, b) = PAIRS[kind as usize];
                c.cursor = (kind as usize + 1) % PAIRS.len();
                tiers[a] == 3 && tiers[b] == 3
            };
            let cast = self.aim_convergence(kind, boosted);
            self.fusion.attacks.convergence.active = Some(cast);
        }
        let Some(mut cast) = self.fusion.attacks.convergence.active else {
            return;
        };
        cast.delay -= dt;
        if cast.delay <= 0.0 && cast.step == cast.beats() {
            let c = &mut self.fusion.attacks.convergence;
            c.active = None;
            c.ready = c.select(self.time, tiers);
            return;
        }
        if let Some(radius) = cast.well_radius() {
            let pos = cast.frame.endpoint(cast.focus);
            self.pull_well(pos, radius, dt, 3.0);
        }
        // Never catch up multiple beats in one tick. Even the eight-ray
        // Collapse + four novas + well fits in 13 GPU attack records.
        if cast.delay <= 0.0 {
            self.convergence_beat(cast);
            cast.step += 1;
            cast.delay += BEAT;
        }
        self.fusion.attacks.convergence.active = Some(cast);
    }

    fn aim_convergence(&mut self, kind: Combo, boosted: bool) -> Cast {
        let frame = self.player_frame;
        let focus = self
            .boss
            .as_ref()
            .filter(|b| b.state == BossState::Active && b.hp > 0.0 && !self.boss_core_locked())
            .map(|b| b.pos)
            .or_else(|| self.fusion_target(self.player.pos, true, 0.0))
            .map(|p| frame.delta_to(p).clamp_length_max(380.0))
            .unwrap_or(Vec2::ZERO);
        let axis = focus
            .try_normalize()
            .unwrap_or_else(|| Vec2::from_angle(self.time * 1.13));
        let sounds = [
            AUDIO_THUNDERHEAD,
            AUDIO_RAZOR_ORBIT,
            AUDIO_SUNFALL,
            AUDIO_EVENTIDE,
        ];
        self.audio_event_bits |= match PAIRS.get(kind as usize) {
            Some(&(_, a, b)) => sounds[a] | sounds[b],
            None => AUDIO_THUNDERHEAD | AUDIO_EVENTIDE,
        };
        Cast {
            kind,
            boosted,
            frame,
            focus,
            axis,
            step: 0,
            delay: 0.0,
        }
    }

    fn convergence_cut(&mut self, start: Vec2, end: Vec2, family: usize, radius: f32, damage: f32) {
        self.cut_segment(start, end, radius, damage, 0.52, family == RAZOR);
        self.damage_boss_with_secondary_beam(start, end, radius, damage * 0.15);
        self.fusion.attacks.convergence.trails.push(Trail {
            start,
            end,
            family,
            radius,
            age: 0.0,
        });
    }

    fn convergence_nova(&mut self, pos: Vec2, radius: f32, damage: f32) {
        self.damage_area(pos, radius, damage, 0.0, 0.35, 0.24);
        // A normal Sunfall lives for almost seven beats. Limit additive
        // overdraw here to the current and two previous waves.
        self.fusion.attacks.impacts.push(Impact {
            kind: SUN,
            shape: METEOR_CHOIR,
            pos,
            radius,
            age: 0.0,
            duration: 2.5 * BEAT,
        });
    }

    fn convergence_beat(&mut self, cast: Cast) {
        let power = self.fusion_power();
        let step = cast.step as f32;
        let last = cast.step + 1 == cast.beats();
        let t = step / (cast.beats() - 1) as f32;
        let origin = |p| cast.frame.endpoint(p);
        let target = |p| origin(cast.focus + p);
        let center = target(Vec2::ZERO);
        let axis = cast.axis;
        let radial = |i: usize, n: usize, phase: f32| {
            axis.rotate(Vec2::from_angle(i as f32 * TAU / n as f32 + phase))
        };
        match cast.kind {
            Combo::ArcSaw => {
                let n = if cast.boosted { 7 } else { 5 };
                let tooth = |i| origin(radial(i, n, t * 1.48) * (73.0 + t * 600.0));
                for i in 0..n {
                    self.convergence_cut(tooth(i), tooth(i + 1), i % 2, 54.0, 760.0 * power);
                }
            }
            Combo::SolarTempest => {
                let n = if cast.boosted { 3 } else { 2 };
                let from = origin(axis * (step * 110.0));
                for i in 0..n {
                    let lane = i as f32 - (n - 1) as f32 * 0.5;
                    let tip = origin(axis * (step * 110.0 + 110.0) + axis.perp() * (lane * 158.0));
                    self.convergence_cut(from, tip, THUNDER, 40.0, 380.0 * power);
                    self.convergence_nova(tip, 111.0, 735.0 * power);
                }
            }
            Combo::IonVortex => {
                let n = if cast.boosted { 5 } else { 3 };
                for i in 0..n {
                    let tip = target(radial(i, n, t * PI) * (535.0 - t * 300.0));
                    self.convergence_cut(center, tip, THUNDER, 43.0, 415.0 * power);
                }
                if last {
                    self.damage_area(center, 278.0, 1020.0 * power, 0.0, 1.5, 0.3);
                    self.impact(THUNDER, STORM_GRID, center, 278.0);
                }
            }
            Combo::HelixFlare => {
                let n = if cast.boosted { 3 } else { 2 };
                for i in 0..n {
                    let blade = |s: f32| {
                        let phase = s * 1.14 + TAU * i as f32 / n as f32;
                        origin(
                            axis * (s * 112.0 + 42.0 * phase.cos())
                                + axis.perp() * (168.0 * phase.sin()),
                        )
                    };
                    let tip = blade(step + 1.0);
                    self.convergence_cut(blade(step), tip, RAZOR, 53.0, 795.0 * power);
                    if cast.step.is_multiple_of(2) {
                        self.convergence_nova(tip, 134.0, 915.0 * power);
                    }
                }
            }
            Combo::TidalShear => {
                for i in 0..if cast.boosted { 2 } else { 1 } {
                    let along = if i == 0 { axis } else { axis.perp() };
                    for sign in [-1.0, 1.0] {
                        let blade = along.rotate(Vec2::from_angle(sign * (1.0 - t) * 1.1));
                        let pivot = along.perp() * (sign * (1.0 - t) * 214.0);
                        let family = if sign > 0.0 { RAZOR } else { TIDE };
                        self.convergence_cut(
                            target(pivot - blade * 530.0),
                            target(pivot + blade * 530.0),
                            family,
                            50.0,
                            710.0 * power,
                        );
                    }
                }
            }
            Combo::TotalEclipse => {
                if !last {
                    let n = if cast.boosted { 5 } else { 3 };
                    for i in 0..n {
                        let tip = target(radial(i, n, t * 2.6) * (465.0 * (1.0 - t)));
                        self.convergence_nova(tip, 112.0, 980.0 * power);
                    }
                }
            }
            Combo::PrismCollapse => {
                if !last {
                    for i in 0..8 {
                        let tip = target(radial(i, 8, t * 1.42) * (740.0 - 460.0 * t));
                        self.convergence_cut(center, tip, i % 4, 55.0, 735.0 * power);
                        if i % 2 == 0 && cast.step.is_multiple_of(3) {
                            self.convergence_nova(tip, 166.0, 1480.0 * power);
                        }
                    }
                }
            }
        }
        if last && matches!(cast.kind, Combo::TotalEclipse | Combo::PrismCollapse) {
            let collapse = cast.kind == Combo::PrismCollapse;
            let radius = if collapse { 790.0 } else { 396.0 };
            let damage = power * if collapse { 4900.0 } else { 1880.0 };
            self.damage_area(center, radius, damage, 0.0, 0.8, 0.34);
            self.impact(TIDE, WHITE_HOLE, center, radius);
            self.audio_event_bits |= AUDIO_SUNFALL;
            self.shake_amount = self.shake_amount.max(4.0);
        }
    }

    pub(super) fn draw_convergence(&mut self) {
        let c = &self.fusion.attacks.convergence;
        for trail in &c.trails {
            let p = self.camera_project(trail.start);
            let q = self.camera_project(trail.end);
            let fade = 1.0 - trail.age / TRAIL;
            let [r, g, b] = COLORS[trail.family];
            self.beam_buf.push(BeamInstance {
                x0: p.x,
                y0: p.y,
                x1: q.x,
                y1: q.y,
                r,
                g,
                b,
                thickness: trail.radius * (0.12 + 0.32 * fade),
                a: 0.84 * fade,
                glow: 1.25,
            });
            if trail.family == RAZOR || trail.family == THUNDER {
                let shape = if trail.family == RAZOR {
                    STAR_SLING
                } else {
                    BALL_LIGHTNING
                };
                self.circle_buf.push(CircleInstance {
                    x: q.x,
                    y: q.y,
                    radius: trail.radius * 0.8,
                    r,
                    g,
                    b,
                    a: fade,
                    glow: 1.4,
                    shape: shape as f32 + 1.0 - fade,
                });
            }
        }
        let Some(cast) = c.active else { return };
        if let Some(radius) = cast.well_radius() {
            let p = self.camera_project(cast.frame.endpoint(cast.focus));
            let t = (cast.step as f32 - cast.delay / BEAT) / cast.beats() as f32;
            let [r, g, b] = COLORS[TIDE];
            self.circle_buf.push(CircleInstance {
                x: p.x,
                y: p.y,
                radius: radius * (0.41 - 0.27 * t),
                r,
                g,
                b,
                a: 0.77,
                glow: 1.5,
                shape: TWIN_HORIZONS as f32 + t.min(0.99),
            });
        }
    }
}
