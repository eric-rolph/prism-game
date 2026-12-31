//! Kite stays in the player's transported tangent frame. Roles share levels,
//! but their independent clocks keep ticking even when another role is active.
use super::*;

#[cfg(test)]
mod tests;

#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum Role {
    #[default]
    Strike,
    Guard,
    Gather,
}

#[derive(Default)]
pub(super) struct Wing {
    role: Role,
    next_shot: f32,
    shield_ready: f32,
    vacuum_end: f32,
    shots: u32,
    blocked: f32,
    repaired: f32,
    gathered: u32,
}

impl Game {
    pub fn cycle_wing(&mut self) {
        if self.dead || self.leveling_up {
            return;
        }
        self.wing.role = match self.wing.role {
            Role::Strike => Role::Guard,
            Role::Guard => Role::Gather,
            Role::Gather => Role::Strike,
        };
    }

    pub fn wing_role(&self) -> u8 {
        self.wing.role as u8
    }

    pub fn wing_charge(&self) -> u32 {
        self.gems_collected
            .saturating_add(self.parries().saturating_mul(5))
    }

    pub fn wing_level(&self) -> u8 {
        match self.wing_charge() {
            0..=23 => 1,
            24..=95 => 2,
            _ => 3,
        }
    }

    pub fn wing_shield_cd(&self) -> f32 {
        (self.wing.shield_ready - self.time).max(0.0)
    }

    pub fn wing_vacuum(&self) -> f32 {
        (self.wing.vacuum_end - self.time).max(0.0)
    }

    pub fn wing_shots(&self) -> u32 {
        self.wing.shots
    }

    pub fn wing_blocked(&self) -> f32 {
        self.wing.blocked
    }

    pub fn wing_repaired(&self) -> f32 {
        self.wing.repaired
    }

    pub fn wing_gathered(&self) -> u32 {
        self.wing.gathered
    }

    pub fn wing_angle(&self) -> f32 {
        self.time * 1.62 - 1.1
    }

    pub fn wing_radius(&self) -> f32 {
        (self.screen_size.min_element() * 0.16).clamp(52.0, 76.0)
    }

    pub(super) fn wing_guard(&mut self, damage: f32) -> f32 {
        if damage <= 0.0 || self.wing.role != Role::Guard || self.wing_shield_cd() > 0.0 {
            return damage;
        }
        let blocked = damage.min(8.0 + 6.0 * self.wing_level() as f32);
        self.wing.blocked += blocked;
        self.wing.shield_ready = self.time + 6.0;
        damage - blocked
    }

    pub(super) fn wing_magnet(&self, radius: f32, speed: f32) -> (f32, f32) {
        if self.wing_vacuum() > 0.0 {
            (radius.max(720.0), speed.max(1250.0))
        } else if self.wing.role == Role::Gather {
            (
                radius + 75.0 + 50.0 * self.wing_level() as f32,
                speed * 1.55,
            )
        } else {
            (radius, speed)
        }
    }

    pub(super) fn wing_collect(&mut self, count: u32) {
        if self.wing.role == Role::Gather || self.wing_vacuum() > 0.0 {
            self.wing.gathered += count;
        }
    }

    pub(super) fn update_wing(&mut self, burst: bool) {
        match self.wing.role {
            // Leave the opening salvo to the pilot. A deliberate Burst overrides spin-up.
            Role::Strike if burst || self.time >= self.wing.next_shot.max(0.9) => {
                self.wing_fire(burst)
            }
            Role::Guard if burst && self.hp() > 0.0 => {
                let heal = (4.0 + 2.0 * self.wing_level() as f32)
                    .min((self.max_hp() - self.hp()).max(0.0));
                self.wing.repaired += heal;
                self.player.hp += heal;
            }
            Role::Gather if burst => self.wing.vacuum_end = self.time + 2.0,
            _ => {}
        }
    }

    fn wing_fire(&mut self, fan: bool) {
        let offset = Vec2::from_angle(self.wing_angle()) * self.wing_radius();
        let origin = self.player_frame.endpoint(offset);
        let boss = self
            .local_boss_targets(self.player_frame)
            .into_iter()
            .flatten()
            .filter(|p| p.length_squared() < 520.0 * 520.0)
            .min_by(|p, q| p.length_squared().total_cmp(&q.length_squared()));
        let target = boss.or_else(|| {
            self.fusion_target(self.player.pos, false, 0.0)
                .map(|p| self.player_frame.delta_to(p))
        });
        if target.is_none() && !fan {
            self.wing.next_shot = self.time + 0.18;
            return;
        }
        let dir = target
            .map(|p| p - offset)
            .unwrap_or(self.input)
            .try_normalize()
            .unwrap_or_else(|| offset.normalize());
        let level = self.wing_level() as f32;
        self.wing.next_shot = self.time + 1.65 - level * 0.25;
        let damage = (105.0 + level * 70.0) * self.fusion_power();
        let half = if fan { 2 } else { 0 };
        for i in -half..=half {
            let ray = Vec2::from_angle(i as f32 * 0.33).rotate(dir);
            let end = self.player_frame.endpoint(offset + ray * 700.0);
            self.piercing_link(origin, end, if fan { 13.0 } else { 7.0 }, damage, 0.0);
            self.beams.push(Beam {
                start: origin,
                end,
                life: 0.0,
                max_life: if fan { 0.36 } else { 0.21 },
                thickness: if fan { 5.5 } else { 3.2 },
                color: [1.0, 0.52, 0.12],
                is_echo: false,
            });
            self.wing.shots += 1;
        }
    }
}
