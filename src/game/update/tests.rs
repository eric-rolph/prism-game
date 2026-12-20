use super::*;

const DT: f32 = 1.0 / 60.0;

#[test]
fn chord_rejection_matches_arc_distance_at_contact_and_field_edges() {
    for reach in [6.0, 21.0, 55.0, 110.0, 164.0] {
        for offset in [-0.25, -0.001, 0.001, 0.25] {
            let distance = reach + offset;
            let chord = 2.0 * (distance / (2.0 * GLOBE_RADIUS)).sin();
            assert_eq!(within_arc(chord * chord, reach), distance < reach);
        }
    }
}

#[test]
fn overlapping_pulses_integrate_in_order_across_the_longitude_seam() {
    let mut g = Game::new(1280.0, 720.0, 42);
    g.fire_timer = 1.0;
    g.mine_timer = 1.0;
    g.inventory.levels[ShardKind::Magnet.as_index()] = 3;
    g.inventory.levels[ShardKind::Minefield.as_index()] = 3;
    let start = Vec2::new(std::f32::consts::PI * GLOBE_RADIUS - 1.0, 1580.0);
    g.spawn_enemy_near_pos(EnemyKind::Brute, start);
    g.enemies[0].speed = 0.0;
    let mut expected = start;
    for offset in [Vec2::X * 90.0, Vec2::new(115.0, -70.0), Vec2::Y * 75.0] {
        let pos = tangent_endpoint_on_globe(start, offset);
        g.pulses.push(InterferencePulse {
            pos,
            life: 0.4,
            max_life: 1.0,
            max_radius: 500.0,
            kind: PulseKind::Interference,
            damage_multiplier: 1.0,
        });
        let delta = nearest_globe_delta(expected, pos);
        let reach = 500.0 * (0.4 + DT) + 110.0;
        let speed = 70.0 + 3.0 * MAGNET_SPEED_PER_LEVEL * 0.45;
        let step = delta.normalize() * (speed * DT * (1.0 - delta.length() / reach));
        move_on_globe(&mut expected, step);
    }
    g.update(DT);
    assert!(expected.x < 0.0);
    assert!(globe_distance(g.enemies[0].pos, expected) < 0.01);
    g.ensure_spatial_grid();
    assert!(g.spatial.normal(0).distance(globe_normal(expected)) * GLOBE_RADIUS < 0.01);
}

#[test]
fn crystal_push_updates_contact_and_separates_through_the_pole() {
    let mut g = Game::new(1280.0, 720.0, 42);
    g.fire_timer = 1.0;
    let north = std::f32::consts::FRAC_PI_2 * GLOBE_RADIUS;
    let center = Vec2::new(0.0, north - 28.0);
    g.crystals.push(Crystal {
        pos: center,
        radius: 40.0,
        drift_vel: Vec2::ZERO,
        ior: 1.5,
        dispersion: 0.0,
        angle: 0.0,
        spin: 0.0,
    });
    g.spawn_enemy_near_pos(EnemyKind::Drone, Vec2::new(0.0, north - 15.0));
    g.enemies[0].speed = 0.0;
    let reach = 40.0 + g.enemies[0].radius;
    g.player.pos = tangent_endpoint_on_globe(center, Vec2::Y * (reach + 4.0));
    g.enemies[0].spawn_grace = 0.0;
    g.player.iframe_timer = 0.0;
    let hp = g.player.hp;
    g.update(DT);
    assert!(
        g.player.hp < hp,
        "pushed into contact after the grid was built"
    );
    let separation = globe_distance(center, g.enemies[0].pos);
    assert!((separation - reach).abs() < 0.03);
}

#[test]
fn airborne_salvo_intercepts_only_shells_crossing_the_beam_at_the_seam() {
    let mut g = Game::new(1280.0, 720.0, 42);
    g.fire_timer = 1.0;
    g.jump_timer = JUMP_DURATION * 0.5;
    let start = Vec2::X * (std::f32::consts::PI * GLOBE_RADIUS - 150.0);
    g.beams.push(Beam {
        start,
        end: tangent_endpoint_on_globe(start, Vec2::X * 300.0),
        life: 0.0,
        max_life: 1.0,
        thickness: 4.0,
        color: [1.0; 3],
        is_echo: false,
    });
    for i in 0..12 {
        let offset = Vec2::new(12.0 + 24.0 * i as f32, 120.0 * (i % 2) as f32);
        let pos = tangent_endpoint_on_globe(start, offset);
        g.void_shells.push(VoidShell {
            pos,
            target: pos,
            altitude: 0.9,
            radius: VOID_SHELL_RADIUS,
            descent_speed: 1.0,
        });
    }
    g.update(DT);
    assert_eq!(g.void_shells.len(), 6);
    assert!(g.void_shells.iter().all(|s| s.pos.y > 100.0));
}
