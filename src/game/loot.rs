//! Permanent choices scoped to a single run. Seeded artifact pools have an
//! independent random stream so combat timing never rerolls a vault.
use super::*;

mod powers;
#[cfg(test)]
mod tests;

pub(super) const VAULTS: [u32; 5] = [4, 13, 25, 40, 60];

// Index-locked with the artifact catalogue in web/src/treasures.ts.
#[repr(u8)]
#[derive(Copy, Clone)]
pub(super) enum Artifact {
    BlackGlass,
    Afterburner,
    GraveBloom,
    IceNine,
    RailChoir,
    Doppelganger,
    HarvestMoon,
    StolenHour,
    Phoenix,
    LoadedDice,
    VoidMirror,
    ForbiddenPrism,
}
use Artifact::*;

const RARE: [Artifact; 8] = [
    BlackGlass,
    Afterburner,
    GraveBloom,
    IceNine,
    RailChoir,
    Doppelganger,
    HarvestMoon,
    StolenHour,
];
const MYTHIC: [Artifact; 4] = [Phoenix, LoadedDice, VoidMirror, ForbiddenPrism];

#[derive(Default)]
pub(super) struct Loot {
    pub(super) branches: [u8; 4],
    pub(super) pending_vault: bool,
    pending_weapon: Option<u8>,
    owned: u32,
    seen: u32,
    // A weapon traded for an artifact cannot later be ascended.
    traded: u8,
    phoenix_spent: bool,
    dash_kills: u32,
    afterburner_ready: f32,
    gems: u32,
    salvos: u32,
    frost_timer: f32,
    twin_timer: f32,
    mirror_timer: f32,
    bloom_count: u32,
    blooms: Vec<(Vec2, f32)>,
    flashes: Vec<(Vec2, f32, f32, [f32; 3])>,
}

impl Game {
    pub fn ascension(&self, id: u8) -> u8 {
        self.loot.branches.get(id as usize).copied().unwrap_or(0)
    }

    pub fn artifact_bits(&self) -> u32 {
        self.loot.owned
    }
    pub fn phoenix_spent(&self) -> bool {
        self.loot.phoenix_spent
    }
    pub fn traded_weapons(&self) -> u8 {
        self.loot.traded
    }

    pub(super) fn has_artifact(&self, artifact: Artifact) -> bool {
        self.loot.owned & (1 << artifact as u8) != 0
    }

    pub(super) fn fusion_haste(&self) -> f32 {
        if !self.has_artifact(StolenHour) {
            1.0
        } else if self.deadeye_timer > 0.0 {
            2.5
        } else {
            1.25
        }
    }

    pub fn shard_gain(&self) -> u8 {
        1 + u8::from(self.relic_chest_active) + u8::from(self.has_artifact(LoadedDice))
    }

    pub(super) fn bonus_hand(&self) -> bool {
        matches!(
            self.level_choices[0],
            Some(UpgradeOffer::Ascension(_) | UpgradeOffer::Artifact(_))
        )
    }

    pub(super) fn queue_weapon(&mut self, old: [u8; 4]) {
        self.loot.pending_weapon = (0..4u8).find(|&id| {
            old[id as usize] < 2
                && self.fusion_tier(id) >= 2
                && self.ascension(id) == 0
                && self.loot.traded & (1 << id) == 0
        });
    }

    fn deal_artifact(&mut self, rng: &mut Rng, mythic: bool, hand: u32) -> Option<UpgradeOffer> {
        // Avoid repeats until the pool has been seen once, then allow another
        // look at declined items. Never duplicate a held item or an open card.
        for pool in if mythic {
            [&MYTHIC[..], &RARE[..]]
        } else {
            [&RARE[..], &MYTHIC[..]]
        } {
            for exclude in [self.loot.seen, 0] {
                let mut available = pool
                    .iter()
                    .copied()
                    .filter(|&k| (self.loot.owned | hand | exclude) & (1 << k as u8) == 0);
                let len = available.clone().count();
                if len > 0 {
                    let id = available.nth(rng.next_u32() as usize % len)? as u8;
                    self.loot.seen |= 1 << id;
                    return Some(UpgradeOffer::Artifact(id));
                }
            }
        }
        None
    }

    pub(super) fn open_bonus_hand(&mut self) -> bool {
        let weapon = self.loot.pending_weapon.take();
        if weapon.is_none() && !self.loot.pending_vault {
            return false;
        }
        let salt = weapon.map_or(0x7b19_3300, |id| 0x13b4_a780 + u32::from(id));
        let mut rng = Rng::new(self.seed ^ self.rank.wrapping_mul(0x9e37_79b9) ^ salt);
        if let Some(id) = weapon {
            self.level_choices = [
                Some(UpgradeOffer::Ascension(id * 2)),
                Some(UpgradeOffer::Ascension(id * 2 + 1)),
                self.deal_artifact(&mut rng, false, 0),
            ];
        } else {
            self.loot.pending_vault = false;
            // One in five vaults features a mythic, with a guaranteed shot
            // at rank 25. Ascension trades draw from the ordinary rare pool.
            let special = self.rank == 25 || rng.next_u32() % 5 == 0;
            let mut hand = 0;
            for i in 0..3 {
                let card = self.deal_artifact(&mut rng, special && i == 0, hand);
                if let Some(UpgradeOffer::Artifact(id)) = card {
                    hand |= 1 << id;
                }
                self.level_choices[i] = card;
            }
        }
        self.leveling_up = true;
        self.relic_chest_active = false;
        true
    }

    pub(super) fn trade_weapon(&mut self) {
        if let Some(UpgradeOffer::Ascension(branch)) = self.level_choices[0] {
            self.loot.traded |= 1 << (branch / 2);
        }
    }

    pub(super) fn accept_artifact(&mut self, id: u8) {
        self.trade_weapon();
        self.loot.owned |= 1 << id;
        if id == BlackGlass as u8 {
            self.player.max_hp *= 0.5;
            self.player.hp = self.player.hp.min(self.player.max_hp);
        }
        if id == ForbiddenPrism as u8 {
            for evo in [
                EvolutionKind::AfterimageEngine,
                EvolutionKind::Whiteout,
                EvolutionKind::Kaleidoscope,
            ] {
                self.inventory.unlock_evolution(evo);
            }
        }
        if id == StolenHour as u8 {
            self.overdrive_charge = 1.0;
        }
    }
}
