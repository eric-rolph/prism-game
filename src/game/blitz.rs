//! Six consecutive boss duels. Only live combat spends the shared clock.
use super::*;

#[cfg(test)]
mod tests;

const HEALTH: [f32; 6] = [4200., 6700., 9800., 15600., 24400., 38000.];
const REWARD: f32 = 12.0;
const PARRY_LIMIT: u8 = 3;

pub(super) struct Blitz {
    bank: f32,
    elapsed: f32,
    splits: [f32; 6],
    parries: u8,
    refunds: u8,
    trades: u8,
    pub(super) pin: Option<usize>,
    opening: usize,
}

impl Game {
    pub fn blitz_default(core: u8) -> u8 {
        [2, 1, 3, 0][PrismCore::from_index(core) as usize]
    }

    pub fn enable_blitz(&mut self) {
        if self.time != 0.0 || self.dead || self.is_rush() || self.is_blitz() || self.endless_mode {
            return;
        }
        let opening = self
            .fusion
            .focus
            .unwrap_or(Self::blitz_default(self.prism_core as u8) as usize);
        for &kind in &fusion::RECIPES[opening][..2] {
            self.inventory.upgrade(kind);
        }
        self.rebuild_halos();
        self.blitz = Some(Blitz {
            bank: 30.0,
            elapsed: 0.0,
            splits: [0.0; 6],
            parries: 0,
            refunds: 0,
            trades: 0,
            pin: self.fusion.focus,
            opening,
        });
    }

    pub fn is_blitz(&self) -> bool {
        self.blitz.is_some()
    }

    pub fn blitz_left(&self) -> f32 {
        self.blitz.as_ref().map_or(0., |b| b.bank.max(0.))
    }

    pub fn blitz_split(&self, index: u8) -> f32 {
        self.blitz
            .as_ref()
            .and_then(|b| b.splits.get(index as usize))
            .copied()
            .unwrap_or(0.)
    }

    pub fn blitz_elapsed(&self) -> f32 {
        self.blitz.as_ref().map_or(0., |b| b.elapsed)
    }

    pub fn blitz_refunds(&self) -> u8 {
        self.blitz.as_ref().map_or(0, |b| b.refunds)
    }

    pub fn blitz_trades(&self) -> u8 {
        self.blitz.as_ref().map_or(0, |b| b.trades)
    }

    pub(super) fn trade_blitz_relic(&mut self) -> bool {
        if !self.relic_chest_active {
            return false;
        }
        let Some(b) = self.blitz.as_mut() else {
            return false;
        };
        b.bank += 3.0;
        b.trades += 1;
        true
    }

    pub fn blitz_opening(&self) -> i32 {
        self.blitz.as_ref().map_or(-1, |b| b.opening as i32)
    }

    pub fn blitz_fighting(&self) -> bool {
        self.is_blitz()
            && self
                .boss
                .as_ref()
                .is_some_and(|b| b.state == BossState::Active)
    }

    pub(super) fn blitz_tick(&mut self, dt: f32) {
        if !self.blitz_fighting() {
            return;
        }
        let b = self.blitz.as_mut().unwrap();
        let cost = dt.min(b.bank);
        b.bank -= cost;
        b.elapsed += cost;
    }

    pub(super) fn blitz_spawn(&mut self) {
        if self.boss.is_some() {
            return;
        }
        let Some(&hp) = HEALTH.get(self.boss_kills as usize) else {
            return;
        };
        let distance = (self.screen_size.min_element() * 0.34).clamp(135., 255.);
        self.spawn_duel_boss(self.boss_kills, distance, hp);
    }

    pub(super) fn blitz_parry(&mut self) {
        if !self.blitz_fighting() {
            return;
        }
        let b = self.blitz.as_mut().unwrap();
        if b.parries < PARRY_LIMIT {
            b.bank += 1.0;
            b.parries += 1;
            b.refunds += 1;
        }
    }

    // Credit at the end of the death animation, which never costs clock time.
    pub(super) fn blitz_clear(&mut self) {
        let Some(b) = self.blitz.as_mut() else { return };
        b.splits[self.boss_kills as usize - 1] = b.elapsed;
        b.elapsed = 0.0;
        b.parries = 0;
        self.void_shells.clear();
        self.void_shockwaves.clear();
        self.projectiles.clear();
        self.enemies.clear();
        self.mark_spatial_dirty();
        self.player.dash_cooldown = 0.0;
        if self.boss_kills < 6 {
            self.blitz.as_mut().unwrap().bank += REWARD;
            self.player.hp = (self.player.hp + 0.5 * self.player.max_hp).min(self.player.max_hp);
        } else {
            self.dead = true;
            self.leveling_up = false;
            self.score = self.compute_score();
        }
    }

    pub(super) fn blitz_expired(&self) -> bool {
        self.blitz_left() <= 0. && self.blitz_fighting()
    }

    pub(super) fn blitz_score(&self) -> u32 {
        let bonus = if self.boss_kills == 6 {
            (self.blitz_left() * 100.0).floor() as u32
        } else if self.boss.is_some() {
            ((1.0 - self.boss_hp_pct()) * 9000.0) as u32
        } else {
            0
        };
        self.boss_kills * 10_000 + bonus
    }
}
