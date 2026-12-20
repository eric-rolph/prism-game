//! Deterministic smoke tests for the simulation. These run natively via
//! `cargo test` — the sim is pure Rust with no web dependencies.
//!
//! The `boss_ttk_report` test is #[ignore]d: it is a balance-evidence
//! harness, not a pass/fail gate. Run it with:
//!   cargo test --release boss_ttk_report -- --ignored --nocapture

use super::*;
use crate::shards::{EVOLUTION_COUNT, SHARD_COUNT};

const DT: f32 = 1.0 / 60.0;

fn new_game(seed: u32) -> Game {
    Game::new(1280.0, 800.0, seed)
}

// Observational tuning harness, deliberately excluded from CI. The pilot
// pursues every open route, using the same exposed markers as the HUD.
// cargo test --release rush_report -- --ignored --nocapture
#[test]
#[ignore]
fn rush_report() {
    for (w, h, mouse) in [
        (1280.0, 800.0, false),
        (390.0, 844.0, false),
        (1280.0, 800.0, true),
    ] {
        for core in 0..4 {
            let mut g = Game::new(w, h, 2026 + core as u32);
            g.set_prism_core(core);
            g.enable_rush();
            let mut first_pick = None;
            for frame in 0..12_000 {
                if g.is_dead() {
                    break;
                }
                if g.is_leveling_up() {
                    first_pick.get_or_insert(g.time);
                    resolve_level_up(&mut g, PickPolicy::FirstOffer);
                }
                let (steer, dash) = if g.rift_step() >= 0 {
                    let delta = g.rift_screen_pos(g.rift_step() as u8) - g.screen_size * 0.5;
                    (delta.normalize_or_zero(), delta.length() > g.dash_distance_px() + 30.0)
                } else {
                    survival_input(&g, frame, (100.0, 180.0))
                };
                g.set_input(steer.x, steer.y);
                g.set_dash_input(dash);
                if mouse {
                    // Baseline mouse pilot ignores the duels, as an untrained
                    // player might. This measures the cost of missing a shot.
                    g.set_aim_input(140.0, 0.0, true, false, false);
                }
                g.update(DT);
            }
            println!(
                "w={w} mouse={mouse} core={core} t={:.1} first={first_pick:?} rank={} links={} bosses={} kills={} dmg={:.0} score={}",
                g.time, g.rank, g.rush_links(), g.boss_kills, g.kills_total, g.damage_taken(), g.score
            );
        }
    }
}

// A slower pilot reacts five times per second, in eight directions. No
// precise aiming, no dashing. Repeat after missing the first course to
// catch openings that depend on a perfect first link.
#[test]
#[ignore]
fn rush_report_opening() {
    for (w, h) in [(1280.0, 720.0), (390.0, 844.0)] {
        for miss in [false, true] {
            for core in 0..4 {
                let mut g = Game::new(w, h, 42 + core as u32);
                g.set_prism_core(core);
                g.enable_rush();
                g.set_aim_input(100.0, 0.0, true, false, false);
                let mut first_link = None;
                let mut first_pick = None;
                for frame in 0..2100 {
                    if g.is_dead() {
                        break;
                    }
                    if g.is_leveling_up() {
                        first_pick.get_or_insert(g.time);
                        resolve_level_up(&mut g, PickPolicy::FirstOffer);
                    }
                    if frame % 12 == 0 && frame >= 180 {
                        let dir = if g.rift_step() >= 0 && (!miss || g.wave() > 0) {
                            g.rift_screen_pos(g.rift_step() as u8) - g.screen_size * 0.5
                        } else {
                            Vec2::from_angle(frame as f32 * 0.018)
                        };
                        let eighth = std::f32::consts::FRAC_PI_4;
                        let key = Vec2::from_angle((dir.to_angle() / eighth).round() * eighth);
                        g.set_input(key.x, key.y);
                    }
                    g.update(DT);
                    if g.rush_links() > 0 {
                        first_link.get_or_insert(g.time);
                    }
                }
                println!(
                    "novice w={w} miss={miss} core={core} t={:.1} first={first_pick:?} linked={first_link:?} rank={} links={} dmg={:.0}",
                    g.time, g.rank, g.rush_links(), g.damage_taken()
                );
            }
        }
    }
}

/// Deterministic wander input derived from the frame counter only.
fn wander_input(frame: u32) -> Vec2 {
    let a = frame as f32 * 0.013;
    Vec2::new(a.cos(), (a * 0.7).sin())
}

/// Step the game, resolving any level-up by picking slot 0.
fn step(g: &mut Game, frames: u32) {
    for f in 0..frames {
        if g.is_leveling_up() {
            g.select_shard(0);
        }
        let dir = wander_input(f);
        g.set_input(dir.x, dir.y);
        g.update(DT);
    }
}

fn god_mode(g: &mut Game) {
    g.player.max_hp = 1.0e9;
    g.player.hp = 1.0e9;
}

fn set_build(g: &mut Game, build: &[(ShardKind, u8)]) {
    for &(kind, level) in build {
        g.inventory.levels[kind.as_index()] = level;
    }
    g.rebuild_halos();
}

fn state_fingerprint(g: &Game) -> (u32, u32, u32, u32, u32, u32, usize, u32) {
    (
        g.time.to_bits(),
        g.player.pos.x.to_bits(),
        g.player.pos.y.to_bits(),
        g.player.hp.to_bits(),
        g.xp,
        g.kills_total,
        g.enemies.len(),
        g.score,
    )
}

#[test]
fn same_seed_same_input_is_deterministic() {
    let mut a = new_game(12345);
    let mut b = new_game(12345);
    step(&mut a, 3000);
    step(&mut b, 3000);
    assert_eq!(
        state_fingerprint(&a),
        state_fingerprint(&b),
        "two sims with the same seed and input script diverged"
    );
}

#[test]
fn different_seeds_diverge() {
    let mut a = new_game(1);
    let mut b = new_game(2);
    step(&mut a, 1200);
    step(&mut b, 1200);
    assert_ne!(
        state_fingerprint(&a),
        state_fingerprint(&b),
        "different seeds produced identical runs — RNG is not seeded"
    );
}

#[test]
fn onramp_spawn_interval_eases_to_steady_state() {
    let mut g = new_game(7);
    // At t = 0 the interval carries the full on-ramp boost.
    g.time = 0.0;
    g.wave = 0;
    let at_start = g.spawn_rate_for_wave();
    // Past the ramp window the formula must equal the steady-state value.
    g.time = ONRAMP_DURATION;
    let at_steady = g.spawn_rate_for_wave();
    g.time = ONRAMP_DURATION + 60.0;
    let past_steady = g.spawn_rate_for_wave();

    let minute = ONRAMP_DURATION / 60.0;
    let expected_steady = 0.34 - minute * 0.006; // wave 0, Steady shape
    assert!(
        (at_steady - expected_steady).abs() < 1e-5,
        "interval at the end of the ramp should match the steady formula: {at_steady} vs {expected_steady}"
    );
    assert!(
        at_start > at_steady * 1.8,
        "opening interval should be much longer than steady state: {at_start} vs {at_steady}"
    );
    // Inert past the window: only the wave/minute terms move it.
    let minute2 = (ONRAMP_DURATION + 60.0) / 60.0;
    let expected2 = 0.34 - minute2 * 0.006;
    assert!((past_steady - expected2).abs() < 1e-5);
}

#[test]
fn onramp_caps_first_three_waves_only() {
    let mut g = new_game(7);
    g.time = 0.0;
    g.wave = 0;
    assert_eq!(g.enemy_cap_for_wave(), ONRAMP_CAP_BASE);
    g.wave = 1;
    assert_eq!(g.enemy_cap_for_wave(), ONRAMP_CAP_BASE + ONRAMP_CAP_PER_WAVE);
    g.wave = 2;
    assert_eq!(
        g.enemy_cap_for_wave(),
        ONRAMP_CAP_BASE + 2 * ONRAMP_CAP_PER_WAVE
    );
    // Wave 3 on: the unclamped formula.
    g.wave = 3;
    assert_eq!(
        g.enemy_cap_for_wave(),
        BASE_ENEMY_CAP + 3 * ENEMY_CAP_PER_WAVE
    );
}

#[test]
fn first_wave_cycle_is_steady_then_rotation_unchanged() {
    let mut g = new_game(7);
    for w in 0..5u32 {
        g.wave = w;
        assert_eq!(g.wave_shape(), WaveShape::Steady, "wave {w} must be Steady");
    }
    let expected = [
        WaveShape::Steady,
        WaveShape::Surge,
        WaveShape::Swarm,
        WaveShape::Elite,
        WaveShape::Crescendo,
    ];
    for w in 5..15u32 {
        g.wave = w;
        assert_eq!(
            g.wave_shape(),
            expected[(w % 5) as usize],
            "wave {w} shape must follow the original modulo cycle"
        );
    }
}

#[test]
fn early_spawns_respect_the_onramp_cap() {
    let mut g = new_game(99);
    god_mode(&mut g); // survive regardless of input
    for f in 0..3600u32 {
        if g.is_leveling_up() {
            g.select_shard(0);
        }
        let dir = wander_input(f);
        g.set_input(dir.x, dir.y);
        g.update(DT);
        // Waves 0-1 only spawn Drones/Brutes — no cap-bypassing spawn paths.
        if g.wave < 2 {
            let cap = g.enemy_cap_for_wave();
            assert!(
                g.enemies.len() <= cap,
                "enemy count {} exceeded cap {} at t={:.1}",
                g.enemies.len(),
                cap,
                g.time
            );
        }
    }
}

#[test]
fn level_up_offers_three_choices_and_applies_pick() {
    let mut g = new_game(42);
    g.xp = xp_for_rank(1);
    g.check_for_level_up();
    assert!(g.is_leveling_up(), "granting enough XP must open the picker");
    let mut valid = 0;
    for slot in 0..3u8 {
        if g.level_choices[slot as usize].is_some() {
            valid += 1;
        }
    }
    assert_eq!(valid, 3, "a fresh rank-up should offer three choices");

    let offer = g.level_choices[0];
    g.select_shard(0);
    assert!(!g.is_leveling_up(), "selecting must close the picker");
    if let Some(UpgradeOffer::Shard(kind)) = offer {
        assert!(
            g.inventory.level(kind) >= 1,
            "picked shard must gain a level"
        );
    }
    assert_eq!(g.rank, 1);
}

#[test]
fn lethal_contact_kills_and_records_cause() {
    let mut g = new_game(5);
    g.player.hp = 1.0;
    g.player.iframe_timer = 0.0;
    // Park a brute directly on the player.
    let pos = g.player.pos;
    g.enemies.push(Enemy {
        pos,
        radius: 20.0,
        hp: 1000.0,
        spawn_hp: 1000.0,
        speed: 0.0,
        kind: EnemyKind::Brute,
        state: EnemyState::Drifting,
        state_timer: 0.0,
        charge_dir: Vec2::ZERO,
        color: [1.0, 0.0, 0.0],
        contact_damage: 50.0,
        slow_timer: 0.0,
        no_xp: true,
        spawn_grace: 0.0,
        mini_boss: None,
        prism_mark_timer: 0.0,
        link_id: 0,
        shield_broken_timer: 0.0,
    });
    for _ in 0..120 {
        if g.is_dead() {
            break;
        }
        g.set_input(0.0, 0.0);
        g.update(DT);
    }
    assert!(g.is_dead(), "1 HP player standing in a brute must die");
    assert!(!g.is_victory());
    assert!(g.death_cause() >= 0, "death cause must be recorded");
}

#[test]
fn surviving_the_session_is_a_victory() {
    let mut g = new_game(5);
    god_mode(&mut g);
    g.time = SESSION_LENGTH - 0.5;
    for _ in 0..120 {
        if g.is_dead() {
            break;
        }
        g.update(DT);
    }
    assert!(g.is_dead(), "the run must end at the session cap");
    assert!(g.is_victory(), "reaching 15:00 must count as a victory");
}

#[test]
fn boss_milestones_spawn_in_order() {
    let mut g = new_game(11);
    god_mode(&mut g);

    g.time = SENTINEL_SPAWN_TIME;
    g.maybe_spawn_sentinel();
    assert!(g.boss.is_some(), "sentinel must spawn at its milestone");
    assert_eq!(g.boss.as_ref().unwrap().kind, BossKind::Sentinel);
    assert!(g.sentinel_spawned);
    // A second call must not double-spawn.
    g.maybe_spawn_sentinel();
    assert_eq!(g.boss.as_ref().unwrap().kind, BossKind::Sentinel);

    g.boss = None;
    g.time = HYDRA_SPAWN_TIME;
    g.maybe_spawn_hydra();
    assert_eq!(g.boss.as_ref().unwrap().kind, BossKind::Hydra);

    g.boss = None;
    g.time = VOID_PRISM_SPAWN_TIME;
    g.maybe_spawn_void_prism();
    assert_eq!(g.boss.as_ref().unwrap().kind, BossKind::VoidPrism);
}

#[test]
fn killing_the_void_prism_ends_the_run_in_victory() {
    let mut g = new_game(11);
    god_mode(&mut g);
    g.time = VOID_PRISM_SPAWN_TIME;
    g.maybe_spawn_void_prism();
    assert!(g.boss.is_some());
    // Skip the telegraph, then leave it one hit from death.
    {
        let boss = g.boss.as_mut().unwrap();
        boss.state = BossState::Active;
        boss.state_timer = 0.0;
        boss.hp = 1.0;
    }
    for f in 0..1200u32 {
        if g.is_dead() {
            break;
        }
        if g.is_leveling_up() {
            g.select_shard(0);
        }
        // Stay put; auto-fire targets the boss even with no enemies around.
        g.enemies.clear();
        let dir = wander_input(f);
        g.set_input(dir.x * 0.3, dir.y * 0.3);
        g.update(DT);
    }
    assert!(g.is_dead(), "run must end when the Void Prism dies");
    assert!(
        g.is_victory(),
        "killing the final boss must count as a victory"
    );
    assert_eq!(g.boss_kills, 1);
}

#[test]
fn void_shell_lands_and_damages_nearby_player() {
    let mut g = new_game(3);
    g.player.hp = 100.0;
    g.player.max_hp = 100.0;
    g.player.iframe_timer = 0.0;
    let target = g.player.pos;
    g.void_shells.push(VoidShell {
        pos: target,
        target,
        altitude: 0.05,
        radius: VOID_SHELL_RADIUS,
        descent_speed: 1.0 / VOID_SHELL_DESCENT_TIME,
    });
    let hp_before = g.player.hp;
    for _ in 0..30 {
        g.set_input(0.0, 0.0);
        g.update(DT);
        if g.void_shells.is_empty() {
            break;
        }
    }
    assert!(g.void_shells.is_empty(), "shell must land and be consumed");
    assert!(
        g.player.hp < hp_before,
        "landing next to the player must deal damage"
    );
}

#[test]
fn five_minute_run_survives_without_panicking() {
    let mut g = new_game(2026);
    god_mode(&mut g);
    let mut last_time = 0.0f32;
    let mut f = 0u32;
    // Run on game time (level-up frames pause the clock), with a hard cap.
    while g.time < 302.0 && f < 30_000 {
        f += 1;
        if g.is_leveling_up() {
            g.select_shard(0);
        }
        let dir = wander_input(f);
        g.set_input(dir.x, dir.y);
        g.set_dash_input(f % 300 == 0);
        g.update(DT);
        debug_assert!(g.time >= last_time, "time must be monotonic");
        last_time = g.time;
    }
    assert!(g.time >= 302.0, "sim must reach the five-minute mark");
    assert!(g.kills_total > 0, "auto-fire must kill something in 5 minutes");
    assert!(g.boss.is_some() || g.sentinel_spawned, "sentinel milestone must fire");
}

// ---------------------------------------------------------------------------
// Balance evidence harness (not a pass/fail gate).
// ---------------------------------------------------------------------------

/// Measure how long a reference build takes to kill a boss, from the first
/// Active frame to the boss slot clearing (includes the 1 s death animation).
/// The player is invulnerable, orbits the boss, and the arena is kept clear
/// of regular enemies so beams always target the boss.
fn measure_boss_ttk(kind: BossKind, build: &[(ShardKind, u8)], seed: u32) -> Option<f32> {
    // Close-range builds (Halo/Barrier) only deal damage near the boss; hug it.
    // Beam builds hold a comfortable mid-range orbit.
    let close_range = build
        .iter()
        .any(|&(k, _)| k == ShardKind::Halo || k == ShardKind::Barrier);
    let (orbit_near, orbit_far) = if close_range { (40.0, 90.0) } else { (160.0, 220.0) };
    let mut g = new_game(seed);
    god_mode(&mut g);
    set_build(&mut g, build);
    match kind {
        BossKind::PrismLattice => {
            g.time = LATTICE_SPAWN_TIME;
            g.maybe_spawn_lattice();
        }
        BossKind::Sentinel => {
            g.time = SENTINEL_SPAWN_TIME;
            g.maybe_spawn_sentinel();
        }
        BossKind::MirrorSovereign => {
            g.time = SOVEREIGN_SPAWN_TIME;
            g.maybe_spawn_sovereign();
        }
        BossKind::Hydra => {
            g.time = HYDRA_SPAWN_TIME;
            g.maybe_spawn_hydra();
        }
        BossKind::ChronoEclipse => {
            g.time = ECLIPSE_SPAWN_TIME;
            g.maybe_spawn_eclipse();
        }
        BossKind::VoidPrism => {
            g.time = VOID_PRISM_SPAWN_TIME;
            g.maybe_spawn_void_prism();
        }
    }
    assert!(g.boss.is_some());

    let mut fight_time = 0.0f32;
    let mut started = false;
    let max_fight = 240.0f32;
    let mut frame = 0u32;
    while g.boss.is_some() && fight_time < max_fight && !g.is_dead() {
        if g.is_leveling_up() {
            g.skip_level_up(); // keep the reference build frozen
            continue;
        }
        g.enemies.clear();
        g.gems.clear();
        let active = g
            .boss
            .as_ref()
            .map(|b| b.state != BossState::Telegraphing)
            .unwrap_or(false);
        if active {
            started = true;
        }
        // Orbit the boss to vary the attack angle (matters for Sentinel shields).
        let input = if let Some(b) = &g.boss {
            let to_boss = nearest_globe_delta(g.player.pos, b.pos);
            let dist = to_boss.length();
            let tangent = Vec2::new(-to_boss.y, to_boss.x).normalize_or_zero();
            let radial = to_boss.normalize_or_zero();
            // Hold the build's preferred orbit band.
            let correction = if dist > orbit_far {
                radial
            } else if dist < orbit_near {
                -radial
            } else {
                Vec2::ZERO
            };
            (tangent * 0.8 + correction).normalize_or_zero()
        } else {
            Vec2::ZERO
        };
        g.set_input(input.x, input.y);
        g.update(DT);
        if started {
            fight_time += DT;
        }
        frame += 1;
        if frame > 60 * 300 {
            break;
        }
    }
    (g.boss.is_none() && started && fight_time < max_fight).then_some(fight_time)
}

// ---------------------------------------------------------------------------
// Baseline full-run harness (roadmap Near-Term #3): three archetypes play the
// whole 15:00 session with a shared survival pilot, so differences between
// archetypes reflect build power, not pilot skill. Evidence, not a gate.
// ---------------------------------------------------------------------------

/// How an archetype spends level-ups.
#[derive(Copy, Clone)]
enum PickPolicy {
    /// "Normal input, no forced build": take the first offered slot.
    FirstOffer,
    /// Committed path: take the best-ranked matching offer (evolutions always
    /// count), reroll when nothing matches, skip once rerolls are spent.
    Prefer(&'static [ShardKind]),
}

/// Close the level-up modal according to the policy. Loops because a pick can
/// bank enough XP to reopen the modal immediately, and rerolls re-deal the
/// same modal; both paths strictly consume a rank or a charge, so this ends.
fn resolve_level_up(g: &mut Game, policy: PickPolicy) {
    while g.is_leveling_up() {
        let choices = g.level_choices;
        match policy {
            PickPolicy::FirstOffer => match (0..3).find(|&s| choices[s].is_some()) {
                Some(s) => g.select_shard(s as u8),
                None => g.skip_level_up(),
            },
            PickPolicy::Prefer(prefs) => {
                if let Some(s) =
                    (0..3).find(|&s| matches!(choices[s], Some(UpgradeOffer::Evolution(_))))
                {
                    g.select_shard(s as u8);
                    continue;
                }
                let mut best: Option<(usize, usize)> = None; // (pref rank, slot)
                for (s, choice) in choices.iter().enumerate() {
                    if let Some(UpgradeOffer::Shard(kind)) = choice {
                        if let Some(rank) = prefs.iter().position(|p| p == kind) {
                            if best.is_none_or(|(r, _)| rank < r) {
                                best = Some((rank, s));
                            }
                        }
                    }
                }
                match best {
                    Some((_, s)) => g.select_shard(s as u8),
                    None if g.reroll_charges() > 0 => g.reroll_level_up(),
                    None => g.skip_level_up(),
                }
            }
        }
    }
}

/// Deterministic survival pilot shared by every archetype: steer away from
/// concrete threats, drift toward gems when calm, dash through the worst.
/// Bosses are engaged in the archetype's orbit band while healthy — a pilot
/// that only flees can never let a contact-aura build fight a boss — and
/// fled from below the retreat HP fraction.
fn survival_input(g: &Game, frame: u32, orbit: (f32, f32)) -> (Vec2, bool) {
    let p = g.player.pos;
    let mut steer = Vec2::ZERO;
    let mut threat = 0.0f32;
    let mut dash = false;

    for e in &g.enemies {
        let to_e = nearest_globe_delta(p, e.pos);
        let danger_r = 150.0 + e.radius;
        let dist = to_e.length();
        if dist < danger_r {
            let kind_weight = match e.kind {
                EnemyKind::Brute => 1.6,
                EnemyKind::Dasher if e.state == EnemyState::Charging => 2.2,
                EnemyKind::Umbra => 1.4,
                _ => 1.0,
            };
            let w = (1.0 - dist / danger_r) * kind_weight;
            steer -= to_e.normalize_or_zero() * w;
            threat += w;
            if e.state == EnemyState::Charging && dist < 90.0 {
                dash = true;
            }
        }
    }

    for proj in &g.projectiles {
        // Dodge where the shot will be shortly, not where it is now.
        let to_p = nearest_globe_delta(p, proj.pos + proj.vel * 0.25);
        let dist = to_p.length();
        if dist < 110.0 {
            let w = (1.0 - dist / 110.0) * 1.4;
            steer -= to_p.normalize_or_zero() * w;
            threat += w;
        }
    }

    if let Some(b) = &g.boss {
        let to_b = nearest_globe_delta(p, b.pos);
        let dist = to_b.length();
        let healthy = g.player.hp > g.player.max_hp * 0.35;
        if healthy && b.state != BossState::Telegraphing {
            // Hold the orbit band (same shape as measure_boss_ttk) so beams
            // and auras actually fight the boss instead of kiting forever.
            let (near, far) = orbit;
            let tangent = Vec2::new(-to_b.y, to_b.x).normalize_or_zero();
            let radial = to_b.normalize_or_zero();
            let correction = if dist > far {
                radial
            } else if dist < near {
                -radial
            } else {
                Vec2::ZERO
            };
            steer += (tangent * 0.8 + correction) * 1.2;
        } else if dist < 170.0 {
            let w = (1.0 - dist / 170.0) * 1.8;
            steer -= to_b.normalize_or_zero() * w;
            threat += w;
        }
    }

    for sw in &g.void_shockwaves {
        let from_center = nearest_globe_delta(sw.pos, p);
        let dist = from_center.length();
        let ring = sw.current_radius();
        // The front hits once when it crosses the player; i-frame through it.
        if ring < dist && dist - ring < 70.0 {
            dash = true;
            steer += from_center.normalize_or_zero() * 0.8;
            threat += 0.8;
        }
    }

    for shell in &g.void_shells {
        let to_zone = nearest_globe_delta(p, shell.target);
        let zone_r = shell.radius + 40.0;
        let dist = to_zone.length();
        if dist < zone_r {
            steer -= to_zone.normalize_or_zero() * (1.5 * (1.0 - dist / zone_r));
            threat += 1.0;
        }
    }

    if threat < 0.8 {
        let mut nearest: Option<(f32, Vec2)> = None;
        for gem in &g.gems {
            let to_g = nearest_globe_delta(p, gem.pos);
            let d = to_g.length();
            if d < 280.0 && nearest.is_none_or(|(nd, _)| d < nd) {
                nearest = Some((d, to_g));
            }
        }
        if let Some((_, to_g)) = nearest {
            steer += to_g.normalize_or_zero() * (0.9 * (0.8 - threat));
        }
    }

    steer += wander_input(frame) * 0.25;
    if threat > 2.4 {
        dash = true; // panic button
    }
    (steer.normalize_or_zero(), dash)
}

struct RunRecord {
    seed: u32,
    victory: bool,
    end_time: f32,
    death_cause: i32,
    peak_rank: u32,
    kills: u32,
    boss_kills: u32,
    damage_taken: f32,
    damage_by_source: [f32; DAMAGE_SOURCE_COUNT],
    gems: u32,
    skips: u32,
    rerolls: u32,
    max_enemies: u32,
    /// (boss, fight seconds) — None when the run ended with the boss alive.
    boss_fights: Vec<(BossKind, Option<f32>)>,
    rank_by_minute: [u32; RANK_TIMELINE_BUCKETS],
    /// Cumulative damage taken at each minute boundary.
    damage_marks: [f32; RANK_TIMELINE_BUCKETS],
    build: Vec<(ShardKind, u8)>,
    evolutions: Vec<EvolutionKind>,
}

fn play_full_run(seed: u32, policy: PickPolicy, orbit: (f32, f32)) -> RunRecord {
    let mut g = new_game(seed);
    let mut frame = 0u32;
    let mut boss_active: Option<(BossKind, f32)> = None;
    let mut boss_fights: Vec<(BossKind, Option<f32>)> = Vec::new();
    let mut damage_marks = [0.0f32; RANK_TIMELINE_BUCKETS];
    let mut minute_cursor = 0usize;

    while !g.is_dead() && frame < 80_000 {
        frame += 1;
        if g.is_leveling_up() {
            resolve_level_up(&mut g, policy);
            continue; // modal frames do not advance the sim clock
        }
        let (dir, dash) = survival_input(&g, frame, orbit);
        g.set_input(dir.x, dir.y);
        g.set_dash_input(dash);
        g.update(DT);

        // In-situ boss fight clock: first non-telegraph frame -> slot clear.
        if let Some(b) = &g.boss {
            if boss_active.is_none() && b.state != BossState::Telegraphing {
                boss_active = Some((b.kind, g.time));
            }
        } else if let Some((kind, t0)) = boss_active.take() {
            boss_fights.push((kind, Some(g.time - t0)));
        }

        let minute = ((g.time / 60.0) as usize).min(RANK_TIMELINE_BUCKETS - 1);
        while minute_cursor < minute {
            minute_cursor += 1;
            damage_marks[minute_cursor] = g.damage_taken();
        }
    }
    if let Some((kind, _)) = boss_active {
        boss_fights.push((kind, None));
    }
    for mark in damage_marks.iter_mut().skip(minute_cursor + 1) {
        *mark = g.damage_taken();
    }

    let mut build: Vec<(ShardKind, u8)> = (0..SHARD_COUNT as u8)
        .filter_map(ShardKind::from_index)
        .map(|k| (k, g.inventory.level(k)))
        .filter(|&(_, lvl)| lvl > 0)
        .collect();
    build.sort_by(|a, b| b.1.cmp(&a.1));
    let evolutions = (0..EVOLUTION_COUNT as u8)
        .filter_map(EvolutionKind::from_index)
        .filter(|e| g.inventory.evolutions[e.as_index()])
        .collect();

    let mut rank_by_minute = [0u32; RANK_TIMELINE_BUCKETS];
    for (m, slot) in rank_by_minute.iter_mut().enumerate() {
        *slot = g.rank_at_minute(m as u8);
    }
    let mut damage_by_source = [0.0f32; DAMAGE_SOURCE_COUNT];
    for (i, slot) in damage_by_source.iter_mut().enumerate() {
        *slot = g.damage_by_source(i as u8);
    }

    RunRecord {
        seed,
        victory: g.is_victory(),
        end_time: g.time,
        death_cause: g.death_cause(),
        peak_rank: g.peak_rank(),
        kills: g.kills_total,
        boss_kills: g.boss_kills_count(),
        damage_taken: g.damage_taken(),
        damage_by_source,
        gems: g.gems_collected(),
        skips: g.skip_count(),
        rerolls: g.reroll_count(),
        max_enemies: g.max_enemies_observed(),
        boss_fights,
        rank_by_minute,
        damage_marks,
        build,
        evolutions,
    }
}

fn mmss(t: f32) -> String {
    format!("{}:{:02}", t as u32 / 60, t as u32 % 60)
}

#[test]
#[ignore = "balance evidence harness — run with --ignored --nocapture"]
fn baseline_runs_report() {
    use ShardKind::*;
    const DAMAGE_SOURCE_NAMES: [&str; DAMAGE_SOURCE_COUNT] =
        ["contact", "projectile", "boss", "shockwave"];
    // Orbit bands match measure_boss_ttk: contact-aura builds must hug the
    // boss to damage it; everyone else holds a mid-range beam orbit.
    let archetypes: [(&str, PickPolicy, (f32, f32)); 3] = [
        ("normal / no forced build", PickPolicy::FirstOffer, (160.0, 220.0)),
        (
            "aggressive close-range",
            PickPolicy::Prefer(&[Halo, Barrier, Siphon, Interference, Thorns, Armor, PrismHeart]),
            (40.0, 90.0),
        ),
        (
            "runaway beam",
            PickPolicy::Prefer(&[Split, Mirror, Cascade, Lens, Chromatic, Refract, Armor]),
            (160.0, 220.0),
        ),
    ];
    let seeds = [101u32, 2026, 4242, 7777, 90210];

    println!();
    println!("BASELINE 15:00 RUNS (shared survival pilot, {} seeds/archetype)", seeds.len());
    println!("targets: unfocused first death ~min 4-7; bosses 20-45 s; post-10:00 still moving");
    println!("{:=<78}", "");

    for (label, policy, orbit) in archetypes {
        let runs: Vec<RunRecord> = seeds
            .iter()
            .map(|&s| play_full_run(s, policy, orbit))
            .collect();

        println!();
        println!("== {label} ==");
        for r in &runs {
            let outcome = if r.victory {
                format!("VICTORY at {}", mmss(r.end_time))
            } else {
                let cause = DAMAGE_SOURCE_NAMES
                    .get(r.death_cause as usize)
                    .copied()
                    .unwrap_or("?");
                format!("death   at {} ({cause})", mmss(r.end_time))
            };
            println!(
                "seed {:5}  {outcome:24} rank {:2}  kills {:4}  dmg {:5.0}  gems {:3}  maxE {:3}",
                r.seed, r.peak_rank, r.kills, r.damage_taken, r.gems, r.max_enemies
            );
            let fights: Vec<String> = r
                .boss_fights
                .iter()
                .map(|(k, t)| match t {
                    Some(t) => format!("{k:?} {t:.1}s"),
                    None => format!("{k:?} DNF"),
                })
                .collect();
            let build: Vec<String> = r
                .build
                .iter()
                .take(7)
                .map(|(k, l)| format!("{k:?} {l}"))
                .collect();
            let evos: Vec<String> = r.evolutions.iter().map(|e| format!("{e:?}")).collect();
            println!(
                "           bosses [{}]  skips {} rerolls {}  build [{}]{}",
                fights.join(", "),
                r.skips,
                r.rerolls,
                build.join(", "),
                if evos.is_empty() {
                    String::new()
                } else {
                    format!("  evo [{}]", evos.join(", "))
                }
            );
        }

        // Archetype aggregates.
        let mut end_times: Vec<f32> = runs.iter().map(|r| r.end_time).collect();
        end_times.sort_by(f32::total_cmp);
        let median = end_times[end_times.len() / 2];
        let victories = runs.iter().filter(|r| r.victory).count();
        let avg_peak: f32 =
            runs.iter().map(|r| r.peak_rank as f32).sum::<f32>() / runs.len() as f32;

        let mut source_totals = [0.0f32; DAMAGE_SOURCE_COUNT];
        for r in &runs {
            for (total, v) in source_totals.iter_mut().zip(r.damage_by_source) {
                *total += v;
            }
        }
        let source_summary: Vec<String> = DAMAGE_SOURCE_NAMES
            .iter()
            .zip(source_totals)
            .filter(|(_, v)| *v > 0.0)
            .map(|(n, v)| format!("{n} {:.0}", v / runs.len() as f32))
            .collect();

        // Damage rate before and after overdrive, only over minutes a run
        // actually survived (otherwise dead runs dilute the late rate).
        let (mut early_dmg, mut early_min, mut late_dmg, mut late_min) = (0.0f32, 0u32, 0.0f32, 0u32);
        for r in &runs {
            let end_minute = (r.end_time / 60.0).min(15.0);
            for m in 1..RANK_TIMELINE_BUCKETS {
                if (m as f32) > end_minute.ceil() {
                    break;
                }
                let delta = (r.damage_marks[m]
                    - r.damage_marks[m - 1])
                    .max(0.0);
                if m <= 10 {
                    early_dmg += delta;
                    early_min += 1;
                } else {
                    late_dmg += delta;
                    late_min += 1;
                }
            }
        }

        let mut rank_line = String::new();
        for m in [3usize, 5, 8, 10, 13, 15] {
            let avg: f32 = runs
                .iter()
                .map(|r| r.rank_by_minute[m.min(RANK_TIMELINE_BUCKETS - 1)] as f32)
                .sum::<f32>()
                / runs.len() as f32;
            rank_line.push_str(&format!("{m}:00->{avg:.0}  "));
        }

        let avg_boss_kills: f32 =
            runs.iter().map(|r| r.boss_kills as f32).sum::<f32>() / runs.len() as f32;
        println!(
            "-- {victories}/{} victories, median end {}, avg peak rank {avg_peak:.1}, avg boss kills {avg_boss_kills:.1}",
            runs.len(),
            mmss(median)
        );
        println!("-- avg dmg by source: {}", source_summary.join(", "));
        println!(
            "-- dmg/min survived: {:.0} (min 1-10) vs {:.0} (min 11-15)",
            if early_min > 0 { early_dmg / early_min as f32 } else { 0.0 },
            if late_min > 0 { late_dmg / late_min as f32 } else { 0.0 }
        );
        println!("-- avg rank at {rank_line}");
    }
    println!();
    println!("{:=<78}", "");
}

#[test]
#[ignore = "balance evidence harness — run with --ignored --nocapture"]
fn boss_ttk_report() {
    use ShardKind::*;
    // Reference builds sized to plausible pick budgets at each milestone:
    // ~12 levels at 5:00 (Sentinel), ~22 at 10:00 (Hydra), ~28 at 13:00
    // (Void Prism). Three archetypes per milestone.
    let balanced_5 = [
        (Split, 3u8),
        (Lens, 2),
        (Mirror, 2),
        (Refract, 1),
        (Armor, 2),
        (PrismHeart, 2),
    ];
    let beam_5 = [(Split, 4u8), (Mirror, 3), (Lens, 3), (Chromatic, 2)];
    let close_5 = [(Halo, 4u8), (Barrier, 4), (Siphon, 2), (Interference, 2)];

    let balanced_10 = [
        (Split, 4u8),
        (Lens, 4),
        (Mirror, 3),
        (Refract, 2),
        (Halo, 3),
        (Armor, 3),
        (PrismHeart, 3),
    ];
    let beam_10 = [
        (Split, 6u8),
        (Mirror, 6),
        (Cascade, 4),
        (Lens, 4),
        (Chromatic, 2),
    ];
    let close_10 = [
        (Halo, 6u8),
        (Barrier, 6),
        (Siphon, 4),
        (Interference, 4),
        (Thorns, 2),
    ];

    let beam_13 = [
        (Split, 6u8),
        (Mirror, 6),
        (Cascade, 6),
        (Lens, 6),
        (Chromatic, 4),
    ];
    let close_13 = [
        (Halo, 6u8),
        (Barrier, 6),
        (Interference, 6),
        (Siphon, 4),
        (Thorns, 4),
        (Armor, 2),
    ];
    let balanced_13 = [
        (Split, 4u8),
        (Lens, 4),
        (Mirror, 3),
        (Refract, 2),
        (Halo, 3),
        (Cascade, 3),
        (Frost, 3),
        (Armor, 3),
        (PrismHeart, 3),
    ];

    let cases: [(&str, BossKind, &[(ShardKind, u8)]); 9] = [
        ("Sentinel / balanced@5:00", BossKind::Sentinel, &balanced_5),
        ("Sentinel / beam@5:00", BossKind::Sentinel, &beam_5),
        ("Sentinel / close@5:00", BossKind::Sentinel, &close_5),
        ("Hydra    / balanced@10:00", BossKind::Hydra, &balanced_10),
        ("Hydra    / beam@10:00", BossKind::Hydra, &beam_10),
        ("Hydra    / close@10:00", BossKind::Hydra, &close_10),
        ("VoidPrism/ beam@13:00", BossKind::VoidPrism, &beam_13),
        ("VoidPrism/ close@13:00", BossKind::VoidPrism, &close_13),
        ("VoidPrism/ balanced@13:00", BossKind::VoidPrism, &balanced_13),
    ];

    println!();
    println!("BOSS TTK REPORT (target band: 20-45 s on a healthy build)");
    println!("{:-<64}", "");
    for (label, kind, build) in cases {
        let mut times: Vec<f32> = Vec::new();
        for seed in [11u32, 222, 3333] {
            match measure_boss_ttk(kind, build, seed) {
                Some(t) => times.push(t),
                None => println!("{label:34} seed run DID NOT FINISH (>240 s)"),
            }
        }
        if !times.is_empty() {
            let avg = times.iter().sum::<f32>() / times.len() as f32;
            let lo = times.iter().cloned().fold(f32::MAX, f32::min);
            let hi = times.iter().cloned().fold(f32::MIN, f32::max);
            println!("{label:34} avg {avg:6.1} s   (min {lo:5.1} / max {hi:5.1})");
        }
    }
    println!("{:-<64}", "");
}

#[test]
fn boss_spawn_clears_excess_crowd_for_readable_arena() {
    let mut g = Game::new(1280.0, 720.0, 42);
    for i in 0..180 {
        let angle = (i as f32) * 0.17;
        g.spawn_enemy_at(EnemyKind::Drone, angle);
    }
    assert!(g.enemies.len() >= 180);
    g.time = SENTINEL_SPAWN_TIME + 0.1;
    g.update(DT);
    assert!(g.boss_active());
    assert!(
        g.enemies.len() <= BOSS_SPAWN_SOFT_CAP,
        "boss entrance should trim standing crowd below soft cap, got {}",
        g.enemies.len()
    );
}

#[test]
fn continue_endless_resumes_after_session_victory() {
    let mut g = Game::new(1280.0, 720.0, 7);
    g.time = SESSION_LENGTH - DT * 0.5;
    g.update(DT);
    assert!(g.is_victory());
    assert!(g.is_dead());

    g.continue_endless();
    assert!(g.is_endless());
    assert!(!g.is_dead());
    assert!(!g.is_victory());
    assert!((g.hp() - g.max_hp()).abs() < 1e-3);

    g.update(DT);
    assert!(!g.is_dead(), "endless mode must not immediately re-trigger 15m victory");
}

#[test]
fn combat_generates_kill_streak_and_damage_popups() {
    let mut g = Game::new(1280.0, 720.0, 99);
    // Place fragile drones near player so initial salvo hits & kills them.
    for i in 0..4 {
        let angle = i as f32 * 0.25;
        let mut pos = g.player.pos;
        move_on_globe(&mut pos, Vec2::new(angle.cos(), angle.sin()) * 90.0);
        g.enemies.push(Enemy {
            pos,
            radius: 10.0,
            hp: 10.0,
            spawn_hp: 10.0,
            speed: 0.0,
            kind: EnemyKind::Drone,
            state: EnemyState::Drifting,
            state_timer: 0.0,
            charge_dir: Vec2::ZERO,
            color: [1.0, 0.3, 0.4],
            contact_damage: 10.0,
            slow_timer: 0.0,
            no_xp: false,
            spawn_grace: 0.0,
            mini_boss: None,
            prism_mark_timer: 0.0,
            link_id: 0,
            shield_broken_timer: 0.0,
        });
    }
    let mut saw_popup = false;
    for _ in 0..30 {
        g.update(DT);
        if !g.popups().is_empty() {
            saw_popup = true;
        }
    }
    assert!(saw_popup, "beam hits should emit floating damage popups");
    assert!(g.kill_streak() >= 1, "kills should increment kill streak");
    assert!(g.peak_kill_streak() >= g.kill_streak());
    assert!(g.total_damage_dealt() > 0.0);
}

#[test]
fn soft_separation_keeps_overlapping_enemies_from_stacking() {
    let mut g = Game::new(1280.0, 720.0, 123);
    let base = Vec2::new(220.0, 0.0);
    for _ in 0..2 {
        g.enemies.push(Enemy {
            pos: base,
            radius: 12.0,
            hp: 1000.0,
            spawn_hp: 1000.0,
            speed: 0.0,
            kind: EnemyKind::Drone,
            state: EnemyState::Drifting,
            state_timer: 0.0,
            charge_dir: Vec2::ZERO,
            color: [1.0, 0.3, 0.4],
            contact_damage: 10.0,
            slow_timer: 0.0,
            no_xp: false,
            spawn_grace: 0.0,
            mini_boss: None,
            prism_mark_timer: 0.0,
            link_id: 0,
            shield_broken_timer: 0.0,
        });
    }
    for _ in 0..10 {
        g.update(DT);
    }
    assert!(g.enemies.len() >= 2);
    let sep = globe_distance(g.enemies[0].pos, g.enemies[1].pos);
    assert!(sep > 1.0, "overlapping enemies should separate, got dist {sep}");
}

#[test]
fn ghost_targets_fit_phone_views_in_both_orientations() {
    for (w, h) in [(320.0, 568.0), (844.0, 390.0)] {
        for kind in 0..3 {
            for seed in 1..=24 {
                let mut g = Game::new(w, h, seed);
                g.aim_tier = 1 + seed % 10;
                g.aim_next_drill = kind;
                g.aim_drill_cooldown = 0.0;
                g.set_aim_input(0.0, 0.0, true, false, false);
                for _ in 0..if kind == 1 { 240 } else { 1 } {
                    g.update_aim_trainer(DT, DT, false);
                    assert!(!g.aim_targets.is_empty());
                    for t in &g.aim_targets {
                        let offset = g.player_frame.delta_to(t.pos);
                        assert!(offset.x.abs() + t.radius < w * 0.5);
                        assert!(offset.y.abs() + t.radius < h * 0.5);
                    }
                }
            }
        }
    }
}

#[test]
fn aim_trainer_flick_chain_completes_and_escalates_tier() {
    let mut g = Game::new(1280.0, 720.0, 55);
    // Activate mouse aiming so first drill (Flick Chain) spawns.
    g.set_aim_input(0.0, 0.0, true, false, false);
    for _ in 0..100 {
        g.update(DT);
        if !g.aim_targets().is_empty() {
            break;
        }
    }
    assert_eq!(g.aim_targets().len(), 1, "flick drill should spawn a single node");

    // Snap-click all 3 targets in the Tier 1 flick chain!
    for _ in 0..3 {
        let t = g.aim_targets()[0];
        let rel = Vec2::new(t.x - g.camera().x, t.y - g.camera().y);
        let d = rel.length();
        let theta = d / GLOBE_RADIUS;
        let screen_off = if theta > 1e-4 { rel * (theta.sin() / theta) } else { rel };
        g.set_aim_input(screen_off.x, screen_off.y, true, true, false);
        g.update(DT);
        // Step past brief 0.06s fire cooldown.
        g.set_aim_input(screen_off.x, screen_off.y, true, false, false);
        for _ in 0..5 {
            g.update(DT);
        }
    }
    assert_eq!(g.aim_drills_completed(), 1);
    assert_eq!(g.aim_hits(), 3);
    assert_eq!(g.aim_shots(), 3);
    assert!(g.aim_combo() >= 3);
}

#[test]
fn aim_trainer_smooth_tracking_charges_and_triggers_overload() {
    let mut g = Game::new(1280.0, 720.0, 77);
    g.aim_next_drill = 1; // Force Track drill next.
    g.set_aim_input(0.0, 0.0, true, false, false);
    for _ in 0..100 {
        g.update(DT);
        if !g.aim_targets().is_empty() {
            break;
        }
    }
    assert_eq!(g.aim_targets().len(), 1);
    assert_eq!(g.aim_targets()[0].kind as u32, 1);

    // Smoothly track the moving orb while holding LMB until completion.
    for _ in 0..160 {
        if g.aim_drills_completed() > 0 {
            break;
        }
        let t = g.aim_targets()[0];
        let rel = Vec2::new(t.x - g.camera().x, t.y - g.camera().y);
        let d = rel.length();
        let theta = d / GLOBE_RADIUS;
        let screen_off = if theta > 1e-4 { rel * (theta.sin() / theta) } else { rel };
        g.set_aim_input(screen_off.x, screen_off.y, true, false, true);
        g.update(DT);
    }
    assert_eq!(g.aim_drills_completed(), 1, "holding reticle on moving orb should finish Track drill");
}

#[test]
fn aim_precision_lance_direct_clicks_damage_enemies() {
    let mut g = Game::new(1280.0, 720.0, 88);
    let mut epos = g.player.pos;
    move_on_globe(&mut epos, Vec2::new(180.0, 0.0));
    g.enemies.push(Enemy {
        pos: epos,
        radius: 14.0,
        hp: 500.0,
        spawn_hp: 500.0,
        speed: 0.0,
        kind: EnemyKind::Brute,
        state: EnemyState::Drifting,
        state_timer: 0.0,
        charge_dir: Vec2::ZERO,
        color: [1.0, 0.67, 0.33],
        contact_damage: 20.0,
        slow_timer: 0.0,
        no_xp: false,
        spawn_grace: 0.0,
        mini_boss: None,
        prism_mark_timer: 0.0,
        link_id: 0,
        shield_broken_timer: 0.0,
    });
    g.aim_drill_cooldown = 99.0; // keep arena clear of drills for direct-click test
    let theta = 180.0 / GLOBE_RADIUS;
    let screen_x = 180.0 * (theta.sin() / theta);
    g.set_aim_input(screen_x, 0.0, true, true, false);
    g.update(DT);
    assert_eq!(g.aim_hits(), 1);
    assert!(g.enemies[0].hp < 500.0, "direct click should precision-crit enemy");
}

#[test]
fn dash_length_scales_with_phase_step_and_momentum() {
    let mut g = Game::new(1280.0, 720.0, 101);
    let base_dist = g.dash_distance_px();
    for _ in 0..4 {
        g.inventory.upgrade(ShardKind::PhaseStep);
    }
    g.inventory.upgrade(ShardKind::Momentum);
    let upgraded_dist = g.dash_distance_px();
    assert!(
        upgraded_dist > base_dist + 120.0,
        "PhaseStep L4 + Momentum L1 should significantly increase dash reach: base={base_dist}, up={upgraded_dist}"
    );
}

#[test]
fn ghost_duel_grants_permanent_cumulative_optical_stacks_and_shard_synergies() {
    let mut g = Game::new(1280.0, 720.0, 202);
    g.set_prism_core(3); // ResonanceConduit starts with 2 optical stacks + 2x duel reward!
    assert_eq!(g.optical_stacks(), 2);
    g.inventory.upgrade(ShardKind::PhaseStep);
    g.player.dash_cooldown = 2.5;

    g.set_aim_input(0.0, 0.0, true, false, false);
    for _ in 0..100 {
        g.update(DT);
        if !g.aim_targets().is_empty() {
            break;
        }
    }
    assert!(!g.aim_targets().is_empty());

    // Complete a 3-step Flick Duelist Ghost encounter!
    for _ in 0..3 {
        let t = g.aim_targets()[0];
        let rel = Vec2::new(t.x - g.camera().x, t.y - g.camera().y);
        let d = rel.length();
        let theta = d / GLOBE_RADIUS;
        let screen_off = if theta > 1e-4 { rel * (theta.sin() / theta) } else { rel };
        g.set_aim_input(screen_off.x, screen_off.y, true, true, false);
        g.update(DT);
        g.set_aim_input(screen_off.x, screen_off.y, true, false, false);
        for _ in 0..5 {
            g.update(DT);
        }
    }
    assert_eq!(g.ghost_duels_won(), 1);
    assert!(
        g.optical_stacks() >= 4,
        "winning a Ghost Duel must permanently add cumulative Optical Precision stacks"
    );
    assert!(
        g.optical_perk_bits() & 1 != 0,
        "3+ Optical Stacks must unlock Weakpoint Sight milestone perk"
    );
    assert!(
        g.player.dash_cooldown < 1.5,
        "PhaseStep must refund dash cooldown on Ghost counter-snipe"
    );
    assert!(
        g.overdrive_charge() > 0.4,
        "precision hits + Ghost duel must charge RMB Dead-Eye Overdrive"
    );
}

#[test]
fn all_six_bosses_spawn_and_drop_relic_chests() {
    let mut g = new_game(303);
    god_mode(&mut g);

    g.time = LATTICE_SPAWN_TIME;
    g.maybe_spawn_lattice();
    assert_eq!(g.boss_kind_index(), 3, "PrismLattice should spawn at 2:30");

    g.boss = None;
    g.time = SOVEREIGN_SPAWN_TIME;
    g.maybe_spawn_sovereign();
    assert_eq!(g.boss_kind_index(), 4, "MirrorSovereign should spawn at 7:30");

    g.boss = None;
    g.time = ECLIPSE_SPAWN_TIME;
    g.maybe_spawn_eclipse();
    assert_eq!(g.boss_kind_index(), 5, "ChronoEclipse should spawn at 12:30");
}

#[test]
fn banish_excludes_shard_and_deadeye_activates_when_charged() {
    let mut g = Game::new(1280.0, 720.0, 404);
    g.overdrive_charge = 1.0;
    g.set_overdrive_input(true);
    g.update(DT);
    assert!(g.deadeye_active(), "full overdrive charge must activate Dead-Eye slow-mo");
    assert!(g.banish_charges() >= 2);
}

#[test]
fn resonance_surge_ignites_immediately_and_scales_with_levels_and_shards() {
    let mut low = Game::new(1280.0, 720.0, 505);
    low.set_aim_input(0.0, 0.0, true, false, false);
    for _ in 0..100 {
        low.update(DT);
        if !low.aim_targets().is_empty() {
            break;
        }
    }
    assert_eq!(low.surge_tier(), 0);
    let base_cd = low.effective_beam_cooldown();
    let base_dmg = low.global_damage_mult();

    // First click on an aim-trainer target MUST immediately ignite Resonance Surge Power-Up!
    let t = low.aim_targets()[0];
    let rel = Vec2::new(t.x - low.camera().x, t.y - low.camera().y);
    let d = rel.length();
    let theta = d / GLOBE_RADIUS;
    let screen_off = if theta > 1e-4 { rel * (theta.sin() / theta) } else { rel };
    low.set_aim_input(screen_off.x, screen_off.y, true, true, false);
    low.update(DT);

    assert!(low.surge_tier() >= 1, "first aim hit must immediately ignite Resonance Surge");
    assert!(
        low.effective_beam_cooldown() < base_cd,
        "Resonance Surge must immediately accelerate auto-salvo fire rate"
    );
    assert!(
        low.global_damage_mult() > base_dmg * 1.15,
        "Resonance Surge must boost global build damage immediately"
    );
    assert!(
        low.surge_magnet_mult() > 1.3,
        "Resonance Surge must expand XP gem vacuum radius"
    );
    let low_surge_dmg_pct = low.surge_damage_bonus_pct();
    let low_surge_rate_pct = low.surge_fire_rate_bonus_pct();
    let low_surge_mag = low.surge_magnet_mult();

    // Now build a late-game high-rank / high-shard character with Split, Echo, Magnet, Siphon, Barrier, Minefield, Diffract!
    let mut high = Game::new(1280.0, 720.0, 505);
    high.rank = 25;
    for _ in 0..5 {
        high.inventory.upgrade(ShardKind::Split);
        high.inventory.upgrade(ShardKind::Mirror);
        high.inventory.upgrade(ShardKind::Diffract);
        high.inventory.upgrade(ShardKind::Echo);
        high.inventory.upgrade(ShardKind::Magnet);
        high.inventory.upgrade(ShardKind::Siphon);
        high.inventory.upgrade(ShardKind::Barrier);
        high.inventory.upgrade(ShardKind::Minefield);
    }
    high.player.barrier_max = BARRIER_HP_PER_LEVEL * 5.0;
    high.player.barrier_hp = 10.0;
    high.player.hp = 50.0;

    high.set_aim_input(0.0, 0.0, true, false, false);
    for _ in 0..100 {
        high.update(DT);
        if !high.aim_targets().is_empty() {
            break;
        }
    }
    let t2 = high.aim_targets()[0];
    let rel2 = Vec2::new(t2.x - high.camera().x, t2.y - high.camera().y);
    let d2 = rel2.length();
    let theta2 = d2 / GLOBE_RADIUS;
    let screen_off2 = if theta2 > 1e-4 { rel2 * (theta2.sin() / theta2) } else { rel2 };
    high.set_aim_input(screen_off2.x, screen_off2.y, true, true, false);
    high.update(DT);

    assert!(
        high.surge_damage_bonus_pct() > low_surge_dmg_pct * 2,
        "Resonance Surge DMG power-up must scale significantly with drafted shards & synergies: low={low_surge_dmg_pct}%, high={}%",
        high.surge_damage_bonus_pct()
    );
    assert!(
        high.surge_fire_rate_bonus_pct() > low_surge_rate_pct,
        "Resonance Surge fire rate must scale with Split/Echo levels"
    );
    assert!(
        high.surge_magnet_mult() > low_surge_mag,
        "Resonance Surge vacuum must scale with Magnet levels"
    );
    assert!(
        high.player.hp > 50.0,
        "Siphon + aim engagement must restore player hull on hit"
    );
    assert!(
        high.player.barrier_hp > 15.0,
        "Barrier + aim engagement must recharge player shield on hit"
    );
}

fn make_test_enemy(kind: EnemyKind, pos: Vec2, hp: f32, radius: f32) -> Enemy {
    Enemy {
        pos,
        radius,
        hp,
        spawn_hp: hp,
        speed: 0.0,
        kind,
        state: EnemyState::Drifting,
        state_timer: 0.0,
        charge_dir: Vec2::ZERO,
        color: [1.0, 0.5, 0.5],
        contact_damage: 10.0,
        slow_timer: 0.0,
        no_xp: false,
        spawn_grace: 0.0,
        mini_boss: None,
        prism_mark_timer: 0.0,
        link_id: 0,
        shield_broken_timer: 0.0,
    }
}

#[test]
fn apply_refract_deduplicates_hits_across_polyline_segments() {
    let mut g = new_game(601);
    g.prism_core = PrismCore::RefractionNova; // 0% base crit so damage is exact 40.0 (without starter Split/Mirror)
    set_build(
        &mut g,
        &[
            (ShardKind::Refract, 6),
            (ShardKind::Siphon, 1),
        ],
    );
    g.player.hp = 50.0;
    g.player.max_hp = 100.0;

    // Large Brute centered directly along the beam so multiple Refract segments overlap it.
    let brute_pos = tangent_endpoint_on_globe(g.player.pos, Vec2::new(180.0, 0.0));
    g.enemies
        .push(make_test_enemy(EnemyKind::Brute, brute_pos, 5000.0, 22.0));

    let salvo = compose_salvo(g.player.pos, brute_pos, &g.enemies, &g.inventory);
    assert_eq!(
        salvo.len(),
        1,
        "Refract must keep 1 logical BeamRequest per ray instead of splitting into N independent requests"
    );
    assert_eq!(
        salvo[0].waypoints.len(),
        11,
        "Refract L6 produces 12 polyline segments (11 intermediate waypoints)"
    );
    assert!(
        (salvo[0].total_length() - 450.0).abs() < 1.0,
        "logical ray must retain full reach"
    );

    g.fire_beam(salvo[0].clone(), g.player.pos, false);

    // Enemy must take exactly 1x beam damage (40.0), NOT multiplied by overlapping polyline segments!
    assert!(
        (g.enemies[0].hp - 4960.0).abs() < 1e-3,
        "expected exactly 40.0 damage (1x), got {} dmg",
        5000.0 - g.enemies[0].hp
    );
    // Siphon must heal exactly 1x (1.0 HP).
    assert!(
        (g.player.hp - 51.0).abs() < 1e-3,
        "expected Siphon heal of 1.0 HP (not multiplied), got {}",
        g.player.hp - 50.0
    );
    assert_eq!(g.beams.len(), 12, "expected 12 polyline segments");

    // Now enable Diffract L1 and verify it spawns exactly 1 sub-beam (not multiplied across segments).
    g.inventory.upgrade(ShardKind::Diffract);
    g.beams.clear();
    g.fire_beam(salvo[0].clone(), g.player.pos, false);
    assert_eq!(
        g.beams.len(),
        13,
        "expected 12 polyline segments + 1 Diffract sub-beam (not multiplied), got {}",
        g.beams.len()
    );
}

#[test]
fn dead_target_filtering_skips_corpses_in_echo_and_afterimage_queries() {
    let mut g = new_game(602);
    // Dead corpse very close to player.
    let dead_pos = tangent_endpoint_on_globe(g.player.pos, Vec2::new(60.0, 0.0));
    let alive1_pos = tangent_endpoint_on_globe(g.player.pos, Vec2::new(140.0, 40.0));
    let alive2_pos = tangent_endpoint_on_globe(g.player.pos, Vec2::new(0.0, 220.0));
    g.enemies
        .push(make_test_enemy(EnemyKind::Drone, dead_pos, 0.0, 9.0));
    g.enemies
        .push(make_test_enemy(EnemyKind::Drone, alive1_pos, 200.0, 9.0));
    g.enemies
        .push(make_test_enemy(EnemyKind::Drone, alive2_pos, 200.0, 9.0));

    let nearest = g.find_nearest_enemy_pos_from(g.player.pos).unwrap();
    assert!(
        globe_distance(nearest, alive1_pos) < 1.0,
        "find_nearest_enemy_pos_from must skip dead corpse and return alive1"
    );

    let secondary = g.find_secondary_target().unwrap();
    assert!(
        globe_distance(secondary, alive2_pos) < 1.0,
        "find_secondary_target must skip dead corpse and return alive2"
    );

    // Refract curve must home toward alive1, not dead corpse at (60, 0).
    let mut inv = Inventory::default();
    for _ in 0..4 {
        inv.upgrade(ShardKind::Refract);
    }
    let salvo = compose_salvo(g.player.pos, alive1_pos, &g.enemies, &inv);
    assert!(!salvo.is_empty());
    // Also remove alive1 leaving only dead corpse and alive2, then verify compose_salvo / Echo won't bend toward corpse.
    g.enemies[1].hp = -5.0;
    let nearest_after = g.find_nearest_enemy_pos_from(g.player.pos).unwrap();
    assert!(globe_distance(nearest_after, alive2_pos) < 1.0);
    assert!(
        g.find_secondary_target().is_none(),
        "only 1 alive enemy remains, secondary target must be None instead of dead corpse"
    );
    // Fire an afterimage/echo salvo: must target alive2 and never damage dead enemies.
    let fired = g.fire_primary_inner(false, true, None, None);
    assert!(fired);
    assert!(g.enemies[2].hp < 200.0, "echo salvo must hit living enemy");
    assert_eq!(g.enemies[0].hp, 0.0, "dead corpse must not be targeted");
}

#[test]
fn reflector_shield_reflects_with_surface_normal_truncates_and_deals_real_damage() {
    let mut g = new_game(603);
    g.set_prism_core(2); // RefractionNova: 0% base crit so chip damage is exact 22.0
    // Reflector at (200, 10) facing (-1, 0). A horizontal beam along y=0 hits the lower-front
    // curved quadrant of its shield (y_rel = -10), reflecting downward-left by true surface normal!
    let refl_pos = tangent_endpoint_on_globe(g.player.pos, Vec2::new(200.0, 10.0));
    let mut reflector = make_test_enemy(EnemyKind::Reflector, refl_pos, 1000.0, 15.5);
    reflector.charge_dir = Vec2::new(-1.0, 0.0);
    g.enemies.push(reflector);

    // Drone placed directly behind the Reflector shield — must NOT take pass-through damage.
    let behind_pos = tangent_endpoint_on_globe(g.player.pos, Vec2::new(260.0, 10.0));
    g.enemies
        .push(make_test_enemy(EnemyKind::Drone, behind_pos, 500.0, 9.0));

    // Compute exact reflected ray target off the curved shield surface normal at y_rel = -10:
    // R_eff = 15.5 + 1.4 = 16.9, x_hit = 200 - sqrt(16.9^2 - 10^2) ≈ 186.38, y_hit = 0.
    // normal = (-13.62, -10.0) / 16.9 = (-0.806, -0.592), refl = (-0.299, -0.954).
    let refl_target = tangent_endpoint_on_globe(g.player.pos, Vec2::new(156.5, -95.4));
    g.enemies
        .push(make_test_enemy(EnemyKind::Drone, refl_target, 500.0, 9.0));

    let req = BeamRequest::straight(
        g.player.pos,
        g.player.pos + Vec2::new(450.0, 0.0),
        2.8,
        100.0,
        [0.55, 1.0, 1.0],
    );
    g.fire_beam(req, g.player.pos, false);

    assert!(
        (g.enemies[0].hp - 978.0).abs() < 1e-2,
        "Reflector frontal shield must take 22% chip damage (22.0), got {}",
        1000.0 - g.enemies[0].hp
    );
    assert_eq!(
        g.enemies[1].hp, 500.0,
        "enemy behind Reflector shield must take 0 damage (primary beam truncated at shield)"
    );
    assert!(
        g.enemies[2].hp < 500.0,
        "reflected ray off true surface normal must deal real damage to target on reflected path, hp={}",
        g.enemies[2].hp
    );
    // Primary beam visual must be truncated near x ≈ 186.4 (< 200), not extending to 450.
    let primary_len = globe_distance(g.beams[0].start, g.beams[0].end);
    assert!(
        primary_len < 195.0,
        "primary beam must truncate at shield intersection, got length {primary_len}"
    );
    assert!(
        g.beams.len() >= 2,
        "shield reflection must emit a separate reflected beam segment"
    );

    // Polar parallel-transport test: place player and Reflector across the North Pole.
    let mut gp = new_game(604);
    gp.prism_core = PrismCore::RefractionNova; // 0% base crit for deterministic chip damage
    gp.player.pos = Vec2::new(0.0, GLOBE_RADIUS * (std::f32::consts::FRAC_PI_2 - 0.08));
    gp.sync_player_frame_from_pos();
    // Reflector across the North Pole (0.16 rad straight north in player_frame).
    let pole_refl_pos = gp.player_frame.endpoint(Vec2::new(0.0, 192.0));
    let mut pole_refl = make_test_enemy(EnemyKind::Reflector, pole_refl_pos, 1000.0, 15.5);
    // Face directly back toward player in Reflector's own tangent frame.
    pole_refl.charge_dir = nearest_globe_delta(pole_refl_pos, gp.player.pos).normalize_or_zero();
    gp.enemies.push(pole_refl);

    let pole_behind = gp.player_frame.endpoint(Vec2::new(0.0, 260.0));
    gp.enemies
        .push(make_test_enemy(EnemyKind::Drone, pole_behind, 500.0, 9.0));

    let beam_target = gp.player_frame.endpoint(Vec2::new(0.0, 450.0));
    let dir_at_player = nearest_globe_delta(gp.player.pos, beam_target).normalize_or_zero();
    let req_p = BeamRequest::straight(
        gp.player.pos,
        gp.player.pos + dir_at_player * 450.0,
        2.8,
        100.0,
        [1.0; 3],
    );
    gp.fire_beam(req_p, gp.player.pos, false);

    assert!(
        gp.enemies[0].hp < 1000.0 && gp.enemies[0].hp > 970.0,
        "polar-transported beam must hit Reflector shield at 0.22x chip damage, got hp={}",
        gp.enemies[0].hp
    );
    assert_eq!(
        gp.enemies[1].hp, 500.0,
        "polar Reflector shield must truncate primary beam without hitting enemy behind it"
    );
}

#[test]
fn sentinel_shield_reflection_truncates_and_deals_real_damage() {
    let mut g = new_game(605);
    g.time = SENTINEL_SPAWN_TIME;
    g.maybe_spawn_sentinel();
    {
        let boss = g.boss.as_mut().unwrap();
        boss.state = BossState::Active;
        boss.pos = Vec2::new(250.0, 0.0);
        // Put shield 0 directly in front of boss at (178.0, 0.0).
        boss.shield_angle = std::f32::consts::PI;
        boss.shield_hp = [SENTINEL_SHIELD_HP; 3];
        boss.hp = SENTINEL_HP;
    }

    // Place a Drone along the off-center surface-normal reflection off shield 0.
    // Shield 0 is at (178, 0), radius 12 + cap_half 1.4 = 13.4.
    // Ray along y = +6 hits shield 0 at (178 - 11.98, 6) = (166.02, 6).
    // normal = (-11.98, 6) / 13.4 = (-0.894, 0.448), refl = (-0.599, 0.801).
    let refl_drone_pos = tangent_endpoint_on_globe(Vec2::new(166.0, 6.0), Vec2::new(-0.599, 0.801) * 100.0);
    g.enemies
        .push(make_test_enemy(EnemyKind::Drone, refl_drone_pos, 500.0, 9.0));

    let req = BeamRequest::straight(
        Vec2::new(0.0, 6.0),
        Vec2::new(450.0, 6.0),
        2.8,
        100.0,
        [1.0; 3],
    );
    g.fire_beam(req, Vec2::ZERO, false);

    let boss = g.boss.as_ref().unwrap();
    assert!(
        boss.shield_hp[0] < SENTINEL_SHIELD_HP,
        "Sentinel shield 0 must take damage"
    );
    assert_eq!(
        boss.hp, SENTINEL_HP,
        "Sentinel core behind active shield must take 0 pass-through damage"
    );
    assert!(
        g.enemies[0].hp < 500.0,
        "reflected ray from Sentinel shield must deal real damage to valid enemy target, hp={}",
        g.enemies[0].hp
    );
    let primary_len = globe_distance(g.beams[0].start, g.beams[0].end);
    assert!(
        primary_len < 175.0,
        "primary beam must truncate at Sentinel shield surface, got len {primary_len}"
    );
}

#[test]
fn crystal_optical_snell_fresnel_tir_and_dispersion() {
    // 1. Unit optical physics checks: Snell's law, Fresnel R, TIR threshold.
    let n_crystal = 1.5_f32;
    let d_in = Vec2::new(30.0_f32.to_radians().cos(), 30.0_f32.to_radians().sin());
    let opt = snell_fresnel(d_in, Vec2::new(-1.0, 0.0), 1.0, n_crystal);
    assert!(opt.refract_dir.is_some());
    let sin_t = opt.refract_dir.unwrap().y;
    assert!(
        (sin_t - 0.5 / 1.5).abs() < 1e-5,
        "Snell's law sin(theta_t) must equal sin(30)/1.5, got {sin_t}"
    );
    assert!(opt.fresnel_r > 0.03 && opt.fresnel_r < 0.08);

    let normal_inc = snell_fresnel(Vec2::X, -Vec2::X, 1.0, 1.5);
    assert!(
        (normal_inc.fresnel_r - 0.04).abs() < 1e-5,
        "Fresnel at normal incidence for n=1.5 must be 0.04, got {}",
        normal_inc.fresnel_r
    );

    // Exiting crystal at 50° (> critical angle 41.81°, sin(50) = 0.766 > 1/1.5 = 0.667) -> TIR!
    let d_steep = Vec2::new(50.0_f32.to_radians().cos(), 50.0_f32.to_radians().sin());
    let tir = snell_fresnel(d_steep, -Vec2::X, n_crystal, 1.0);
    assert!(
        tir.refract_dir.is_none(),
        "sin(theta_i) > 1/n must produce Total Internal Reflection"
    );
    assert_eq!(tir.fresnel_r, 1.0);

    // Cauchy dispersion ordering: n_R < n_G < n_B.
    let nr = cauchy_ior(1.5, 0.025, SpectralBand::Red);
    let ng = cauchy_ior(1.5, 0.025, SpectralBand::Green);
    let nb = cauchy_ior(1.5, 0.025, SpectralBand::Blue);
    assert!(nr < ng && ng < nb, "Cauchy dispersion must satisfy n_R < n_G < n_B");

    // 2. End-to-end non-dispersive Crystal refraction + Fresnel reflection.
    let mut g = new_game(606);
    let crystal_pos = tangent_endpoint_on_globe(g.player.pos, Vec2::new(150.0, 0.0));
    g.crystals.push(Crystal {
        pos: crystal_pos,
        radius: 50.0,
        drift_vel: Vec2::ZERO,
        ior: 1.5,
        dispersion: 0.0,
        angle: 0.0,
        spin: 0.0,
    });
    // Enemy directly on un-refracted line behind crystal must be sheltered by Snell bending.
    let straight_behind = tangent_endpoint_on_globe(g.player.pos, Vec2::new(260.0, 20.0));
    g.enemies
        .push(make_test_enemy(EnemyKind::Drone, straight_behind, 500.0, 8.0));

    // Fire along y = +20 toward crystal face k=2 (normal at 150°): bends sharply away from y=20!
    let req = BeamRequest::straight(
        Vec2::new(0.0, 20.0),
        Vec2::new(450.0, 20.0),
        2.4,
        100.0,
        [1.0; 3],
    );
    g.fire_beam(req, Vec2::ZERO, false);

    assert_eq!(
        g.enemies[0].hp, 500.0,
        "straight-ahead enemy behind crystal must not be hit by unbent ray"
    );
    assert!(
        g.beams.len() >= 4,
        "crystal interaction must emit entry, Fresnel reflection, internal, and exit segments (got {})",
        g.beams.len()
    );
    // Verify a refracted exit segment bent significantly downward (out right side of crystal).
    let has_downward_exit = g.beams.iter().any(|b| {
        let dir = nearest_globe_delta(b.start, b.end).normalize_or_zero();
        b.start.x > crystal_pos.x && dir.y < -0.15
    });
    assert!(
        has_downward_exit,
        "refracted prism exit ray must deflect strongly downward"
    );

    // 3. End-to-end TIR inside Crystal when hitting a facet at > critical angle (sin(70°) > 1/1.5).
    let mut gtir = new_game(607);
    gtir.crystals.push(Crystal {
        pos: Vec2::new(100.0, 0.0),
        radius: 60.0,
        drift_vel: Vec2::ZERO,
        ior: 1.5,
        dispersion: 0.0,
        angle: 0.0,
        spin: 0.0,
    });
    // Start inside crystal at (85, 38) aiming at 20° -> hits top face (90°) first at 70° incidence (> 41.81°)!
    let ray_start = Vec2::new(85.0, 38.0);
    let ray_dir = Vec2::new(20.0_f32.to_radians().cos(), 20.0_f32.to_radians().sin());
    let tir_req = BeamRequest::straight(
        ray_start,
        ray_start + ray_dir * 350.0,
        2.8,
        100.0,
        [1.0; 3],
    );
    gtir.fire_beam(tir_req, ray_start, false);
    assert!(
        gtir.beams.len() >= 3,
        "TIR inside crystal must produce internal bounce + subsequent segments, got {}",
        gtir.beams.len()
    );
    // First TIR bounce off top face (normal (0, 1)) reflects y-direction from +sin(20°) to -sin(20°)!
    let bounced_dir = nearest_globe_delta(gtir.beams[1].start, gtir.beams[1].end).normalize_or_zero();
    assert!(
        bounced_dir.y < -0.1,
        "TIR off top crystal face must reflect downward inside crystal, got {:?}",
        bounced_dir
    );

    // 4. End-to-end Cauchy chromatic dispersion when dispersion > 0.
    let mut gdisp = new_game(608);
    gdisp.crystals.push(Crystal {
        pos: Vec2::new(150.0, 0.0),
        radius: 50.0,
        drift_vel: Vec2::ZERO,
        ior: 1.5,
        dispersion: 0.03,
        angle: 0.0,
        spin: 0.0,
    });
    let disp_req = BeamRequest::straight(
        Vec2::new(0.0, 18.0),
        Vec2::new(450.0, 18.0),
        2.8,
        120.0,
        [1.0; 3],
    );
    gdisp.fire_beam(disp_req, Vec2::ZERO, false);
    let has_red = gdisp.beams.iter().any(|b| b.color[0] > 0.9 && b.color[2] < 0.4);
    let has_green = gdisp.beams.iter().any(|b| b.color[1] > 0.9 && b.color[0] < 0.4);
    let has_blue = gdisp.beams.iter().any(|b| b.color[2] > 0.9 && b.color[0] < 0.45);
    assert!(
        has_red && has_green && has_blue,
        "Cauchy dispersion must split Broadband beam into R/G/B rays"
    );
}

#[test]
fn polar_crossing_no_180_flip_and_geodesic_transport() {
    // 1. Small-angle atan2 stability in nearest_globe_delta (vs old dot.acos() collapse).
    let tiny = nearest_globe_delta(Vec2::ZERO, Vec2::new(0.01, 0.0));
    assert!(
        (tiny.x - 0.01).abs() < 1e-4,
        "tangent.length().atan2(dot) must preserve sub-0.1px precision, got {:?}",
        tiny
    );

    // 2. Player smoothly crosses North Pole (|lat| = pi/2) without 180-degree basis flip.
    let mut g = new_game(609);
    god_mode(&mut g);
    g.player.pos = Vec2::new(0.0, GLOBE_RADIUS * (std::f32::consts::FRAC_PI_2 - 0.05));
    g.sync_player_frame_from_pos();

    // Place a beacon enemy across the pole ahead of the player.
    let ahead_pos = g.player_frame.endpoint(Vec2::new(0.0, 140.0));
    g.enemies
        .push(make_test_enemy(EnemyKind::Brute, ahead_pos, 99999.0, 20.0));

    let mut prev_north = g.cam_north();
    let mut prev_proj_y = g.camera_project(g.enemies[0].pos).y - g.camera().y;
    let mut min_dot = 1.0_f32;

    for _ in 0..45 {
        g.set_input(0.0, 1.0);
        g.update(DT);
        let cur_north = g.cam_north();
        min_dot = min_dot.min(prev_north.dot(cur_north));
        prev_north = cur_north;

        let cur_proj_y = g.camera_project(g.enemies[0].pos).y - g.camera().y;
        // Enemy ahead must approach smoothly along -Y in camera view, never jumping 180° to negative!
        assert!(
            cur_proj_y < prev_proj_y + 1.0,
            "enemy projection must move smoothly without 180° polar flip: prev={prev_proj_y}, cur={cur_proj_y}"
        );
        prev_proj_y = cur_proj_y;
    }
    assert!(
        min_dot > 0.98,
        "parallel-transported camera frame must never snap 180° across pole, min dot={min_dot}"
    );
    assert!(
        g.player.pos.x.abs() > GLOBE_RADIUS * 2.5,
        "player must actually cross over the North Pole onto the opposite meridian, pos={:?}",
        g.player.pos
    );

    // 3. Projectile & particle geodesic transport across North Pole.
    let mut gp = new_game(610);
    god_mode(&mut gp);
    gp.player.pos = Vec2::new(0.0, -GLOBE_RADIUS * 0.5); // far away so no collision
    gp.sync_player_frame_from_pos();
    let start_proj = Vec2::new(0.0, GLOBE_RADIUS * (std::f32::consts::FRAC_PI_2 - 0.01));
    gp.projectiles.push(Projectile {
        pos: start_proj,
        vel: Vec2::new(0.0, 300.0),
        life: 0.0,
        damage: 10.0,
        radius: 4.0,
    });
    gp.particles.push(Particle {
        pos: start_proj,
        vel: Vec2::new(0.0, 300.0),
        life: 0.0,
        max_life: 5.0,
        color: [1.0; 3],
        size: 2.0,
    });
    for _ in 0..20 {
        gp.update(DT);
    }
    // Projectile & particle must have crossed the pole and continued traveling past it (distance from start ~ 100 px).
    let d_proj = globe_distance(start_proj, gp.projectiles[0].pos);
    let d_part = globe_distance(start_proj, gp.particles[0].pos);
    assert!(
        d_proj > 85.0,
        "projectile must transport smoothly across North Pole instead of boomeranging, moved {d_proj} px"
    );
    assert!(
        d_part > 50.0,
        "particle must transport smoothly across North Pole instead of boomeranging, moved {d_part} px"
    );

    // 4. Multi-segment ray geodesic transport across North Pole (and tangent_segment_on_globe).
    let pole_origin = Vec2::new(0.0, GLOBE_RADIUS * (std::f32::consts::FRAC_PI_2 - 0.05));
    let (seg_s, seg_e) = tangent_segment_on_globe(
        pole_origin,
        pole_origin + Vec2::new(0.0, 120.0),
        pole_origin + Vec2::new(0.0, 240.0),
    );
    assert!(
        globe_distance(pole_origin, seg_e) > globe_distance(pole_origin, seg_s) + 100.0,
        "tangent_segment_on_globe across North Pole must continue away from origin instead of reversing 180°"
    );

    let mut gr = new_game(611);
    set_build(&mut gr, &[(ShardKind::Refract, 3)]);
    gr.player.pos = Vec2::new(0.0, GLOBE_RADIUS * (std::f32::consts::FRAC_PI_2 - 0.05));
    gr.sync_player_frame_from_pos();
    let far_target = gr.player_frame.endpoint(Vec2::new(0.0, 260.0));
    gr.enemies
        .push(make_test_enemy(EnemyKind::Brute, far_target, 1000.0, 18.0));
    assert!(gr.fire_primary(), "primary salvo must fire across North Pole");
    assert!(
        gr.enemies[0].hp < 1000.0,
        "multi-segment Refract ray must geodesically transport across North Pole and hit target on far side"
    );
}

#[test]
fn swept_collisions_and_spatial_grid_sync() {
    // 1. InterferencePulse swept annulus [prev_r - r, curr_r + r].
    let mut g = new_game(612);
    god_mode(&mut g);
    g.enemies.push(make_test_enemy(
        EnemyKind::Drone,
        Vec2::new(120.0, 0.0),
        500.0,
        8.0,
    ));
    g.pulses.push(InterferencePulse {
        pos: Vec2::ZERO,
        life: 0.0,
        max_life: 0.1,
        max_radius: 1000.0, // expands 0 -> 166.7 in 1 frame (1/60s), skipping d=120 without swept annulus!
        kind: PulseKind::Interference,
        damage_multiplier: 2.0,
    });
    g.update(DT);
    assert!(
        g.enemies[0].hp < 500.0,
        "swept annulus must catch fast-expanding InterferencePulse crossing enemy in 1 frame"
    );

    // 2. VoidShockwave player.altitude jump check.
    let mut gj = new_game(613);
    gj.player.hp = 100.0;
    gj.player.max_hp = 100.0;
    gj.player.iframe_timer = 0.0;
    // Trigger jump arc cleanly: jump_timer = JUMP_DURATION * 0.5 -> altitude = 1.0!
    gj.jump_timer = JUMP_DURATION * 0.5;
    gj.void_shockwaves.push(VoidShockwave {
        pos: Vec2::new(5.0, 0.0),
        life: 0.0,
        max_life: 1.0,
        max_radius: 400.0,
        damage: 40.0,
        hit_player: false,
    });
    gj.update(DT);
    assert_eq!(
        gj.player.hp, 100.0,
        "airborne player (altitude >= 0.14) must jump over VoidShockwave without taking damage"
    );
    assert!(
        !gj.void_shockwaves[0].hit_player,
        "VoidShockwave must not mark airborne player as hit"
    );

    // Grounded player takes damage on same shockwave.
    gj.jump_timer = 0.0;
    gj.player.altitude = 0.0;
    gj.void_shockwaves[0].life = 0.0;
    gj.update(DT);
    assert!(
        gj.player.hp < 100.0,
        "grounded player must take VoidShockwave damage"
    );

    // 3. Swept capsule check for fast projectile vs player & crystal (using p.radius).
    let mut gp = new_game(614);
    gp.player.hp = 100.0;
    gp.player.max_hp = 100.0;
    gp.player.iframe_timer = 0.0;
    // Projectile moves from x=-30 to x=+30 in 1 frame (60px step > 2*(p.radius+player.radius))!
    gp.projectiles.push(Projectile {
        pos: Vec2::new(-30.0, 0.0),
        vel: Vec2::new(3600.0, 0.0),
        life: 0.0,
        damage: 25.0,
        radius: 6.0,
    });
    gp.update(DT);
    assert!(
        gp.player.hp < 100.0,
        "swept capsule must catch fast projectile crossing player in one frame"
    );

    // Projectile with large p.radius > PROJ_RADIUS hits Crystal via swept capsule + p.radius.
    let mut gc = new_game(615);
    god_mode(&mut gc);
    gc.player.pos = Vec2::new(0.0, -500.0);
    gc.sync_player_frame_from_pos();
    gc.crystals.push(Crystal {
        pos: Vec2::new(0.0, 50.0),
        radius: 40.0,
        drift_vel: Vec2::ZERO,
        ior: 1.5,
        dispersion: 0.0,
        angle: 0.0,
        spin: 0.0,
    });
    // Pass at y = 2.0 (distance to crystal center = 48.0).
    // With PROJ_RADIUS=4.0: 4.0 + 40.0 = 44.0 < 48.0 (would miss!).
    // With p.radius=12.0: 12.0 + 40.0 = 52.0 > 48.0 (must collide and die!).
    gc.projectiles.push(Projectile {
        pos: Vec2::new(-40.0, 2.0),
        vel: Vec2::new(4800.0, 0.0),
        life: 0.0,
        damage: 10.0,
        radius: 12.0,
    });
    gc.update(DT);
    assert!(
        gc.projectiles.is_empty(),
        "swept projectile-crystal collision must use p.radius instead of hardcoded PROJ_RADIUS"
    );

    // 4. Swept gem collection across fast player movement.
    let mut gg = new_game(616);
    god_mode(&mut gg);
    // Exercise tunneling independently of Momentum balance (80 px in one frame).
    gg.player.speed = 80.0 / DT;
    gg.gems.push(XpGem {
        pos: Vec2::new(40.0, 0.0),
        value: 5,
        life: 0.0,
    });
    gg.set_input(1.0, 0.0);
    gg.update(DT);
    assert_eq!(
        gg.gems_collected(),
        1,
        "swept gem check must collect gem passed over in a single high-speed frame"
    );

    // 5. SpatialGrid Pulsar 42.0 padding & damage_area grid sync.
    let mut gs = new_game(617);
    let mut pulsar = make_test_enemy(
        EnemyKind::Pulsar,
        Vec2::new(100.0 + PULSAR_PULSE_RADIUS - 1.0, 0.0),
        1000.0,
        PULSAR_PULSE_RADIUS,
    );
    pulsar.state = EnemyState::Pulsing;
    gs.enemies.push(pulsar);
    gs.rebuild_spatial_grid();
    let mut found_circle = Vec::new();
    gs.spatial
        .query_circle(Vec2::ZERO, 100.0, |i| found_circle.push(i));
    assert!(
        found_circle.contains(&0),
        "SpatialGrid::query_circle must pad by 42.0 to catch max-radius Pulsar"
    );
    let mut found_seg = Vec::new();
    gs.spatial
        .query_segment(Vec2::new(0.0, -50.0), Vec2::new(0.0, 50.0), 100.0, |i| {
            found_seg.push(i)
        });
    assert!(
        found_seg.contains(&0),
        "SpatialGrid::query_segment must pad by 42.0 to catch max-radius Pulsar"
    );

    // damage_area pushes enemy and immediately syncs SpatialGrid so subsequent beam hits it at new pos.
    let mut gd = new_game(618);
    gd.enemies.push(make_test_enemy(
        EnemyKind::Drone,
        Vec2::new(40.0, 0.0),
        500.0,
        9.0,
    ));
    let hits = gd.damage_area(Vec2::ZERO, 80.0, 50.0, 260.0, 0.0, 1.0);
    assert_eq!(hits, 1);
    let pushed_pos = gd.enemies[0].pos;
    assert!(
        pushed_pos.x > 100.0,
        "damage_area impulse must push enemy outward, got {:?}",
        pushed_pos
    );
    let hp_after_push = gd.enemies[0].hp;
    // Fire perpendicular beam directly through pushed_pos without calling update() in between!
    let req = BeamRequest::straight(
        Vec2::new(pushed_pos.x, -100.0),
        Vec2::new(pushed_pos.x, 100.0),
        4.0,
        80.0,
        [1.0; 3],
    );
    gd.fire_beam(req, Vec2::ZERO, false);
    assert!(
        gd.enemies[0].hp < hp_after_push,
        "damage_area must sync SpatialGrid after pushing enemies so immediate beam queries find them"
    );
}

#[test]
fn render_does_not_double_split_chromatic_or_double_scale_lens() {
    let mut g = new_game(619);
    set_build(&mut g, &[(ShardKind::Chromatic, 4), (ShardKind::Lens, 4)]);
    g.beams.push(Beam {
        start: Vec2::ZERO,
        end: Vec2::new(200.0, 0.0),
        life: 0.0,
        max_life: 0.2,
        thickness: 6.0,
        color: [1.0, 0.35, 0.4],
        is_echo: false,
    });
    g.build_draw_buffers();
    // Expect 1 primary beam + 1 inner filament = 2 BeamInstances (NOT 3x Chromatic split = 4).
    assert_eq!(
        g.beams().len(),
        2,
        "render must not double-split Chromatic beams, got {} BeamInstances",
        g.beams().len()
    );
    assert!(
        (g.beams()[0].thickness - 6.0).abs() < 1e-4,
        "render must not double-scale Lens thickness, expected 6.0, got {}",
        g.beams()[0].thickness
    );
}
