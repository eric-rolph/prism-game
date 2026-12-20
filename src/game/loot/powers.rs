//! Artifact effects use the same damage, targeting, XP and boss rules as the
//! original weapons. Never recurse into an on-kill attack on the death stack.
use super::*;
use std::f32::consts::TAU;

const ICE: [f32; 3] = [0.36, 0.84, 1.0];
const GOLD: [f32; 3] = [1.0, 0.78, 0.24];
const VIOLET: [f32; 3] = [0.81, 0.4, 1.0];
const GREEN: [f32; 3] = [0.35, 1.0, 0.65];

impl Game {
    fn artifact_flash(&mut self, pos: Vec2, radius: f32, color: [f32; 3]) {
        if self.loot.flashes.len() < 18 {
            self.loot.flashes.push((pos, radius, 0.0, color));
        }
    }

    pub(in crate::game) fn phoenix_rescue(&mut self) -> bool {
        if !self.has_artifact(Phoenix) || self.loot.phoenix_spent {
            return false;
        }
        self.loot.phoenix_spent = true;
        self.death_cause = None;
        self.player.max_hp += 50.0;
        self.player.hp = self.player.max_hp;
        self.player.iframe_timer = 2.5;
        self.player.dash_cooldown = 0.0;
        self.projectiles.clear();
        self.damage_area(
            self.player.pos,
            480.0,
            1550.0 * self.global_damage_mult(),
            0.0,
            1.5,
            0.7,
        );
        for i in 1..=3 {
            self.artifact_flash(self.player.pos, 160.0 * i as f32, GOLD);
        }
        self.screen_flash = self.screen_flash.max(0.55);
        true
    }

    pub(in crate::game) fn artifact_kill(&mut self, pos: Vec2) {
        // Longer than the airborne part of a phase dash. Route and seal
        // rewards remain independent, even on consecutive gate pickups.
        if self.has_artifact(Afterburner) && self.time >= self.loot.afterburner_ready {
            self.loot.dash_kills += 1;
            if self.loot.dash_kills >= 25 {
                self.player.dash_cooldown = 0.0;
                self.loot.dash_kills = 0;
                self.loot.afterburner_ready = self.time + 1.6;
            }
        }
        if self.has_artifact(StolenHour) {
            self.overdrive_charge = (self.overdrive_charge + 0.01).min(1.0);
        }
        if self.has_artifact(GraveBloom) {
            self.loot.bloom_count += 1;
            if self.loot.bloom_count >= 12 {
                self.loot.bloom_count = 0;
                if self.loot.blooms.len() < 8 {
                    self.loot.blooms.push((pos, 0.3));
                }
            }
        }
    }

    pub(in crate::game) fn artifact_dash(&mut self, origin: Vec2) {
        if !self.has_artifact(Afterburner) {
            return;
        }
        let blades = self.fusion_tier(1) > 0;
        let n = if blades { 6 } else { 3 };
        let level = self.inventory.level(ShardKind::Minefield).max(1);
        let power = (210.0 + self.mine_damage(level)) * self.global_damage_mult();
        for i in 0..n {
            let offset = Vec2::from_angle(self.time + TAU * i as f32 / n as f32) * 115.0;
            self.emit_mine(
                tangent_endpoint_on_globe(origin, offset),
                104.0,
                power,
                level,
                0.85,
            );
        }
    }

    pub(in crate::game) fn artifact_gems(&mut self, count: u32) {
        if !self.has_artifact(HarvestMoon) {
            return;
        }
        self.loot.gems += count;
        if self.loot.gems < 20 {
            return;
        }
        let heals = self.loot.gems / 20;
        self.loot.gems %= 20;
        self.player.hp = (self.player.hp + 6.0 * heals as f32).min(self.player.max_hp);
        // Pull the visible field in for pickup on the next update. Retain each
        // gem's value and use the normal swept collection and level-up path.
        for gem in &mut self.gems {
            let local = self.player_frame.delta_to(gem.pos);
            if local.length() < 650.0 {
                gem.pos = self.player_frame.endpoint(local.normalize_or_zero() * 13.0);
            }
        }
        self.artifact_flash(self.player.pos, 200.0, GOLD);
    }

    pub(in crate::game) fn artifact_salvo(&mut self) {
        if !self.has_artifact(RailChoir) {
            return;
        }
        self.loot.salvos += 1;
        if self.loot.salvos % 4 != 0 {
            return;
        }
        let Some(aim) = self.find_nearest_enemy_pos_from(self.player.pos) else {
            return;
        };
        let angle = (aim - self.player.pos).to_angle();
        let wings = if self.fusion_tier(2) > 0 { 2 } else { 1 };
        for i in -wings..=wings {
            let delta = Vec2::from_angle(angle + 0.27 * i as f32) * 520.0;
            let to = tangent_endpoint_on_globe(self.player.pos, delta);
            self.fire_precision_lance(to, GOLD, 0.8, false);
        }
    }

    fn twin_pos(&self) -> Vec2 {
        self.player_frame
            .endpoint(Vec2::from_angle(self.time * 1.55) * 122.0)
    }

    pub(in crate::game) fn update_artifacts(&mut self, dt: f32) {
        if self.loot.owned == 0 {
            return;
        }
        self.loot.flashes.retain_mut(|f| {
            f.2 += dt;
            f.2 < 0.42
        });
        if self.has_artifact(Doppelganger) {
            self.loot.twin_timer -= dt;
            if self.loot.twin_timer <= 0.0 {
                let pos = self.twin_pos();
                let target = self.find_nearest_enemy_pos_from(pos);
                if target.is_some() {
                    self.fire_primary_inner(false, true, target, Some(pos));
                }
                self.loot.twin_timer = (self.effective_beam_cooldown() * 1.8).max(0.18);
            }
        }
        if self.has_artifact(IceNine) {
            self.loot.frost_timer -= dt;
            if self.loot.frost_timer <= 0.0 {
                self.loot.frost_timer = 2.8;
                self.damage_area(
                    self.player.pos,
                    275.0,
                    72.0 * self.global_damage_mult(),
                    0.0,
                    1.8,
                    0.35,
                );
                self.artifact_flash(self.player.pos, 275.0, ICE);
            }
            let pct = if self.fusion_tier(0) > 0 { 0.55 } else { 0.30 };
            for e in &mut self.enemies {
                if e.hp > 0.0 && e.slow_timer > 0.0 && e.mini_boss.is_none() {
                    if e.hp <= e.spawn_hp * pct {
                        self.total_damage_dealt += e.hp;
                        e.hp = 0.0;
                    }
                }
            }
        }
        if self.has_artifact(VoidMirror) {
            self.loot.mirror_timer -= dt;
            if self.loot.mirror_timer <= 0.0 {
                self.loot.mirror_timer = 3.0;
                let before = self.projectiles.len();
                self.projectiles
                    .retain(|p| globe_distance(p.pos, self.player.pos) > 255.0);
                let absorbed = (before - self.projectiles.len()).min(12);
                self.artifact_flash(self.player.pos, 255.0, VIOLET);
                for j in 0..8 {
                    let to = self
                        .player_frame
                        .endpoint(Vec2::from_angle(self.time + TAU * j as f32 / 8.0) * 510.0);
                    self.fire_precision_lance(to, VIOLET, 1.0 + absorbed as f32 * 0.35, false);
                }
            }
        }
        let mut idx = 0;
        while idx < self.loot.blooms.len() {
            self.loot.blooms[idx].1 -= dt;
            if self.loot.blooms[idx].1 > 0.0 {
                idx += 1;
                continue;
            }
            let (pos, _) = self.loot.blooms.swap_remove(idx);
            let radius = if self.fusion_tier(3) > 0 {
                170.0
            } else {
                102.0
            };
            self.damage_area(
                pos,
                radius,
                420.0 * self.global_damage_mult(),
                0.0,
                0.0,
                0.5,
            );
            self.artifact_flash(pos, radius, GREEN);
        }
    }

    pub(in crate::game) fn draw_artifacts(&mut self) {
        if self.loot.owned == 0 {
            return;
        }
        if self.has_artifact(Doppelganger) {
            let p = self.camera_project(self.twin_pos());
            for (shape, radius) in [(SHAPE_PRISM, 13.0), (SHAPE_RING, 20.0)] {
                self.circle_buf.push(CircleInstance {
                    x: p.x,
                    y: p.y,
                    radius,
                    r: 0.26,
                    g: 1.0,
                    b: 0.94,
                    a: 0.95,
                    glow: 1.6,
                    shape,
                });
            }
        }
        for &(pos, delay) in &self.loot.blooms {
            let p = self.camera_project(pos);
            self.circle_buf.push(CircleInstance {
                x: p.x,
                y: p.y,
                radius: 5.0 + 24.0 * delay,
                r: 0.3,
                g: 1.0,
                b: 0.5,
                a: 0.92,
                glow: 1.8,
                shape: SHAPE_STAR,
            });
        }
        for &(pos, radius, age, [r, g, b]) in &self.loot.flashes {
            let p = self.camera_project(pos);
            let f = 1.0 - age / 0.42;
            self.circle_buf.push(CircleInstance {
                x: p.x,
                y: p.y,
                radius: radius * (1.0 - f * f * 0.9),
                r,
                g,
                b,
                a: f,
                glow: 1.6 * f,
                shape: SHAPE_RING,
            });
        }
    }
}
