use super::*;

fn crowd(count: usize) -> Game {
    let mut g = Game::new(1440.0, 810.0, 42);
    g.crystals.clear();
    g.enemies.clear();
    let cols = ((count as f32 * 1.6).sqrt() as usize).max(1);
    let spacing = 1320.0 / cols as f32;
    for i in 0..count {
        let x = ((i % cols) as f32 + 0.35) * spacing - 660.0;
        let y = ((i / cols) as f32 + 0.35) * spacing - 410.0;
        let pos = g.player_frame.endpoint(Vec2::new(x, y));
        g.spawn_enemy_near_pos(EnemyKind::Drone, pos);
        let e = g.enemies.last_mut().unwrap();
        e.hp = 750.0;
        e.spawn_hp = e.hp;
        e.radius = 12.0;
    }
    g
}

#[test]
fn indexed_homing_agrees_with_linear_search_at_overflow_and_ties() {
    let mut g = crowd(2100);
    let origin = g.player.pos;
    for radius in [-1200.0, 1200.0, 1200.0] {
        g.spawn_enemy_near_pos(EnemyKind::Drone, g.player_frame.endpoint(Vec2::X * radius));
    }
    for e in g.enemies.iter_mut().step_by(5) {
        e.hp = 0.0;
    }
    g.ensure_spatial_grid();
    for i in 0..190 {
        let p = Vec2::from_angle(0.35 * i as f32) * (i * 8) as f32;
        let idx = g.spatial.nearest(p, |i| g.enemies[i].hp > 0.0);
        let expected = (0..g.enemies.len())
            .filter(|&i| g.enemies[i].hp > 0.0)
            .min_by(|&a, &b| {
                g.spatial
                    .local_pos(a)
                    .distance_squared(p)
                    .total_cmp(&g.spatial.local_pos(b).distance_squared(p))
            });
        assert_eq!(idx, expected);
    }
    for _ in 0..6 {
        g.inventory.upgrade(ShardKind::Refract);
        g.inventory.upgrade(ShardKind::Chromatic);
        g.inventory.upgrade(ShardKind::Split);
    }
    let target = origin + Vec2::new(198.0, 506.0);
    let mut locals = g.enemies.clone();
    for (i, e) in locals.iter_mut().enumerate() {
        e.pos = origin + g.spatial.local_pos(i);
    }
    let reference = compose_salvo(origin, target, &locals, &g.inventory);
    let actual = crate::shards::compose_salvo_tracking(origin, target, &g.inventory, false, |p| {
        g.spatial
            .nearest(p - origin, |i| g.enemies[i].hp > 0.0)
            .map(|i| origin + g.spatial.local_pos(i))
    });
    assert_eq!(actual.len(), reference.len());
    for (a, b) in actual.iter().zip(reference) {
        assert_eq!(a.waypoints, b.waypoints);
        assert_eq!(a.end, b.end);
    }
}

#[test]
fn off_center_death_rays_match_exhaustive_capsules_at_poles_and_overflow() {
    for lat in [1.53, -1.54, 0.0] {
        let mut g = Game::new(1280.0, 720.0, 1234);
        g.player.pos = Vec2::new(3.12, lat) * GLOBE_RADIUS;
        g.sync_player_frame_from_pos();
        for range in [0.0, 720.0, 1320.0, 3540.0] {
            g.enemies.clear();
            let origin = g.player_frame.endpoint(Vec2::Y * range);
            let frame = GlobeFrame::from_pos(origin);
            let offset = Vec2::from_angle(0.72) * 130.0;
            let end = frame.endpoint(offset);
            for j in 0..192 {
                let local = Vec2::from_angle(j as f32 * 2.51) * (0.95 * j as f32);
                g.spawn_enemy_near_pos(EnemyKind::Drone, frame.endpoint(local));
            }
            let expected: Vec<_> = g
                .enemies
                .iter()
                .map(|e| capsule_circle_intersect_globe(origin, end, 1.0, e.pos, e.radius))
                .collect();
            g.damage_death_ray(origin, offset, 1.0, 13.0, 0.65);
            for (e, hit) in g.enemies.iter().zip(expected) {
                assert_eq!(e.hp < e.spawn_hp, hit);
                assert_eq!(e.slow_timer > 0.0, hit);
            }
        }
    }
}

#[test]
fn siphon_caps_multiray_salvos_and_blood_pact_once_per_volley() {
    let mut g = crowd(1);
    g.enemies[0].pos = g.player.pos;
    g.enemies[0].hp = 1.0e7;
    g.spawn_enemy_near_pos(EnemyKind::Brute, g.player_frame.endpoint(Vec2::X * 60.0));
    for _ in 0..6 {
        g.inventory.upgrade(ShardKind::Siphon);
        g.inventory.upgrade(ShardKind::Split);
        g.inventory.upgrade(ShardKind::Chromatic);
        g.inventory.upgrade(ShardKind::Thorns);
    }
    g.player.hp = 10.0;
    let target = g.player.pos + Vec2::X * 60.0;
    assert!(g.fire_primary_inner(false, false, Some(target), None));
    assert!(g.beams.len() > 20);
    assert_eq!(g.player.hp, 10.0 + SIPHON_MAX_HEAL_PER_SALVO);
    g.fire_thorns(6);
    assert_eq!(g.player.hp, 10.0 + 2.0 * SIPHON_MAX_HEAL_PER_SALVO);
    g.player.hp = 0.0;
    g.fire_thorns(6);
    assert_eq!(g.player.hp, 0.0);
}

#[test]
fn diffract_budget_keeps_primary_hits_and_reopens_on_next_tick() {
    let mut g = crowd(1);
    let pos = g.player.pos;
    let request = BeamRequest::straight(pos, pos + Vec2::X * 300.0, 2.0, 12.0, [1.0; 3]);
    g.inventory.upgrade(ShardKind::Diffract);
    g.enemies[0].pos = g.player_frame.endpoint(Vec2::X * 40.0);
    g.beam_scratch.ray_stamp = u32::MAX;
    g.beam_scratch.diffracted = Game::DIFFRACT_RAY_BUDGET;
    g.fire_beam(request.clone(), pos, false);
    assert!(g.enemies[0].hp < g.enemies[0].spawn_hp);
    assert_eq!(g.beams.len(), 1);
    g.reset_beam_budget();
    g.fire_beam(request, pos, false);
    assert_eq!(g.beams.len(), 3);
}

#[test]
fn formation_breakup_uses_gpu_with_rewards_and_frost_effects() {
    let mut g = crowd(1);
    let mut dead = g.enemies.pop().unwrap();
    dead.state = EnemyState::Formation { bank: 0 };
    dead.slow_timer = 1.0;
    g.inventory.unlock_evolution(EvolutionKind::Whiteout);
    for _ in 0..200 {
        g.on_enemy_death(&dead, 0);
    }
    assert_eq!(g.gems.len(), 200);
    assert_eq!(g.kills_total, 200);
    assert!(g.particles.is_empty());
    assert_eq!(g.frost_fields.len(), MAX_FROST_FIELDS);
    assert_eq!(g.beams.len(), Game::DEATH_RAY_BUDGET);
}

#[test]
fn transported_velocity_agrees_with_reference_frame_at_chart_boundaries() {
    for origin in [
        Vec2::new(0.0, 1.53),
        Vec2::new(3.14, -1.52),
        Vec2::new(-3.141, 0.0),
    ] {
        for step in [Vec2::Y * 170.0, -Vec2::Y * 200.0, Vec2::new(-23.0, 41.0)] {
            let mut p = origin * GLOBE_RADIUS;
            let mut v = Vec2::new(-44.0, 127.0);
            let mut reference = GlobeFrame::from_pos(p);
            reference.move_by(step);
            let v3 = reference.east * v.x + reference.north * v.y;
            move_on_globe_transport(&mut p, &mut v, step);
            let (n, east, north) = globe_basis(p);
            assert!(n.distance(reference.normal) < 0.00002);
            assert!(v3.distance(east * v.x + north * v.y) < 0.004);
        }
    }
}

/// Compare the same seeded workload between builds. Uses the real salvo
/// generator, spatial rebuild and combat code without a graphics driver.
#[test]
#[ignore = "machine-dependent native combat benchmark"]
fn crowd_throughput() {
    use std::time::Instant;
    for n in [320, 2400] {
        for mode in ["straights", "seeking", "diffract", "cascades", "arc"] {
            let mut g = crowd(n);
            for _ in 0..6 {
                for shard in [
                    ShardKind::Split,
                    ShardKind::Mirror,
                    ShardKind::Chromatic,
                    ShardKind::Lens,
                ] {
                    g.inventory.upgrade(shard);
                }
                match mode {
                    "seeking" => {
                        g.inventory.upgrade(ShardKind::Refract);
                    }
                    "diffract" => {
                        g.inventory.upgrade(ShardKind::Diffract);
                    }
                    "arc" => {
                        g.inventory.upgrade(ShardKind::Arc);
                    }
                    _ => (),
                };
            }
            let mut times = Vec::new();
            for _ in 0..9 {
                for e in &mut g.enemies {
                    e.hp = e.spawn_hp;
                }
                g.cascade_rays = 0;
                g.arc_timer = 0.0;
                g.reset_beam_budget();
                g.beams.clear();
                g.hit_flash_positions.clear();
                g.raw_popups.clear();
                g.total_damage_dealt = 0.0;
                g.mark_spatial_dirty();
                let start = Instant::now();
                match mode {
                    "cascades" => g.fire_cascade_beams(g.player.pos, 24, 3, [1.0; 3]),
                    "arc" => g.update_extra_weapons(0.01),
                    _ => {
                        assert!(g.fire_primary());
                    }
                }
                times.push(start.elapsed().as_micros());
                std::hint::black_box(&g);
            }
            times.sort_unstable();
            println!(
                "{n} {mode} median {} us, emitted {} beams, {:.0} damage",
                times[4],
                g.beams.len(),
                g.total_damage_dealt
            );
        }
    }
}
