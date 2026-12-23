# How Prism works

Notes for developers. Players want the [README](../README.md) or the [player's guide](PLAYERS_GUIDE.md).

The simulation is written in Rust and compiled to WebAssembly. A TypeScript front end draws it with WebGL2 and plays the audio. Where WebGPU is available, a compute simulation adds a second population of independent fighters. A Cloudflare Worker serves the game and a small ghost roster API.

- [Measure the fleet](#measure-the-fleet)
- [Rendering](#rendering)
- [Music and sound](#music-and-sound)
- [Ghost network](#ghost-network)
- [Code layout](#code-layout)

## Measure the fleet

### Foes and sprites

The HUD and run report count **foes** and **sprites** separately. A squad has one movement path, health pool and collision volume. The renderer expands a 32-byte squad record into a leader and wing ships with a single instanced point draw for the whole fleet. The fleet budget allows up to 320,000 ship and debris sprites per frame. Other effects add to the displayed sprite count. Beams are tracked separately.

The renderer thins cosmetic wings as the independent swarm fills the arena or frame rate drops. This preserves the tactical leaders and their hit areas.

### WebGPU swarm

The WebGPU simulation uses a 12-byte persistent record per fighter and an 8-byte spatial entry. The spatial entry packs a 25-bit fighter ID and a 7-bit radius alongside the position.

| At twenty million fighters | Size |
| --- | ---: |
| Fighter records and spatial entries | About 381 MiB |
| Visible ID list | Up to 76 MiB |
| Largest single binding | 240,000,000 bytes |

At full density each of the three per-fighter passes uses three rows of 52,084 workgroups. Each group covers 128 slots. The final 256 slots are padding. A compute pass compacts the visible ID list for an indirect draw.

Offscreen fighters still move and take damage. Dense groups sample a rotating subset of neighbors for separation. Each fighter checks the pilot and its local weapon hits every tick. A 12-byte asynchronous report carries kills, pilot contacts and a targeting candidate back to Rust. The run report counts confirmed kills through the latest packet.

During the gauntlet, the GPU indexes attacks in 64-pixel tiles. A tile can skip the movement and damage calculations only when a single hit is guaranteed to destroy every fighter in it. Each kill still increments the counter and respawns that fighter. Large shockwaves use a mesh around the visible rim so the renderer can skip the transparent center.

### Frame pacing

Above ten million fighters, the game checks for outstanding GPU work before rendering an early frame. If the previous submission is still in flight and less than 7.5 ms has elapsed, it waits for the next animation callback. The next simulation step uses the elapsed time since the last rendered frame. On a fast display this can reduce input lag and uneven frame intervals. At 120 Hz or below, regular refresh intervals already exceed that threshold.

### Benchmarks

| To measure | Do this |
| --- | --- |
| Fleet rendering | With the development server running, open [the fleet benchmark](http://localhost:5173/bench/fleet.html). It renders a fixed 1440 × 810 scene at four densities. Times are medians of five 12-frame batches including readback, excluding game logic and HUD |
| CPU update and draw-buffer time with 2,048 high-health squads and a heavy beam build | `cargo test --release crowded_arena -- --ignored --nocapture` |
| Stationary and moving builds during the last ten seconds of Rush | `cargo test --release swarm_finale_profile -- --ignored --nocapture` |
| Two Rush pilots and two full Classic builds | `cargo test --release swarm_pilot -- --ignored --nocapture` |
| Rift Rush balance | `cargo test --release rush_report -- --ignored --nocapture` |

`/?seed=2026&mode=rush` and `/?seed=2026` give a repeatable local start. The seed initializes the simulation. Steering, input timing, viewport size, and draft choices affect the outcome.

### Five-minute stress test

Hold twenty million fighters active from 25:00 through 30:00 in a separate benchmark build. Compare against the normal adaptive ramp on High.

1. Check that fighters on both sides of the dispatch rows and the 24-bit ID boundary, plus the last fighter in the pool, all move and retain their own health.
2. Check the active population and completed submissions throughout.
3. Compare frame intervals against the 16.67 ms budget and report the slowest rolling second.

Time spent in hit-stop can make five minutes of gameplay take longer than five minutes of wall time.

## Rendering

Stars drift across a nebula that changes color as the run heats up. Each enemy family has a distinct silhouette. Fusion shaders use the same clock as their damage, so the well contracts on impact even during Dead-Eye. Reduced quality pares back stars, particles and beam detail.

- **Tone mapping.** Hundreds of overlapping beams in a late run would normally add up to white. The renderer lowers the energy of each beam as density rises (`u_beam_density`) and adds thin-film interference fringes, so dense overlaps keep their color.
- **Bloom.** A four-level Dual Kawase pyramid samples down through 1/2, 1/4, 1/8 and 1/16 size, then back up with an 8-tap additive tent. Temporal persistence adds trails.
- **Shapes.** Distance fields on the GPU draw the six-faceted player prism, diamond gems, beveled crystal hexes, chevron drones, 8-point starburst elites and bosses, and hollow wave rings. They sit over an anti-aliased globe and a procedural starfield.
- **Recovery.** The renderer restores itself after the browser loses and returns the WebGL context.

## Music and sound

All audio is synthesized live with the Web Audio API. There are no audio files. `web/src/music.ts` schedules notes ahead of time and `web/src/audio.ts` plays effects in tune with the current chord. The top bar shows the current track, tempo and state.

The mix runs through a 2-second stereo convolution reverb (`ConvolverNode`), soft tape saturation (`WaveShaperNode`), a bus that ducks with the kick drum, and a stereo ping-pong delay locked to the live tempo.

### What the music reacts to

| In the game | In the music |
| --- | --- |
| Wave, swarm density, kill speed, Surge tier and boss phase | The tempo rises, up to 156 BPM |
| Resonance Surge | Wide supersaw chords, a doubled lead and ride cymbals. The filter opens, and a choir joins at tier IV |
| Dead-Eye | A 390 Hz low-pass filter, heavy reverb and 0.64× tempo, then a crash and a drum hit when the shots land |
| A ghost locks on | A tense plucked pattern that doubles in speed when the ghost is about to fire |
| Capturing an obelisk | A swelling choir |
| Hull below 35% | A low heartbeat |

### Tracks

| Track | Key | Starting tempo | Style |
| --- | --- | ---: | --- |
| I. Nebula Awakening | D Dorian | 118 BPM | Progressive synth-rock with a sliding Reese bass and polyrhythmic arpeggios |
| II. Spectral Velocity | F# Dorian | 126 BPM | Liquid drum-and-bass with octave slap bass |
| III. Baroque Reactor | D harmonic minor | 128 BPM | Bach-inspired FM harpsichord over a descending chromatic bassline |
| IV. Chromatic Drift | Neo-Riemannian, shifting modes | 122 BPM | Chromatic mediants (`Dm9 → F#maj7 → Bm9`) and half-time drops on a Neapolitan `bII` (`Ebmaj7`) |
| V. Hyper-Prism Overdrive | E Dorian | 134 BPM | Four-on-the-floor climax with two-part counterpoint |

| Boss theme | Plays for | Starting tempo |
| --- | --- | ---: |
| Iron Geometry | Prism Lattice and Prism Sentinel | 136 BPM |
| Chrono Paradox, in 7/8 | Mirror Sovereign and Chrono Eclipse | 138 BPM |
| Void Apocalypse | Chromatic Hydra and Void Prism | 142 BPM |

## Ghost network

`worker/index.js` serves the static site and keeps the ghost roster in a Cloudflare Durable Object with SQLite storage.

| Request | What it does |
| --- | --- |
| `GET /api/ghosts` | Returns ghosts and network totals |
| `POST /api/ghosts` | Uploads a finished Classic or Daily run |
| `POST /api/ghosts/duel` | Adds one to the shared count of won duels |

An uploaded ghost holds a callsign, core, play style, peak rank, aim results, score, wave, color and top shard. The server also stores the sender's IP address with it. Each address can keep six ghosts, and the roster keeps at most 72 from players. Requests are rate-limited. The API does not return IP addresses.

If the API can't be reached, the game uses ghosts saved in the browser and eight built-in Ace Phantoms.

## Code layout

```
prism-game/
├── src/
│   ├── lib.rs                      #[wasm_bindgen] surface + #[repr(C)] zero-copy GPU/popup/ghost structs
│   ├── game/                       Modular simulation (see AGENTS.md for the main submodules)
│   ├── spatial.rs                  Zero-allocation flat spatial hash grid (O(N) broadphase & separation)
│   ├── shards.rs                   23 shard operators, 19 synergies, 5 evolutions, 4 Hyper-Prism Overclocks, Banish
│   ├── entities.rs                 PrismCore archetypes, enemies, bosses, PrismObelisk & GhostProfile
│   ├── math.rs                     Deterministic seeded xorshift RNG
│   └── game_tests.rs               Deterministic simulation tests and balance reports
├── tests/                          Node tests for the swarm budget, ghosts and front-end helpers
├── worker/
│   └── index.js                    Cloudflare Worker + SQLite Durable Object live Ghost Roster API (/api/ghosts)
└── web/
    ├── index.html                  UI, Prism Core selector, Optical Mastery / Dead-Eye HUD, Relic Chests
    ├── bench/fleet.html            Fleet rendering benchmark
    ├── public/                     Strict CSP _headers, favicon, launch art and font
    └── src/
        ├── main.ts                 Bootstrap, RAF loop, Core selector, Ghost sync, Banish/Relic modal, Dossier
        ├── lobby.ts                Mode and core selection, controls, settings and art
        ├── rifts.ts                Gate markers, link history and route guidance
        ├── fusions.ts              Fusion recipes, tiers and pair attacks in the HUD
        ├── treasures.ts            Run rules, ascensions and artifacts
        ├── input.ts                Keyboard, mouse sniping and Dead-Eye, touch & twin-stick gamepad
        ├── touch.ts                Steering, direct aiming and ability buttons
        ├── ghosts.ts               Client GhostNetwork sync (/api/ghosts + localStorage + Ace Phantom fallback)
        ├── swarm.ts, swarm.wgsl    WebGPU swarm simulation
        ├── swarmBudget.ts          Swarm size over time, quality caps and frame-time control
        ├── fleet.ts                Instanced squad drawing
        ├── renderer.ts             WebGL2 5-pass Dual Kawase HDR pipeline + beam density attenuation
        ├── shaders.ts              GLSL 300 ES — faceted SDFs, beams, globe/starfield, thin-film tonemap
        ├── overlay.ts              2D canvas Ghost callsigns, weakpoint reticles, Dead-Eye vignette & beacons
        ├── music.ts                Adaptive soundtrack: five movements and three boss themes
        ├── audio.ts                Harmonically-locked SFX + Ghost Lock/Shot, Dead-Eye & Obelisk synth
        └── shardIcons.ts           23 inline-SVG optical shard emblems + 5 evolution glyphs
```
