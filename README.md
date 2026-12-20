# Prism

[![Play Live](https://img.shields.io/badge/Play%20Live-prism.ericrolph.workers.dev-38bdf8)](https://prism.ericrolph.workers.dev/)
[![Rust + WASM](https://img.shields.io/badge/Rust-WebAssembly%20%2B%20GLSL-f97316?logo=rust&logoColor=white)](https://github.com/eric-rolph/prism-game)

Prism is a browser action roguelite. Steer a crystal around a globe, refract your auto-fire through shards, and duel ghost snipers. Choose a three-minute score chase or the full six-boss run.

**[▶ Play Live at prism.ericrolph.workers.dev](https://prism.ericrolph.workers.dev/)**

<p align="center">
  <a href="https://prism.ericrolph.workers.dev/">
    <img src="docs/preview-title.png" alt="Prism launch screen with three modes and four playable cores" width="760" />
  </a>
</p>

<p align="center">
  <a href="https://prism.ericrolph.workers.dev/">
    <img src="docs/preview.png" alt="Rift Rush with three numbered gates, a countdown, and the Phase Blade core" width="760" />
  </a>
</p>

## Pick a run

- **Rift Rush** opens a route every 12 seconds, starting at 0:02. Steer through gates 1, 2, and 3 in order within eight seconds. Each gate restores your dash. The third fires a shockwave that clears shots, shatters nearby enemies, and strikes an unsealed boss. A missed route costs the bonus, and you can try the next one.
- **Classic** is the 15-minute run with six bosses, golden obelisks, ghost duels, and optional Endless play.
- **Daily** uses the same rules as Classic with one shared starting seed per UTC day.

Rush gives you 15 chances to link a route. Sentinel, Hydra, and Void Prism arrive at 0:30, 1:30, and 2:30. Each retreats after 30 seconds. Defeat a boss within its window for a relic chest. Each link and boss defeat is worth 500 points. Surviving to 3:00 adds another 500.

**Records** keeps five local scores for Rush and five for Classic and Daily together. Retry a saved seed with the original core. Previous daily seeds open in Classic. Rush uses the ghost roster for opponents and keeps its scores and duel results local.

## Fight the swarm

On a WebGPU-capable browser the orange **SWARM** counter tracks a second enemy population. Each fighter steers, takes damage and collides independently. Sweeping beams cut paths, Eventide pulls crowds into its well, and Cascade can ignite nearby fighters. The large burst counter includes both tactical and swarm kills. The run report lists swarm kills separately.

Keep **FX** on **High** for maximum density. The director aims for 60 FPS and adjusts to frame times and queued GPU work. These are population targets across the area around the pilot, including fighters approaching from outside the viewport.

| Run | 100,000 | 400,000 | 2,000,000 |
| --- | ---: | ---: | ---: |
| Rift Rush | 0:45 | 2:45 | Ends at 3:00 |
| Classic or Daily | 1:30 | 13:00 | 20:00 in Endless |

At 15:00 choose **Continue Endless** to keep your build. On High, capable devices ramp from two million fighters at 20:00 to eleven million at 22:30 and **twenty million at 25:00**. The target holds through all five duels and overtime while frame times and GPU queue depth allow. Devices with the standard 128 MiB WebGPU storage binding limit keep the previous ramp to ten million. **Balanced** caps the swarm at 100,000 and **Reduced** at 25,000. If WebGPU is unavailable, the WebGL2 game still runs with its tactical enemies, bosses, gauntlet and superweapons.

Swarm breaches deal one shieldable hit per cooldown. XP rewards scale with the fraction of the swarm destroyed and average at most 1.5% of a level per second. A larger population cannot directly multiply your score or tactical streak.

In WebGPU runs, Classic and Daily reserve up to 1,024 tactical formation slots alongside the swarm. From minute ten, large fans and echoes combine adjacent shots into wider, stronger rays. Refract concentrates its steering into two segments. This leaves room for superweapons and keeps the pilot visible when several volleys overlap.

## Survive the final stand

[![An evolved build cutting through converging formations six seconds before the end of Rift Rush](docs/final-stand.jpg)](https://prism.ericrolph.workers.dev/)

Squads arrive more frequently as the clock advances. The gold interceptors bank toward your path, so change direction after they commit. Crowd control gives you room to dodge when the next ranks overlap. Pause to check the current pressure.

Watch the **red lanes**. Leave the shaded area before the dotted lines meet or phase dash at impact. The first shot covers one lane. Later volleys add a crossing shot and a third that aims ahead of your movement. A volley can hit only once. Boss seals suspend this attack.

In Classic and Daily, breaking the Void Prism gives you a relic and 500 extra points. You still have to survive until **15:00** to win and unlock Endless. The [gauntlet](#survive-the-gauntlet) begins ten minutes later. Rush ends at **3:00**.

**Siphon** repairs up to eight hull per volley. **Afterburner** needs 1.6 seconds to recharge after a dash reset. Gates still reset your dash immediately.

## Find your run's rule

Fresh Rush and Classic runs shuffle through six rules before repeating while the page stays open. Daily and saved seeds keep their rule. Check the meter under your hull or pause to read the effect.

| Rule | How to use it |
| --- | --- |
| Slipstream | Dash across incoming fire to leave a burning trail that eats shots. |
| Dead Calm | Hold still for 1.2 seconds to release a piercing starburst. |
| Star Forge | Pick up eight gems to launch three homing comets. |
| Kinetic Return | Travel 500 m to launch a boomerang through the crowd. |
| Close Call | Skim enemies to charge a shockwave that repels them and clears shots. |
| Echo Colony | Plant a turret at your position every 15 kills. |

## Build a fusion

[![Rift Rush with all four fusion weapons cutting through two drone flanks](docs/constellations.jpg)](https://prism.ericrolph.workers.dev/)

Choose two **different** shards from a row to fire a second weapon automatically. The third unlocks tier II. Reach eight combined levels across all three to hit tier III. Weapons stack, so you can run all four together.

| Weapon | Recipe | Tier I → III |
| --- | --- | --- |
| Thunderhead | Arc, Frost, Echo | Chain chilling lightning through up to 3, 5, then 9 targets. |
| Razor Orbit | Halo, Phase Step, Mirror | Spin 2, 4, then 6 blades. Dash to fling them outward and reel them back. |
| Sunfall | Lens, Split, Chromatic | Drop 1, 2, then 4 suns on dense packs. |
| Eventide | Cascade, Magnet, Interference | Pull enemies into a spiral and crush them. Each tier widens the well and shortens its cooldown. |

Try **Thunderhead + Razor Orbit**. Each blade fires lightning on a dash, then deals double damage to slowed enemies. **Sunfall + Eventide** makes every collapsing well erupt into a ring of suns.

Click or tap a recipe during a draft to pin it. Press `F` on the keyboard or `X` on a controller to cycle pins. The next draft or reroll reserves a regular shard offer for that recipe while an eligible part remains. Your current hand stays put. Click the pin again to clear it.

## Choose an ascension

At tier II, each fusion gets a bonus choice. Pick one of two forms or take the rare artifact on the third card. Taking the artifact keeps the original weapon and gives up its ascension for this run. Either way, you can still reach tier III and trigger the weapon's pair effects.

![Gallery of the eight ascension effects rendered by the game's shaders](docs/ascensions.webp)

| Fusion | First form | Second form |
| --- | --- | --- |
| Thunderhead | **Ball Lightning** hunts packs, chilling enemies and chaining bolts. | **Storm Grid** cuts through up to six directions at once. |
| Razor Orbit | **Saturn** spins two blade rings in opposite directions. Dash to expand both. | **Star Sling** throws blades that cut again on return. Dash to relaunch them. |
| Sunfall | **Solar Lance** sweeps a continuous beam through dense packs. | **Meteor Choir** sends explosions rippling out from each impact. |
| Eventide | **Twin Horizons** tears enemies apart between two orbiting black holes. | **White Hole** blasts swarms away in expanding waves. |

**Artifact vaults** open after your regular pick at ranks 4, 13, 25, 40 and 60. Choose one of three artifacts for free. Each vault has a one-in-five chance to offer a mythic, with a guaranteed mythic offer at rank 25. **Loaded Dice** adds a level to every future shard pick. **Forbidden Prism** unlocks Kaleidoscope, Afterimage Engine and Whiteout together.

Try **Ball Lightning + Ice Nine** to shatter chilled enemies below 55% health. Or take **Twin Horizons + Grave Bloom** to draw enemies into the 170 m blast that follows every twelfth kill. Add **Meteor Choir** to light up each collapse.

## Break a boss seal

Each boss has a different pattern. When the countdown ends, be inside a mint ring or mid-dash. Success breaks the seal, removes part of the boss's health and opens a brief 1.75× damage window. Missing costs hull through your barrier and gives you another attempt. Strong builds can face up to three seals before the gauntlet, and a single huge hit stops at the next seal.

## Survive the gauntlet

Jump into [Gauntlet practice](https://prism.ericrolph.workers.dev/?practice=gauntlet) at 25:00 or [fight Star Eater](https://prism.ericrolph.workers.dev/?practice=star-eater) at 29:00. Both links give you all four tier III superweapons, show live FPS and keep practice results out of records and the Ghost roster. Restart repeats practice. Return to the title screen for a normal run.

At **25:00** in Endless, a new boss arrives every minute. The first four retreat without dropping a chest if their minute expires. **Star Eater** will chase you past 30:00. The run continues after its defeat.

| Time | Boss | Seals | Where to move |
| --- | --- | ---: | --- |
| 25:00 | Iron Crown | 5 | Follow one of the four corners as it folds inward. |
| 26:00 | Mirror Tempest | 6 | Aim for the nearer of two reflections trading places. |
| 27:00 | Trinity | 7 | Three rings reverse rotation on alternating seals. |
| 28:00 | Falling Star | 8 | Intercept the single descending moon. |
| 29:00 | Star Eater | 10 | Survive the four previous patterns, then alternate between a shrinking band and twin stars. Stay out of the hole. |

**Dash as the red lanes fire** to reflect the barrage, trigger a blast and get your dash back. Between volleys, watch the meter below your hull. Each dash adds 20% charge. From 25:00 your tier II superweapons automatically cycle through every available pair. Two tier IIIs add extra strikes.

| Pair | Attack |
| --- | --- |
| Thunderhead + Razor Orbit | **Arc Saw** expands a crackling ring of blades. |
| Thunderhead + Sunfall | **Solar Tempest** ignites suns along a path of lightning. |
| Thunderhead + Eventide | **Ion Vortex** sweeps electric spokes around a gravity well. |
| Razor Orbit + Sunfall | **Helix Flare** spirals solar blades down a lane. |
| Razor Orbit + Eventide | **Tidal Shear** closes a pair of gravitational scissors. |
| Sunfall + Eventide | **Total Eclipse** drags flares into a collapsing well. |

From **29:00**, reach tier III on all four to unleash **Prism Collapse** on the next cast and every fourth cast after it. The rotating star pulls the swarm in, cuts four lanes and detonates. Time it for an exposed boss.

## Controls

- **Keyboard + Mouse (Full Hybrid Mode):**
  - `WASD` / Arrow keys — glide across the 3D sphere
  - **Mouse Aim + Left Click (`LMB`)** — counter-snipe hostile **Pink Ghost Player Snipers**, shatter **Boss Weakpoints / Lattice Relays / Reflector Rear Cores**, or fire precision-crit **Focused Prism Lances** (modified by your shards!); **Hold `LMB`** on orbital **Track Hunter Ghosts** to break their lock
  - **Right Click (`RMB`) / `Q`** — trigger **Prismatic Dead-Eye Overdrive** when 100% charged (`0.32×` time-dilation — sweep cursor to paint up to 6 golden orbital rail locks!); falls back to **Phase Dash** while charging
  - `Space` / `Shift` — **Phase Dash** (scales from `125M → 317M+` with `Phase Step` & `Momentum` and leaves a damaging **Chromatic Warp Ribbon**)
  - `1` / `2` / `3` — pick shard / evolution / Hyper-Prism Overclock (`R` Reroll, `X` Skip, click `BANISH` on any card to permanently prune it) · `Esc` — Pause & Build Spectrum
- **Twin-Stick Gamepad:** Left stick / D-pad move · **Right stick** steers the optical crosshair · `RT`/`RB` snipe/track · `LB` Dead-Eye Overdrive · `A`/`LT` Phase Dash · `Start` pause · D-pad + `A`/`Y`/`B` in shard picker
- **Touch** — Drag to steer. Tap to snipe or hold and follow a moving ghost. Aim with a second finger while steering. Double-tap or use the cyan button to dash. Sweep from the charged gold button to mark Dead-Eye targets.

## Core Loop, Ghost Sniper Duels & 6-Boss Escalation

1. **15:00 Run · 6 Distinct Multi-Phase Bosses (Target Rank 45–50 + Endless Overclock):**
   - `2:30` **The Prism Lattice** (rotating crystal shield relays — click relays to stagger)
   - `5:00` **Prism Sentinel** (armored beam fortress with glowing breakable shield)
   - `7:30` **The Mirror Sovereign** (telegraphing sniper clone boss — counter-snipe its mirror lock!)
   - `10:00` **Chromatic Hydra** (multi-headed radial barrage titan)
   - `12:30` **The Chrono Eclipse** (orbiting Lunar Prisms — snipe prisms to halt time-freeze rings)
   - `14:00` **Void Prism — Apex Finale** (defeat it for a relic, then hold out until 15:00)
   - Every boss and captured **Golden Prism Obelisk** drops a **Relic Chest** (`+2` shard levels + full hull heal + Reroll + Banish).
2. **4 Playable Prism Cores + 13 Tactical Enemy Archetypes:**
   - Choose *Sniper Lens*, *Phase Blade*, *Refraction Nova*, or *Resonance Conduit* on launch.
   - Fight 13 distinct enemy behaviors including **Weaver** laser-tether pairs, **Reflector** directional mirror shields (flank or snipe rear weakpoint), **Anchor** gravity wells, **Stalker** predictive teleporters, and fleeing golden **Carrier** loot beetles.
3. **Hostile Ghost Player Sniper Network, Resonance Surge Power-Up & Cumulative Optical Mastery:**
   - Qualifying Classic and Daily runs upload asynchronously to a **Cloudflare SQLite Durable Object** (`/api/ghosts`), letting real players' callsigns & builds invade other arenas as hostile Pink Spectral Snipers (plus 8 built-in Ace Phantoms & rare **Golden Ace Phantoms**).
   - **Immediate 4-Tier Build-Scaling Resonance Surge Power-Up:** Every single aim-trainer hit, Smooth Track tick, or boss weakpoint snipe immediately ignites & escalates **Resonance Surge** (`I · Focused → II · Amplified → III · Supercharged → IV · Hyper-Prism`), visibly haloing your prism and supercharging your **entire drafted build**:
     - Global build damage up to **`+220%`** (scaling multiplicatively with your Rank, total shard levels, active synergies, and evolutions across auto-beams, Halo, Arc, Minefield, Lance, Interference, and Barrier)
     - Auto-salvo fire rate up to **`+100%+`**, bonus extra Overdrive beam at Surge III+, faster move speed & Dash recharge, and **`1.5× → 6×` Global XP Vacuum**
     - **Every Shard Scales With Aim & Surge:** `Halo` spins up to `2.4×` faster, `Arc` chains `+4` extra jumps & strikes from targets, `Minefield` drops supercharged mines on hit, `Siphon`/`Barrier` restore HP & Shield on every hit, `Frost` unleashes Cryo Novas, `Diffract` scatters starbursts, `Mirror` adds rear/quad sniper lances, `Lance` shaves cooldown per hit, and **completing a Ghost Duel fires a full Phantom Build Salvo** using your entire `compose_salvo` build directly from the shattered Ghost!
   - **Cumulative Optical Mastery + RMB Dead-Eye:** Winning Ghost Duels permanently stacks Optical Mastery (`+5%` global DMG & `+2%` crit per stack), unlocks **4 Milestone Perks** at `3 / 7 / 12 / 20` stacks (*Weakpoint Sight*, *Prism Ricochet*, *Phase Refund*, *Spectral Overclock*), and charges **RMB Prismatic Dead-Eye Overdrive**.

## Studio-Grade Adaptive Procedural Soundtrack (`web/src/music.ts`)

100% real-time Web Audio API synthesis driven by a sample-accurate lookahead scheduler — zero external audio files:
- **Studio DSP Mastering Bus:** Procedural 2-second stereo **Hall/Plate Convolution Reverb** (`ConvolverNode`), warm **analog tape soft-saturation** (`WaveShaperNode`), **kick-triggered sidechain pumping bus**, and **tempo-locked stereo ping-pong delay** that automatically tracks live BPM shifts.
- **Dynamic Live Gameplay Reactivity (7 Vertical Stems + Living Tempo):**
  - **Live BPM Pace Scaling:** Tempo accelerates smoothly (`+0 to +16 BPM`) with wave progression, swarm density, kill velocity, Resonance Surge tier, and boss phases.
  - **Resonance Surge (`I–IV`):** Ignites wide detuned supersaw power-chords, twin harmony/octave lead doubling, driving ride cymbals, celestial formant choir at Tier IV, and opens the master filter wide.
  - **Prismatic Dead-Eye Slow-Mo:** Immediately dives the soundtrack underwater (`390 Hz` resonant low-pass + heavy dark reverb wash + `0.64×` tempo stretch), slamming back open with a wide crash + war-taiko drop on rail detonation.
  - **Hostile Ghost Sniper Lock-On:** Injects an in-key staccato sonar-pizzicato tension ostinato that doubles speed when `FIRE IMMINENT!`.
  - **Obelisk Capture & Low Hull:** Swelling dual-formant celestial choir during Obelisk captures, and a visceral sub-bass heartbeat pulse below 35% Hull.
- **5 Evolving 4-Phrase Movements + 3 Bespoke Boss Themes (including 7/8 Odd-Meter!):**
  1. *I. Nebula Awakening* (`D Dorian`, 118+ BPM) — progressive synth-rock groove with portamento Reese bass & polyrhythmic arps
  2. *II. Spectral Velocity* (`F# Dorian`, 126+ BPM) — liquid drum-and-bass two-step breakbeat & octave slap bass
  3. *III. Baroque Reactor* (`D Harmonic Minor`, 128+ BPM) — Bach-inspired 16th FM-harpsichord counterpoint over descending chromatic bassline
  4. *IV. Chromatic Drift* (`Neo-Riemannian Modal Interchange`, 122+ BPM) — chromatic mediants (`Dm9 → F#maj7 → Bm9`) & Neapolitan `bII` (`Ebmaj7`) cinematic half-time drops
  5. *V. Hyper-Prism Overdrive* (`E Dorian`, 134+ BPM) — cyber-symphonic four-on-the-floor climax with two-part counterpoint
  6. *Boss Themes:* **Iron Geometry** (*Lattice & Sentinel*), **Chrono Paradox [7/8]** (14-step odd-meter progressive clockwork for *Mirror Sovereign & Chrono Eclipse*), and **Void Apocalypse** (142+ BPM war-taiko symphonic finale for *Hydra & Void Prism*)
- **Harmonically-Locked SFX (`web/src/audio.ts`):** Gem pickup cascades, aim hits, and Surge fanfares pull consonant frequencies directly from the currently sounding chord in `MusicEngine`, with live track/BPM/state displayed in the top telemetry bar.

## Spectral WebGL2 Rendering Pipeline

Stars drift across a nebula that changes color as the run heats up. Each enemy family has a distinct silhouette. Fusion shaders use the same clock as their damage, so the well contracts on impact even during Dead-Eye. Reduced quality pares back stars, particles and beam detail.

- **Anti-Whiteout Chroma-Preserving Thin-Film Tone Mapping:** Replaces blinding additive whiteouts in 1,600-beam late-game storms with dynamic per-beam density attenuation (`u_beam_density`) and thin-film optical interference fringes so dense overlaps refract into vivid jewel filaments.
- **4-Level Dual Kawase HDR Bloom Pyramid** (`1/2 → 1/4 → 1/8 → 1/16` down + 8-tap additive tent up) + temporal persistence + WebGL context loss/restore recovery.
- **GPU Faceted Geometric SDFs:** Spinning 6-faceted rainbow player prism, diamond gems, beveled crystal hexes, sharp chevron drones, 8-point starburst elites/bosses, and hollow chromatic wave rings over an anti-aliased sapphire Fresnel globe and procedural starfield.

## Measure the fleet

The HUD and run report count **foes** and **sprites** separately. A squad has one movement path, health pool and collision volume. The renderer expands a 32-byte squad record into a leader and wing ships with a single instanced point draw for the whole fleet. The fleet budget allows up to 320,000 ship and debris sprites per frame. Other effects add to the displayed sprite count. Beams are tracked separately.

The renderer thins cosmetic wings as the independent swarm fills the arena or frame rate drops. This preserves the tactical leaders and their hit areas. The WebGPU simulation uses a 12-byte persistent record per fighter and an 8-byte spatial entry. Twenty million fighters use about 381 MiB for those buffers and up to 76 MiB for the visible ID list. The largest binding requires 240,000,000 bytes. The spatial entry packs a 25-bit fighter ID and a 7-bit radius alongside the position. At full density each of the three per-fighter passes uses three rows of 52,084 workgroups. Each group covers 128 slots. The final 256 slots are padding. A compute pass compacts that list for an indirect draw. Offscreen fighters still move and take damage. Dense groups sample a rotating subset of neighbors for separation. Each fighter checks the pilot and its local weapon hits every tick. A 12-byte asynchronous report carries kills, pilot contacts and a targeting candidate back to Rust. The run report counts confirmed kills through the latest packet.

During the gauntlet, the GPU indexes attacks in 64-pixel tiles. A tile can skip the movement and damage calculations only when a single hit is guaranteed to destroy every fighter in it. Each kill still increments the counter and respawns that fighter. Large shockwaves use a mesh around the visible rim so the renderer can skip the transparent center.

Above ten million fighters, the game checks for outstanding GPU work before rendering an early frame. If the previous submission is still in flight and less than 7.5 ms has elapsed, it waits for the next animation callback. The next simulation step uses the elapsed time since the last rendered frame. On a fast display this can reduce input lag and uneven frame intervals. At 120 Hz or below, regular refresh intervals already exceed that threshold.

For a five-minute stress test, hold twenty million fighters active from 25:00 through 30:00 in a separate benchmark build. Compare against the normal adaptive ramp on High. Check that fighters on both sides of the dispatch rows and the 24-bit ID boundary, plus the last fighter in the pool, all move and retain their own health. Check the active population and completed submissions throughout, then compare frame intervals against the 16.67 ms budget and report the slowest rolling second. Time spent in hit-stop can make five minutes of gameplay take longer than five minutes of wall time.

- With the development server running, open [the fleet benchmark](http://localhost:5173/bench/fleet.html). It renders a fixed 1440 × 810 scene at four densities. Times are medians of five 12-frame batches including readback, excluding game logic and HUD.
- Run `cargo test --release crowded_arena -- --ignored --nocapture` for CPU update and draw-buffer timings with 2,048 high-health squads and a heavy beam build.
- Run `cargo test --release swarm_finale_profile -- --ignored --nocapture` to compare stationary and moving builds during the last ten seconds of Rush.

## Local Development

```bash
# Run the simulation tests and optional Rift Rush balance reports
cargo test
cargo test --release rush_report -- --ignored --nocapture
# Profile two Rush pilots and two full Classic builds
cargo test --release swarm_pilot -- --ignored --nocapture

# Build optimized release WebAssembly module
wasm-pack build --release --target web --out-dir web/wasm --out-name prism

# Typecheck & run Vite dev server
cd web
npm ci
npm run dev
```

For a repeatable local start, open `/?seed=2026&mode=rush` or `/?seed=2026` for Classic. The seed initializes the simulation. Steering, input timing, viewport size, and draft choices affect the outcome.

The WebGL2 arena and audio are procedural. The launch screen uses original generated artwork in `web/public/refraction.webp` and a self-hosted Space Grotesk Latin font distributed under the [SIL Open Font License](web/public/Space-Grotesk-OFL.txt).

## Layout

```
prism-game/
├── src/
│   ├── lib.rs                      #[wasm_bindgen] surface + #[repr(C)] zero-copy GPU/popup/ghost structs
│   ├── game/                       Modular simulation (mod, constants, globe, enemies, boss, weapons, combat, aim, progression, rush, update, render)
│   ├── spatial.rs                  Zero-allocation flat spatial hash grid (O(N) broadphase & separation)
│   ├── shards.rs                   23 shard operators, 19 synergies, 5 evolutions, 4 Hyper-Prism Overclocks, Banish
│   ├── entities.rs                 PrismCore archetypes, enemies, bosses, PrismObelisk & GhostProfile
│   ├── math.rs                     Deterministic seeded xorshift RNG
│   └── game_tests.rs               Deterministic simulation tests and balance reports
├── worker/
│   └── index.js                    Cloudflare Worker + SQLite Durable Object live Ghost Roster API (/api/ghosts)
└── web/
    ├── index.html                  Bespoke UI, Prism Core selector, Optical Mastery / Dead-Eye HUD, Relic Chests
    ├── public/                     Strict CSP _headers + geometric SVG favicon
    └── src/
        ├── main.ts                 Bootstrap, RAF loop, Core selector, Ghost sync, Banish/Relic modal, Dossier
        ├── lobby.ts                Mode and core selection, controls, settings and art
        ├── rifts.ts                Gate markers, link history and route guidance
        ├── touch.ts                Steering, direct aiming and ability buttons
        ├── ghosts.ts               Client GhostNetwork sync (/api/ghosts + localStorage + Ace Phantom fallback)
        ├── renderer.ts             WebGL2 5-pass Dual Kawase HDR pipeline + beam density attenuation
        ├── shaders.ts              GLSL 300 ES — faceted SDFs, beams, globe/starfield, thin-film tonemap
        ├── overlay.ts              2D canvas Ghost callsigns, weakpoint reticles, Dead-Eye vignette & beacons
        ├── music.ts                6-movement classic/modern adaptive synth & drum soundtrack engine
        ├── audio.ts                Harmonically-locked SFX + Ghost Lock/Shot, Dead-Eye & Obelisk synth
        ├── shardIcons.ts           23 bespoke inline-SVG optical shard emblems + 5 evolution glyphs
        └── input.ts                Keyboard, Mouse sniping/RMB Dead-Eye, Touch & Twin-Stick Gamepad
```
