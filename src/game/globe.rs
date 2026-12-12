//! Spherical globe coordinate math, tangent-plane projection, and capsule collision helpers.

use crate::math::Rng;
use glam::{Vec2, Vec3};

use super::constants::{GLOBE_RADIUS, POLAR_BOUNDARY_Y};

fn globe_normal(pos: Vec2) -> Vec3 {
    let lon = pos.x / GLOBE_RADIUS;
    let lat = pos.y / GLOBE_RADIUS;
    let (sin_lon, cos_lon) = lon.sin_cos();
    let (sin_lat, cos_lat) = lat.sin_cos();
    Vec3::new(sin_lon * cos_lat, sin_lat, cos_lon * cos_lat).normalize_or_zero()
}

fn globe_basis(pos: Vec2) -> (Vec3, Vec3, Vec3) {
    let lon = pos.x / GLOBE_RADIUS;
    let lat = pos.y / GLOBE_RADIUS;
    let (sin_lon, cos_lon) = lon.sin_cos();
    let (sin_lat, cos_lat) = lat.sin_cos();
    let normal = Vec3::new(sin_lon * cos_lat, sin_lat, cos_lon * cos_lat).normalize_or_zero();
    let east = Vec3::new(cos_lon, 0.0, -sin_lon).normalize_or_zero();
    let north = Vec3::new(-sin_lon * sin_lat, cos_lat, -cos_lon * sin_lat).normalize_or_zero();
    (normal, east, north)
}

fn globe_pos_from_normal(normal: Vec3) -> Vec2 {
    let n = normal.normalize_or_zero();
    if n.length_squared() < 1e-8 {
        return Vec2::ZERO;
    }
    let lat = n.y.clamp(-1.0, 1.0).asin();
    let lon = n.x.atan2(n.z);
    Vec2::new(lon * GLOBE_RADIUS, lat * GLOBE_RADIUS)
}

pub(super) fn nearest_globe_delta(from: Vec2, to: Vec2) -> Vec2 {
    let (normal, east, north) = globe_basis(from);
    let target = globe_normal(to);
    let dot = normal.dot(target).clamp(-1.0, 1.0);
    let angle = dot.acos();
    if angle < 1e-5 {
        return Vec2::ZERO;
    }

    let tangent = target - normal * dot;
    if tangent.length_squared() < 1e-8 {
        return Vec2::new(angle * GLOBE_RADIUS, 0.0);
    }

    let dir = tangent.normalize();
    Vec2::new(dir.dot(east), dir.dot(north)) * (angle * GLOBE_RADIUS)
}

pub(super) fn nearest_globe_pos(reference: Vec2, pos: Vec2) -> Vec2 {
    reference + nearest_globe_delta(reference, pos)
}

pub(super) fn globe_distance(a: Vec2, b: Vec2) -> f32 {
    nearest_globe_delta(a, b).length()
}

pub(super) fn move_on_globe(pos: &mut Vec2, surface_delta: Vec2) {
    let distance = surface_delta.length();
    if distance < 1e-6 {
        return;
    }

    let (normal, east, north) = globe_basis(*pos);
    let tangent = east * surface_delta.x + north * surface_delta.y;
    if tangent.length_squared() < 1e-8 {
        return;
    }

    let theta = distance / GLOBE_RADIUS;
    let dir = tangent.normalize();
    let next = normal * theta.cos() + dir * theta.sin();
    *pos = globe_pos_from_normal(next);
}

fn tangent_point_on_globe(origin: Vec2, local_pos: Vec2) -> Vec2 {
    let mut pos = origin;
    move_on_globe(&mut pos, local_pos - origin);
    pos
}

pub(super) fn tangent_endpoint_on_globe(start: Vec2, surface_delta: Vec2) -> Vec2 {
    let mut end = start;
    move_on_globe(&mut end, surface_delta);
    end
}

pub(super) fn tangent_segment_on_globe(origin: Vec2, start: Vec2, end: Vec2) -> (Vec2, Vec2) {
    let globe_start = tangent_point_on_globe(origin, start);
    let globe_end = tangent_endpoint_on_globe(globe_start, end - start);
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

fn capsule_circle_intersect(a: Vec2, b: Vec2, cap_half: f32, c: Vec2, cr: f32) -> bool {
    let ab = b - a;
    let len_sq = ab.length_squared();
    if len_sq < 1e-6 {
        return a.distance(c) <= cap_half + cr;
    }
    let t = ((c - a).dot(ab) / len_sq).clamp(0.0, 1.0);
    let closest = a + ab * t;
    closest.distance(c) <= cap_half + cr
}

pub(super) fn capsule_circle_intersect_globe(a: Vec2, b: Vec2, cap_half: f32, c: Vec2, cr: f32) -> bool {
    capsule_circle_intersect(
        a,
        nearest_globe_pos(a, b),
        cap_half,
        nearest_globe_pos(a, c),
        cr,
    )
}
