# Prism Development Roadmap

## December 2026 Boss Blitz

- [Boss Blitz](PLAYERS_GUIDE.md#pick-a-run) reuses all six boss patterns. The opening pin equips a fusion. Live combat spends a shared clock and a successful dash can buy time. A relic chest offers a choice between a full repair with upgrades and three extra seconds.
- The duel HUD shows all six encounters. Each has its own planet lighting, badge and accent. Records store the seed, core, opening choice, parries, relic trades and individual fight times on a separate local board. Blitz sends no ghost results.
- Simulation tests cover all core and opening combinations, the last shot at zero, refunds, restart, score and a six-boss clear with each core using ordinary movement, dash, Burst, Kite and draft inputs. The scripted pilots must clear at both 1280×800 and 390×844. With a 20-second bank and five seconds per win they finished all eight runs on seeds 2026–2029 with 23.5 to 28.5 seconds left. Browser unit tests cover stored results, split comparisons and HUD reset.
- For human playtests, compare relic trades, time left and missed seals on controller and touch. Check whether the transition from two to three seals needs a longer warning.

## December 2026 Kite wingmate

- [Kite](PLAYERS_GUIDE.md#command-kite) follows the pilot in the transported globe frame. Switch between piercing fire, hull protection and gem collection in combat. Each Core Burst marks its role. A full set triggers all three bonuses and an eight-second Triad formation. Repeat casts preserve the other marks. Gems and parries advance a shared level within the run.
- Strike uses the existing boss seal checks and swarm capsules. Guard applies after armor. Gather uses the swept gem collection pass and gives no additional XP per gem. The pause and run reports show activity across all roles.
- Test the role switch alongside steering and Burst on a physical controller and a small phone. Watch for pilots camping in Gather after reaching level III. Compare first-draft timing, damage taken and role choice before adjusting ranges or shield cooldowns.

## December 2026 Core Burst and dash parries

- [Core Burst](PLAYERS_GUIDE.md#use-your-core-burst) gives each core an active attack in every mode. The simulation controls targeting, shield checks, hit timing and recharge. Projectile sweeps and the existing red lane timer award one parry per dash. The last dash step stops at the distance shown on the meter.
- Three medals per core track single-run achievements on the device, separately from the score tables. Practice runs skip medal writes. New goals should preserve the existing records.
- Regression coverage includes all four powers, retargeting across the globe seam, boss seals, the independent swarm attack queue and dash distances at 30, 60 and 144 Hz. Check real controller and phone comfort, especially reaching Burst while steering. Compare parries, casts and win rates by core before adjusting the 12-second cooldown.

## December 2026 gold routes and opening fusion pins

- [Rift Rush](PLAYERS_GUIDE.md#pick-a-run) now offers a repair or a timed gold detour after gate 2. A gold finish adds a chain bonus and six seconds of Helios. Its rotating beam uses the same capsule for tactical fighters and the independent swarm, with the existing boss shield and seal rules.
- [Fusion pins](PLAYERS_GUIDE.md#build-a-fusion) can guide the first draft in Rush, Classic and Daily. Saved retries restore the opening choice. A mid-run change still applies to the next draft or reroll.
- The steering test covers all four cores at 320×568, 844×390 and 1920×1080 without dashing. In human tests, track how often players notice the star, miss the gold clock but recover the repair, and change their starting pin after the first attempt. Compare gold chains across screen sizes before changing the 2.5-second window.

## December 2026 independent swarms

- The [swarm guide](PLAYERS_GUIDE.md#fight-the-swarm) lists density targets and graphics limits. High targets 400,000 fighters before victory, two million at 20 minutes and up to twenty million from 25:00 through the entire gauntlet and overtime. The controller lowers density when GPU work backs up or the game misses its frame budget. Adapters that support a 240 MB storage binding can run the full ramp. Standard 128 MiB devices retain the ten-million ceiling.
- The [Endless gauntlet](PLAYERS_GUIDE.md#survive-the-gauntlet) brings five timed boss encounters from 25:00 through 30:00, dash parries, six tier II pair attacks and the four-weapon Prism Collapse. Track seal completion and overtime against Star Eater on touch, keyboard and gamepad. Check peak population, frame-time percentiles and the slowest second during a live duel.
- WebGPU updates independent fighters in the transported globe frame. A spatial grid bounds separation work, with rotating samples inside exceptionally dense clumps. Tiled attack masks preserve individual weapon tests. Swarm kills, breaches and target positions return to Rust asynchronously. At twenty million, three per-fighter compute passes share a three-row dispatch grid. A 25-bit ID keeps every fighter distinct beyond 16,777,216. Rust accumulates the kill reports in a 64-bit counter.
- Test both the WebGL2 fallback and the live WebGPU path. Compare sustained frame times on integrated GPUs and phones, check red lanes and weak points during large bursts, and watch XP and survivability across quality settings.

## December 2026 final stand

- The [pressure curve](PLAYERS_GUIDE.md#survive-the-final-stand) now extends to the survival timer even after a Void Prism kill. Later formations overlap, armored interceptors lead the pilot and lane attacks punish stationary builds. Multikills no longer slow down the final waves.
- Squads use an instanced WebGL point pass. Adaptive wing detail preserves squad leaders and collision volumes across graphics settings. The run report records peak foe and sprite counts separately.
- The simulation reuses spatial queries and projected coordinates across beam segments. Secondary diffraction rays have a per-tick budget. Siphon now caps the entire volley and Afterburner has a rearm interval.
- The [profiling guide](HOW_IT_WORKS.md#measure-the-fleet) covers three repeatable scenarios. For human playtests, compare survival time, crossfire readability and late frame pacing on phone hardware and integrated GPUs. The rendering benchmark alone cannot predict frame rate during combat.

## December 2026 ascensions

- Six seeded rules change how movement, kills and pickups feed combat. The [run guide](PLAYERS_GUIDE.md#find-your-runs-rule) explains how to trigger each one.
- Each of the four fusions can take one of two [ascensions](PLAYERS_GUIDE.md#choose-an-ascension) or trade the choice for an artifact. Five bonus vaults offer eight rare artifacts and four mythics across a run.
- All six bosses test positioning with seals. Damage stops at the next seal even when a build can erase the whole health bar in one hit.
- In human playtests, compare first-seal misses on touch and keyboard, the frequency of artifact trades and which forms players choose to pair. Check that the mint rings stay readable when all four weapons fire at once.

## December 2026 combat update

- All modes have four stackable fusion weapons. The [recipe guide](PLAYERS_GUIDE.md#build-a-fusion) covers tiers, pairing effects and pinned drafts. Classic and Daily Momentum now add 16% speed per level. Rush keeps 12%.
- Drone pincers, curling columns and rings with escape lanes respond to clear speed and remaining hull. Late Rush adds armored escorts and interceptors. Scripted pilots can profile the four-weapon build with `cargo test --release swarm_pilot -- --ignored --nocapture`.
- The WebGL2 arena keeps the starfield and drifting nebula behind the action. The ringed planet and moon were removed to make enemies and weapon effects easier to see. Reduced quality cuts the most expensive layers. Short kill bursts have a separate counter and sound from the sustained streak.
- In human playtests, check time to first fusion, whether players discover the paired attacks, how often they change pins and whether the final minute of Rush still asks for movement. Compare touch and keyboard runs at similar ranks.

## December 2026 release

- **Rift Rush** adds a three-minute alternative to Classic. Fifteen timed routes reward steering and dash timing. Sentinel, Hydra, and Void Prism each get a 30-second window. The Rush score table is separate from Classic and Daily.
- Classic and Daily retain the full six-boss arc and Endless option. All modes use the revised WebGL arena, distinct player emblems and mobile aiming.
- The lobby now includes settings, controls and saved-seed retries. See the [README](../README.md) for current controls and the [player's guide](PLAYERS_GUIDE.md#pick-a-run) for scoring.
- Run `cargo test --release rush_report -- --ignored --nocapture` to compare openings and full runs. The pilots are scripted. For the next balance pass, measure first-link time, missed routes and deaths by boss window with human players on touch and desktop.

## May 2026 planning baseline

The sections below preserve the earlier planning notes and milestones.

This roadmap is the living source of truth for the next Prism pushes. It supersedes the early April review docs where they describe the game as missing health, waves, gems, enemy variety, a spatial background, or shard synergies; those foundations now exist. The next phase is about turning the 15-minute run into a deliberate arc with bosses, more expressive upgrade decisions, audio, replay goals, and playtest-driven balance.

## Current Baseline

Prism is now a playable browser bullet-heaven with:

- Rust/WASM simulation, WebGL2 SDF rendering, HDR-ish bloom fallback, temporal trails, globe projection, and zero-copy draw buffers.
- A 15:00 survival win condition with wave pacing, adaptive breathers, enemy caps that ramp by wave, overdrive pressure after 10:00, and special late-wave events.
- Player HP, i-frames, dash, death/victory screen, score, XP gems, level-up modal, shard tray, dash meter, HP meter, wave banner, and active/near synergy HUD.
- Eight enemy roles: Drone, Brute, Dasher, Splitter, Orbiter, Emitter, Pulsar, Umbra.
- Globe traversal with latitude/longitude grid, polar/limb visual cues, crystals as moving obstacles, and screen shake/hit flashes.
- Twenty shards at max level 6: Split, Refract, Mirror, Chromatic, Lens, Diffract, Echo, Halo, Cascade, Interference, Siphon, Frost, Barrier, Thorns, Magnet, Momentum (active), plus Armor, Luck, Prism Heart, Phase Step (passive).
- Eleven implemented synergies: Chain Reaction, Blizzard, Supernova, Prism Cannon, Tracking Echo, Frozen Orbit, Event Horizon, Blood Pact, Martyrdom, Resonance, Gravity Well.

## Current Diagnosis

- The full boss arc now exists: Sentinel teaches shield positioning, Hydra teaches target priority, and Void Prism closes the run with pull/shockwave space control. The remaining boss work is balance/readability, not missing infrastructure.
- The strongest senior-dev question remains: what does the player decide every 5 seconds? Each new feature should create a readable choice about positioning, target priority, route planning, or build direction.
- Pickup readability needs to stay sacred. Radiance gems must be instantly distinct from enemies in shape, color, animation, and motion trail.
- Upgrade choices now have skip, reroll, passives, and the first evolution offer. The remaining economy work is to add the planned level-6 capstones and only add banish/lock if playtests show persistent bad-offer frustration.
- The death/victory screen now tells the build story and saves local best runs. The remaining replay work is optional endless mode and any meta-progression, both gated behind balance confidence.
- Procedural audio is shipped. Future audio work should be tuning and new event voices for new mechanics, not a new asset pipeline.
- Balance now needs measured playtests at the full 15-minute length: time-to-death, rank curve, kill count, damage sources, shard pick order, synergy/evolution timing, entity pressure, and common winning shard clusters.
- Older docs still contain useful designs, but some status tables are stale. Treat `docs/ENEMY_WAVE_DESIGN.md` as a boss/enemy idea bank and `docs/GENRE_GAP_ANALYSIS.md` as historical context.

## Senior Game-Dev Direction

Prism should avoid adding “more stuff” unless the stuff creates a player decision or strengthens feedback. The goal is not higher entity count; it is sharper reads.

Design principles for the next passes:

- Every 5 seconds, the player should make a decision: dodge, route toward gems, break a cage, hunt a ranged threat, reposition around a boss shield, or commit to a build path.
- Readability beats surprise. Enemies, pickups, boss shields, projectiles, and hazards need distinct silhouettes and motion language.
- Bosses should be rule changes, not large enemies. Sentinel teaches shield positioning; Hydra should teach target priority; Void Prism should teach phase and space management.
- Upgrades need both immediate value and long-horizon intent. Synergies are mid-run excitement; level-6 evolutions are build goals.
- Tune from run evidence. Major balance changes should follow run summaries, not intuition alone.

Immediate senior-dev execution sequence:

1. ✅ Make radiance gems visually unmistakable as pickups.
2. ✅ Add basic debug run summaries for balance evidence.
3. ✅ Improve Sentinel shield feedback and add one explicit attack pattern.
4. ✅ Ship Hydra and Void Prism before deeper extraction work.
5. ✅ Add procedural audio for beams, pickups, shield cracks, rank-up, boss warnings, death, and victory.
6. ✅ Add high-granularity telemetry before heavy balance tuning.
7. ✅ All five level-6 evolutions are shipped.
8. Extract boss/wave/progression modules from `game.rs` once telemetry confirms stability.

## Slice 1: Boss Milestones

Status: started; boss infrastructure and 5:00 Sentinel are implemented.

Goal: make the run feel like a beginning, middle, and finale rather than one continuous pressure ramp.

### 1.1 Boss Infrastructure

- ✅ Add `BossKind`, `BossState`, and a boss entity path that can still render through the existing circle/beam instance buffers.
- ✅ Track boss HP, phase, spawn timer, death timer, and boss-kill count separately from regular enemies.
- ✅ Add boss spawn telegraph, boss-active HUD label, and boss death clear/fanfare state.
- ✅ During boss spawn, pause or heavily reduce continuous spawns until enemy count is manageable.
- ✅ Add a 3-second post-boss breather and bonus XP gem burst.

### 1.2 5:00 Sentinel

- ✅ Large single-body boss with orbiting shields.
- ✅ Slow drift toward the player, high contact damage, and phase color changes.
- ✅ Shields absorb beams until the player moves around or breaks them.
- Intended lesson to playtest: bosses have rules; raw beam density is not always enough.

### 1.3 10:00 Hydra

- ✅ Three colored lobes (red/green/blue) orbiting a shared center, each with 6500 HP.
- ✅ Lobe death spawns 3 type-specific adds (Dasher/Emitter/Orbiter) and a particle burst.
- ✅ Formation speeds up as lobes die; surviving lobes fire projectiles periodically.
- ✅ Boss HP bar reflects total remaining lobe health.
- Intended lesson: target priority matters under late-wave pressure.

### 1.4 13:00 Void Prism

- ✅ Final globe-bound boss with a dark core and bright violet rim.
- ✅ Pulls all enemies inward, emits expanding player-damaging shockwave rings at intervals.
- ✅ Phase 2 (≤ 50% HP): faster movement, shorter shockwave interval, larger rings.
- ✅ Killing it ends the run immediately with a victory; surviving to 15:00 also grants victory.

### 1.5 Boss Damage Policy

- ✅ Beam-like primary and secondary effects, including Diffract and Cascade, respect Sentinel shields and can trigger shield-break feedback.
- ✅ Aura/field effects such as Halo, Barrier contact, and Interference intentionally bypass Sentinel shields because they reward risky positioning rather than aim angle.

## Slice 2: Upgrade Economy

Status: ✅ complete; all evolutions, passive shards, skip, and reroll are implemented.

Goal: give level-ups short-term tactics and long-term build planning.

- ✅ Add skip: closes the level-up modal and grants a small heal or radiance payout.
- ✅ Add reroll: two charges per run by default; later affected by Luck.
- Add banish/lock only if playtests show bad-offer frustration after reroll/skip exists.
- ✅ Add passive shards:
  - ✅ Armor: reduces all incoming damage by 8% per level (up to 48% at L6).
  - ✅ Luck: boosts rare shard weight ×0.25/level and legendary ×0.50/level in rolls.
  - ✅ Prism Heart: +15 max HP per level (instant heal on pick); level-up heals 10% more per level.
  - ✅ Phase Step: +0.12s dash i-frames per level; L3+: particle afterimage on dash start.
- ✅ Add evolution-offer plumbing: when a linked pair reaches level 6, level-up can offer a named super-shard instead of another normal upgrade.
- ✅ Add all five planned level-6 evolutions.
- Keep active synergies at level 3; evolutions are the level-6 “capstone” layer, not a replacement for synergies.

Evolutions (all shipped):

- ✅ Kaleidoscope: Split 6 + Mirror 6; radial fan salvos become patterned great-circle bursts.
- ✅ Whiteout: Frost 6 + Diffract 6; frozen kills emit freezing starbursts and longer frost fields.
- ✅ Singularity: Magnet 6 + Interference 6; pulse rings become stronger gravity wells with a dark center.
- ✅ Solar Crown: Halo 6 + Barrier 6; orbitals reinforce the shield and flare on contact.
- ✅ Afterimage Engine: Echo 6 + Momentum 6; dash leaves a temporary firing echo.

## Slice 3: Audio Event System

Status: ✅ complete.

Goal: make Prism feel physical without shipping a sound-asset pipeline.

- Add a small Web Audio manager in TypeScript, initialized on first user gesture.
- Expose a compact Rust event buffer or counters for important events:
  - beam fired
  - enemy killed
  - XP gem collected
  - player damaged
  - rank up
  - synergy activated
  - boss spawn
  - boss phase change
  - victory/death
- Use synthesized voices first: crystalline ping, low impact thump, shimmer pickup, glassy rank-up chord, warning pulse.
- Add voice limits and cooldowns so dense late-game kills do not turn into noise.
- Duck/low-pass the mix while the level-up modal is open.

## Slice 4: Run Goals And Persistence

Status: in progress; post-run stat storytelling and local best runs are implemented.

Goal: make every run leave a footprint.

- ✅ Expand post-run stats:
  - ✅ time survived
  - ✅ peak rank
  - ✅ kills
  - ✅ active synergies
  - ✅ top-level shards
  - ✅ boss kills
  - ✅ damage taken
  - ✅ barrier damage absorbed
  - ✅ gems collected
- ✅ Save local high scores in `localStorage`.
- ✅ Add a “best run” panel on the death/victory screen.
- Add optional endless mode after a 15:00 victory once bosses are stable.
- Add lightweight meta-progression only after high scores prove replay interest. Avoid permanent upgrades until base balance feels good without them.

## Slice 5: Playtest Telemetry And Balance

Status: in progress; high-granularity run summary telemetry is implemented, and the first bot-piloted baseline pass is done (see `baseline_runs_report` findings under Done). Boss-fight crowd dilution and early contact pressure are the next tuning targets.

Goal: tune from run evidence, not vibes.

- ✅ Add a debug run summary export to console with seed, outcome, duration, score, rank/peak rank, total kills, boss kills, enemy kills by kind, damage totals, gems collected, active synergies/evolutions, and final shard levels.
- ✅ Add high-granularity telemetry:
  - ✅ death cause
  - ✅ rank timeline
  - ✅ damage taken by source
  - ✅ shard pick order
  - ✅ skip/reroll counts
  - ✅ active synergy times
  - ✅ max enemies/circles/beams observed
- Run three baseline 15-minute playtests:
  - no rerolls, normal input
  - aggressive close-range build
  - runaway beam build
- Target balance:
  - First death should be plausible by minute 4-7 on an unfocused build.
  - Strong builds should still need movement after 10:00.
  - Bosses should take 20-45 seconds on a healthy build, not evaporate instantly.
  - Rank-ups should remain frequent early, then slow enough that choices matter.

## Slice 6: Technical Hardening

Status: opportunistic, but do before public sharing.

- Add WebGL context loss and restore handling.
- Add CSP/security headers for the Worker deployment.
- Revisit release `opt-level = "z"` if performance becomes more important than smallest WASM.
- Add a spatial broad phase if 420 enemies plus beams causes collision cost spikes on low-end devices.
- Add deterministic smoke tests around shard choice, death/victory, and key enemy state transitions.
- Keep `src/game.rs` from growing into an unreviewable monolith by extracting boss, waves, and progression modules as each subsystem stabilizes.

## Near-Term Order

1. ✅ Fix Hydra aura damage (Halo/Interference wrote boss.hp, overwritten each frame by lobe sum) and auto-targeting (aimed at center with no hitbox; now targets nearest living lobe).
2. ✅ Add touch dash: short tap on mobile now triggers dash; HUD label updated to DASH [SPACE / TAP].
3. ✅ Baseline 15-minute runs for all three archetypes via the bot-piloted
   `baseline_runs_report` harness (5 seeds each; findings under Done).
4. Tune from the baseline evidence, in priority order:
   - Boss-fight crowd dilution: the standing crowd absorbs nearly all damage,
     so in-situ Sentinel kills take 174-286 s vs the 20-45 s isolated band,
     which defers or cancels Hydra/Void Prism and stalls spawn pressure for
     minutes. Cull or redirect the crowd at boss spawn (the original "reduce
     spawns until manageable" intent never engages at 1000+ standing enemies).
   - Early contact pressure: every archetype's unfocused deaths cluster at
     3:30-5:15, all to contact damage (~95% of damage taken across runs);
     projectiles are background noise. First-death timing is at the early edge
     of the 4-7 minute target, and ranged threats create no decisions.
   - Beam-path fragility: the runaway-beam archetype dies at median 4:05 with
     only Split 2/Mirror 1 assembled — the beam-dominance design debt is
     unreachable in real runs because the build never comes online.
5. Add structured telemetry export (JSON history, fixed seed, boss TTK, offer sets, death context) before heavy balance tuning.
6. Do technical hardening before public sharing: WebGL context loss/restore, Worker security headers, CI workflow, deterministic smoke tests, Rust/TS constant deduplication, and selective `game.rs` extraction.
7. Add endless mode only after the 15-minute arc feels stable under telemetry evidence.

## Cut Features

- **Corruption patches (June 2026).** Lingering enemies stained the surface with dark patches that slowed the player, healed the player (contradictory), erupted Void Spawn mini-bosses, and dimmed the globe. Cut entirely: every causal link (3s linger → invisible growth → off-screen eruption) was unreadable, beams silently deleted patches on contact so the system mostly operated off-screen, cleansing had no reward, and 48 dark zero-glow blotches wrecked late-run readability — playtesting feedback was "unclear what the blotches are." The Pulsar's VoidShell survives as pure telegraphed artillery (warning ring now matches the true damage radius), and the VoidSpawn mini-boss was deleted with the system (it was a Brute reskin with no identity beyond corruption). If territory pressure returns, it must obey the readability principles above: visible causality, a reason to engage, and one clear rule.

## Done / Completed

- Baseline full-run harness + first evidence pass (June 2026): `cargo test --release baseline_runs_report -- --ignored --nocapture` plays the whole 15:00 session for all three roadmap archetypes (normal first-offer, committed close-range, committed beam) with a shared deterministic survival pilot — threat avoidance, gem routing, dash i-frames through shockwave fronts, and boss engagement in a build-appropriate orbit band. Findings (5 seeds/archetype): unfocused first death median 4:23 (target band 4-7 min, low edge); close-range survives to median 9:09 with one 15:00 victory while normal/beam die by ~4:20; in-situ Sentinel TTK is 174-286 s vs the 20-45 s isolated-arena band because the standing crowd dilutes all boss damage, which defers/cancels Hydra and Void Prism (boss milestones only fire on an empty boss slot) and collapses late pressure via the 45-enemy boss spawn soft cap (close-range dmg/min: 68 before 10:00 → 12 after); contact damage is ~95% of all damage taken in every archetype; max simultaneous enemies observed 264-1421 (rank cap permits up to 5000 — relevant to the Slice 6 broad-phase concern, which was raised at 420).

- Re-light pass (June 2026, from the art-direction review): bloom input now soft-knee thresholded (luma 0.60-1.10) so only genuinely bright pixels bloom, composite bloom weight raised from intensity×0.04 (effectively off) to 0.45+intensity×0.55; temporal persistence enabled at 0.55 (max-blend light trails, no compounding); player renders 1.5× its hitbox with a lantern aura and brighter core; enemy atmospheric-glow layer halved with crisper bodies and hotter cores; XP gems 4.5→7.0 px with ~2× glow; HP bar is solid terminal cyan with amber (≤50%) and blinking red (≤25%) states replacing the permanent rainbow gradient. Remaining art items: palette governance recolors (Splitter/Pulsar/Dasher), faceted shard hexagons, title/boot screen, globe presence lift.

- Boss TTK tuning from harness evidence (June 2026): replaced the blanket `BOSS_HP_MULTIPLIER = 4.0` with per-boss HP (Sentinel 62k / shield 4.4k, Hydra 100k per lobe, Void Prism 700k) and added `AURA_BOSS_DAMAGE_MULT = 25` so Halo/Barrier/Interference are a real boss archetype (their crowd-tuned ~100-130 flat DPS could never finish five-figure HP pools). Result: Sentinel 44.5/10.8/24.0 s and Hydra 40.9/21.4/43.8 s for balanced/beam/close on-curve builds (band 20-45 s); Void Prism intentionally stays the longest fight (22.5 s beam, ~74 s balanced, ~108 s close in the 120 s window) because killing it is optional. Known design debt: beam-count multiplication (Split×Mirror) makes beam the dominant single-target archetype; revisit with diminishing returns vs single targets if it warps builds.

- Deterministic smoke tests + boss TTK harness (June 2026): `cargo test` covers determinism, on-ramp invariants, level-up flow, death/victory paths, boss milestones, Void Prism kill-to-win, and VoidShell landings; `cargo test --release boss_ttk_report -- --ignored --nocapture` prints boss kill times for reference builds. CI workflow runs the suite on every PR. First evidence pass: Sentinel takes ~171 s on an on-curve balanced build (target 20-45 s), beam builds kill the Void Prism in ~16 s, and aura-only builds cannot kill Hydra or Void Prism at all — boss HP/aura-damage tuning is the next balance task.
- Opening on-ramp (June 2026): spawn interval eases from 2.2× to steady state over the first 100 s, enemy cap is 80/155/230 for waves 0-2, and the first five waves are Steady so the Surge/Swarm/Elite/Crescendo rotation starts at wave 5 (2:30). The "increase difficulty" pass had applied its 300-enemy base cap from wave 0, flooding the tutorial minute (bot A/B: median time-to-death 33 s → 66 s; everything past wave 3 / 100 s is formula-identical).
- Radiance gems rendered as distinct pickup crystals/sparkles instead of enemy-like round dots.
- 15-minute session length.
- Max shard level 6.
- Wave-ramped enemy cap and catch-up spawning.
- Stronger overdrive scaling after 10:00.
- Late-wave special events at waves 12, 15, 18, 21, 24, and 27.
- Enemy roster expansion through Umbra.
- XP gems and Magnet support.
- Momentum and dash support.
- Level-up healing.
- Rarity tags on shard cards.
- Active and near synergy HUD.
- All 11 planned synergy effects.
- Background globe/grid, screen shake, hit flash, HP ring, death/victory screen.
- Boss infrastructure and 5:00 Prism Sentinel.
- 10:00 Hydra (three 6500 HP lobes) and 13:00 Void Prism bosses.
- All five level-6 evolutions: Kaleidoscope, Whiteout, Singularity, Solar Crown, Afterimage Engine.
- All four passive shards: Armor, Luck, Prism Heart, Phase Step (+0.12s i-frames/level).
- High-granularity run telemetry export.
- Procedural audio event system.
- Hydra aura-damage bug fixed: Halo and Interference now write lobe_hp[i], not boss.hp.
- Hydra auto-targeting fixed: beams now aim at nearest living lobe, not the center.
- Touch dash: tap to dash on mobile; tap detection threshold 12 px / 220 ms.
