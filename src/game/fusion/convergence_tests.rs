use super::*;

const DT: f32 = 1.0 / 60.0;

fn endless(time: f32) -> Game {
    let mut g = Game::new(1366.0, 768.0, 151);
    g.endless_mode = true;
    g.set_swarm_active(true);
    g.time = time;
    g
}

#[test]
fn activates_only_for_endless_with_two_complete_recipes_at_25_minutes() {
    let mut g = endless(START - DT);
    for kind in RECIPES[THUNDER] {
        g.inventory.levels[kind.as_index()] = 3;
    }
    for kind in RECIPES[RAZOR] {
        g.inventory.levels[kind.as_index()] = 1;
    }
    g.update_fusions(DT);
    assert_eq!(g.convergence_id(), -1);
    g.time = START;
    g.endless_mode = false;
    g.update_fusions(DT);
    assert_eq!(g.convergence_id(), -1);
    g.endless_mode = true;
    let slot = RECIPES[RAZOR][2].as_index();
    g.inventory.levels[slot] = 0;
    g.update_fusions(DT);
    assert_eq!(g.convergence_id(), -1);
    assert_eq!(g.convergence_charge(), 0.0);
    g.inventory.levels[slot] = 1;
    g.update_fusions(DT);
    assert_eq!(g.convergence_id(), Combo::ArcSaw as i32);
    assert!(g.convergence_charge() > 0.0);
}

#[test]
fn charge_scales_with_time_haste_and_each_distinct_dash() {
    let mut g = endless(START);
    g.update_convergence(DT, [2; 4], 1.0);
    g.player.dash_timer = 0.23;
    for _ in 0..5 {
        g.update_convergence(DT, [2; 4], 1.0);
    }
    let expected = 0.20 + 6.0 * DT / 4.8;
    assert!((g.convergence_charge() - expected).abs() < 0.0001);
    g.time = 30.0 * 60.0;
    g.player.dash_timer = 0.0;
    g.update_convergence(DT, [2; 4], 2.5);
    g.player.dash_timer = 0.23;
    g.update_convergence(DT, [2; 4], 2.5);
    assert!((g.convergence_charge() - expected - 0.20 - 5.0 * DT / 1.95).abs() < 0.0001);
}

#[test]
fn collapse_interrupts_the_pair_cycle_every_fourth_cast_only_with_all_four_tier_three() {
    let mut g = endless(FINALE - DT);
    g.update_convergence(DT, [3; 4], 1.0);
    assert_eq!(g.convergence_id(), 0);
    g.time = FINALE;
    g.update_convergence(DT, [3, 3, 3, 2], 1.0);
    assert_eq!(g.convergence_id(), 0);
    let mut order = Vec::new();
    for _ in 0..1900 {
        g.time += DT;
        g.gpu_swarm.begin_tick(true);
        g.update_convergence(DT, [3; 4], 1.0);
        if g.convergence_casts() > order.len() as u32 {
            order.push(g.convergence_id());
            assert_eq!(g.convergence_charge(), 1.0);
        }
        if order.len() == 9 {
            break;
        }
    }
    assert_eq!(order, [6, 0, 1, 2, 6, 3, 4, 5, 6]);
}

// Run a full cast over a pole. Count only shapes that deal damage,
// excluding the zero-damage inward force on the GPU.
fn play_cast(tiers: [u8; 4], expected: Combo) -> usize {
    let mut g = endless(FINALE);
    g.player.pos = Vec2::Y * (PI * GLOBE_RADIUS * 0.5 - 38.0);
    g.player_frame = GlobeFrame::from_pos(g.player.pos);
    g.spawn_enemy_near_pos(EnemyKind::Brute, g.player_frame.endpoint(Vec2::Y * 164.0));
    let hp = 100_000_000.0;
    g.enemies.last_mut().unwrap().hp = hp;
    g.fusion.attacks.convergence.charge = 1.0;
    let mut records = 0;
    for _ in 0..64 {
        g.gpu_swarm.begin_tick(true);
        g.update_convergence(DT, tiers, 1.0);
        if g.fusion.attacks.convergence.active.is_none() {
            break;
        }
        assert_eq!(g.convergence_id(), expected as i32);
        g.gpu_swarm.finish_tick(g.player_frame, g.player_frame);
        assert!(g.swarm_attacks().len() <= 13);
        assert!(g.swarm_attacks().iter().flatten().all(|v| v.is_finite()));
        records += g.swarm_attacks().iter().filter(|v| v[5] > 0.0).count();
        g.circle_buf.clear();
        g.beam_buf.clear();
        g.draw_fusions();
        assert!(!g.beams().is_empty() || !g.circles().is_empty());
        assert!(g.beams().len() <= 16);
        assert!(g.circles().len() < 40);
    }
    assert_eq!(g.convergence_casts(), 1);
    assert!(g.enemies[0].hp < hp, "no tactical hits for {expected:?}");
    records
}

#[test]
fn all_six_pairs_deal_tactical_and_gpu_damage_with_a_larger_tier_three_pattern() {
    for (kind, a, b) in PAIRS {
        let mut tiers = [0; 4];
        tiers[a] = 3;
        tiers[b] = 2;
        let base = play_cast(tiers, kind);
        assert!(base > 0);
        tiers[b] = 3;
        assert!(play_cast(tiers, kind) > base);
    }
}

#[test]
fn collapse_fires_nine_eight_ray_volleys_three_nova_quartets_and_a_final_blast() {
    assert_eq!(play_cast([3; 4], Combo::PrismCollapse), 9 * 8 + 3 * 4 + 1);
}

#[test]
fn collapse_respects_the_last_boss_seals_and_damages_the_exposed_core() {
    let mut g = endless(FINALE);
    g.maybe_spawn_endless_boss();
    g.boss.as_mut().unwrap().state_timer = DT;
    g.update_boss(DT);
    assert!(g.boss_core_locked());
    let mut cast = g.aim_convergence(Combo::PrismCollapse, true);
    g.convergence_beat(cast);
    cast.step = cast.beats() - 1;
    g.convergence_beat(cast);
    assert_eq!(g.boss_hp_pct(), 1.0);

    g.player.dash_timer = 0.24;
    g.advance_boss_trial(g.boss_trial_left());
    let before = g.boss_hp_pct();
    g.convergence_beat(cast);
    g.reconcile_boss_trial();
    assert!(g.boss_hp_pct() < before);
    assert!(g.boss_hp_pct() >= 1.0 - 1.0 / g.boss_trial_rounds() as f32 - 1e-5);
}

#[test]
fn eclipse_with_both_tier_three_weapons_limits_live_novas_to_three_waves() {
    let mut g = endless(START);
    for id in [SUN, TIDE] {
        for kind in RECIPES[id] {
            g.inventory.levels[kind.as_index()] = 3;
        }
    }
    g.fusion.attacks.cooldowns = [60.0; 4];
    g.fusion.attacks.convergence.charge = 1.0;
    let mut peak = 0;
    for _ in 0..120 {
        g.time += DT;
        g.update_fusions(DT);
        let count = g
            .fusion
            .attacks
            .impacts
            .iter()
            .filter(|fx| fx.kind == SUN)
            .count();
        peak = peak.max(count);
    }
    assert_eq!(peak, 15);
    assert!(g.fusion.attacks.impacts.is_empty());
}
