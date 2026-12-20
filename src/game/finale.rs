//! Five consecutive one-minute duels in Endless. Their clocks run in game
//! time, so pausing, picking an upgrade or opening a chest costs no time.
use super::*;

mod practice;

const START: f32 = 25.0 * 60.0;
const END: f32 = 30.0 * 60.0;

// Star Eater recalls each previous fight before switching to its own pattern.
pub(super) fn form(slot: u8, round: u8) -> u8 {
    if slot == 5 && round <= 4 {
        round
    } else {
        slot
    }
}

#[derive(Default)]
pub(super) struct Finale {
    last_slot: u8,
    active: u8,
    kills: u8,
}

impl Game {
    pub fn finale_boss(&self) -> u8 {
        self.finale.active
    }

    pub fn finale_kills(&self) -> u8 {
        self.finale.kills
    }

    pub(super) fn in_finale_window(&self) -> bool {
        (START..END).contains(&self.time)
    }

    // Same shell indices as the normal Endless rotation, omitting Sentinel.
    pub(super) fn next_finale_encounter(&mut self) -> Option<(u32, f32, f32)> {
        let slot = 1 + ((self.time - START) / 60.0) as u8;
        if slot <= self.finale.last_slot
            || self
                .boss
                .as_ref()
                .is_some_and(|b| b.state == BossState::Dying)
        {
            return None;
        }
        // Retiring a live opponent gives no kill, loot or relic. A boss in
        // its death animation instead gets to finish and pay its rewards.
        self.boss_trial = None;
        self.void_shockwaves.clear();
        self.void_shells.clear();
        self.finale.last_slot = slot;
        self.finale.active = slot;
        // These five fights take the place of two ordinary 150s spawns.
        if slot == 1 || slot == 4 {
            self.endless_boss_cycle += 1;
        }
        self.next_endless_boss_time = END + 60.0;
        let kind = [0, 2, 3, 4, 5][(slot - 1) as usize];
        let hp_scale = 3.0 + 0.75 * slot as f32;
        let distance = (self.screen_size.min_element() * 0.34).clamp(140.0, 310.0);
        Some((kind, hp_scale, distance))
    }

    pub(super) fn record_finale_kill(&mut self) {
        if self.finale.active == 0 {
            return;
        }
        self.finale.kills += 1;
        self.finale.active = 0;
        // The last opponent can be fought into overtime. Leave a breather
        // even if the next point on the ordinary rotation has already passed.
        self.next_endless_boss_time = self.next_endless_boss_time.max(self.time + 30.0);
        self.void_shockwaves.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn endless(width: f32) -> Game {
        let mut g = Game::new(width, 768.0, 381);
        g.endless_mode = true;
        g
    }

    #[test]
    fn finale_retires_live_boss_rewards_a_dying_boss_once_and_allows_overtime() {
        let mut g = endless(1366.0);
        g.time = START - 1.0;
        g.maybe_spawn_endless_boss();
        assert!(g.boss_active());
        assert_eq!(g.finale_boss(), 0);
        g.time = START;
        g.maybe_spawn_endless_boss();
        assert_eq!(g.finale_boss(), 1);
        g.update_boss(BOSS_TELEGRAPH_TIME);
        assert_eq!(g.boss_trial_rounds(), 5);
        g.time += 60.0;
        g.maybe_spawn_endless_boss();
        assert_eq!(g.finale_boss(), 2);
        assert_eq!(g.boss_trial_phase(), 0);
        assert_eq!(g.boss_kills_count(), 0);
        assert_eq!(g.pending_relic_chests, 0);
        g.start_boss_death();
        g.time += 60.0;
        g.maybe_spawn_endless_boss();
        assert_eq!(g.finale_boss(), 2);
        g.update_boss(BOSS_DEATH_TIME);
        assert_eq!(g.finale_kills(), 1);
        g.maybe_spawn_endless_boss();
        assert_eq!(g.finale_boss(), 3);
        g.start_boss_death();
        g.update_boss(BOSS_DEATH_TIME);
        g.maybe_spawn_endless_boss();
        assert!(!g.boss_active());
        assert_eq!(g.finale_kills(), 2);
        g.time = END - 60.0;
        g.maybe_spawn_endless_boss();
        g.time = END + 100.0;
        g.maybe_spawn_endless_boss();
        assert_eq!(g.finale_boss(), 5);
        g.start_boss_death();
        g.update_boss(BOSS_DEATH_TIME);
        g.maybe_spawn_endless_boss();
        assert!(!g.boss_active());
        g.time += 30.0;
        g.maybe_spawn_endless_boss();
        assert!(g.boss_active());
        assert_eq!(g.finale_boss(), 0);
        assert_eq!(g.finale_kills(), 3);
        assert_eq!(g.boss_kills_count(), 3);
    }

    #[test]
    fn finale_every_seal_is_reachable_without_dash_and_resists_overkill() {
        for width in [1366.0, 360.0] {
            let mut g = endless(width);
            for (index, rounds) in [5, 6, 7, 8, 10].into_iter().enumerate() {
                let start = START + index as f32 * 60.0;
                g.time = start;
                g.maybe_spawn_endless_boss();
                g.time += BOSS_TELEGRAPH_TIME;
                g.update_boss(BOSS_TELEGRAPH_TIME);
                assert_eq!(g.boss_trial_rounds(), rounds);
                for round in 1..=rounds {
                    assert_eq!(g.boss_trial_round(), round);
                    assert_eq!(g.boss_trial_phase(), 1);
                    let pos = g.boss.as_ref().unwrap().pos;
                    assert_eq!(g.damage_boss_area(pos, 500.0, 1e9, 1.0), 0);
                    let lock = g.boss_trial_left() - 0.53;
                    g.time += lock;
                    g.advance_boss_trial(lock);
                    assert!(!g.boss_trial_safe());
                    let zone = g.boss_sanctuary(0);
                    let target =
                        zone.center - zone.center.normalize() * ((zone.inner + zone.radius) * 0.5);
                    assert!(target.length() < PLAYER_SPEED * 0.5);
                    g.move_player_frame(target);
                    assert!(g.boss_trial_safe());
                    g.time += 0.54;
                    g.advance_boss_trial(0.54);
                    assert_eq!(g.boss_trial_phase(), 2);
                    g.damage_boss_area(pos, 500.0, 1e9, 1.0);
                    g.reconcile_boss_trial();
                    if round < rounds {
                        assert!(g.boss_hp_pct() > 0.0);
                        assert_eq!(g.boss_trial_phase(), 4);
                        assert_eq!(g.damage_boss_area(pos, 500.0, 1e9, 1.0), 0);
                        let barrage = g.boss_trial_left();
                        g.time += barrage;
                        g.advance_boss_trial(barrage);
                        g.reconcile_boss_trial();
                    } else {
                        assert_eq!(g.boss_hp_pct(), 0.0);
                        g.start_boss_death();
                        g.time += BOSS_DEATH_TIME;
                        g.update_boss(BOSS_DEATH_TIME);
                    }
                }
                assert_eq!(g.finale_kills(), index as u8 + 1);
                if index < 4 {
                    assert!((30.0..55.0).contains(&(g.time - start)));
                } else {
                    assert!((58.0..62.0).contains(&(g.time - start)));
                }
            }
        }
    }
}
