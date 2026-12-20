use super::*;

const DT: f32 = 1.0 / 60.0;
const HP: f32 = 100_000.0;

fn equip(g: &mut Game, id: usize, branch: u8) {
    for kind in RECIPES[id] {
        g.inventory.levels[kind.as_index()] = 3;
    }
    g.loot.branches[id] = branch;
}

fn weapon(id: usize, branch: u8) -> Game {
    let mut g = Game::new(1366.0, 768.0, 151);
    equip(&mut g, id, branch);
    g
}

fn target(g: &mut Game, offset: Vec2) {
    g.spawn_enemy_near_pos(EnemyKind::Brute, g.player_frame.endpoint(offset));
    g.enemies.last_mut().unwrap().hp = HP;
}

fn run(g: &mut Game, ticks: usize) {
    for _ in 0..ticks {
        g.time += DT;
        g.hit_flash_positions.clear();
        g.update_fusions(DT);
    }
    g.circle_buf.clear();
    g.beam_buf.clear();
    g.draw_fusions();
}

fn shape(g: &Game, kind: u8) -> usize {
    g.circles()
        .iter()
        .filter(|fx| fx.shape as u8 == kind)
        .count()
}

#[test]
fn ball_lightning_chases_the_pack_and_damages_on_contact_between_salvos() {
    let mut g = weapon(THUNDER, 1);
    target(&mut g, Vec2::X * 300.0);
    run(&mut g, 6);
    assert_eq!(shape(&g, BALL_LIGHTNING), 1);
    assert_eq!(g.beams.len(), 5);
    let hp = g.enemies[0].hp;
    run(&mut g, 26);
    let orb = g.fusion.attacks.orb.unwrap();
    assert!(globe_distance(orb, g.enemies[0].pos) < 1.0);
    assert!(g.enemies[0].hp < hp && g.enemies[0].slow_timer > 1.0);
    assert_eq!(g.beams.len(), 5);
}

#[test]
fn grid_pierces_the_nearer_target_and_stops_at_six_spokes() {
    let mut g = weapon(THUNDER, 2);
    for i in 0..6 {
        let axis = Vec2::from_angle((i as f32 + 0.5) * TAU / 6.0);
        target(&mut g, axis * 370.0);
        target(&mut g, axis * 115.0);
    }
    run(&mut g, 1);
    assert_eq!(shape(&g, STORM_GRID), 6);
    assert!(g.enemies.iter().all(|e| e.hp < HP && e.slow_timer > 0.0));
    assert!(g.enemies[0].hp < g.enemies[1].hp);
}

#[test]
fn saturn_rings_counterrotate_and_both_emit_thunder_on_dash() {
    let mut g = weapon(RAZOR, 1);
    run(&mut g, 1);
    assert_eq!(shape(&g, SATURN), 12);
    let a = &g.fusion.attacks;
    assert!(a.blade_offset(0).y > 0.0 && a.blade_offset(6).y < 0.0);
    assert!(a.blade_offset(6).length() > a.blade_offset(0).length() + 89.0);
    equip(&mut g, THUNDER, 1);
    target(&mut g, Vec2::X * 121.0);
    g.player.dash_timer = 0.12;
    run(&mut g, 1);
    assert_eq!(g.beams.len(), 5 * (12 + 1));
}

#[test]
fn sling_pierces_outward_and_back_then_restarts_on_dash() {
    let mut g = weapon(RAZOR, 2);
    target(&mut g, Vec2::X * 191.0);
    run(&mut g, 29);
    assert_eq!(shape(&g, STAR_SLING), 6);
    let hp = g.enemies[0].hp;
    assert!(hp < HP);
    assert!(g.fusion.attacks.orbit > 430.0);
    run(&mut g, 28);
    assert!(g.enemies[0].hp < hp);
    run(&mut g, 18);
    assert!(g.fusion.attacks.orbit > 300.0);
    g.player.dash_timer = 0.1;
    run(&mut g, 1);
    assert!(g.fusion.attacks.orbit < 50.0);
}

#[test]
fn solar_lance_sweeps_across_its_target_then_releases_the_beam() {
    let mut g = weapon(SUN, 1);
    target(&mut g, Vec2::X * 146.0);
    target(&mut g, Vec2::X * 370.0);
    run(&mut g, 1);
    assert!(g.beams()[0].y1 < g.camera.y);
    assert_eq!(shape(&g, SOLAR_LANCE), 1);
    assert!(g.enemies.iter().all(|e| e.hp == HP));
    run(&mut g, 58);
    assert!(g.beams()[0].y1 > g.camera.y);
    assert!(g.enemies.iter().all(|e| e.hp < HP));
    run(&mut g, 22);
    assert!(g.beams().is_empty());
}

#[test]
fn meteor_ring_finishes_around_the_original_target_even_after_it_dies() {
    let mut g = weapon(SUN, 2);
    target(&mut g, Vec2::X * 172.0);
    g.enemies[0].hp = 1.0;
    run(&mut g, 1);
    assert!(g.enemies[0].hp <= 0.0);
    assert_eq!(shape(&g, METEOR_CHOIR), 1);
    run(&mut g, 54);
    assert_eq!(g.beams.len(), 9);
    for beam in &g.beams[1..] {
        assert!((globe_distance(beam.end, g.beams[0].end) - 153.0).abs() < 0.5);
    }
}

#[test]
fn twin_horizons_cut_the_gap_and_both_spawn_coronas_on_collapse() {
    let mut g = weapon(TIDE, 1);
    target(&mut g, Vec2::X * 8.0);
    run(&mut g, 1);
    assert_eq!(shape(&g, TWIN_HORIZONS), 2);
    assert_eq!(g.beams().len(), 1);
    assert!(g.enemies[0].hp < HP);
    equip(&mut g, SUN, 1);
    run(&mut g, 70);
    assert_eq!(shape(&g, 10), 10);
    assert!(g.beams().iter().all(|b| b.glow != -2.0));
}

#[test]
fn white_hole_reaches_the_outer_pack_only_on_the_final_pulse() {
    let mut g = weapon(TIDE, 2);
    target(&mut g, Vec2::X * 85.0);
    target(&mut g, Vec2::X * 399.0);
    run(&mut g, 25);
    assert_eq!(shape(&g, WHITE_HOLE), 2);
    assert!(globe_distance(g.player.pos, g.enemies[0].pos) > 150.0);
    assert_eq!(g.enemies[1].hp, HP);
    run(&mut g, 20);
    assert!(g.enemies[1].hp < HP);
}

#[test]
fn white_hole_pushes_outward_on_the_far_side_of_a_pole() {
    let mut g = weapon(TIDE, 2);
    g.player.pos = Vec2::Y * (PI * GLOBE_RADIUS * 0.5 - 35.0);
    g.player_frame = GlobeFrame::from_pos(g.player.pos);
    target(&mut g, Vec2::Y * 83.0);
    g.enemies[0].state = EnemyState::Formation { bank: 1 };
    g.enemies[0].charge_dir = Vec2::X;
    run(&mut g, 1);
    let e = &g.enemies[0];
    assert!(g.player_frame.delta_to(e.pos).y > 135.0);
    assert!((e.charge_dir.length() - 1.0).abs() < 0.001);
}

#[test]
fn a_draft_mid_cast_preserves_the_old_collapse_and_then_changes_pattern() {
    let mut g = weapon(TIDE, 0);
    target(&mut g, Vec2::X * 154.0);
    run(&mut g, 29);
    g.loot.branches[TIDE] = 2;
    run(&mut g, 42);
    assert!(g.enemies[0].hp < HP);
    assert_eq!(shape(&g, 11), 1);
    assert_eq!(shape(&g, WHITE_HOLE), 0);
    run(&mut g, 116);
    assert_eq!(shape(&g, 11), 0);
    assert_eq!(shape(&g, WHITE_HOLE), 1);
}

#[test]
fn sustained_haste_keeps_dense_battles_bounded() {
    for branch in [1, 2] {
        let mut g = weapon(THUNDER, branch);
        for id in [RAZOR, SUN, TIDE] {
            equip(&mut g, id, branch);
        }
        g.accept_artifact(crate::game::loot::Artifact::StolenHour as u8);
        g.deadeye_timer = 8.0;
        for i in 0..600 {
            let p = Vec2::from_angle(i as f32 * 2.4) * (95.0 + (i * 39 % 490) as f32);
            target(&mut g, p);
        }
        for _ in 0..180 {
            g.beams.clear();
            g.mark_spatial_dirty();
            run(&mut g, 1);
            assert!(g.beams.len() <= 40);
            assert!(g.circles().len() < 64);
            assert!(g
                .circles()
                .iter()
                .all(|fx| fx.x.is_finite() && fx.y.is_finite()));
        }
        assert!(g.total_damage_dealt > 10_000.0);
    }
}
