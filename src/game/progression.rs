//! XP progression, level-up modal & Relic Chests, shard/evolution/overclock application,
//! halo orbital reconstruction, and run telemetry recording.

use super::*;

pub(super) fn xp_for_rank(rank: u32) -> u32 {
    8 + rank * 5 + (rank * rank * 3) / 2
}

impl Game {
    pub fn inventory_level(&self, kind_idx: u8) -> u8 {
        ShardKind::from_index(kind_idx)
            .map(|k| self.inventory.level(k))
            .unwrap_or(0)
    }
    pub fn active_synergy_bits(&self) -> u32 {
        self.inventory.active_synergy_bits()
    }
    pub fn near_synergy_bits(&self) -> u32 {
        self.inventory.near_synergy_bits()
    }
    pub fn active_evolution_bits(&self) -> u32 {
        self.inventory.active_evolution_bits()
    }
    pub fn level_choice_type(&self, slot: u8) -> i32 {
        if (slot as usize) >= 3 {
            return -1;
        }
        match self.level_choices[slot as usize] {
            Some(UpgradeOffer::Shard(_)) => 0,
            Some(UpgradeOffer::Evolution(_)) => 1,
            Some(UpgradeOffer::Overclock(_)) => 2,
            Some(UpgradeOffer::Ascension(_)) => 3,
            Some(UpgradeOffer::Artifact(_)) => 4,
            None => -1,
        }
    }
    pub fn level_choice(&self, slot: u8) -> i32 {
        if (slot as usize) >= 3 {
            return -1;
        }
        match self.level_choices[slot as usize] {
            Some(UpgradeOffer::Shard(k)) => k as i32,
            Some(UpgradeOffer::Evolution(e)) => e as i32,
            Some(UpgradeOffer::Overclock(o)) => o as i32,
            Some(UpgradeOffer::Ascension(i) | UpgradeOffer::Artifact(i)) => i as i32,
            None => -1,
        }
    }

    fn apply_shard_level(&mut self, kind: ShardKind) {
        if !self.inventory.upgrade(kind) {
            return;
        }
        if kind == ShardKind::Halo {
            self.rebuild_halos();
        }
        if kind == ShardKind::Barrier {
            self.player.barrier_max =
                BARRIER_HP_PER_LEVEL * self.inventory.level(ShardKind::Barrier) as f32;
            self.player.barrier_hp = (self.player.barrier_hp + self.player.barrier_max * 0.5)
                .min(self.player.barrier_max);
        }
        if kind == ShardKind::PrismHeart {
            self.player.max_hp += PRISM_HEART_HP_PER_LEVEL;
            self.player.hp = (self.player.hp + PRISM_HEART_HP_PER_LEVEL).min(self.player.max_hp);
        }
        match kind {
            ShardKind::Arc => self.arc_timer = self.arc_timer.min(0.0),
            ShardKind::Minefield => self.mine_timer = self.mine_timer.min(0.0),
            ShardKind::Lance => self.lance_timer = self.lance_timer.min(0.0),
            _ => {}
        }
    }

    pub fn select_shard(&mut self, slot: u8) {
        if !self.leveling_up || (slot as usize) >= 3 {
            return;
        }
        if let Some(offer) = self.level_choices[slot as usize] {
            let is_relic = self.relic_chest_active;
            self.record_upgrade_pick(offer);
            match offer {
                UpgradeOffer::Shard(kind) => {
                    let tiers = [0,1,2,3].map(|id| self.fusion_tier(id));
                    for _ in 0..self.shard_gain() { self.apply_shard_level(kind); }
                    self.queue_weapon(tiers);
                }
                UpgradeOffer::Ascension(i) => {
                    self.loot.branches[(i / 2) as usize] = 1 + i % 2;
                    self.screen_flash = self.screen_flash.max(0.6);
                }
                UpgradeOffer::Artifact(id) => {
                    self.accept_artifact(id);
                    self.screen_flash = self.screen_flash.max(0.5);
                }
                UpgradeOffer::Evolution(evolution) => {
                    self.inventory.unlock_evolution(evolution);
                    self.spawn_evolution_particles(evolution);
                    self.audio_event_bits |= AUDIO_EVOLUTION;
                    self.screen_flash = self.screen_flash.max(0.75);
                }
                UpgradeOffer::Overclock(oc) => {
                    let stacks = if is_relic { 2 } else { 1 };
                    self.overclock_count += stacks;
                    match oc {
                        OverclockKind::PrismAmplify => self.overclock_dmg_stacks += stacks,
                        OverclockKind::CadenceBoost => self.overclock_cadence_stacks += stacks,
                        OverclockKind::HullAscension => {
                            self.player.max_hp += 30.0 * stacks as f32;
                            self.player.hp = self.player.max_hp;
                        }
                        OverclockKind::HyperPhase => self.overclock_phase_stacks += stacks,
                    }
                    self.audio_event_bits |= AUDIO_EVOLUTION;
                    self.screen_flash = self.screen_flash.max(0.55);
                }
            }
            if is_relic {
                self.player.hp = self.player.max_hp;
                self.reroll_charges += 1;
                self.banish_charges += 1;
                self.relic_chest_active = false;
            }
            self.record_new_synergies();
            self.leveling_up = false;
            self.level_choices = [None; 3];
            // A single on_death or Boss Relic Chest can trigger another modal.
            self.check_for_level_up();
        }
        // If slot was None (empty), do nothing — don't close the modal.
    }

    pub fn banish_level_choice(&mut self, slot: u8) {
        if !self.leveling_up || self.banish_charges == 0 || (slot as usize) >= 3 {
            return;
        }
        if let Some(UpgradeOffer::Shard(kind)) = self.level_choices[slot as usize] {
            if self.inventory.banish(kind) {
                self.banish_charges -= 1;
                // Immediately reroll fresh choices with that shard permanently banished!
                self.roll_draft();
            }
        }
    }

    pub fn skip_level_up(&mut self) {
        if !self.leveling_up {
            return;
        }
        let traded = self.trade_blitz_relic();
        self.trade_weapon();
        self.leveling_up = false;
        self.relic_chest_active = false;
        self.level_choices = [None; 3];
        self.record_skip_pick();
        if !traded {
            let prism_heart = self.inventory.level(ShardKind::PrismHeart) as f32;
            let heal = 6.0 * (1.0 + prism_heart * PRISM_HEART_HEAL_MULT_PER_LEVEL);
            self.player.hp = (self.player.hp + heal).min(self.player.max_hp);
        }
        self.check_for_level_up();
    }

    pub fn reroll_level_up(&mut self) {
        if !self.leveling_up || self.reroll_charges() == 0 {
            return;
        }
        self.reroll_charges -= 1;
        self.reroll_count += 1;
        self.roll_draft();
    }

    fn record_upgrade_pick(&mut self, offer: UpgradeOffer) {
        let (offer_type, offer_index) = match offer {
            UpgradeOffer::Shard(kind) => (UPGRADE_PICK_SHARD, kind as i32),
            UpgradeOffer::Evolution(evolution) => (UPGRADE_PICK_EVOLUTION, evolution as i32),
            UpgradeOffer::Overclock(oc) => (UPGRADE_PICK_OVERCLOCK, oc as i32),
            UpgradeOffer::Ascension(i) => (UPGRADE_PICK_ASCENSION, i as i32),
            UpgradeOffer::Artifact(i) => (UPGRADE_PICK_ARTIFACT, i as i32),
        };
        self.upgrade_pick_order.push(UpgradePick {
            time: self.time,
            offer_type,
            offer_index,
        });
    }

    fn record_skip_pick(&mut self) {
        self.skip_count += 1;
        self.upgrade_pick_order.push(UpgradePick {
            time: self.time,
            offer_type: UPGRADE_PICK_SKIP,
            offer_index: -1,
        });
    }

    fn record_new_synergies(&mut self) {
        let active_bits = self.inventory.active_synergy_bits();
        for i in 0..SYNERGY_COUNT {
            if ((active_bits >> i) & 1) == 1 && self.synergy_times[i] < 0.0 {
                self.synergy_times[i] = self.time;
            }
        }
    }

    pub(super) fn record_rank_timeline(&mut self) {
        let minute = (self.time / 60.0).floor() as usize;
        let bucket = minute.min(RANK_TIMELINE_BUCKETS - 1);
        self.rank_timeline[bucket] = self.rank_timeline[bucket].max(self.rank);
    }

    pub(super) fn check_for_level_up(&mut self) {
        if self.leveling_up {
            return;
        }
        // Resolve the last pick before consuming any other reward or XP.
        if self.open_bonus_hand() { return; }
        // Relic Chests (from Bosses or Prism Obelisks) open before the next rank.
        if self.pending_relic_chests > 0 {
            self.pending_relic_chests -= 1;
            self.roll_draft();
            if self.level_choices.iter().any(|c| c.is_some()) {
                self.relic_chest_active = true;
                self.leveling_up = true;
                self.audio_event_bits |= AUDIO_OBELISK_CAPTURE;
                return;
            }
        }
        while self.xp >= self.xp_needed() {
            let needed = self.xp_needed();
            self.xp -= needed;
            self.rank += 1;
            self.loot.pending_vault = loot::VAULTS.contains(&self.rank);
            self.peak_rank = self.peak_rank.max(self.rank);
            self.record_rank_timeline();
            self.audio_event_bits |= AUDIO_RANK_UP;
            self.screen_flash = self.screen_flash.max(0.55);
            let prism_heart = self.inventory.level(ShardKind::PrismHeart) as f32;
            let heal = (20.0 - self.rank as f32 * 0.6).max(6.0)
                * (1.0 + prism_heart * PRISM_HEART_HEAL_MULT_PER_LEVEL);
            self.player.hp = (self.player.hp + heal).min(self.player.max_hp);
            self.roll_draft();
            if self.level_choices.iter().any(|c| c.is_some()) {
                self.relic_chest_active = false;
                self.leveling_up = true;
                break;
            }
        }
    }

    fn spawn_evolution_particles(&mut self, evolution: EvolutionKind) {
        let color = match evolution {
            EvolutionKind::AfterimageEngine => [1.0, 0.72, 0.36],
            EvolutionKind::Whiteout => [0.72, 0.95, 1.0],
            EvolutionKind::Kaleidoscope => [0.9, 0.5, 1.0],
            EvolutionKind::Singularity => [0.35, 0.25, 1.0],
            EvolutionKind::SolarCrown => [1.0, 0.92, 0.42],
        };
        self.shake_amount += 4.0;
        for _ in 0..32 {
            let a = self.rng.angle();
            self.particles.push(Particle {
                pos: self.player.pos,
                vel: Vec2::new(a.cos(), a.sin()) * self.rng.range(60.0, 220.0),
                life: 0.0,
                max_life: self.rng.range(0.35, 0.9),
                color,
                size: self.rng.range(2.5, 7.0),
            });
        }
    }

    pub(super) fn rebuild_halos(&mut self) {
        let level = self.inventory.level(ShardKind::Halo) as usize;
        self.halos.clear();
        for i in 0..level {
            let even = i % 2 == 0;
            self.halos.push(Halo {
                angle: (i as f32) * std::f32::consts::TAU / level as f32,
                radius: 38.0 + 22.0 * i as f32,
                size: 5.0,
                angular_speed: if even { 1.8 } else { -1.4 },
            });
        }
    }

    pub(super) fn compute_score(&self) -> u32 {
        if self.is_blitz() { return self.blitz_score(); }
        let time_bonus = (self.time / 10.0) as u32;
        self.kills_total + self.rank * 5 + time_bonus + self.boss_kills * 500
            + self.rush_links() * RIFT_BONUS + self.rush_bonus()
            + u32::from(self.void_cleared) * 500
    }
}
