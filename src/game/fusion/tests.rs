use super::*;

const DT: f32 = 1.0 / 60.0;

fn game() -> Game {
    Game::new(1366.0, 768.0, 2026)
}

fn grant(g: &mut Game, id: usize, levels: [u8; 3]) {
    for (kind, level) in RECIPES[id].into_iter().zip(levels) {
        g.inventory.levels[kind.as_index()] = level;
    }
}

fn target(g: &mut Game, x: f32, y: f32) {
    let pos = g.player_frame.endpoint(Vec2::new(x, y));
    g.spawn_enemy_near_pos(EnemyKind::Brute, pos);
}

#[test]
fn relic_preview_matches_actual_pick_and_distinct_shards_are_required() {
    for id in 0..4 {
        let mut g = game();
        grant(&mut g, id, [6, 0, 0]);
        assert_eq!(g.fusion_tier(id as u8), 0);
        grant(&mut g, id, [1, 1, 0]);
        assert_eq!(g.fusion_tier(id as u8), 1);
        grant(&mut g, id, [1, 4, 1]);
        assert_eq!(g.fusion_tier(id as u8), 2);
        g.leveling_up = true;
        g.focus_fusion(id as i32);
        g.level_choices[0] = Some(UpgradeOffer::Shard(RECIPES[id][0]));
        assert_eq!(g.fusion_preview(id as u8, 0), 2);
        g.relic_chest_active = true;
        assert_eq!(g.fusion_preview(id as u8, 0), 3);
        g.select_shard(0);
        assert_eq!(g.fusion_tier(id as u8), 3);
        assert_eq!(g.fusion_focus(), -1);
    }
}

#[test]
fn lobby_pin_steers_first_hand_for_every_core_then_locks_during_combat() {
    for core in 0..4 {
        for (id, recipe) in RECIPES.iter().enumerate() {
            let mut g = game();
            g.set_prism_core(core);
            g.focus_fusion(id as i32);
            g.update(DT);
            g.focus_fusion(-1);
            assert_eq!(g.fusion_focus(), id as i32);
            g.xp = g.xp_needed();
            g.check_for_level_up();
            assert!(g.level_choices.iter().any(|o| matches!(
                o, Some(UpgradeOffer::Shard(k)) if recipe.contains(k) && g.inventory.level(*k) == 0
            )));
            g.focus_fusion(-1);
            assert_eq!(g.fusion_focus(), -1);
        }
    }
}

#[test]
fn pin_is_prospective_and_preserves_distinct_drafts_and_banishes() {
    let mut g = game();
    g.leveling_up = true;
    g.roll_draft();
    let hand = g.level_choices;
    g.focus_fusion(0);
    assert_eq!(g.level_choices, hand);
    g.inventory.banish(ShardKind::Echo);
    for _ in 0..50 {
        g.roll_draft();
        let [a, b, c] = g.level_choices;
        assert!(a != b && a != c && b != c);
        assert!(g.level_choices.iter().any(|o| matches!(
            o,
            Some(UpgradeOffer::Shard(ShardKind::Arc | ShardKind::Frost))
        )));
        assert!(!g
            .level_choices
            .contains(&Some(UpgradeOffer::Shard(ShardKind::Echo))));
    }
    g.inventory.banish(ShardKind::Frost);
    assert_eq!(g.fusion_focus(), -1);
    g.focus_fusion(99);
    assert_eq!(g.fusion_focus(), -1);
    assert_eq!(g.fusion_ingredient(99, 0), -1);
}

#[test]
fn every_starter_can_unlock_a_weapon_on_the_first_draft() {
    for core in 0..4 {
        let mut g = game();
        g.set_prism_core(core);
        g.roll_draft();
        assert!((0..4).any(|id| (0..3).any(|s| g.fusion_preview(id, s) == 1)));
    }
}

#[test]
fn lightning_jumps_and_slows_but_cannot_chain_back_to_a_lone_boss() {
    let mut g = game();
    grant(&mut g, 0, [1, 1, 0]);
    target(&mut g, 110.0, 0.0);
    target(&mut g, 245.0, 0.0);
    g.update_fusions(DT);
    assert!(g.enemies[0].slow_timer > 1.0);
    assert_eq!(g.enemies[1].slow_timer, 0.0);
    for _ in 0..6 {
        g.update_fusions(DT);
    }
    assert!(g.enemies[1].slow_timer > 1.0);

    let mut g = game();
    grant(&mut g, 0, [4, 2, 2]);
    g.time = SENTINEL_SPAWN_TIME;
    g.maybe_spawn_sentinel();
    let boss = g.boss.as_mut().unwrap();
    boss.state = BossState::Active;
    boss.pos = Vec2::X * 180.0;
    let hp = boss.hp;
    g.update_fusions(DT);
    let after = g.boss.as_ref().unwrap().hp;
    assert!(after < hp);
    for _ in 0..45 {
        g.update_fusions(DT);
    }
    assert_eq!(g.boss.as_ref().unwrap().hp, after);
}

#[test]
fn dash_forks_from_every_blade_and_the_orbit_contracts() {
    let mut g = game();
    grant(&mut g, 0, [1, 0, 1]);
    grant(&mut g, 1, [3, 3, 2]);
    g.update_fusions(DT);
    target(&mut g, 200.0, 0.0);
    g.enemies[0].hp = 100_000.0;
    g.player.dash_timer = 0.1;
    g.update_fusions(DT);
    assert_ne!(g.audio_event_bits & (1 << 24), 0);
    assert_eq!(g.beams.len(), 6 * 5);
    g.player.dash_timer = 0.0;
    for _ in 0..20 {
        g.update_fusions(DT);
    }
    g.build_draw_buffers();
    let outer = g
        .circles()
        .iter()
        .filter(|c| {
            (9.0..10.0).contains(&c.shape) && (Vec2::new(c.x, c.y) - g.camera).length() > 230.0
        })
        .count();
    assert_eq!(outer, 6);
    for _ in 0..30 {
        g.update_fusions(DT);
    }
    g.build_draw_buffers();
    assert!(g
        .circles()
        .iter()
        .filter(|c| (9.0..10.0).contains(&c.shape))
        .all(|c| (Vec2::new(c.x, c.y) - g.camera).length() < 150.0));
}

#[test]
fn eventide_draws_in_a_pack_then_fires_the_solar_corona_once() {
    for sun in [false, true] {
        let mut g = game();
        grant(&mut g, 3, [1, 1, 0]);
        if sun {
            grant(&mut g, 2, [1, 0, 1]);
        }
        target(&mut g, 200.0, 0.0);
        target(&mut g, 200.0, 85.0);
        for e in &mut g.enemies {
            e.hp = 10000.0;
        }
        for _ in 0..60 {
            g.update_fusions(DT);
        }
        assert!(globe_distance(g.enemies[0].pos, g.enemies[1].pos) < 10.0);
        let hp = g.enemies[0].hp;
        let mut bursts = 0;
        for _ in 0..25 {
            g.audio_event_bits = 0;
            g.update_fusions(DT);
            if g.audio_event_bits & (1 << 26) != 0 {
                bursts += 1;
            }
        }
        assert_eq!(bursts, 1);
        assert!(g.enemies[0].hp < hp - 500.0);
        g.build_draw_buffers();
        let suns = g
            .circles()
            .iter()
            .filter(|c| (10.0..11.0).contains(&c.shape))
            .count();
        assert_eq!(suns, if sun { 3 } else { 0 });
    }
}
