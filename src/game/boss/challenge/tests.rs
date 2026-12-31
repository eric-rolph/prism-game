use super::*;

const DT: f32 = 1.0 / 60.0;

fn overpowered(g: &mut Game) {
    for id in 0..4 {
        for slot in 0..3 {
            let kind = g.fusion_ingredient(id, slot) as usize;
            g.inventory.levels[kind] = 3;
        }
        assert_eq!(g.fusion_tier(id), 3);
    }
}

fn encounter(kind: BossKind, seed: u32, strong: bool) -> Game {
    let mut g = Game::new(390.0, 844.0, seed);
    if strong {
        overpowered(&mut g);
    }
    let mut boss = make_boss_shell(kind, Vec2::new(300.0, 0.0), 40.0, 3000.0, 0.0, 0.0);
    if kind == BossKind::Hydra {
        boss.lobe_hp = [1000.0; 3];
        boss.lobe_alive = [true; 3];
    }
    boss.state_timer = DT;
    g.boss = Some(boss);
    g.update_boss(DT);
    assert_eq!(g.boss_trial_phase(), 1);
    g
}

#[test]
fn seals_are_seeded_and_every_boss_has_a_reachable_safe_zone() {
    let kinds = [
        BossKind::Sentinel,
        BossKind::Hydra,
        BossKind::VoidPrism,
        BossKind::PrismLattice,
        BossKind::MirrorSovereign,
        BossKind::ChronoEclipse,
    ];
    for kind in kinds {
        let mut g = encounter(kind, 90210, false);
        assert_eq!(g.boss_trial_rounds(), 1);
        let a = g.boss_sanctuary(0).center;
        assert_eq!(a, encounter(kind, 90210, false).boss_sanctuary(0).center);
        assert_ne!(a, encounter(kind, 90211, false).boss_sanctuary(0).center);
        g.advance_boss_trial(g.boss_trial_left() - 0.52);
        assert!(!g.boss_trial_safe());
        let zone = g.boss_sanctuary(0);
        let target = if zone.inner > 0.0 {
            zone.center - zone.center.normalize() * (zone.radius + zone.inner) * 0.5
        } else {
            zone.center
        };
        assert!(target.length() < PLAYER_SPEED * 0.5);
        g.move_player_frame(target);
        assert!(g.boss_trial_safe());
        g.advance_boss_trial(0.53);
        assert_eq!(g.boss_trial_phase(), 2);
        assert!((g.boss_hp_pct() - 0.78).abs() < 0.001);
        assert!(g.boss.as_ref().unwrap().stun_timer > 1.0);
    }
}

#[test]
fn a_miss_costs_hull_through_barrier_retries_and_a_timed_dash_counters_it() {
    let mut g = encounter(BossKind::Sentinel, 44, true);
    let hp = g.player.hp;
    g.player.iframe_timer = 9.0;
    g.player.barrier_hp = 1000.0;
    assert_eq!(g.damage_boss_area(g.player.pos, 900.0, 1e9, 1.0), 0);
    g.advance_boss_trial(g.boss_trial_left());
    assert_eq!(g.boss_trial_phase(), 3);
    assert!((g.player.hp - hp * 0.69).abs() < 0.001);
    assert_eq!(g.player.barrier_hp, 1000.0);
    assert_eq!(g.boss_hp_pct(), 1.0);
    g.advance_boss_trial(0.81);
    assert_eq!(g.boss_trial_round(), 1);
    assert_eq!(g.boss_trial_phase(), 1);
    g.advance_boss_trial(g.boss_trial_left() - 0.22);
    g.set_dash_input(true);
    for _ in 0..15 {
        g.update(DT);
    }
    assert_eq!(g.boss_trial_phase(), 2);
    assert!(g.boss_hp_pct() < 1.0);
}

#[test]
fn hydra_lobes_cannot_bypass_seals_or_resurrect_dead_heads() {
    let mut g = encounter(BossKind::Hydra, 67, true);
    // Simulate huge direct hits from aura pulses before Hydra checks for adds.
    g.boss.as_mut().unwrap().lobe_hp = [-1e8; 3];
    g.reconcile_boss_trial();
    g.update_boss(DT);
    assert_eq!(g.boss.as_ref().unwrap().lobe_alive, [true; 3]);
    g.player.altitude = 1.0;
    g.advance_boss_trial(g.boss_trial_left());
    let b = g.boss.as_mut().unwrap();
    b.lobe_hp[0] = -1e8;
    g.reconcile_boss_trial();
    g.update_boss(DT);
    let b = g.boss.as_ref().unwrap();
    assert!(b.hp >= 1999.9);
    assert!(b.lobe_hp[0] > 0.0);
    assert!(b.lobe_hp[1] > b.lobe_hp[0]);
    g.advance_boss_trial(0.73);
    g.reconcile_boss_trial();
    assert_eq!(g.boss_trial_round(), 2);
    g.advance_boss_trial(g.boss_trial_left());
    g.boss.as_mut().unwrap().lobe_hp[0] = -1e8;
    g.reconcile_boss_trial();
    g.update_boss(DT);
    assert!(!g.boss.as_ref().unwrap().lobe_alive[0]);
    g.boss.as_mut().unwrap().lobe_hp = [0.0; 3];
    g.reconcile_boss_trial();
    assert_eq!(g.boss.as_ref().unwrap().lobe_hp[0], 0.0);
    assert!(g.boss_hp_pct() > 0.32);
}

#[test]
fn burst_without_fusions_still_stops_at_the_next_seal() {
    let mut g = encounter(BossKind::VoidPrism, 0, false);
    g.player.altitude = 1.0;
    g.advance_boss_trial(g.boss_trial_left());
    g.damage_boss_area(g.player.pos, 900.0, 1e9, 1.0);
    g.reconcile_boss_trial();
    assert_eq!(g.boss_trial_rounds(), 3);
    assert_eq!(g.boss_trial_phase(), 4);
    assert!(g.boss_core_locked());
    assert!((g.boss_hp_pct() - 2.0 / 3.0).abs() < 0.001);
    assert!((g.total_damage_dealt - 1000.0).abs() < 0.01);
    assert_eq!(g.damage_boss_area(g.player.pos, 900.0, 1e9, 1.0), 0);
    g.reconcile_boss_trial();
    assert!((g.total_damage_dealt - 1000.0).abs() < 0.01);
}

fn click(g: &mut Game, point: Vec2) {
    let d = g.player_frame.delta_to(point);
    let theta = d.length() / GLOBE_RADIUS;
    let screen = d * (theta.sin() / theta);
    g.aim_fire_cooldown = 0.0;
    g.set_aim_input(screen.x, screen.y, true, true, false);
    g.update_aim_trainer(DT, DT, false);
}

#[test]
fn sealed_weakpoint_is_hidden_and_not_consumed_until_exposed() {
    let mut g = encounter(BossKind::VoidPrism, 123, false);
    let target = Game::boss_weakpoint_pos(g.boss.as_ref().unwrap());
    g.build_draw_buffers();
    assert!(!g.aim_target_buf.iter().any(|t| t.kind == 3.0));
    click(&mut g, target);
    assert_eq!(g.boss.as_ref().unwrap().weakpoint_cooldown, 0.0);
    assert_eq!(g.total_damage_dealt, 0.0);
    assert_eq!(g.aim_hits, 0);
    assert!(!g.aim_hovering_target);
    g.player.altitude = 1.0;
    g.advance_boss_trial(g.boss_trial_left());
    g.build_draw_buffers();
    assert!(g.aim_target_buf.iter().any(|t| t.kind == 3.0));
    click(&mut g, target);
    assert!(g.boss.as_ref().unwrap().weakpoint_cooldown > 0.0);
    assert_eq!(g.aim_hits, 1);
    assert_ne!(g.audio_event_bits & AUDIO_WEAKPOINT_CRIT, 0);
    g.reconcile_boss_trial();
    assert!((g.total_damage_dealt - (3000.0 - g.boss.as_ref().unwrap().hp)).abs() < 0.01);
}

#[test]
fn sealed_counter_interrupts_and_ricochets_cannot_farm_crit_rewards() {
    for kind in [
        BossKind::MirrorSovereign,
        BossKind::ChronoEclipse,
        BossKind::PrismLattice,
    ] {
        let mut g = encounter(kind, 54, false);
        g.inventory.levels[ShardKind::Refract.as_index()] = 1;
        let boss = g.boss.as_mut().unwrap();
        let target = match kind {
            BossKind::MirrorSovereign => {
                boss.aim_charge = 0.8;
                boss.pos
            }
            BossKind::ChronoEclipse => {
                boss.phase = 1;
                boss.lunar_prisms[0] = (boss.pos + Vec2::Y * 40.0, true);
                boss.lunar_prisms[0].0
            }
            _ => Game::lattice_relay_pos(boss, 0),
        };
        for _ in 0..8 {
            click(&mut g, target);
        }
        let boss = g.boss.as_ref().unwrap();
        match kind {
            BossKind::MirrorSovereign => {
                assert_eq!(boss.aim_charge, 0.0);
                assert!(boss.stun_timer > 0.0);
            }
            BossKind::ChronoEclipse => assert!(!boss.lunar_prisms[0].1),
            _ => assert!(boss.spoke_disabled[0] > 0.0),
        }
        assert_eq!(boss.hp, boss.max_hp);
        assert_eq!(g.aim_hits, 0);
        assert_eq!(g.aim_combo, 0);
        assert_eq!(g.surge_energy, 0.0);
        assert_eq!(g.overdrive_charge, 0.0);
        assert_eq!(g.total_damage_dealt, 0.0);
        assert_eq!(g.audio_event_bits & AUDIO_WEAKPOINT_CRIT, 0);
        assert!(g.pulses.is_empty());
    }
}

#[test]
fn core_powers_respect_seal_floors() {
    for core in 0..4 {
        let mut g = encounter(BossKind::Hydra, 1337, false);
        g.set_prism_core(core);
        g.boss.as_mut().unwrap().pos = Vec2::new(80.0, 0.0);
        g.set_burst_input(true);
        g.update_burst();
        g.update_wing(true);
        assert_eq!(g.boss.as_ref().unwrap().lobe_hp, [1000.0; 3]);
    }
}

#[test]
fn sealed_rift_burst_preserves_stun_and_route_rewards_but_grants_no_damage() {
    for kind in [BossKind::Hydra, BossKind::Sentinel] {
        let mut g = encounter(kind, 1337, false);
        g.enable_rush();
        g.wave_timer = RIFT_DELAY;
        g.update_rifts(g.player.pos);
        for i in 0..3 {
            let node = g.rift_screen_pos(i) - g.screen_size * 0.5;
            g.move_player_frame(unproject_globe_offset(node));
            g.update_rifts(g.player.pos);
        }
        assert_eq!(g.rush_links(), 1);
        assert!(g.surge_energy > 0.0);
        let boss = g.boss.as_ref().unwrap();
        assert!(boss.stun_timer >= 1.0);
        assert_eq!(boss.hp, boss.max_hp);
        if kind == BossKind::Hydra {
            assert_eq!(boss.lobe_hp, [1000.0; 3]);
        }
        g.reconcile_boss_trial();
        assert_eq!(g.total_damage_dealt, 0.0);
    }
}

#[test]
fn secondary_beams_credit_actual_stun_damage_and_stop_at_the_seal_floor() {
    for kind in [BossKind::Hydra, BossKind::VoidPrism, BossKind::Sentinel] {
        let mut g = encounter(kind, 82, true);
        let b = g.boss.as_ref().unwrap();
        let target = if kind == BossKind::Hydra {
            Game::hydra_lobe_pos(b, 0)
        } else {
            b.pos
        };
        assert!(!g.damage_boss_with_secondary_beam(g.player.pos, target, 8.0, 100.0));
        g.player.altitude = 1.0;
        g.advance_boss_trial(g.boss_trial_left());
        let before = g.total_damage_dealt;
        assert!(g.damage_boss_with_secondary_beam(g.player.pos, target, 8.0, 100.0));
        g.reconcile_boss_trial();
        assert!((g.total_damage_dealt - before - 175.0).abs() < 0.01);
        assert!(g.damage_boss_with_secondary_beam(g.player.pos, target, 8.0, 1e9));
        g.reconcile_boss_trial();
        assert!((g.total_damage_dealt - 1000.0).abs() < 0.01);
        assert_eq!(g.boss_trial_phase(), 4);
        assert!(!g.damage_boss_with_secondary_beam(g.player.pos, target, 8.0, 1e9));
    }
}

#[test]
fn rush_all_four_max_fusions_and_lethal_area_damage_must_play_every_seal() {
    for (start, w, h) in [
        (30.0, 390.0, 844.0),
        (90.0, 1366.0, 768.0),
        (150.0, 760.0, 360.0),
    ] {
        let mut g = Game::new(w, h, 77);
        g.enable_rush();
        g.time = start;
        overpowered(&mut g);
        let mut rounds = 0;
        for _ in 0..(18 * 60) {
            // Keep the focus on the trial itself, including auto-targeting,
            // movement, dash state, real boss AI, and final death handling.
            g.leveling_up = false;
            g.xp = 0;
            g.player.iframe_timer = 5.0;
            let mut input = Vec2::ZERO;
            if g.boss_trial_phase() == 1 {
                rounds = rounds.max(g.boss_trial_round());
                let zone = g.boss_sanctuary(0);
                let target = if zone.inner > 0.0 {
                    zone.center + Vec2::Y * (zone.inner + zone.radius) * 0.5
                } else {
                    zone.center
                };
                if target.length() > 12.0 {
                    input = target.normalize();
                }
            }
            g.set_input(input.x, input.y);
            g.damage_boss_area(g.player.pos, 1800.0, 1e9, 1.0);
            g.update(DT);
            assert_ne!(g.boss_trial_phase(), 3);
            if g.boss_kills_count() > 0 {
                break;
            }
        }
        assert_eq!(rounds, 3);
        assert_eq!(g.boss_kills_count(), 1);
        assert_eq!(g.boss_trial_phase(), 0);
        assert!(!g.dead);
        assert!((9.0..18.0).contains(&(g.time - start)));
        eprintln!("rush {start}: three seals, kill in {:.2}s", g.time - start);
    }
}

#[test]
fn rush_retreat_and_survival_expiry_still_end_a_locked_encounter() {
    let mut g = Game::new(1366.0, 768.0, 189);
    g.enable_rush();
    g.time = 32.0;
    g.update_rush_boss_window();
    g.update_boss(BOSS_TELEGRAPH_TIME);
    assert_eq!(g.boss_trial_phase(), 1);
    g.time = 60.0;
    g.update(DT);
    assert_eq!(g.boss_trial_phase(), 0);
    assert!(!g.boss_active());
    g.time = 160.0;
    g.update_rush_boss_window();
    g.update_boss(BOSS_TELEGRAPH_TIME);
    assert_eq!(g.boss_trial_phase(), 1);
    g.time = RUSH_LENGTH;
    g.update(DT);
    assert!(g.is_victory());
    assert_eq!(g.boss_kills_count(), 0);
}
