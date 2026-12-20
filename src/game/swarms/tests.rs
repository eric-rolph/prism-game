use super::*;

const DT: f32 = 1.0 / 60.0;

#[test]
fn opening_pincers_enter_in_view_with_two_sides_and_grace() {
    for (w, h) in [(1280.0, 720.0), (390.0, 844.0), (720.0, 320.0)] {
        let mut g = Game::new(w, h, 42);
        g.player.pos = Vec2::new(0.0, FRAC_PI_2 - 0.012) * GLOBE_RADIUS;
        g.sync_player_frame_from_pos();
        g.time = FIRST_PASS;
        g.spawn_directed_wave(DT, false);
        let mut wings = [0; 2];
        for e in &g.enemies {
            let delta = g.player_frame.delta_to(e.pos);
            let long_axis = if w > h { delta.x } else { delta.y };
            wings[usize::from(long_axis < 0.0)] += 1;
            assert!(e.spawn_grace > 0.6);
            assert!(delta.length() >= 120.0);
            assert!(delta.x.abs() < w * 0.5 && delta.y.abs() < h * 0.5);
        }
        assert!(wings.iter().all(|&n| n >= 8));
    }
}

#[test]
fn ring_holds_three_escape_lanes_through_all_ranks() {
    let f = Formation {
        pattern: Pattern::Ring,
        angle: 0.8,
        count: MAX_PACK,
        axes: Vec2::new(450.0, 290.0),
    };
    for i in 0..f.count {
        let (offset, bank) = f.slot(i);
        assert_eq!(bank, 0);
        let angle = (offset / f.axes).to_angle();
        let sector = TAU / 3.0;
        let phase = (angle - f.angle + sector * 0.5).rem_euclid(sector);
        assert!(phase > 0.25 && phase < sector - 0.25);
    }
}

#[test]
fn a_dive_leads_the_pilot_then_commits_to_a_fixed_course() {
    let mut g = Game::new(1280.0, 720.0, 41);
    g.time = FIRST_PASS;
    g.spawn_directed_wave(DT, false);
    let drone = &mut g.enemies[0];
    drone.pos = Vec2::new(260.0, 0.0);
    drone.charge_dir = -Vec2::X * drone.speed;
    drone.state_timer = 1.25;
    for _ in 0..40 {
        let v = drone.charge_dir;
        steer(drone, 1, Vec2::Y * 100.0, DT);
        assert!(v.distance(drone.charge_dir) < drone.speed * 0.07);
    }
    assert!(drone.charge_dir.y > drone.speed * 0.25);
    drone.state_timer = 2.15;
    let mut other = drone.clone();
    for _ in 0..60 {
        steer(drone, 1, Vec2::Y * 100.0, DT);
        steer(&mut other, 1, -Vec2::Y * 100.0, DT);
    }
    assert_eq!(drone.pos, other.pos);
}

#[test]
fn director_respects_breathers_grows_with_strength_and_eases_when_hurt() {
    let mut g = Game::new(1280.0, 720.0, 7);
    g.rank = 34;
    g.wave = 19;
    g.time = 619.0;
    g.spawn_directed_wave(DT, true);
    assert!(g.enemies.is_empty());
    g.spawn_directed_wave(DT, false);
    let fresh = g.enemies.len();
    assert!(fresh > 180);
    g.spawn_directed_wave(DT, false);
    assert_eq!(g.enemies.len(), fresh, "no back-to-back packs");
    g.enemies.clear();
    g.time = g.swarms.next;
    g.kills_total = fresh as u32;
    g.spawn_directed_wave(DT, false);
    assert!(g.enemies.len() > fresh);
    g.enemies.clear();
    g.time = g.swarms.next;
    g.player.hp = 12.0;
    g.spawn_directed_wave(DT, false);
    assert!(g.enemies.len() < fresh);
}

#[test]
fn rush_escorts_vary_by_attack_and_relent_on_low_hull() {
    let mut g = Game::new(1280.0, 720.0, 42);
    g.enable_rush();
    g.time = 135.0;
    g.rank = 15;
    for (pattern, kind) in [
        (Pattern::Pincer, EnemyKind::Reflector),
        (Pattern::Ribbons, EnemyKind::Stalker),
        (Pattern::Ring, EnemyKind::Anchor),
    ] {
        for (hp, expected) in [(90.0, true), (25.0, false)] {
            g.enemies.clear();
            g.player.hp = hp;
            g.launch_formation(
                Formation {
                    pattern,
                    angle: 0.0,
                    axes: Vec2::splat(300.0),
                    count: 160,
                },
                0.7,
            );
            assert_eq!(g.enemies.iter().any(|e| e.kind == kind), expected);
            assert_eq!(g.enemies.len(), 160);
        }
    }
}

#[test]
fn offscreen_retreat_preserves_pending_deaths_and_has_no_kill_credit() {
    let mut g = Game::new(1280.0, 720.0, 3);
    g.time = FIRST_PASS;
    g.spawn_directed_wave(DT, false);
    for e in &mut g.enemies {
        e.pos = Vec2::X * 900.0;
        e.state_timer = LAST_PASS + 0.5;
    }
    g.enemies[0].hp = 0.0;
    g.rebuild_spatial_grid();
    assert_eq!(g.remaining_drones(), 1);
    assert!(g.spatial_dirty);
    assert_eq!(g.enemies[0].hp, 0.0);
    assert_eq!(g.kills_total(), 0);
    assert!(g.gems.is_empty());
}

// Reproducible playtest pilot. Pin a recipe through the same API as the player,
// prioritize missing ingredients, and take an evolution when available.
fn draft(g: &mut Game) {
    let plan = [
        (3, 1),
        (2, 2),
        (0, 2),
        (3, 2),
        (1, 2),
        (3, 3),
        (2, 3),
        (0, 3),
        (1, 3),
    ];
    let focus = plan
        .iter()
        .find(|&&(id, tier)| g.fusion_tier(id) < tier)
        .map(|p| p.0);
    let slot = (0..3)
        .filter(|&i| g.level_choice_type(i) >= 0)
        .max_by_key(|&i| {
            if g.level_choice_type(i) == 1 {
                return 10;
            }
            if let Some(id) = focus {
                if g.fusion_preview(id, i) > g.fusion_tier(id) {
                    return 8;
                }
                if (0..3).any(|k| g.fusion_ingredient(id, k) == g.level_choice(i)) {
                    return 6;
                }
            }
            if (0..4).any(|id| g.fusion_preview(id, i) > g.fusion_tier(id)) {
                return 4;
            }
            0
        });
    if let Some(i) = slot {
        let next = plan
            .iter()
            .find(|&&(id, tier)| g.fusion_preview(id, i) < tier);
        g.focus_fusion(next.map_or(-1, |p| p.0 as i32));
        g.select_shard(i);
    } else {
        g.skip_level_up();
    }
}

/// cargo test --release swarm_pilot -- --ignored --nocapture
#[test]
#[ignore = "cross-mode balance and performance sample"]
fn swarm_pilot() {
    use std::time::Instant;
    for (rush, core, seed) in [
        (true, 0, 42),
        (true, 2, 98),
        (false, 2, 2026),
        (false, 0, 42),
    ] {
        let mut g = Game::new(1280.0, 720.0, seed);
        g.set_prism_core(core);
        if rush {
            g.enable_rush();
        }
        let mut samples = Vec::new();
        let mut peak_kills = 0;
        let mut rank_times = Vec::new();
        let mut max_gems = 0;
        let mut last_kills = 0;
        for frame in 0..60_000 {
            if g.is_dead() {
                break;
            }
            while g.is_leveling_up() {
                if rank_times.len() < 10 {
                    rank_times.push(g.time.round() as u32);
                }
                draft(&mut g);
            }
            // Steer toward open routes, then orbit as close as the crowd allows.
            if frame % 8 == 0 {
                let mut dir = Vec2::from_angle(g.time * 1.14);
                if let Some(boss) = &g.boss {
                    let to = g.player_frame.delta_to(boss.pos);
                    let radius = match boss.kind {
                        BossKind::PrismLattice => LATTICE_SPOKE_LENGTH + 64.0,
                        BossKind::VoidPrism => VOID_PRISM_SHOCKWAVE_MAX_RADIUS + 68.0,
                        _ => 150.0,
                    };
                    dir = to.normalize_or_zero().perp()
                        + to.normalize_or_zero() * ((to.length() - radius) / 70.0).clamp(-1.0, 1.0);
                }
                if g.rift_step() >= 0 {
                    dir = g.rift_screen_pos(g.rift_step() as u8) - g.screen_size * 0.5;
                }
                let near = g
                    .enemies
                    .iter()
                    .filter(|e| g.player_frame.delta_to(e.pos).length() < 78.0)
                    .count();
                let escape =
                    near >= 3 || (g.rift_step() >= 0 && dir.length() > g.dash_distance_px() + 30.0);
                dir = dir.normalize_or_zero();
                g.set_input(dir.x, dir.y);
                g.set_dash_input(escape);
            }
            // Also exercise one hybrid run: short aiming windows separated
            // by missed duels, then the occasional shot at a boss weak point.
            if !rush && core == 0 {
                let target = g
                    .aim_targets
                    .first()
                    .map(|t| t.pos)
                    .or_else(|| g.boss.as_ref().map(Game::boss_weakpoint_pos));
                let delta = g.player_frame.delta_to(target.unwrap_or(g.player.pos));
                let theta = delta.length() / GLOBE_RADIUS;
                let aim = if theta < 0.001 {
                    delta
                } else {
                    delta * (theta.sin() / theta)
                };
                let aiming = target.is_some()
                    && (frame % 900) < 500
                    && aim.x.abs() < 640.0
                    && aim.y.abs() < 360.0;
                g.set_aim_input(aim.x, aim.y, true, aiming && frame % 20 == 0, aiming);
            }
            let start = Instant::now();
            g.update(DT);
            samples.push(start.elapsed().as_micros());
            peak_kills = peak_kills.max(g.kills_total - last_kills);
            last_kills = g.kills_total;
            max_gems = max_gems.max(g.gems.len());
        }
        samples.sort_unstable();
        let micros = |p: usize| samples[(samples.len() - 1) * p / 100];
        let levels = [0, 1, 2, 3].map(|id| g.fusion_tier(id));
        println!("rush={rush} core={core} seed={seed} t={:.1} won={} rank={} drafts={rank_times:?} tiers={levels:?} kills={} links={} bosses={} dealt={:.0} taken={:.0} by={:?} peak kills/tick={peak_kills} max enemies={} max gems={max_gems} p50/p95/p99/peak us={}/{}/{}/{}",
            g.time, g.is_victory(), g.rank, g.kills_total, g.rush_links(), g.boss_kills, g.total_damage_dealt, g.damage_taken, g.damage_by_source, g.max_enemies_observed, micros(50), micros(95), micros(99), micros(100));
    }
}
