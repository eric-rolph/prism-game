use super::*;

#[test]
fn squad_projection_culls_behind_camera_and_keeps_the_rim() {
    let frame = GlobeFrame::from_pos(Vec2::new(1.22, 1.55) * GLOBE_RADIUS);
    let half = Vec2::new(360., 200.);
    assert!(project(frame, -frame.normal, half, 10.).is_none());
    let expected = Vec2::new(369., 0.);
    let target = frame.endpoint(Vec2::new(
        (expected.x / GLOBE_RADIUS).asin() * GLOBE_RADIUS,
        0.,
    ));
    assert!(
        project(frame, globe_normal(target), half, 12.)
            .unwrap()
            .distance(expected)
            < 0.01
    );
    assert!(project(
        frame,
        globe_normal(frame.endpoint(Vec2::new(0., 310.))),
        half,
        12.
    )
    .is_none());
}

#[test]
fn debris_is_bounded_ages_in_simulation_time_and_resets() {
    let mut g = Game::new(1280., 720., 19);
    g.enable_rush();
    g.time = 180.;
    for _ in 0..600 {
        g.fleet.burst(g.player.pos, 12., [1., 0.68, 0.22], g.time);
    }
    g.build_draw_buffers();
    assert_eq!(g.squad_width(), 160);
    assert_eq!(g.squad_data().len(), DEBRIS_LIMIT);
    assert!(g.squad_data().iter().all(|r| r[3] < 0. && r[6] == 3.));
    g.time += 0.4;
    g.build_draw_buffers();
    assert!(g.squad_data().is_empty());
    g.restart();
    g.build_draw_buffers();
    assert_eq!(g.squad_width(), 1);
}

#[test]
fn a_late_chain_clear_does_not_retrigger_slow_motion() {
    let mut g = Game::new(1280., 720., 19);
    g.enable_rush();
    g.time = 131.;
    g.wave = 10;
    for _ in 0..3 {
        for i in 0..30 {
            g.spawn_enemy_near_pos(EnemyKind::Drone, Vec2::new(i as f32 * 8., 225.));
            let e = g.enemies.last_mut().unwrap();
            e.state = EnemyState::Formation { bank: 0 };
            e.hp = 0.;
            e.no_xp = true;
        }
        g.update(1. / 60.);
        assert_eq!(g.hit_stop_pulse(), 0.);
        assert!(g.shake_amount < 4.);
    }
    assert!(g.kills_total >= 90);
}

#[test]
fn victory_needs_a_surviving_pilot_on_the_last_frame() {
    let mut g = Game::new(1280., 720., 19);
    g.time = SESSION_LENGTH;
    g.dead = true;
    g.void_cleared = true;
    g.player.hp = 0.;
    assert!(!g.is_victory());
    g.player.hp = 1.;
    assert!(g.is_victory());
    g.continue_endless();
    assert!(!g.is_victory());
    assert_eq!(g.pressure(), 1.);
}

// Reproducible CPU load, independent of spawn timings. For GPU timings use web/bench/.
// cargo test --release crowded_arena -- --ignored --nocapture
#[test]
#[ignore = "timing harness for the dense combat path"]
fn crowded_arena() {
    use std::time::Instant;
    let mut g = Game::new(1440., 810., 753);
    g.enable_rush();
    g.time = 141.;
    g.rank = 38;
    g.player.iframe_timer = 100.;
    for kind in [
        ShardKind::Arc,
        ShardKind::Frost,
        ShardKind::Echo,
        ShardKind::Halo,
        ShardKind::PhaseStep,
        ShardKind::Mirror,
        ShardKind::Lens,
        ShardKind::Split,
        ShardKind::Chromatic,
        ShardKind::Cascade,
        ShardKind::Magnet,
        ShardKind::Interference,
        ShardKind::Diffract,
    ] {
        for _ in 0..3 {
            g.inventory.upgrade(kind);
        }
    }
    for i in 0..2048 {
        let offset = Vec2::new((i % 64) as f32 - 31.5, (i / 64) as f32 - 15.5) * 20.;
        let pos = g.player_frame.endpoint(offset);
        g.spawn_enemy_near_pos(EnemyKind::Drone, pos);
        let e = g.enemies.last_mut().unwrap();
        e.state = EnemyState::Formation { bank: 0 };
        e.speed = 65.;
        e.charge_dir = -offset.normalize_or_zero() * e.speed;
        e.hp = 1e8;
        e.spawn_hp = e.hp;
    }
    let mut draw = Vec::new();
    let mut tick = Vec::new();
    for i in 0..210 {
        let start = Instant::now();
        g.update(1.0 / 60.);
        let sim = start.elapsed().as_micros();
        let start = Instant::now();
        g.build_draw_buffers();
        if i >= 30 {
            draw.push(start.elapsed().as_micros());
            tick.push(sim);
        }
    }
    assert!(g.time > 144.);
    for (name, mut samples) in [("draw packing", draw), ("full update", tick)] {
        samples.sort_unstable();
        println!(
            "{name} 2048 squads, microseconds p50/p95/max = {}/{}/{}",
            samples[90], samples[171], samples[179]
        );
    }
}
