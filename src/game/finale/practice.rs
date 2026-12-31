//! Unranked jumps into the actual Endless timeline. No special rules persist
//! once play starts. The caller keeps these sessions off the leaderboard.
use super::*;
use crate::shards::MAX_SHARD_LEVEL;
use loot::Artifact::*;

impl Game {
    pub fn start_gauntlet_practice(&mut self, star_eater: bool) {
        if self.time != 0.0 || self.rank != 0 || self.is_rush() || self.is_blitz() || self.dead || self.endless_mode {
            return;
        }
        self.endless_mode = true;
        self.time = if star_eater { END - 60.0 } else { START };
        self.wave = if star_eater { 53 } else { 46 };
        self.endless_boss_cycle = if star_eater { 5 } else { 3 };
        self.rank = if star_eater { 79 } else { 72 };
        self.peak_rank = self.rank;
        self.record_rank_timeline();

        // Skip the six earlier spawns without crediting kills or chests.
        // Let the first regular update emit the gauntlet arrival cue.
        self.lattice_spawned = true;
        self.sentinel_spawned = true;
        self.sovereign_spawned = true;
        self.hydra_spawned = true;
        self.eclipse_spawned = true;
        self.void_prism_spawned = true;

        // A Loaded Dice run with four ascensions and five vault picks.
        self.inventory.levels.fill(MAX_SHARD_LEVEL);
        self.inventory.evolutions.fill(true);
        self.loot.branches = [2; 4];
        for relic in [
            GraveBloom,
            Doppelganger,
            HarvestMoon,
            StolenHour,
            LoadedDice,
        ] {
            self.accept_artifact(relic as u8);
        }
        self.rebuild_halos();
        self.player.barrier_max =
            BARRIER_HP_PER_LEVEL * self.inventory.level(ShardKind::Barrier) as f32;
        self.player.barrier_hp = self.player.barrier_max;
        self.overclock_count = 2; // Two Hull Ascension stacks.
        self.player.max_hp = PLAYER_MAX_HP
            + PRISM_HEART_HP_PER_LEVEL * self.inventory.level(ShardKind::PrismHeart) as f32
            + 30.0 * self.overclock_count as f32;
        self.player.hp = self.player.max_hp;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gauntlet_practice_starts_the_requested_fight_without_prior_rewards() {
        for (star, time, wave, slot) in [(false, START, 46, 1), (true, END - 60.0, 53, 5)] {
            let mut g = Game::new(1280.0, 720.0, 77);
            g.set_prism_core(1);
            g.start_gauntlet_practice(star);
            assert_eq!((g.time, g.wave()), (time, wave));
            assert!(g.is_endless());
            assert_eq!(g.hp(), 250.0);
            assert!(g.player.barrier_hp > 0.0 && !g.halos.is_empty());
            assert_eq!(g.artifact_bits().count_ones(), 5);
            assert_eq!(g.active_evolution_bits().count_ones(), 5);
            for id in 0..4 {
                assert_eq!((g.fusion_tier(id), g.ascension(id)), (3, 2));
            }
            assert_eq!((g.score(), g.kills_total, g.boss_kills_count()), (0, 0, 0));
            g.start_gauntlet_practice(!star);
            g.update(1.0 / 60.0);
            assert_eq!(g.finale_boss(), slot);
            assert_ne!(g.audio_event_bits & AUDIO_BOSS_SPAWN, 0);
            assert_eq!((g.finale_kills(), g.pending_relic_chests), (0, 0));
            assert!(!g.is_leveling_up());
        }
    }

    #[test]
    fn gauntlet_practice_leaves_rush_and_live_games_alone() {
        for rush in [false, true] {
            let mut g = Game::new(390.0, 844.0, 8);
            if rush {
                g.enable_rush();
            } else {
                g.update(1.0 / 60.0);
            }
            let time = g.time;
            g.start_gauntlet_practice(true);
            assert_eq!(g.is_rush(), rush);
            assert_eq!(g.time, time);
            assert!(!g.is_endless());
            assert_eq!((g.rank(), g.total_shard_levels()), (0, 0));
        }
    }
}
