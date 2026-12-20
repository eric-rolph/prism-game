use super::*;

const DT: f32 = 1.0 / 60.0;

fn game(id: u8) -> Game {
    Game::new(900.0, 600.0, id as u32)
}

fn target(g: &mut Game, x: f32, y: f32) {
    let p = g.player_frame.endpoint(Vec2::new(x, y));
    g.spawn_enemy_near_pos(EnemyKind::Brute, p);
}

fn bullet(g: &mut Game, x: f32, y: f32) {
    g.projectiles.push(Projectile {
        pos: g.player_frame.endpoint(Vec2::new(x, y)),
        vel: Vec2::ZERO,
        radius: 4.0,
        life: 0.0,
        damage: 10.0,
    });
}

#[test]
fn six_seeded_rules_ignore_core_and_leave_the_spawn_rng_alone() {
    for id in 0..6 {
        let mut g = game(id);
        let mut control = game(id);
        g.set_prism_core(3);
        control.set_prism_core(3);
        assert_eq!(g.anomaly_id(), id);
        assert_eq!(game(id + 6).anomaly_id(), id);
        for _ in 0..100 {
            g.update_anomaly(DT);
            assert!((0.0..=1.0).contains(&g.anomaly_charge()));
        }
        assert_eq!(g.rng.next_u32(), control.rng.next_u32());
    }
}

#[test]
fn slipstream_persists_after_dash_then_expires() {
    let mut g = game(SLIPSTREAM);
    g.player.dash_timer = 0.1;
    g.update_anomaly(DT);
    g.move_player_frame(Vec2::X * 130.0);
    g.player.dash_timer = 0.0;
    g.update_anomaly(DT);
    target(&mut g, -65.0, 12.0);
    let hp = g.enemies[0].hp;
    bullet(&mut g, -65.0, 7.0);
    bullet(&mut g, -65.0, 90.0);
    g.update_anomaly(DT);
    assert!(g.enemies[0].hp < hp);
    assert_eq!(g.projectiles.len(), 1);
    for _ in 0..145 {
        g.update_anomaly(DT);
    }
    assert!(g.anomaly.effects.is_empty());
    bullet(&mut g, -65.0, 7.0);
    g.update_anomaly(DT);
    assert_eq!(g.projectiles.len(), 2);
}

#[test]
fn dead_calm_breaks_on_movement_and_pierces_two_targets() {
    let mut g = game(DEAD_CALM);
    target(&mut g, 100.0, 0.0);
    target(&mut g, 250.0, 0.0);
    let hp = g.enemies[0].hp;
    for _ in 0..60 {
        g.update_anomaly(DT);
    }
    assert!(g.anomaly_charge() > 0.8);
    g.input = Vec2::X;
    g.update_anomaly(DT);
    assert_eq!(g.anomaly_charge(), 0.0);
    g.input = Vec2::ZERO;
    for _ in 0..72 {
        g.update_anomaly(DT);
    }
    assert_eq!(g.beams.len(), 14);
    assert!(g.enemies.iter().all(|e| e.hp < hp));
}

#[test]
fn star_forge_banks_surplus_and_homes_in_on_a_target() {
    let mut g = game(STAR_FORGE);
    target(&mut g, -190.0, 50.0);
    let hp = g.enemies[0].hp;
    g.gems_collected = 7;
    g.update_anomaly(DT);
    assert!(g.anomaly.effects.is_empty());
    g.gems_collected += 1;
    g.update_anomaly(DT);
    assert_eq!(g.anomaly.effects.len(), 3);
    for _ in 0..45 {
        g.update_anomaly(DT);
    }
    assert!(g.enemies[0].hp < hp);
    assert!(g.anomaly.effects.is_empty());
    g.gems_collected += 80;
    for _ in 0..6 {
        g.update_anomaly(DT);
    }
    assert_eq!(g.anomaly.effects.len(), 12);
    assert_eq!(g.anomaly.spent, 5);
}

#[test]
fn kinetic_return_hits_on_both_legs_and_follows_the_player_home() {
    let mut g = game(KINETIC_RETURN);
    for _ in 0..51 {
        g.move_player_frame(Vec2::X * 10.0);
        g.update_anomaly(DT);
    }
    assert_eq!(g.anomaly.effects.len(), 1);
    target(&mut g, 150.0, 0.0);
    let hp = g.enemies[0].hp;
    for _ in 0..21 {
        g.update_anomaly(DT);
    }
    let outbound = g.enemies[0].hp;
    assert!(outbound < hp);
    g.move_player_frame(Vec2::Y * 40.0);
    for _ in 0..26 {
        g.update_anomaly(DT);
    }
    assert!(g.enemies[0].hp < outbound);
    assert!(g.anomaly.effects.is_empty());
}

#[test]
fn close_call_requires_near_misses_and_only_clears_local_shots() {
    let mut g = game(CLOSE_CALL);
    target(&mut g, 400.0, 0.0);
    g.update_anomaly(DT);
    assert_eq!(g.anomaly_charge(), 0.0);
    target(&mut g, 80.0, 0.0);
    bullet(&mut g, 150.0, 0.0);
    bullet(&mut g, 300.0, 0.0);
    for _ in 0..60 {
        g.update_anomaly(DT);
    }
    assert_eq!(g.projectiles.len(), 1);
    assert!(globe_distance(g.player.pos, g.enemies[1].pos) > 180.0);
    assert_eq!(g.anomaly.effects.len(), 1);
}

#[test]
fn echo_colony_plants_a_stationary_bounded_battery() {
    let mut g = game(ECHO_COLONY);
    g.kills_total = 14;
    g.update_anomaly(DT);
    assert!(g.anomaly.effects.is_empty());
    g.kills_total = 15;
    target(&mut g, 200.0, 0.0);
    let hp = g.enemies[0].hp;
    g.update_anomaly(DT);
    let turret = g.anomaly.effects[0].pos;
    assert!(g.enemies[0].hp < hp);
    g.move_player_frame(Vec2::X * 90.0);
    g.update_anomaly(DT);
    assert_eq!(g.anomaly.effects[0].pos, turret);
    g.kills_total = 450;
    g.update_anomaly(DT);
    assert_eq!(g.anomaly.effects.len(), 4);
    g.draw_anomaly();
    assert_eq!(g.circle_buf.len(), 8);
    for _ in 0..340 {
        g.update_anomaly(DT);
    }
    assert!(g.anomaly.effects.is_empty());
}

#[test]
fn close_call_pushes_away_even_across_the_north_pole() {
    let mut g = game(CLOSE_CALL);
    g.move_player_frame(Vec2::Y * (GLOBE_RADIUS * TAU / 4.0 - 32.0));
    target(&mut g, 0.0, 80.0);
    g.enemies[0].kind = EnemyKind::Orbiter;
    let orbit = Vec2::new(170.0, -1.0);
    g.enemies[0].charge_dir = orbit;
    g.anomaly.progress = 0.999;
    g.update_anomaly(DT);
    assert_eq!(g.enemies[0].charge_dir, orbit);
    assert!(globe_distance(g.player.pos, g.enemies[0].pos) > 180.0);
}

#[test]
fn live_loop_applies_and_draws_the_seed_rule_once() {
    let mut g = game(ECHO_COLONY);
    g.kills_total = 15;
    g.update(DT);
    assert_eq!(g.anomaly.effects.len(), 1);
    let [r, gc, b] = COLORS[ECHO_COLONY as usize];
    let turret = |c: &&CircleInstance| c.radius == 14.0 && [c.r, c.g, c.b] == [r, gc, b];
    assert_eq!(g.circle_buf.iter().filter(turret).count(), 1);
    g.update(DT);
    assert_eq!(g.circle_buf.iter().filter(turret).count(), 1);
}
