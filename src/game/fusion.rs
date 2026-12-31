//! Fusion recipes, progression and draft steering. The UI reads the actual
//! recipes and evaluates picks here, including double levels from relics.
use super::*;
#[cfg(test)]
mod tests;
mod weapons;

pub(super) const RECIPES: [[ShardKind; 3]; 4] = {
    use ShardKind::*;
    [
        [Arc, Frost, Echo],
        [Halo, PhaseStep, Mirror],
        [Lens, Split, Chromatic],
        [Cascade, Magnet, Interference],
    ]
};

#[derive(Default)]
pub(super) struct FusionState {
    pub(super) focus: Option<usize>,
    attacks: weapons::Attacks,
}

fn tier(inv: &Inventory, recipe: &[ShardKind; 3]) -> u8 {
    let levels = recipe.map(|kind| inv.level(kind));
    match levels.iter().filter(|l| **l > 0).count() {
        3 if levels.iter().sum::<u8>() >= 8 => 3,
        3 => 2,
        2 => 1,
        _ => 0,
    }
}

impl Game {
    pub fn fusion_ingredient(&self, id: u8, slot: u8) -> i32 {
        RECIPES
            .get(id as usize)
            .and_then(|r| r.get(slot as usize))
            .map_or(-1, |&k| k as i32)
    }

    pub fn fusion_tier(&self, id: u8) -> u8 {
        RECIPES
            .get(id as usize)
            .map_or(0, |r| tier(&self.inventory, r))
    }

    pub fn fusion_preview(&self, id: u8, slot: u8) -> u8 {
        let Some(recipe) = RECIPES.get(id as usize) else {
            return 0;
        };
        let mut inv = self.inventory.clone();
        if let Some(Some(UpgradeOffer::Shard(k))) = self.level_choices.get(slot as usize) {
            for _ in 0..self.shard_gain() { inv.upgrade(*k); }
        }
        tier(&inv, recipe)
    }

    // Before tier II only missing ingredients advance the recipe. A banish
    // must never strand a pin that can no longer help the player.
    fn advances(&self, id: usize, kind: ShardKind) -> bool {
        let inv = &self.inventory;
        !inv.is_banished(kind)
            && !inv.is_maxed(kind)
            && match tier(inv, &RECIPES[id]) {
                0 | 1 => inv.level(kind) == 0,
                2 => true,
                _ => false,
            }
    }

    pub fn focusable(&self, id: usize) -> bool {
        RECIPES.get(id).is_some_and(|r| {
            let possible = r
                .iter()
                .filter(|&&k| self.inventory.level(k) > 0 || !self.inventory.is_banished(k))
                .count();
            possible >= 2 && r.iter().any(|&k| self.advances(id, k))
        })
    }

    pub fn fusion_focus(&self) -> i32 {
        self.fusion
            .focus
            .filter(|&id| self.focusable(id))
            .map_or(-1, |id| id as i32)
    }

    pub fn focus_fusion(&mut self, id: i32) {
        // The lobby may steer the very first hand. Once play begins, only a
        // regular draft can change the pin, and the current hand stays intact.
        if (self.time == 0.0 || self.leveling_up) && !self.bonus_hand() {
            self.fusion.focus = (id >= 0 && self.focusable(id as usize)).then_some(id as usize);
        }
    }

    pub(super) fn roll_draft(&mut self) {
        self.level_choices = self
            .inventory
            .roll_choices_with_overclock(&mut self.rng, self.endless_mode);
        let pin = self.fusion_focus();
        let mut options = Vec::with_capacity(12);
        for (id, recipe) in RECIPES.iter().enumerate() {
            if pin >= 0 && id != pin as usize {
                continue;
            }
            if pin < 0 {
                // Auto leads with a new weapon or a missing third shard.
                let owned = recipe
                    .iter()
                    .filter(|&&k| self.inventory.level(k) > 0)
                    .count();
                if owned != 1 && owned != 2 {
                    continue;
                }
            }
            options.extend(recipe.iter().copied().filter(|&k| self.advances(id, k)));
        }
        if options.is_empty()
            || self
                .level_choices
                .iter()
                .any(|offer| matches!(offer, Some(UpgradeOffer::Shard(k)) if options.contains(k)))
        {
            return;
        }

        // Keep the existing evolution and overclock slots. The remaining
        // choices follow the original Luck weights and rarity distribution.
        let count = self
            .level_choices
            .iter()
            .filter(|o| matches!(o, Some(UpgradeOffer::Shard(_))))
            .count();
        if count > 0 {
            let n = self.rng.next_u32() as usize % count;
            let kind = options[self.rng.next_u32() as usize % options.len()];
            if let Some(slot) = self
                .level_choices
                .iter_mut()
                .filter(|o| matches!(o, Some(UpgradeOffer::Shard(_))))
                .nth(n)
            {
                *slot = Some(UpgradeOffer::Shard(kind));
            }
        }
    }
}
