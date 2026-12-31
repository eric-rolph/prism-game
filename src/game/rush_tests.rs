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

fn charge_star(g: &mut Game) {
    arrive(g, 0);
    arrive(g, 1);
    assert!((g.rift_gold_left() - GOLD_WINDOW).abs() < 0.001);
    let delta = g.rift_screen_pos(3) - g.screen_size * 0.5;
    let start = g.player.pos;
    // Overshoot the star, as a dash can. Neither endpoint is in the circle.
    g.move_player_frame(unproject_globe_offset(delta) + delta.normalize() * 50.0);
    g.player.dash_cooldown = 1.0;
    g.update_rifts(start);
    assert!(g.rift_charged());
    assert_eq!(g.rift_step(), 2);
    assert_eq!(g.dash_cooldown_pct(), 0.0);
    assert_ne!(g.audio_event_bits() & AUDIO_RIFT_STAR, 0);
}

#[test]
fn gold_requires_an_ordered_detour_and_pays_once() {
    let mut g = rush();
    open_route(&mut g);
    g.player.hp = 49.0;
    g.player.pos = g.rush.as_ref().unwrap().star.unwrap();
    g.update(DT);
    assert!(!g.rift_charged());
    charge_star(&mut g);
    assert_eq!(g.rush_bonus(), 0);
    assert_eq!(g.rush_links(), 0);
    arrive(&mut g, 2);
    assert_eq!(g.rush_gold_links(), 1);
    assert_eq!(g.rush_links(), 1);
    assert_eq!(g.rush_bonus(), 250);
    assert_eq!(g.score(), 750 + g.kills_total());
    assert_eq!(g.player.hp, 49.0);
    assert_ne!(g.audio_event_bits() & AUDIO_RIFT_GOLD, 0);
    assert!(!g.rift_charged());
    assert_eq!(g.rift_gold_left(), 0.0);
    assert_eq!(g.rift_gold_bonus(), 300);
    g.update(DT);
    assert_eq!(g.rush_bonus(), 250);
    assert_eq!(g.audio_event_bits() & AUDIO_RIFT_GOLD, 0);
    g.restart();
    assert_eq!(g.rush_gold_links(), 0);
    assert_eq!(g.rush_bonus(), 0);
    assert_eq!(g.rush_peak_chain(), 0);
    assert_eq!(g.helios_left(), 0.0);
}

#[test]
fn gold_window_freezes_in_draft_and_late_finish_repairs_instead() {
    let mut g = rush();
    open_route(&mut g);
    charge_star(&mut g);
    let remaining = g.rift_gold_left();
    g.xp = g.xp_needed();
    g.check_for_level_up();
    g.update(4.0);
    assert_eq!(g.rift_gold_left(), remaining);
    g.select_shard(0);
    g.time += GOLD_WINDOW;
    g.player.hp = g.player.max_hp - 3.0;
    arrive(&mut g, 2);
    assert_eq!(g.player.hp, g.player.max_hp);
    assert_eq!(g.rush_links(), 1);
    assert_eq!(g.rush_bonus(), 0);
    assert_eq!(g.helios_left(), 0.0);
}

#[test]
fn gold_chain_caps_and_breaks_on_repair_or_timeout() {
    let mut g = rush();
    let mut bonus = 0;
    // Advance just the objective clock to isolate scoring from rank-up drafts.
    for wave in 0..11 {
        g.wave = wave;
        g.wave_timer = RIFT_DELAY;
        g.time = wave as f32 * RUSH_WAVE + g.wave_timer;
        g.update_rifts(g.player.pos);
        if wave == 9 {
            g.wave_timer += RIFT_WINDOW;
            g.update_rifts(g.player.pos);
            continue;
        }
        let direct = wave == 7;
        g.player.hp = 50.0;
        for index in [0, 1, 3, 2] {
            if direct && index == 3 {
                continue;
            }
            let delta = g.rift_screen_pos(index) - g.screen_size * 0.5;
            g.move_player_frame(unproject_globe_offset(delta));
            g.update_rifts(g.player.pos);
        }
        if direct {
            assert_eq!(g.player.hp, 58.0);
        } else {
            bonus += if wave < 7 { 250 + 50 * wave.min(5) } else { 250 };
        }
        assert_eq!(g.rush_bonus(), bonus);
    }
    assert_eq!(g.rush_peak_chain(), 7);
    assert_eq!(g.rush_gold_links(), 9);
    assert_eq!(g.rush_links(), 10);
}

#[test]
fn helios_hits_both_populations_then_stops() {
    let mut g = rush();
    g.set_swarm_active(true);
    open_route(&mut g);
    charge_star(&mut g);
    arrive(&mut g, 2);
    assert!((g.helios_left() - HELIOS_DURATION).abs() < 0.001);
    let pos = g.player_frame.endpoint(Vec2::X * 145.0);
    g.spawn_enemy_near_pos(EnemyKind::Brute, pos);
    let enemy = g.enemies.last_mut().unwrap();
    enemy.pos = pos;
    enemy.hp = 1000.0;
    g.mark_spatial_dirty();
    g.update_helios(DT);
    g.build_draw_buffers();
    let arms = |g: &Game| g.beams().iter().filter(|b| b.glow == -1.0 && b.thickness == 42.0).count();
    assert_eq!(arms(&g), 2);
    let hp = g.enemies.last().unwrap().hp;
    assert!(hp < 1000.0);
    assert!(g.swarm_attacks().iter().any(|a| a[4] == 21.0 && a[5] > 0.0));
    g.time += HELIOS_DURATION;
    g.update_helios(DT);
    assert_eq!(g.enemies.last().unwrap().hp, hp);
    g.build_draw_buffers();
    assert_eq!(arms(&g), 0);
}

#[test]
fn gold_path_is_reachable_by_steering_on_phone_and_desktop() {
    for (w, h) in [(320.0, 568.0), (844.0, 390.0), (1920.0, 1080.0)] {
        for core in 0..4 {
            let mut g = Game::new(w, h, 2026 + core as u32);
            g.set_prism_core(core);
            g.enable_rush();
            open_route(&mut g);
            for _ in 0..480 {
                if g.is_leveling_up() {
                    g.select_shard(0);
                }
                let step = g.rift_step();
                if step < 0 {
                    break;
                }
                let target = if step == 2 && !g.rift_charged() { 3 } else { step as u8 };
                let delta = g.rift_screen_pos(target) - g.screen_size * 0.5;
                let steer = delta.normalize_or_zero();
                g.set_input(steer.x, steer.y);
                g.update(DT);
            }
            assert_eq!(g.rush_gold_links(), 1, "viewport={w}x{h}, core={core}");
        }
    }
}
