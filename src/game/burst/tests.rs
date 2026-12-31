use super::*;

const DT: f32 = 1.0 / 60.0;

fn game(core: u8) -> Game {
    let mut g = Game::new(1280.0, 720.0, 37);
    g.set_prism_core(core);
    g.set_swarm_active(true);
    g
}

fn shot(g: &mut Game, offset: Vec2) {
    g.projectiles.push(Projectile {
        pos: g.player_frame.endpoint(offset),
        vel: Vec2::ZERO,
        radius: 4.0,
        damage: 20.0,
        life: 0.0,
    });
}

#[test]
fn every_power_hits_tactical_and_gpu_targets_and_only_spends_once() {
    for core in 0..4 {
        let mut g = game(core);
        let pos = g.player_frame.endpoint(Vec2::splat(80.0));
        g.spawn_enemy_near_pos(EnemyKind::Brute, pos);
        g.enemies[0].hp = 100_000.0;
        g.set_burst_input(true);
        g.update_burst();
        assert!(g.enemies[0].hp < 100_000.0, "core {core}");
        assert!(!g.swarm_attacks().is_empty());
        assert_eq!(g.burst_cooldown(), COOLDOWN);
        assert_eq!(g.audio_event_bits() & AUDIO_BURST, AUDIO_BURST);
        g.draw_burst();
        assert!(!g.circle_buf.is_empty() || !g.beam_buf.is_empty());
        for n in 1..=600 {
            g.time = DT * n as f32;
            g.set_burst_input(true);
            g.update_burst();
        }
        assert_eq!(g.burst_casts(), 1);
        assert_eq!(g.burst_active(), 0.0);
        assert_eq!(g.swarm_attacks().len(), [3, 2, 3, 9][core as usize]);
        g.time = COOLDOWN;
        g.update_burst();
        assert_eq!(g.burst_casts(), 1, "a cooldown press cannot queue");
        g.set_burst_input(true);
        g.update_burst();
        assert_eq!(g.burst_casts(), 2);
        g.restart();
        assert_eq!(g.burst_casts(), 0);
        assert_eq!(g.burst_cooldown(), 0.0);
    }
}

#[test]
fn rail_retargets_and_pierces_both_targets_across_seam() {
    let mut g = game(0);
    g.player.pos = Vec2::new(std::f32::consts::PI - 0.01, 0.0) * GLOBE_RADIUS;
    g.sync_player_frame_from_pos();
    for v in [Vec2::X * 100.0, Vec2::X * 380.0, Vec2::Y * 170.0] {
        g.spawn_enemy_near_pos(EnemyKind::Drone, g.player_frame.endpoint(v));
    }
    g.set_burst_input(true);
    g.update_burst();
    assert!(g.enemies[0].hp <= 0.0 && g.enemies[1].hp <= 0.0);
    assert!(g.enemies[2].hp > 0.0);
    g.time = 0.41;
    g.update_burst();
    assert!(g.enemies[2].hp <= 0.0);
}

#[test]
fn nova_follows_pilot_but_storm_stays_at_cast_point() {
    for core in [2, 3] {
        let mut g = game(core);
        shot(&mut g, Vec2::X * 80.0);
        shot(&mut g, Vec2::X * 505.0);
        g.set_burst_input(true);
        g.update_burst();
        assert_eq!(g.projectiles.len(), if core == 2 { 1 } else { 2 });
        g.move_player_frame(Vec2::X * 510.0);
        g.time = 0.61;
        g.update_burst();
        assert_eq!(g.projectiles.len(), if core == 2 { 0 } else { 2 });
        let second = g.swarm_attacks()[1];
        assert!((second[0] - if core == 2 { 510.0 } else { 0.0 }).abs() < 0.1);
    }
}

#[test]
fn blade_dance_resets_dash_then_caps_the_new_cooldown() {
    let mut g = game(1);
    g.player.dash_cooldown = 2.0;
    g.set_burst_input(true);
    g.set_dash_input(true);
    g.update(DT);
    assert_eq!(g.player.dash_cooldown, DASH_INTERVAL);
    assert_eq!(g.swarm_attacks().iter().filter(|a| a[4] == 25.0).count(), 2);
    for _ in 0..36 {
        g.update(DT);
    }
    g.set_dash_input(true);
    g.update(DT);
    assert_eq!(g.player.dash_cooldown, DASH_INTERVAL);
    g.time = 4.0;
    g.player.dash_cooldown = 2.0;
    g.dance_dash(Vec2::X);
    assert_eq!(g.player.dash_cooldown, 2.0);
}

#[test]
fn dash_distance_matches_the_meter_and_a_swept_parry_pays_once() {
    for hz in [30, 60, 144] {
        for core in 0..4 {
            let mut g = game(core);
            let start = g.player.pos;
            let distance = g.dash_distance_px();
            g.burst.ready_at = COOLDOWN;
            shot(&mut g, Vec2::X * 35.0);
            shot(&mut g, Vec2::X * (distance + 14.0));
            shot(&mut g, Vec2::Y * 65.0);
            g.set_input(1.0, 0.0);
            g.set_dash_input(true);
            let dt = 1.0 / hz as f32;
            g.update(dt);
            while g.player.dash_timer > 0.0 {
                g.update(dt);
            }
            assert!((globe_distance(start, g.player.pos) - distance).abs() < 0.02);
            assert_eq!(g.parries(), 1);
            assert_eq!(g.burst.ready_at, 6.0);
            assert_eq!(g.projectiles.len(), 1);
            assert_eq!(g.hp(), g.max_hp());
            assert!(g.surge_energy > 0.0);
        }
    }
}

#[test]
fn draft_freezes_power_and_invulnerability_alone_does_not_parry() {
    let mut g = game(3);
    g.set_burst_input(true);
    g.player.iframe_timer = 1.0;
    shot(&mut g, Vec2::X);
    g.update(DT);
    assert_eq!(g.parries(), 0);
    let remaining = (g.burst_cooldown(), g.burst_active());
    g.xp = g.xp_needed();
    g.check_for_level_up();
    g.update(5.0);
    assert_eq!(remaining, (g.burst_cooldown(), g.burst_active()));
}
