use super::*;

const DT: f32 = 1.0 / 60.0;

fn rush() -> Game {
    let mut g = Game::new(1280.0, 720.0, 42);
    g.set_prism_core(1);
    g.enable_rush();
    g
}

fn open_route(g: &mut Game) {
    g.time = RIFT_DELAY;
    g.update(DT);
    assert_eq!(g.rift_step(), 0);
    assert_ne!(g.audio_event_bits() & AUDIO_RIFT_OPEN, 0);
    assert!((g.rift_time_left() - (RIFT_WINDOW - DT)).abs() < 0.001);
}

fn arrive(g: &mut Game, node: usize) {
    g.player.pos = g.rush.as_ref().unwrap().nodes[node];
    g.update(DT);
}

#[test]
fn route_discharge_clears_the_independent_swarm_once() {
    let mut g = rush();
    g.set_swarm_active(true);
    open_route(&mut g);
    let discharge = |g: &Game| g.swarm_attacks().iter().filter(|a| a[4] == 1000.0 && a[5] == f32::MAX).count();
    for step in 0..3 {
        arrive(&mut g, step);
        assert_eq!(discharge(&g), usize::from(step == 2));
    }
    g.update(DT);
    assert_eq!(discharge(&g), 0);
}

#[test]
fn routes_are_ordered_reward_one_discharge_and_refund_dash() {
    let mut g = rush();
    open_route(&mut g);
    arrive(&mut g, 2);
    assert_eq!(g.rift_step(), 0, "skipping a gate should not count");
    for step in 0..2 {
        g.player.dash_cooldown = 1.0;
        arrive(&mut g, step);
        assert_eq!(g.rift_step(), step as i32 + 1);
        assert_eq!(g.dash_cooldown_pct(), 0.0);
        assert_ne!(g.audio_event_bits() & AUDIO_RIFT_TOUCH, 0);
        assert_eq!(g.rush_links(), 0);
    }
    g.spawn_enemy_near_pos(EnemyKind::Brute, g.player.pos);
    g.projectiles.push(Projectile {
        pos: g.player.pos,
        vel: Vec2::X,
        life: 0.0,
        damage: 30.0,
        radius: 5.0,
    });
    let kills = g.kills_total();
    arrive(&mut g, 2);
    assert_eq!(g.rift_step(), -1);
    assert_eq!(g.rush_links(), 1);
    assert_eq!(g.score(), RIFT_BONUS + g.kills_total());
    assert!(g.kills_total() > kills);
    assert!(g.projectiles.is_empty());
    assert!(g.surge_tier() >= 2);
    assert!(g.gems.len() >= 6);
    assert_ne!(g.audio_event_bits() & AUDIO_RIFT_BURST, 0);
    g.update(DT);
    assert_eq!(g.rush_links(), 1);
    assert_eq!(g.audio_event_bits() & AUDIO_RIFT_BURST, 0);
}

#[test]
fn unfinished_routes_expire_and_pause_with_drafts() {
    let mut g = rush();
    open_route(&mut g);
    arrive(&mut g, 0);
    let remaining = g.rift_time_left();
    g.xp = g.xp_needed();
    g.check_for_level_up();
    assert!(g.is_leveling_up());
    g.update(2.0);
    assert_eq!(g.rift_time_left(), remaining);
    g.select_shard(0);
    g.time = RIFT_DELAY + RIFT_WINDOW;
    g.update(DT);
    assert_eq!(g.rift_step(), -1);
    assert_eq!(g.rift_time_left(), 0.0);
    assert_ne!(g.audio_event_bits() & AUDIO_RIFT_EXPIRE, 0);
    for wave in 1..15 {
        g.time = wave as f32 * RUSH_WAVE + RIFT_DELAY;
        g.update(DT);
        assert_eq!(g.wave(), wave);
        assert_eq!(g.rift_step(), 0);
        assert_eq!(g.rush_links(), 0);
        assert_eq!(g.audio_event_bits() & AUDIO_RIFT_OPEN, AUDIO_RIFT_OPEN);
        assert!(!g.obelisk_active());
    }
}

#[test]
fn nodes_fit_the_viewport_and_can_be_crossed_in_one_dash() {
    for (w, h) in [(320.0, 568.0), (844.0, 390.0), (1920.0, 1080.0)] {
        for lat in [0.0, std::f32::consts::FRAC_PI_2 - 0.015] {
            let mut g = rush();
            g.resize(w, h);
            g.player.pos = Vec2::new(std::f32::consts::PI - 0.01, lat) * GLOBE_RADIUS;
            open_route(&mut g);
            for i in 0..3 {
                let p = g.rift_screen_pos(i);
                assert!(p.x > g.rift_radius() && p.x < w - g.rift_radius());
                assert!(p.y > g.rift_radius() && p.y < h - g.rift_radius());
            }
            let offset = g.rift_screen_pos(0) - g.screen_size * 0.5;
            let predicted = g.player_frame.endpoint(unproject_globe_offset(offset));
            assert!(globe_distance(predicted, g.rush.as_ref().unwrap().nodes[0]) < 0.05);
            // Neither endpoint is within the hit radius. The swept segment is.
            let from = g.player.pos;
            g.move_player_frame(unproject_globe_offset(offset) + offset.normalize() * 60.0);
            g.update_rifts(from);
            assert_eq!(g.rift_step(), 1);
        }
    }
}

#[test]
fn each_boss_gets_one_window_and_void_cannot_end_the_run_early() {
    let mut g = rush();
    for (t, kind) in [(30.0, 0), (90.0, 1), (150.0, 2)] {
        g.time = t - 0.1;
        g.update(DT);
        assert!(!g.boss_active());
        g.time = t;
        g.update(DT);
        assert_eq!(g.boss_kind_index(), kind);
        if kind == 2 {
            g.start_boss_death();
            g.finish_boss_death();
            assert!(!g.is_dead());
            assert!(g.relic_chest_active());
            assert_eq!(g.boss_kills_count(), 1);
            g.select_shard(0);
            g.update(DT);
            assert!(!g.boss_active());
        } else {
            g.time = t + 30.0;
            g.update(DT);
            assert!(!g.boss_active());
            assert_eq!(g.boss_kills_count(), 0);
        }
    }
}

#[test]
fn survive_three_minutes_and_retry_without_leaking_into_classic() {
    let mut g = rush();
    open_route(&mut g);
    g.time = RUSH_LENGTH - DT * 0.5;
    g.update(DT);
    assert!(g.is_victory());
    assert_eq!(g.time, RUSH_LENGTH);
    assert_eq!(g.score(), g.compute_score() + 500);
    g.continue_endless();
    assert!(!g.is_endless());
    assert!(g.is_dead());
    g.restart();
    assert!(g.is_rush());
    assert!(!g.is_dead());
    assert_eq!(g.prism_core(), 1);
    assert_eq!(g.rush_links(), 0);
    assert_eq!(g.rift_step(), -1);
    assert_eq!(g.score(), 0);
    assert_eq!(g.time, 0.0);

    let mut classic = Game::new(1280.0, 720.0, g.seed());
    assert!(!classic.is_rush());
    assert!(g.spawn_rate_for_wave() < classic.spawn_rate_for_wave());
    assert!(g.xp_needed() < classic.xp_needed());
    classic.time = RUSH_LENGTH;
    classic.enable_rush(); // only valid before the first tick
    classic.update(DT);
    assert!(!classic.is_dead());
    assert!(!classic.is_rush());
    assert_eq!(classic.rift_step(), -1);
    assert_eq!(classic.boss_kind_index(), 3);
}

#[test]
fn dying_on_the_last_frame_is_not_a_rush_win() {
    let mut g = rush();
    g.time = RUSH_LENGTH - DT * 0.5;
    g.player.hp = 0.0;
    g.update(DT);
    assert!(g.is_dead());
    assert!(!g.is_victory());
    assert_eq!(g.score(), g.compute_score());
}
