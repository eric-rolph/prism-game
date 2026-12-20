//! A formation has a single hull and collision volume. Project each squad once,
//! then let the point sprite pass expand it into ships on the GPU.
use super::*;
use std::collections::VecDeque;

#[cfg(test)]
mod tests;

const DEBRIS_LIFE: f32 = 0.32;
const DEBRIS_LIMIT: usize = 384;

struct Breakup {
    pos: Vec2,
    radius: f32,
    tint: f32,
    born: f32,
}

#[derive(Default)]
pub(super) struct Fleet {
    debris: VecDeque<Breakup>,
    // Two vec4 attributes per squad. Positions are already projected, relative
    // to the viewport center. Negative life represents an expanding breakup.
    pub(super) visible: Vec<[f32; 8]>,
    pub(super) width: usize,
    pub(super) hits: Vec<(u32, u32)>,
}

fn tint(rgb: [f32; 3]) -> f32 {
    if rgb[1] > 0.55 {
        3.
    } else if rgb[2] > 0.5 {
        1.
    } else if rgb[1] > 0.4 {
        2.
    } else {
        0.
    }
}

fn project(frame: GlobeFrame, normal: glam::Vec3, half: Vec2, radius: f32) -> Option<Vec2> {
    if frame.normal.dot(normal) <= 0.0 {
        return None;
    }
    let p = Vec2::new(frame.east.dot(normal), frame.north.dot(normal)) * GLOBE_RADIUS;
    // Allow for glow, shake, and partially visible wings at the screen edge.
    (p.abs().cmple(half + Vec2::splat(radius + 12.)).all()).then_some(p)
}

impl Fleet {
    pub(super) fn burst(&mut self, pos: Vec2, radius: f32, color: [f32; 3], time: f32) {
        if self.debris.len() >= DEBRIS_LIMIT {
            self.debris.pop_front();
        }
        self.debris.push_back(Breakup {
            pos,
            radius,
            tint: tint(color),
            born: time,
        });
    }

    pub(super) fn begin(&mut self, time: f32, pressure: f32, frame: GlobeFrame, half: Vec2) {
        self.visible.clear();
        // 1–160 sprites per hull. Keep the opening chevron legible. The
        // renderer can trim wing detail without touching combat or the seed.
        self.width = 1 + (159. * pressure * pressure.sqrt()).round() as usize;
        while self
            .debris
            .front()
            .is_some_and(|d| time - d.born >= DEBRIS_LIFE)
        {
            self.debris.pop_front();
        }
        for d in &self.debris {
            let age = ((time - d.born) / DEBRIS_LIFE).clamp(0.001, 1.);
            if let Some(p) = project(frame, globe_normal(d.pos), half, d.radius * 4.) {
                self.visible
                    .push([p.x, p.y, d.radius, -age, 1., 0., d.tint, d.born]);
            }
        }
    }

    pub(super) fn push(&mut self, e: &Enemy, frame: GlobeFrame, half: Vec2, hit: bool) {
        // Dot products give the same orthographic projection as the main SDF
        // shader without a great-circle distance and a second basis conversion.
        let (n, east, north) = globe_basis(e.pos);
        let depth = frame.normal.dot(n);
        let r = e.radius * depth.max(0.14).sqrt();
        let Some(p) = project(frame, n, half, r * 1.5) else {
            return;
        };
        let heading = parallel_transport_vec3(
            n,
            frame.normal,
            east * e.charge_dir.x + north * e.charge_dir.y,
        );
        let mut dir =
            Vec2::new(frame.east.dot(heading), frame.north.dot(heading)).normalize_or_zero();
        if dir == Vec2::ZERO {
            dir = Vec2::Y;
        }
        let status = if hit {
            5.
        } else if e.slow_timer > 0. {
            4.
        } else if e.prism_mark_timer > 0. {
            6.
        } else {
            tint(e.color)
        };
        let hp = (e.hp / e.spawn_hp.max(1.)).clamp(0., 1.);
        self.visible
            .push([p.x, p.y, r, hp, dir.x, dir.y, status, e.state_timer]);
    }
}
