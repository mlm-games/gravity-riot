# Gravity Riot

A gravity-bending arcade action game for Poki and the other portals the Playgama
bridge reaches. One tree, three targets: desktop for development, wasm for the
portals.

Scaffolded from `mlm-games/repame-web-game-template` with that repo's
`scripts/new-game.sh`, so every platform hook (ads, rewarded revive, cloud save,
foreground pause) is already wired and testable. The gameplay still runs the
template's orb-collecting demo; replacing it is the next milestone.

```
Cargo.toml / Cargo.lock      repame 0.3.11 + repose 0.31 from crates.io
Trunk.toml / index.html      public_url = "./", so portals can serve from a subpath
playgama-bridge-config.json  ad placements: game_over (interstitial), revive (rewarded)
src/
  lib.rs / main.rs           desktop + wasm entries; wasm pulls the bridge before boot
  app/mod.rs                 the shell: frame loop, input merge, schedule gate, entries
  app/platform.rs            the only file that talks to Playgama (ads, pause, mute, cloud)
  app/audio.rs               procedural sfx, no audio files
  sim/state.rs               run state machine: menu, playing, break, death panel, revive
  sim/platform.rs            headless platform intents, no SDK types
  sim/save.rs                local file (localStorage on wasm) + cloud merge
  rigs.rs                    renamite rig hosts: art layer, playback, placement
  ui/                        HUD, panels, virtual stick on a 960x540 design grid
assets/rigs/                 .svg authoring exports, .ren rig sources, Fredoka
```

## Run

```sh
cargo run                    # desktop
cargo fmt --all              # keep it clean
cargo clippy --all-targets -- -D warnings
cargo test
trunk build --release        # dist/ for the portal
```

## Fixes applied on top of the template

The template was last saved with three defects that break the checks its own
README documents. All three are fixed here; the upstream template still has
them.

- `run_desktop` in `src/app/mod.rs` had no `cfg` gate, so the wasm build failed
  on `env_logger` and a `repame_shell::run_desktop` that does not exist in wasm.
  `trunk build --release` could not have succeeded upstream. Gated to
  `not(any(target_arch = "wasm32", target_os = "android"))`, matching the
  dependency cfg.
- `drop()` on `bevy_ecs 0.19` `Mut` in `src/sim/mod.rs` failed `clippy
  -D warnings` with `drop_non_drop`; `Mut` no longer needs an explicit drop to
  end the borrow. Both call sites now use lexical scopes.
- `test_world()` in `src/sim/state.rs` never registered `Field`, so two wipe
  tests panicked as soon as `begin(Start)` reached `free_spot`. The pristine
  template fails `cargo test` 8 passed / 2 failed.

Scaffolding also renames the package in `Cargo.lock`; the upstream script's
`find` filter does not match `.lock`, so it misses that file.

## The rules this tree inherits

- Engine versions come from crates.io, not local paths. To pick up an
  unreleased fix from `~/Documents/Repos`, uncomment every `[patch.crates-io]`
  line or none: a half-patched tree puts two copies of the renderer in one
  binary and sprites vanish.
- The sim never sees the SDK. Headless tests drive ads by hand; desktop
  behaves like web minus ads.
- Breaks have watchdogs (10 s interstitial, 30 s rewarded) so a silent SDK
  cannot freeze a hosted game. A rewarded ad that pays nothing lands on the
  death panel without the revive button.
- `game_ready` fires only after the first playable frame, and gameplay
  start/stop bracket every run.

## Art

Art is renamite rigs, not sprites. `assets/rigs/*.svg` are the authoring
exports (VectorCraft), `*.ren` is the rig source of truth and what ships via
`include_str!`, and `src/rigs.rs` hosts each rig through `repame-actors` and
paints it as a Repose view.

```sh
renamite import-svg art.svg --output art.ren
renamite validate art.ren
```

House style: flat saturated fields, no gradients; everything wears the same ink
outline; text is Fredoka Bold. To restyle, change `ui/palette.rs` and the tints
in `src/rigs.rs`.