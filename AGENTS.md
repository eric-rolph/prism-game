# Prism Agent Notes

Prism is a Rust/WASM browser bullet-heaven with a TypeScript/WebGL2 front end. The Rust simulation under `src/` builds to `web/wasm/`, and Vite serves the game from `web/`.

## Repository And Deployment

- GitHub source of truth: `https://github.com/eric-rolph/prism-game`.
- Work should land through GitHub, not just remain local. Use a branch, push it, open a PR, and merge to `main` when the change is ready.
- `.github/workflows/deploy.yml` runs on pushes to `main`. It builds the release WASM, builds the web bundle, and deploys the Worker/static assets with Wrangler.
- Cloudflare deployment is therefore validated by GitHub Actions after merge. Do not treat `web/dist/` or a local Wrangler run as the final live deploy.

## Local Development

```bash
wasm-pack build --target web --out-dir web/wasm --out-name prism --dev
cd web
npm install
npm run dev
```

Open `http://localhost:5173`.

For production parity, use the same sequence as CI:

```bash
wasm-pack build --release --target web --out-dir web/wasm --out-name prism
cd web
npm ci
npm run build
```

## Working Rules

- Check `git status` before editing and preserve unrelated local changes.
- If you change Rust exports or simulation behavior, rebuild `web/wasm/` so TypeScript declarations and the generated WASM glue stay in sync.
- Keep `web/src/main.ts` metadata arrays in index-lock with Rust enums and tables in `src/shards.rs`.
- Treat `docs/DEVELOPMENT_ROADMAP.md` as the living planning source. Older docs are useful history, but the roadmap wins when statuses disagree.
- Simulation logic is split into focused submodules under `src/game/` (`mod.rs`, `constants.rs`, `globe.rs`, `enemies.rs`, `boss.rs`, `weapons.rs`, `combat.rs`, `aim.rs`, `progression.rs`, `update.rs`, `render.rs`). Place new code in the matching submodule rather than regrowing a monolith:
  - `mod.rs` — `Game` state, public API, and initialization
  - `constants.rs` — tuning constants, audio event bitflags, and SDF shape IDs
  - `globe.rs` — spherical globe math, tangent-plane projection, and capsule collision helpers
  - `enemies.rs` — enemy stats, wave pacing, spawning, minibosses, and spatial separation
  - `boss.rs` — boss spawning, phase state machines, attacks, weakpoints, and boss damage
  - `weapons.rs` — extra weapon emitters (Arc, Minefield, Lance)
  - `combat.rs` — primary salvos, beam collisions, death cascades, procs, dash blasts, and player damage/thorns
  - `aim.rs` — Prism Focus aim-trainer, Ghost Sniper duels, Precision Lance, Resonance Surge, and Dead-Eye Overdrive
  - `progression.rs` — XP, level-up modal & Relic Chests, shard/evolution/overclock application, halos, and telemetry
  - `update.rs` — main per-frame simulation loop and Prism Obelisk updates
  - `render.rs` — GPU draw-buffer generation (SDF circles, beams, aim targets, damage popups)
