//! Spherical globe coordinate math, parallel-transported tangent frames,
//! geodesic transport, and optical / capsule collision helpers.

use crate::math::Rng;
use crate::shards::SpectralBand;
use glam::{Vec2, Vec3};

use super::constants::{GLOBE_RADIUS, POLAR_BOUNDARY_Y};

pub(super) fn globe_normal(pos: Vec2) -> Vec3 {
    let lon = pos.x / GLOBE_RADIUS;
    let lat = pos.y / GLOBE_RADIUS;
    let (sin_lon, cos_lon) = lon.sin_cos();
    let (sin_lat, cos_lat) = lat.sin_cos();
    Vec3::new(sin_lon * cos_lat, sin_lat, cos_lon * cos_lat).normalize_or_zero()
}

pub(super) fn globe_basis(pos: Vec2) -> (Vec3, Vec3, Vec3) {
    let lon = pos.x / GLOBE_RADIUS;
    let lat = pos.y / GLOBE_RADIUS;
    let (sin_lon, cos_lon) = lon.sin_cos();
    let (sin_lat, cos_lat) = lat.sin_cos();
    let normal = Vec3::new(sin_lon * cos_lat, sin_lat, cos_lon * cos_lat).normalize_or_zero();
    let east = Vec3::new(cos_lon, 0.0, -sin_lon).normalize_or_zero();
    let north = Vec3::new(-sin_lon * sin_lat, cos_lat, -cos_lon * sin_lat).normalize_or_zero();
    (normal, east, north)
}

pub(super) fn globe_pos_from_normal(normal: Vec3) -> Vec2 {
    let n = normal.normalize_or_zero();
    if n.length_squared() < 1e-8 {
        return Vec2::ZERO;
    }
    let lat = n.y.clamp(-1.0, 1.0).asin();
    let lon = n.x.atan2(n.z);
    Vec2::new(lon * GLOBE_RADIUS, lat * GLOBE_RADIUS)
}

/// Parallel-transports a 3D tangent vector from unit normal `from_n` to `to_n`
/// along the shortest great-circle geodesic connecting them.
pub(super) fn parallel_transport_vec3(from_n: Vec3, to_n: Vec3, v: Vec3) -> Vec3 {
    let d = from_n.dot(to_n);
    if 1.0 + d > 1e-5 {
        v - (v.dot(to_n) / (1.0 + d)) * (from_n + to_n)
    } else {
        -v
    }
}

/// Parallel-transports a 2D tangent vector expressed in `globe_basis(from)`
/// into `globe_basis(to)` along the great-circle geodesic from `from` to `to`.
pub(super) fn parallel_transport_2d(from: Vec2, to: Vec2, v: Vec2) -> Vec2 {
    if v.length_squared() < 1e-12 {
        return v;
    }
    let (n1, e1, u1) = globe_basis(from);
    let (n2, e2, u2) = globe_basis(to);
    let v3 = e1 * v.x + u1 * v.y;
    let mut v3_t = parallel_transport_vec3(n1, n2, v3);
    v3_t -= n2 * v3_t.dot(n2);
    Vec2::new(v3_t.dot(e2), v3_t.dot(u2))
}

/// Orthonormal tangent frame on the unit sphere that parallel-transports across
/// poles (`|lat| = π/2`) without suffering the 180° longitude chart snap.
#[derive(Copy, Clone, Debug)]
pub(super) struct GlobeFrame {
    pub normal: Vec3,
    pub east: Vec3,
    pub north: Vec3,
}

impl GlobeFrame {
    pub(super) fn from_pos(pos: Vec2) -> Self {
        let (normal, east, north) = globe_basis(pos);
        Self {
            normal,
            east,
            north,
        }
    }

    pub(super) fn pos(&self) -> Vec2 {
        globe_pos_from_normal(self.normal)
    }

    pub(super) fn transport_to_normal(&mut self, next_normal: Vec3) {
        let n = next_normal.normalize_or_zero();
        if n.length_squared() < 1e-8 {
            return;
        }
        if self.normal.distance_squared(n) < 1e-12 {
            return;
        }
        let old_n = self.normal;
        let e_raw = parallel_transport_vec3(old_n, n, self.east);
        let e = (e_raw - n * e_raw.dot(n)).normalize_or_zero();
        if e.length_squared() > 1e-8 {
            self.normal = n;
            self.east = e;
            self.north = n.cross(e).normalize_or_zero();
        }
    }

    pub(super) fn move_by(&mut self, surface_delta: Vec2) {
        let distance = surface_delta.length();
        if distance < 1e-6 {
            return;
        }
        let tangent = self.east * surface_delta.x + self.north * surface_delta.y;
        if tangent.length_squared() < 1e-12 {
            return;
        }
        let theta = distance / GLOBE_RADIUS;
        let dir = tangent.normalize();
        let (sin_t, cos_t) = theta.sin_cos();
        let next_normal = (self.normal * cos_t + dir * sin_t).normalize_or_zero();
        self.transport_to_normal(next_normal);
    }

    pub(super) fn delta_to(&self, to: Vec2) -> Vec2 {
        self.delta_to_normal(globe_normal(to))
    }

    /// Project a cached world normal without recomputing longitude/latitude
    /// trigonometry for every beam segment that visits the same enemy.
    #[inline]
    pub(super) fn delta_to_normal(&self, target: Vec3) -> Vec2 {
        let dot = self.normal.dot(target).clamp(-1.0, 1.0);
        let tangent = target - self.normal * dot;
        let tangent_len = tangent.length();
        let angle = tangent_len.atan2(dot);
        if angle < 1e-6 {
            return Vec2::ZERO;
        }
        if tangent_len < 1e-7 {
            return Vec2::new(angle * GLOBE_RADIUS, 0.0);
        }
        let dir = tangent / tangent_len;
        Vec2::new(dir.dot(self.east), dir.dot(self.north)) * (angle * GLOBE_RADIUS)
    }

    /// A point move doesn't need to parallel transport a whole camera frame.
    pub(super) fn endpoint(&self, surface_delta: Vec2) -> Vec2 {
        let distance = surface_delta.length();
        if distance < 1e-6 {
            return self.pos();
        }
        let (sin_t, cos_t) = (distance / GLOBE_RADIUS).sin_cos();
        let tangent = self.east * surface_delta.x + self.north * surface_delta.y;
        globe_pos_from_normal(self.normal * cos_t + tangent * (sin_t / distance))
    }

    pub(super) fn move_transport(&self, pos: &mut Vec2, vec: &mut Vec2, surface_delta: Vec2) {
        let frame = self;
        let distance = surface_delta.length();
        if distance < 1e-6 { return; }
        let dir = surface_delta / distance;
        let tangent = frame.east * dir.x + frame.north * dir.y;
        let (sin_t, cos_t) = (distance / GLOBE_RADIUS).sin_cos();
        let next_n = frame.normal * cos_t + tangent * sin_t;
        // Along the great circle only the parallel component of velocity
        // rotates. The perpendicular component remains fixed in world space.
        let v3 = frame.east * vec.x + frame.north * vec.y
            + (tangent * (cos_t - 1.0) - frame.normal * sin_t) * vec.dot(dir);
        *pos = globe_pos_from_normal(next_n);
        let east = Vec3::new(next_n.z, 0.0, -next_n.x).try_normalize().unwrap_or(Vec3::X);
        let north = next_n.cross(east);
        *vec = Vec2::new(v3.dot(east), v3.dot(north));
    }

    pub(super) fn transport_from_pos(&self, from_pos: Vec2, vec_at_from: Vec2) -> Vec2 {
        if vec_at_from.length_squared() < 1e-12 {
            return vec_at_from;
        }
        let (n1, e1, u1) = globe_basis(from_pos);
        let v3 = e1 * vec_at_from.x + u1 * vec_at_from.y;
        let mut v3_t = parallel_transport_vec3(n1, self.normal, v3);
        v3_t -= self.normal * v3_t.dot(self.normal);
        Vec2::new(v3_t.dot(self.east), v3_t.dot(self.north))
    }
}

pub(super) fn nearest_globe_delta(from: Vec2, to: Vec2) -> Vec2 {
    GlobeFrame::from_pos(from).delta_to(to)
}

pub(super) fn nearest_globe_pos(reference: Vec2, pos: Vec2) -> Vec2 {
    reference + nearest_globe_delta(reference, pos)
}

pub(super) fn globe_distance(a: Vec2, b: Vec2) -> f32 {
    nearest_globe_delta(a, b).length()
}

pub(super) fn move_on_globe(pos: &mut Vec2, surface_delta: Vec2) {
    if surface_delta.length_squared() > 1e-12 {
        *pos = GlobeFrame::from_pos(*pos).endpoint(surface_delta);
    }
}

/// Moves `pos` along the great circle by `surface_delta` and parallel-transports
/// tangent vector `vec` from the old basis into the new position's local basis.
pub(super) fn move_on_globe_transport(pos: &mut Vec2, vec: &mut Vec2, surface_delta: Vec2) {
    GlobeFrame::from_pos(*pos).move_transport(pos, vec, surface_delta);
}

pub(super) fn tangent_point_on_globe(origin: Vec2, local_pos: Vec2) -> Vec2 {
    let mut pos = origin;
    move_on_globe(&mut pos, local_pos - origin);
    pos
}

pub(super) fn tangent_endpoint_on_globe(start: Vec2, surface_delta: Vec2) -> Vec2 {
    let mut end = start;
    move_on_globe(&mut end, surface_delta);
    end
}

#[cfg(test)]
pub(super) fn tangent_segment_on_globe(origin: Vec2, start: Vec2, end: Vec2) -> (Vec2, Vec2) {
    let globe_start = tangent_point_on_globe(origin, start);
    let transported_delta = parallel_transport_2d(origin, globe_start, end - start);
    let globe_end = tangent_endpoint_on_globe(globe_start, transported_delta);
    (globe_start, globe_end)
}

/// Exact inverse of shader `projectGlobe(rel) = rel * sin(theta)/theta`.
pub(super) fn unproject_globe_offset(screen_offset: Vec2) -> Vec2 {
    let r = screen_offset.length();
    if r < 1e-4 {
        return Vec2::ZERO;
    }
    let clamped = (r / GLOBE_RADIUS).min(0.985);
    let theta = clamped.asin();
    screen_offset * (theta * GLOBE_RADIUS / r)
}

pub(super) fn smoothstep01(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub(super) fn is_polar_zone(pos: Vec2) -> bool {
    pos.y.abs() > POLAR_BOUNDARY_Y
}

pub(super) fn weighted_pick<T: Copy>(pool: &[(T, u32)], rng: &mut Rng) -> Option<T> {
    let total: u32 = pool.iter().map(|p| p.1).sum();
    if total == 0 {
        return None;
    }
    let mut roll = rng.next_u32() % total;
    for &(kind, weight) in pool {
        if roll < weight {
            return Some(kind);
        }
        roll -= weight;
    }
    None
}

pub(super) fn capsule_circle_intersect(a: Vec2, b: Vec2, cap_half: f32, c: Vec2, cr: f32) -> bool {
    let ab = b - a;
    let len_sq = ab.length_squared();
    if len_sq < 1e-6 {
        return a.distance(c) <= cap_half + cr;
    }
    let t = ((c - a).dot(ab) / len_sq).clamp(0.0, 1.0);
    let closest = a + ab * t;
    closest.distance(c) <= cap_half + cr
}

pub(super) fn capsule_circle_intersect_globe(
    a: Vec2,
    b: Vec2,
    cap_half: f32,
    c: Vec2,
    cr: f32,
) -> bool {
    capsule_circle_intersect(
        a,
        nearest_globe_pos(a, b),
        cap_half,
        nearest_globe_pos(a, c),
        cr,
    )
}

/// First intersection distance `s` in `[0, max_dist]` along ray `origin + dir * s`
/// with circle `(center, radius)`, returning `(s, hit_point, outward_normal)`.
pub(super) fn ray_circle_first_hit(
    origin: Vec2,
    dir: Vec2,
    max_dist: f32,
    center: Vec2,
    radius: f32,
) -> Option<(f32, Vec2, Vec2)> {
    let oc = origin - center;
    let b = oc.dot(dir);
    let c = oc.length_squared() - radius * radius;
    if c > 0.0 && b > 0.0 {
        return None;
    }
    let disc = b * b - c;
    if disc < 0.0 {
        return None;
    }
    let sqrt_d = disc.sqrt();
    let s_enter = -b - sqrt_d;
    let s_exit = -b + sqrt_d;
    if s_exit < 0.0 {
        return None;
    }
    let s = if s_enter >= 0.0 {
        s_enter
    } else if b < 0.0 {
        0.0
    } else {
        return None;
    };
    if s > max_dist {
        return None;
    }
    let hit = origin + dir * s;
    let raw_n = (hit - center).normalize_or_zero();
    let normal = if raw_n.length_squared() > 1e-8 {
        raw_n
    } else {
        -dir
    };
    Some((s, hit, normal))
}

#[derive(Copy, Clone, Debug)]
pub(super) struct HexHit {
    pub s: f32,
    pub hit_local: Vec2,
    pub outward_normal: Vec2,
    pub entering: bool,
}

/// Intersects ray `P(s) = origin + dir * s` (`s in [0, max_dist]`) with a regular hexagon
/// centered at `Vec2::ZERO` with circumradius `radius` rotated by `angle`.
pub(super) fn ray_hex_first_hit(
    origin: Vec2,
    dir: Vec2,
    max_dist: f32,
    radius: f32,
    angle: f32,
    currently_inside: bool,
) -> Option<HexHit> {
    let h = radius * 0.866_025_4; // cos(PI / 6)
    let mut s_enter = f32::NEG_INFINITY;
    let mut s_exit = f32::INFINITY;
    let mut enter_n = Vec2::ZERO;
    let mut exit_n = Vec2::ZERO;
    let mut origin_inside = true;

    for k in 0..6 {
        let a = angle + (k as f32 + 0.5) * (std::f32::consts::PI / 3.0);
        let n = Vec2::new(a.cos(), a.sin());
        let dist_outside = origin.dot(n) - h;
        if dist_outside > 1e-4 {
            origin_inside = false;
        }
        let numer = -dist_outside;
        let denom = dir.dot(n);
        if denom.abs() < 1e-6 {
            if numer < -1e-4 {
                return None;
            }
        } else {
            let s = numer / denom;
            if denom < 0.0 {
                if s > s_enter {
                    s_enter = s;
                    enter_n = n;
                }
            } else if s < s_exit {
                s_exit = s;
                exit_n = n;
            }
        }
    }

    if currently_inside || origin_inside {
        if s_exit > 1e-4 && s_exit <= max_dist && exit_n.length_squared() > 0.5 {
            return Some(HexHit {
                s: s_exit,
                hit_local: origin + dir * s_exit,
                outward_normal: exit_n,
                entering: false,
            });
        }
        return None;
    }

    if s_enter <= s_exit
        && s_enter >= 0.0
        && s_enter <= max_dist
        && s_exit > s_enter + 1e-4
        && enter_n.length_squared() > 0.5
    {
        return Some(HexHit {
            s: s_enter,
            hit_local: origin + dir * s_enter,
            outward_normal: enter_n,
            entering: true,
        });
    }
    None
}

#[derive(Copy, Clone, Debug)]
pub(super) struct OpticalInterface {
    pub fresnel_r: f32,
    pub reflect_dir: Vec2,
    pub refract_dir: Option<Vec2>,
}

/// Computes exact unpolarized Fresnel reflectance, specular reflection direction,
/// and Snell's law refraction direction (returning `None` on Total Internal Reflection
/// when `sin(theta_i) >= n2 / n1`). `n_inc` must oppose `d` (`d.dot(n_inc) <= 0`).
pub(super) fn snell_fresnel(d: Vec2, n_inc: Vec2, n1: f32, n2: f32) -> OpticalInterface {
    let cos_i = (-d.dot(n_inc)).clamp(0.0, 1.0);
    let reflect_dir = (d - 2.0 * d.dot(n_inc) * n_inc).normalize_or_zero();
    let eta = n1 / n2;
    let sin2_t = eta * eta * (1.0 - cos_i * cos_i).max(0.0);
    if sin2_t >= 1.0 {
        return OpticalInterface {
            fresnel_r: 1.0,
            reflect_dir,
            refract_dir: None,
        };
    }
    let cos_t = (1.0 - sin2_t).sqrt();
    let rs = (n1 * cos_i - n2 * cos_t) / (n1 * cos_i + n2 * cos_t).max(1e-6);
    let rp = (n2 * cos_i - n1 * cos_t) / (n2 * cos_i + n1 * cos_t).max(1e-6);
    let fresnel_r = (0.5 * (rs * rs + rp * rp)).clamp(0.0, 1.0);
    let refract_dir = (eta * d + (eta * cos_i - cos_t) * n_inc).normalize_or_zero();
    OpticalInterface {
        fresnel_r,
        reflect_dir,
        refract_dir: Some(refract_dir),
    }
}

/// Cauchy chromatic dispersion formula `n(λ) = A + B / λ²`, anchored at `base_ior` for λ_G = 0.53 µm.
pub(super) fn cauchy_ior(base_ior: f32, dispersion: f32, band: SpectralBand) -> f32 {
    if dispersion <= 0.0 {
        return base_ior.max(1.01);
    }
    const LAMBDA_G: f32 = 0.53;
    const LAMBDA_R: f32 = 0.65;
    const LAMBDA_B: f32 = 0.45;
    let a = base_ior - dispersion / (LAMBDA_G * LAMBDA_G);
    match band {
        SpectralBand::Red => (a + dispersion / (LAMBDA_R * LAMBDA_R)).max(1.01),
        SpectralBand::Green | SpectralBand::Broadband => base_ior.max(1.01),
        SpectralBand::Blue => (a + dispersion / (LAMBDA_B * LAMBDA_B)).max(1.01),
    }
}
