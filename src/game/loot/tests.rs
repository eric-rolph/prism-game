use super::*;

fn game(seed: u32) -> Game {
    Game::new(1366.0, 768.0, seed)
}
fn have(g: &mut Game, artifact: Artifact) {
    g.accept_artifact(artifact as u8);
    assert!(g.has_artifact(artifact));
}
fn shard(g: &mut Game, k: ShardKind) {
    g.leveling_up = true;
    g.level_choices = [Some(UpgradeOffer::Shard(k)), None, None];
    g.select_shard(0);
}

#[test]
fn one_pick_can_queue_a_branch_vault_chest_and_rank_without_losing_any() {
    let mut g = game(71);
    g.rank = 3;
    g.inventory.upgrade(ShardKind::Halo);
    g.inventory.upgrade(ShardKind::Mirror);
    g.xp = g.xp_needed();
    g.check_for_level_up();
    assert_eq!(g.rank, 4);
    g.pending_relic_chests = 1;
    g.xp = g.xp_needed();
    shard(&mut g, ShardKind::PhaseStep);
    assert!(g.bonus_hand());
    assert_eq!(g.level_choice(0), 2);
    assert_eq!(g.level_choice(1), 3);
    assert_eq!(g.level_choice_type(2), 4);
    assert_eq!(g.banish_charges(), 0);
    assert_eq!(g.reroll_charges(), 0);
    let hand = g.level_choices;
    g.banish_level_choice(0);
    g.reroll_level_up();
    assert_eq!(hand, g.level_choices);
    g.select_shard(1);
    assert_eq!(g.ascension(1), 2);
    assert_eq!(g.level_choice_type(0), 4);
    assert!(!g.relic_chest_active());
    g.select_shard(0);
    assert_eq!(g.artifact_bits().count_ones(), 1);
    assert!(g.relic_chest_active());
    g.select_shard(0);
    assert!(!g.relic_chest_active());
    assert_eq!(g.rank, 5);
    assert!(g.leveling_up);
    assert_eq!(g.upgrade_pick_count(), 4);
}

#[test]
fn trading_does_not_enable_a_second_ascension_at_tier_three() {
    let mut g = game(19);
    for k in [ShardKind::Split, ShardKind::Lens, ShardKind::Chromatic] {
        shard(&mut g, k);
    }
    assert_eq!(g.level_choice_type(0), 3);
    g.select_shard(2);
    assert_eq!(g.traded_weapons(), 1 << 2);
    assert_eq!(g.artifact_bits().count_ones(), 1);
    for _ in 0..5 {
        shard(&mut g, ShardKind::Split);
    }
    assert_eq!(g.fusion_tier(2), 3);
    assert_eq!(g.ascension(2), 0);
    assert!(!g.leveling_up);
}

#[test]
fn seeded_vaults_ignore_particle_rng_and_never_repeat_owned_items() {
    let mut early_mythics = 0;
    for seed in 0..128 {
        let mut g = game(seed);
        let mut replay = game(seed);
        for id in 0..4 {
            for session in [&mut g, &mut replay] {
                session.loot.pending_weapon = Some(id);
                session.check_for_level_up();
                session.select_shard(2);
            }
        }
        for rank in VAULTS {
            g.rng.next_u32();
            for session in [&mut g, &mut replay] {
                session.rank = rank;
                session.loot.pending_vault = true;
                session.check_for_level_up();
                let mut bits = session.artifact_bits();
                for slot in 0..3 {
                    let id = session.level_choice(slot);
                    assert_eq!(session.level_choice_type(slot), 4);
                    assert!((0..12).contains(&id));
                    assert_eq!(bits & (1 << id), 0);
                    bits |= 1 << id;
                }
            }
            assert_eq!(g.level_choices, replay.level_choices);
            if rank == 4 && g.level_choice(0) >= 8 {
                early_mythics += 1;
            }
            if rank == 25 {
                assert!(g.level_choice(0) >= 8);
            }
            g.select_shard(0);
            replay.select_shard(0);
        }
        assert_eq!(g.artifact_bits().count_ones(), 9);
    }
    assert!(early_mythics > 10 && early_mythics < 50);
}

#[test]
fn loaded_dice_stacks_with_relic_chests_and_preview_caps_at_six() {
    let mut g = game(68);
    have(&mut g, LoadedDice);
    shard(&mut g, ShardKind::Frost);
    assert_eq!(g.inventory.level(ShardKind::Frost), 2);
    g.relic_chest_active = true;
    shard(&mut g, ShardKind::Frost);
    assert_eq!(g.inventory.level(ShardKind::Frost), 5);
    g.relic_chest_active = true;
    shard(&mut g, ShardKind::Frost);
    assert_eq!(g.inventory.level(ShardKind::Frost), 6);
}

#[test]
fn glass_and_phoenix_have_a_real_cost_and_resurrect_only_once() {
    let mut g = game(79);
    have(&mut g, BlackGlass);
    have(&mut g, Phoenix);
    assert_eq!(g.player.max_hp, 50.0);
    assert_eq!(g.global_damage_mult(), 2.6);
    g.player.hp = -40.0;
    g.death_cause = Some(DamageSource::Projectile);
    g.update(0.016);
    assert!(!g.is_dead());
    assert_eq!(g.player.hp, 100.0);
    assert!(g.phoenix_spent() && g.death_cause.is_none());
    g.player.hp = -1.0;
    g.update(0.016);
    assert!(g.is_dead());
}

#[test]
fn freeze_threshold_uses_spawn_health_and_thunderhead_raises_it() {
    let mut g = game(12);
    have(&mut g, IceNine);
    g.loot.frost_timer = 10.0;
    g.spawn_enemy_near_pos(EnemyKind::Drone, Vec2::new(90.0, 0.0));
    g.time = 750.0;
    let e = &mut g.enemies[0];
    e.spawn_hp = 40.0;
    e.hp = 18.0;
    e.slow_timer = 1.0;
    g.update_artifacts(0.01);
    assert_eq!(g.enemies[0].hp, 18.0);
    g.inventory.upgrade(ShardKind::Echo);
    g.inventory.upgrade(ShardKind::Arc);
    g.update_artifacts(0.01);
    assert_eq!(g.enemies[0].hp, 0.0);
}

#[test]
fn kill_and_pickup_triggers_are_bounded_and_dont_recurse() {
    let mut g = game(5);
    for k in [Afterburner, GraveBloom, HarvestMoon, StolenHour] {
        have(&mut g, k);
    }
    g.player.dash_cooldown = 2.0;
    g.overdrive_charge = 0.0;
    for _ in 0..500 {
        g.artifact_kill(Vec2::X * 250.0);
    }
    assert_eq!(g.player.dash_cooldown, 0.0);
    assert_eq!(g.overdrive_charge, 1.0);
    assert_eq!(g.fusion_haste(), 1.25);
    g.deadeye_timer = 2.0;
    assert_eq!(g.fusion_haste(), 2.5);
    assert_eq!(g.loot.blooms.len(), 8);
    g.update_artifacts(0.31);
    assert!(g.loot.blooms.is_empty());
    g.player.hp = 20.0;
    g.drop_xp_burst(Vec2::X * 120.0, 5, 3, 14.0);
    g.artifact_gems(39);
    assert_eq!(g.player.hp, 26.0);
    assert!(g
        .gems
        .iter()
        .all(|gem| globe_distance(gem.pos, g.player.pos) < 15.0));
    g.artifact_gems(1);
    assert_eq!(g.player.hp, 32.0);
}

#[test]
fn offensive_artifacts_fire_real_salvos_and_consume_incoming_fire() {
    let mut g = game(2);
    for k in [Doppelganger, ForbiddenPrism, RailChoir, VoidMirror] {
        have(&mut g, k);
    }
    assert_eq!(g.active_evolution_bits().count_ones(), 3);
    g.spawn_enemy_near_pos(EnemyKind::Brute, Vec2::X * 170.0);
    g.enemies[0].hp = 1e7;
    for d in [150.0, 410.0] {
        g.projectiles.push(Projectile {
            pos: Vec2::X * d,
            vel: Vec2::ZERO,
            life: 0.0,
            damage: 10.0,
            radius: 5.0,
        });
    }
    g.update_artifacts(0.01);
    assert_eq!(g.projectiles.len(), 1);
    assert!(g.beams.len() >= KALEIDOSCOPE_BEAMS + 8);
    let count = g.beams.len();
    for _ in 0..4 {
        g.artifact_salvo();
    }
    assert!(g.beams.len() >= count + 3);
    assert!(g.enemies[0].hp < 1e7);
}

#[test]
fn afterburner_cannot_chain_invulnerable_dashes_through_a_single_swarm() {
    let mut g = game(82);
    have(&mut g, Afterburner);
    g.player.dash_cooldown = 2.0;
    for _ in 0..25 {
        g.artifact_kill(Vec2::ZERO);
    }
    assert_eq!(g.player.dash_cooldown, 0.0);
    g.player.dash_cooldown = 2.0;
    g.time += 0.6;
    for _ in 0..1000 {
        g.artifact_kill(Vec2::ZERO);
    }
    assert_eq!(g.player.dash_cooldown, 2.0);
    g.time += 1.1;
    for _ in 0..25 {
        g.artifact_kill(Vec2::ZERO);
    }
    assert_eq!(g.player.dash_cooldown, 0.0);
}
