use super::*;

const DT: f32 = 1.0 / 60.0;

fn game() -> Game {
    let mut g = Game::new(1440.0, 810.0, 31);
    g.spawn_timer = 10.0;
    g.set_swarm_active(true);
    g
}

#[test]
fn concentrated_fans_keep_ordinary_runs_intact_and_reserve_room_for_fusions() {
    fn fire(enabled: bool, late: bool) -> Game {
        let mut g = game();
        g.set_swarm_active(enabled);
        g.gpu_swarm.begin_tick(late);
        g.crystals.clear();
        for kind in [
            ShardKind::Mirror,
            ShardKind::Split,
            ShardKind::Chromatic,
            ShardKind::Refract,
            ShardKind::Echo,
        ] {
            g.inventory.levels[kind.as_index()] = 6;
        }
        let target = g.player.pos + Vec2::X * 200.0;
        assert!(g.fire_primary_inner(true, false, Some(target), None));
        g
    }
    let early = fire(true, false);
    let fallback = fire(false, true);
    let mut late = fire(true, true);
    assert_eq!(early.beams.len(), fallback.beams.len());
    assert!(early.beams.len() > 1_000);
    assert!(fallback.swarm_attacks().is_empty());
    assert_eq!(late.inventory.level(ShardKind::Refract), 6);
    assert_eq!(late.pending_echoes.len(), 6);
    assert_eq!(late.beams.len(), 48);
    assert!(late.beams[0].thickness > early.beams[0].thickness);
    for _ in 0..6 {
        assert!(late.fire_primary_inner(false, true, Some(Vec2::X * 200.0), None));
    }
    assert_eq!(late.beams.len(), 48 + 6 * 24);
    assert_eq!(late.swarm_attacks().len(), LATE_RAY_LIMIT);
    late.gpu_swarm.well(Vec2::ZERO, 240.0);
    assert_eq!(late.swarm_attacks().last().unwrap()[7], 3.0);
    for _ in 0..LATE_ATTACK_LIMIT {
        late.gpu_swarm.blast(Vec2::ZERO, 200.0, 20.0);
    }
    assert_eq!(late.swarm_attacks().len(), LATE_ATTACK_LIMIT);
}

#[test]
fn globe_shift_and_attacks_use_the_same_frame_across_the_seam() {
    let mut g = game();
    let start = Vec2::X * (std::f32::consts::PI * GLOBE_RADIUS - 4.0);
    let previous = GlobeFrame::from_pos(start);
    let target = previous.endpoint(Vec2::X * 120.0);
    g.gpu_swarm.cut(start, target, 13.0, 77.0);
    let mut current = previous;
    current.move_by(Vec2::X * 20.0);
    g.gpu_swarm.finish_tick(previous, current);
    assert!(g.swarm_shift().distance(Vec2::X * 20.0) < 0.001);
    let [x0, y0, x1, y1, radius, damage, inner, kind] = g.swarm_attacks()[0];
    assert!(Vec2::new(x0, y0).distance(Vec2::X * -20.0) < 0.001);
    assert!(Vec2::new(x1, y1).distance(Vec2::X * 100.0) < 0.001);
    assert_eq!([radius, damage, inner, kind], [13.0, 77.0, 0.0, 0.0]);
}

#[test]
fn auto_fire_uses_a_recent_swarm_target_and_visual_tails_never_hit_twice() {
    let mut g = game();
    assert!(!g.fire_primary());
    g.swarm_target(120.0, 0.0);
    g.update(DT);
    assert!(g.swarm_attacks().iter().any(|a| a[2] > 90.0 && a[5] > 0.0));
    g.update(DT);
    assert!(!g.beams.is_empty());
    assert!(g.swarm_attacks().is_empty());
    g.time += 0.5;
    assert!(!g.fire_primary());
}

#[test]
fn every_fusion_and_branch_works_with_only_a_swarm_target() {
    for id in 0..4 {
        for branch in 0..=2 {
            let mut g = game();
            for slot in 0..3 {
                let shard = g.fusion_ingredient(id, slot);
                g.inventory.levels[shard as usize] = 3;
            }
            g.loot.branches[id as usize] = branch;
            g.swarm_target(150.0, 0.0);
            g.update_fusions(DT);
            let attacks = g.swarm_attacks();
            assert!(!attacks.is_empty(), "weapon {id} branch {branch}");
            assert!(attacks
                .iter()
                .all(|a| a[4] > 0.0 && a.iter().all(|f| f.is_finite())));
            if id == 3 && branch == 2 {
                assert_eq!(attacks.len(), 1);
                assert_eq!(attacks[0][7], 4.0);
            }
            if id == 3 && branch < 2 {
                assert!(attacks.iter().any(|a| a[7] == 3.0));
                for _ in 0..72 {
                    g.time += DT;
                    g.update_fusions(DT);
                }
                assert!(g.swarm_attacks().iter().any(|a| a[7] == 1.0 && a[5] > 0.0));
            } else {
                assert!(attacks.iter().any(|a| a[5] > 0.0));
            }
        }
    }
}

#[test]
fn swarm_kills_remain_exact_past_four_billion_across_the_web_bridge() {
    let mut g = crate::Game { inner: game() };
    for _ in 0..430 {
        g.swarm_feedback(10_000_000, 0, 10_000_000);
    }
    g.swarm_feedback(1, 0, 10_000_000);
    assert_eq!(g.inner.swarm_kills(), 4_300_000_001);
    assert_eq!(g.swarm_kills(), 4_300_000_001.0_f64);
}

#[test]
fn xp_is_density_normalized_and_rate_limited_without_tactical_credit() {
    for active in [100_000, 400_000, 2_000_000, 10_000_000, 20_000_000] {
        let mut g = game();
        g.rank = 10;
        g.gpu_swarm.take_xp(2.0);
        let score = g.compute_score();
        g.swarm_feedback(active / 4, 0, active);
        g.update(DT);
        assert_eq!(g.swarm_kills(), u64::from(active / 4));
        assert_eq!(g.kills_total(), 0);
        assert_eq!(g.compute_score(), score);
        assert_eq!(g.xp(), 4);
        assert_eq!(g.gems_collected(), 0);
        g.swarm_feedback(active * 100, 0, active);
        g.update(DT);
        assert_eq!(g.xp(), 7);
        g.xp = g.xp_needed() - 1;
        g.gpu_swarm.take_xp(1.0);
        g.swarm_feedback(active, 0, active);
        g.update(DT);
        assert_eq!(g.rank(), 11);
        assert!(g.is_leveling_up());
    }
}

#[test]
fn breaches_use_shields_cooldowns_invulnerability_and_fatal_damage() {
    let mut g = game();
    let hp = g.hp();
    g.player.barrier_hp = 10.0;
    g.swarm_feedback(0, 4000, 100_000);
    g.update(DT);
    assert!(g.player.barrier_hp < 9.0 && g.hp() == hp);
    let shield = g.player.barrier_hp;
    g.player.iframe_timer = 0.0;
    g.swarm_feedback(0, 1, 100_000);
    g.update(DT);
    assert_eq!(g.player.barrier_hp, shield);
    g.time += 4.0;
    g.player.iframe_timer = 0.1;
    g.swarm_feedback(0, 1000, 100_000);
    g.update(DT);
    assert_eq!(g.player.barrier_hp, shield);
    g.player.iframe_timer = 0.0;
    g.player.barrier_hp = 0.0;
    g.player.hp = 1.0;
    g.swarm_feedback(0, 1, 100_000);
    g.update(DT);
    assert!(g.is_dead());
    assert_eq!(g.death_cause(), DamageSource::EnemyContact as i32);
    g.swarm_feedback(1, 0, 100_000);
    assert_eq!(g.swarm_kills(), 0);
}

#[test]
fn pauses_fallback_and_restart_cannot_replay_gpu_work() {
    let mut g = game();
    g.swarm_feedback(13, 0, 100);
    g.gpu_swarm.blast(Vec2::ZERO, 35.0, 20.0);
    g.leveling_up = true;
    g.update(DT);
    g.swarm_feedback(5, 10, 100);
    assert!(g.swarm_attacks().is_empty());
    assert_eq!(g.swarm_kills(), 13);
    g.leveling_up = false;
    g.swarm_target(0.0, 150.0);
    g.swarm_feedback(0, 1, 100);
    g.set_swarm_active(false);
    g.update(DT);
    assert!(g.swarm_attacks().is_empty());
    assert_eq!(g.hp(), g.max_hp());
    assert!(g.gpu_swarm.target(g.time).is_none());
    g.swarm_feedback(100, 0, 100);
    assert_eq!(g.swarm_kills(), 13);
    g.restart();
    assert_eq!(g.swarm_kills(), 0);
    assert!(!g.gpu_swarm.enabled);
}
