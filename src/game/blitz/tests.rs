use super::*;

const DT: f32 = 1.0 / 60.0;

fn game(core: u8, seed: u32, w: f32, h: f32) -> Game {
    let mut g = Game::new(w, h, seed);
    g.set_prism_core(core);
    g.enable_blitz();
    g
}

#[test]
fn opening_has_a_weapon_and_cannot_stack_modes() {
    for core in 0..4 {
        for pin in -1..4 {
            let mut g = Game::new(800., 600., 42);
            g.set_prism_core(core);
            g.focus_fusion(pin);
            g.enable_blitz();
            let weapon = g.blitz_opening();
            if pin >= 0 {
                assert_eq!(pin, weapon);
            }
            assert!(g.fusion_tier(weapon as u8) > 0);
            let levels = g.inventory.levels;
            g.enable_blitz();
            g.enable_rush();
            g.start_gauntlet_practice(true);
            assert!(!g.is_rush() && !g.is_endless());
            assert_eq!(levels, g.inventory.levels);
            g.update(DT);
            assert_eq!(g.boss_kind_index(), 3);
            assert_eq!(g.blitz_left(), 20.);
            g.focus_fusion((weapon + 1) % 4);
            g.restart();
            assert_eq!(g.fusion_focus(), pin);
            assert_eq!(g.blitz_left(), 20.);
            assert_eq!(g.blitz_opening(), weapon);
        }
    }
}

#[test]
fn refunds_are_capped_and_drafts_and_entrances_cost_nothing() {
    let mut g = game(1, 36, 640., 480.);
    g.update(DT);
    g.blitz_tick(50.);
    g.blitz_parry();
    assert_eq!(g.blitz_left(), 20.);
    g.update_boss(BOSS_TELEGRAPH_TIME);
    g.blitz_tick(4.);
    for _ in 0..5 {
        g.blitz_parry();
    }
    assert_eq!(g.blitz_refunds(), 3);
    assert_eq!(g.blitz_left(), 19.);
    g.leveling_up = true;
    g.update(60.);
    assert_eq!(g.blitz_left(), 19.);
    g.leveling_up = false;
    g.blitz_tick(19.);
    g.update(DT);
    assert!(g.is_dead() && !g.is_victory() && g.hp() > 0.);
    assert_eq!(g.blitz_left(), 0.);
    assert_eq!(g.blitz_split(255), 0.);
}

#[test]
fn death_animation_after_a_buzzer_beater_and_final_victory() {
    let mut g = game(2, 688, 1280., 800.);
    for (i, kind) in [3, 0, 4, 1, 5, 2].into_iter().enumerate() {
        g.blitz_spawn();
        assert_eq!(g.boss_kind_index(), kind);
        g.update_boss(BOSS_TELEGRAPH_TIME);
        let left = g.blitz_left();
        g.blitz_tick(left);
        g.start_boss_death();
        assert!(!g.blitz_expired());
        g.blitz_tick(1.0);
        g.update_boss(BOSS_DEATH_TIME + DT);
        assert_eq!(g.blitz_split(i as u8), left);
        if i < 5 {
            assert_eq!(g.blitz_left(), 5.);
            assert!(g.is_leveling_up());
            while g.is_leveling_up() {
                g.select_shard(0);
            }
        }
    }
    assert!(g.is_dead() && g.is_victory() && !g.is_leveling_up());
    assert_eq!(g.score(), 60000);
    g.continue_endless();
    assert!(!g.is_endless());
}

#[test]
fn only_skipping_a_blitz_relic_buys_time_instead_of_healing() {
    let mut g = game(0, 2026, 1280., 800.);
    g.player.hp = 20.;
    g.pending_relic_chests = 1;
    g.check_for_level_up();
    assert!(g.relic_chest_active());
    g.reroll_level_up();
    assert_eq!(g.blitz_trades(), 0);
    g.skip_level_up();
    g.skip_level_up();
    assert_eq!(g.blitz_left(), 23.);
    assert_eq!(g.blitz_trades(), 1);
    assert_eq!(g.hp(), 20.);
    g.leveling_up = true;
    g.skip_level_up();
    assert_eq!(g.blitz_left(), 23.);
    assert_eq!(g.hp(), 26.);
    g.pending_relic_chests = 1;
    g.check_for_level_up();
    g.select_shard(0);
    assert_eq!(g.hp(), g.player.max_hp);
    assert_eq!(g.blitz_left(), 23.);
}

#[test]
fn every_core_can_clear_six_duels_with_normal_inputs() {
    // Use the same inputs available in the browser. Stay near the boss,
    // time dashes against seals and rotate wings after successful casts.
    let mut best = [0; 4];
    for core in 0..4 {
        for (w, h) in [(1280., 800.), (390., 844.)] {
            let mut g = game(core, 2026 + core as u32, w, h);
            for _ in 0..6500 {
                if g.is_dead() {
                    break;
                }
                if g.is_leveling_up() {
                    g.select_shard(0);
                    continue;
                }
                let dir = g.boss_camera_pos() - g.camera();
                let d = dir.length();
                let slash = core == 1
                    && g.burst_active() > 0.
                    && !g.boss_core_locked()
                    && g.dash_cooldown_pct() == 0.;
                let dash = slash || (g.boss_trial_phase() == 1 && g.boss_trial_left() < 0.09);
                let forward = dir.normalize_or_zero();
                let steer = if slash {
                    forward
                } else if dash {
                    forward.perp()
                } else if d > 165. {
                    forward
                } else if d < 115. {
                    -forward
                } else {
                    forward.perp()
                };
                g.set_input(steer.x, steer.y);
                g.set_dash_input(dash);
                if g.blitz_fighting() && !g.boss_core_locked() && g.burst_cooldown() == 0. {
                    if g.burst_casts() > 0 {
                        g.cycle_wing();
                    }
                    g.set_burst_input(true);
                }
                g.update(1. / 30.);
            }
            println!(
                "core {core} {w} kills {} left {:.2} hp {:.1} rank {} splits {:?} boss {:.2}",
                g.boss_kills,
                g.blitz_left(),
                g.hp(),
                g.rank,
                (0..6).map(|i| g.blitz_split(i)).collect::<Vec<_>>(),
                g.boss_hp_pct()
            );
            if g.is_victory() {
                let combat: f32 = (0..6).map(|i| g.blitz_split(i)).sum();
                assert!((combat + g.blitz_left() - (45. + g.blitz_refunds() as f32)).abs() < 0.02);
                assert!(g.score() >= 60000);
            }
            assert!(g.is_dead());
            best[core as usize] = best[core as usize].max(g.boss_kills);
        }
    }
    assert_eq!(best, [6; 4]);
}
