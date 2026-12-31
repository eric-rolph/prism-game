# Prism

[![Play Live](https://img.shields.io/badge/Play%20Live-prism.ericrolph.workers.dev-38bdf8)](https://prism.ericrolph.workers.dev/)
[![Rust + WASM](https://img.shields.io/badge/Rust-WebAssembly%20%2B%20GLSL-f97316?logo=rust&logoColor=white)](https://github.com/eric-rolph/prism-game)

Prism is a browser action roguelite. Steer a crystal around a globe, refract your auto-fire through shards, and duel ghost snipers. Chase a score in Rift Rush, race through six duels in Boss Blitz or build toward Endless in Classic and Daily.

**[▶ Play Prism](https://prism.ericrolph.workers.dev/)** · [Player's guide](docs/PLAYERS_GUIDE.md) · [How it works](docs/HOW_IT_WORKS.md)

[![Rift Rush with all four fusion weapons cutting through two drone flanks](docs/constellations.jpg)](https://prism.ericrolph.workers.dev/)

## Your first run

1. **Keep moving.** Your prism fires by itself. You steer, dash and dodge.
2. **Collect diamonds.** They fill the bar at the bottom. Each new rank lets you pick a shard that changes your shots.
3. **Build a fusion.** Two different shards from one [recipe](#build-a-fusion) add a second weapon that also fires by itself.
4. **Leave the red lanes.** Get out of the shaded area before the dotted lines meet, or dash as they fire.

## Pick a run

| Run | Length | What you do |
| --- | --- | --- |
| **Rift Rush** | 3 min | Steer through gates 1, 2 and 3 in order within eight seconds. A new route opens every 12 seconds. Three bosses |
| **[Boss Blitz](https://prism.ericrolph.workers.dev/?mode=blitz)** | 6 duels | Start with a fusion and 20 seconds. Win a duel for five more seconds, parry for one or trade a relic for three |
| **Classic** | 15 min | Survive six bosses, golden obelisks and ghost duels, then carry on into Endless if you like |
| **Daily** | 15 min | Classic rules, with one shared starting seed per UTC day |

In Rush, each gate restores your dash. The third fires a shockwave that clears shots, shatters nearby enemies and strikes an unsealed boss. A missed route costs only the bonus.

**After gate 2, choose your finish.** Fly straight to 3 to repair up to 8 hull. For a gold route, touch the star and reach 3 within 2.5 seconds of passing 2. You trade the repair for a six-second spinning laser and 250–500 extra points. If the star fades, you can still take the repair before the route closes.

[![Rift Rush with three numbered gates, a countdown and the Phase Blade core](docs/preview.png)](https://prism.ericrolph.workers.dev/)

## Controls

| Action | Keyboard and mouse | Gamepad | Touch |
| --- | --- | --- | --- |
| Move | `WASD` or arrows | Left stick or D-pad | Drag |
| Dash | `Space` or `Shift` | `A` or `LT` | Double-tap or cyan button |
| Aim | Mouse | Right stick | Second finger |
| Snipe, or hold to track | Left click | `RT` or `RB` | Tap or hold |
| Switch Kite | `C` or click the role | `X` | Wing button |
| Core Burst | `E` | `Y` | Purple Burst button |
| Dead-Eye | `Q` or right click | `LB` | Gold button |
| Pick a card | `1` `2` `3` | D-pad, then `A` | Tap |
| Reroll or skip | `R` or `X` | `Y` or `B` | Tap |
| Pin a recipe | `F` | `X` | Tap the recipe |
| Pause | `Esc` | `Start` | Pause button |

**[Kite](docs/PLAYERS_GUIDE.md#command-kite)** flies beside you. Press `C` to cycle between Strike, Guard and Gather. Try switching to Guard just before you fire a Burst to repair your hull. Every gem adds one charge and each parry adds five. All three roles upgrade at 24 and 96 charge. Cast once per role to fly with all three ships for eight seconds.

**Core Burst** starts ready. Press `E` for a piercing volley, rapid dashes, a defensive pulse or a lightning field, depending on your core. Dash through a pink shot or time a dash as the red lanes fire to cut six seconds off the 12-second recharge. See [the four powers and their medals](docs/PLAYERS_GUIDE.md#use-your-core-burst).

**Dead-Eye** slows time while you sweep over up to six targets. With a mouse, keyboard or gamepad, the same button dashes until Dead-Eye is fully charged.

## Build a fusion

On the launch screen, pin a fusion to get a matching offer in your first draft. Try **Sniper Lens + Sunfall**. You start with Lens, so taking Split or Chromatic fires your first sun.

Choose two **different** shards from a row to fire a second weapon automatically. The third unlocks tier II. Reach eight combined levels across all three to hit tier III. Weapons stack, so you can run all four together.

| Weapon | Recipe | What it does |
| --- | --- | --- |
| Thunderhead | Arc, Frost, Echo | Chains chilling lightning between targets |
| Razor Orbit | Halo, Phase Step, Mirror | Spins blades that fly outward when you dash |
| Sunfall | Lens, Split, Chromatic | Drops suns on dense packs |
| Eventide | Cascade, Magnet, Interference | Pulls enemies into a spiral and crushes them |

Try **Thunderhead + Razor Orbit** or **Sunfall + Eventide** first, because each pair boosts the other. The guide covers [tiers and pins](docs/PLAYERS_GUIDE.md#build-a-fusion), [ascensions and artifacts](docs/PLAYERS_GUIDE.md#choose-an-ascension) and the [six run rules](docs/PLAYERS_GUIDE.md#find-your-runs-rule).

## Survive the gauntlet

After you win Classic or Daily, choose **Continue Endless** to keep your build. At **25:00** a new boss arrives every minute for five minutes.

You can practice it now. [Start at 25:00](https://prism.ericrolph.workers.dev/?practice=gauntlet) or [fight Star Eater](https://prism.ericrolph.workers.dev/?practice=star-eater) with all four superweapons at tier III. Practice results stay out of your records. The [boss table](docs/PLAYERS_GUIDE.md#survive-the-gauntlet) shows where to move.

## Fight the swarm

In a browser with WebGPU, a separate orange swarm fills the arena. It can reach twenty million fighters late in Endless on a capable device with **FX** set to **High**. The game aims for 60 FPS and thins the swarm when your device falls behind.

If the game runs slowly, set **FX** to **Balanced** or **Reduced** in Settings. Without WebGPU, the WebGL2 game still runs with its tactical enemies, bosses, gauntlet and superweapons. See the [swarm sizes](docs/PLAYERS_GUIDE.md#fight-the-swarm).

## Online ghosts and your data

Prism has no sign-in. When a Classic or Daily run ends at rank 2 or higher, or with at least 150 points, the game uploads a ghost of it. Your run can then appear as a sniper in other players' arenas. Other players can see your callsign, core, top shard, rank and scores. The server also stores your IP address with the run and uses it to limit how many ghosts each address can keep.

You can change your callsign on the launch screen. Rift Rush, Boss Blitz and practice runs stay local. Your records list is stored in your browser.

## Run it locally

You need stable [Rust](https://www.rust-lang.org/tools/install), [wasm-pack](https://wasm-bindgen.github.io/wasm-pack/installer/) and Node.js.

```bash
# Build the simulation as WebAssembly
wasm-pack build --release --target web --out-dir web/wasm --out-name prism

# Start the web app
cd web
npm ci
npm run dev
```

Open `http://localhost:5173`. For a repeatable start, open `/?seed=2026&mode=rush`, `/?seed=2026&mode=blitz` or `/?seed=2026` for Classic.

`cargo test` runs the simulation tests. Local runs use the built-in ghosts and any saved in your browser.

## For developers

The simulation is Rust compiled to WebAssembly. The front end is TypeScript with WebGL2, plus WebGPU for the swarm. A Cloudflare Worker serves the game and the ghost roster.

| I want to | Read |
| --- | --- |
| Understand the swarm, renderer, music and code layout | [How it works](docs/HOW_IT_WORKS.md) |
| Profile a build | [Measure the fleet](docs/HOW_IT_WORKS.md#measure-the-fleet) |
| See what is planned and what shipped | [Development roadmap](docs/DEVELOPMENT_ROADMAP.md) |
| Work on it with an AI assistant | [Agent notes](AGENTS.md) |

## Credits and license

The WebGL2 arena and audio are procedural. The launch screen uses original generated artwork in `web/public/refraction.webp` and a self-hosted Space Grotesk Latin font distributed under the [SIL Open Font License](web/public/Space-Grotesk-OFL.txt).

Prism is available under the [MIT License](LICENSE).
