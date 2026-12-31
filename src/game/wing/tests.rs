use super::*;

const DT: f32 = 1.0 / 60.0;
fn game() -> Game {
    Game::new(1280.0, 720.0, 37)
}

#[test]
fn strike_tracks_through_seam_and_switching_preserves_its_cooldown() {
    let mut g = game();
    g.set_swarm_active(true);
    g.player.pos = Vec2::X * (std::f32::consts::PI - 0.01) * GLOBE_RADIUS;
    g.sync_player_frame_from_pos();
    g.spawn_enemy_near_pos(EnemyKind::Brute, g.player_frame.endpoint(Vec2::X * 250.0));
    let full = g.enemies[0].hp;
    g.update_wing(false);
    assert_eq!(g.wing_shots(), 0);
    assert_eq!(g.enemies[0].hp, full);
    g.time = 0.9;
    g.update_wing(false);
    assert!(g.enemies[0].hp < full);
    assert_eq!(g.wing_shots(), 1);
    for _ in 0..3 {
        g.cycle_wing();
    }
    g.update_wing(false);
    assert_eq!(g.wing_shots(), 1);
    g.update_wing(true);
    assert_eq!(g.wing_shots(), 6);
    assert_eq!(g.swarm_attacks().len(), 6);
    assert_eq!(g.beams.len(), 6);
}

#[test]
fn opening_burst_bypasses_spin_up_and_holding_cannot_repeat_the_fan() {
    let mut g = game();
    for _ in 0..10 {
        g.set_burst_input(true);
        g.update(DT);
    }
    assert_eq!(g.burst_casts(), 1);
    assert_eq!(g.wing_shots(), 5);
}

#[test]
fn guard_spends_only_on_hull_and_cannot_reset_by_switching() {
    let mut g = game();
    g.cycle_wing();
    g.player.barrier_hp = 30.0;
    g.apply_damage_to_player(30.0, DamageSource::Projectile);
    assert_eq!(g.wing_shield_cd(), 0.0);
    g.apply_damage_to_player(22.0, DamageSource::Projectile);
    assert_eq!(g.wing_blocked(), 14.0);
    assert_eq!(g.max_hp() - g.hp(), 8.0);
    for _ in 0..3 {
        g.cycle_wing();
    }
    g.apply_damage_to_player(15.0, DamageSource::EnemyContact);
    assert_eq!(g.max_hp() - g.hp(), 23.0);
    g.time = 6.0;
    g.apply_damage_to_player(10.0, DamageSource::BossContact);
    assert_eq!(g.wing_blocked(), 24.0);
    assert_eq!(g.damage_taken, 23.0);
    g.player.hp = 0.0;
    g.update_wing(true);
    assert_eq!(g.hp(), 0.0);
}

#[test]
fn only_the_role_on_a_successful_cast_gets_the_bonus() {
    let mut g = game();
    g.cycle_wing();
    g.player.hp -= 4.0;
    g.set_burst_input(true);
    g.update(DT);
    assert_eq!(g.wing_repaired(), 4.0);
    assert_eq!(g.hp(), g.max_hp());
    g.cycle_wing();
    g.set_burst_input(true);
    g.update(DT);
    assert_eq!(g.wing_vacuum(), 0.0);
    assert_eq!(g.wing_marks(), 0b010);
    assert_eq!(g.burst_casts(), 1);
    assert_eq!(g.wing_shots(), 0);
}

#[test]
fn gather_collects_distant_real_gems_without_duplicating_xp() {
    let mut g = game();
    g.cycle_wing();
    g.cycle_wing();
    let gem = g.player_frame.endpoint(Vec2::X * 620.0);
    g.gems.push(XpGem {
        pos: gem,
        value: 3,
        life: 0.0,
    });
    g.update(DT);
    assert_eq!(g.gems[0].pos, gem);
    assert_eq!(g.wing_magnet(100.0, 400.0), (225.0, 620.0));
    g.set_burst_input(true);
    g.update(DT);
    g.cycle_wing();
    assert!(g.wing_vacuum() > 1.9);
    for _ in 0..45 {
        g.update(DT);
    }
    assert_eq!(g.wing_gathered(), 1);
    assert_eq!(g.gems_collected, 1);
    assert_eq!(g.xp, 3);
    g.time += 2.0;
    assert_eq!(g.wing_magnet(100.0, 400.0), (100.0, 400.0));
}

#[test]
fn all_six_orders_complete_once_and_expire_without_changing_the_selected_role() {
    for order in [
        [0, 1, 2],
        [0, 2, 1],
        [1, 2, 0],
        [1, 0, 2],
        [2, 0, 1],
        [2, 1, 0],
    ] {
        let mut g = game();
        for (n, role) in [order[0], order[1], order[0], order[2]]
            .into_iter()
            .enumerate()
        {
            g.time = 12.0 * n as f32;
            while g.wing_role() != role {
                g.cycle_wing();
            }
            let shots = g.wing_shots();
            g.player.hp = 50.0;
            g.update_wing(true);
            if n < 3 {
                assert_eq!(g.wing_triads(), 0);
                assert_ne!(g.wing_marks(), 0);
            } else {
                assert_eq!(g.wing_shots(), shots + 5);
                assert_eq!(g.hp(), 56.0);
                assert_eq!(g.wing_vacuum(), 2.0);
            }
        }
        assert_eq!(g.wing_triads(), 1);
        assert_eq!(g.wing_marks(), 0);
        assert_eq!(g.wing_triad(), 8.0);
        g.time += 3.0;
        assert_eq!(g.wing_guard(10.0), 0.0);
        assert_eq!(g.wing_magnet(100.0, 400.0).0, 225.0);
        g.time += 5.0;
        assert_eq!(g.wing_triad(), 0.0);
        assert_eq!(g.wing_role(), order[2]);
        assert_eq!(g.wing_active(Role::Gather), order[2] == 2);
        assert_eq!(g.wing_shield_cd(), 1.0);
        g.restart();
        assert_eq!(g.wing_triads(), 0);
    }
}

#[test]
fn levels_share_parries_and_gems_and_freeze_during_drafts() {
    let mut g = game();
    g.gems_collected = 19;
    assert_eq!(g.wing_level(), 1);
    g.parry(false);
    assert_eq!(g.wing_level(), 2);
    g.cycle_wing();
    g.gems_collected = 91;
    assert_eq!(g.wing_level(), 3);
    assert_eq!(g.wing_guard(30.0), 4.0);
    g.xp = g.xp_needed();
    g.check_for_level_up();
    g.cycle_wing();
    g.update(8.0);
    assert_eq!(g.wing_role(), 1);
    assert_eq!(g.wing_shield_cd(), 6.0);
    g.restart();
    assert_eq!(g.wing_role(), 0);
    assert_eq!(g.wing_level(), 1);
    assert_eq!(g.wing_blocked(), 0.0);
}
