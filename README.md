# Gravity Riot

Gravity-flip arena action for Poki and the other portals the Playgama bridge
reaches. One tree, three targets: desktop for development, wasm for the
portals.

Scaffolded from `mlm-games/repame-web-game-template` with that repo's
`scripts/new-game.sh`, so every platform hook (ads, rewarded revive, cloud
save, foreground pause) is already wired and testable.

```
Cargo.toml / Cargo.lock      repame 0.3 from crates.io; commented [patch.crates-io]
                             block redirects to ../Repos
Trunk.toml / index.html      public_url = "./", so portals can serve from a subpath
playgama-bridge-config.json  ad placements: game_over (interstitial), revive (rewarded)
src/
  lib.rs / main.rs           desktop + wasm entries; wasm pulls the bridge before boot
  app/mod.rs                 the shell: frame loop, input merge, schedule gate, entries
  app/platform.rs            the only file that talks to Playgama (ads, pause, mute, cloud)
  app/audio.rs               procedural sfx, no audio files
  sim/gravity.rs             the four-direction pull and its rotation maths
  sim/state.rs               run state machine: menu, playing, break, death, revive, rooms
  sim/mod.rs                 gameplay systems: flip, bolts, plates, sweeps, crush, boss
  sim/platform.rs            headless platform intents, no SDK types
  sim/save.rs                local file (localStorage on wasm) + cloud merge
  rigs.rs                    renamite rig hosts: art layer, playback, placement
  ui/                        HUD, panels, flip buttons on a 960x540 design grid
assets/rigs/                 .ren rig sources and .svg authoring exports
assets/STYLE.md              the vector style bible the art generator enforces
tools/art-gen/               regenerates every rig and validates it against STYLE.md
```

## How a run works

- **The pull is the verb.** `1-4` set gravity to an absolute wall, `Q/E` rotate
  it, and every wall of the arena is a floor you can stand on.
- **Plates decide what bolts do.** Every armoured enemy carries a steel plate
  facing a fixed world direction: a bolt clangs off the plate and only bites
  when it travels the way the plate points. Which enemies are killable changes
  with the pull, so a flip is an aiming decision. Sprigs are the unarmoured
  ones you can always hit.
- **Strikes decide where you stand.** A wall striker telegraphs, then races
  along the wall it spawned on at a height no jump clears. Standing on a
  different wall when it passes is the dodge, so a flip is also a survival
  decision. An active strike keeps hugging its wall if the pull moves.
- **Crush is the bonus verb.** An enemy slammed into a wall faster than
  `CRUSH_SPEED` dies regardless of its plate and drops score cores.
- **Rooms climb.** Clearing every enemy in a room banks time and opens a
  harder one, with a floor boss on the boss rooms; dying offers one rewarded
  revive, then the interstitial, then retry. Best score merges with the cloud
  save.

## Build

```sh
cargo run                    # desktop
cargo fmt --all              # keep it clean
cargo clippy --all-targets -- -D warnings
cargo test
trunk build --release        # dist/ for the portal
cd tools/art-gen && cargo run   # regenerate + validate every rig
```

## Art pipeline

Rigs are generated, not hand-drawn: `tools/art-gen` builds each actor as a flat
vector document (solid fills only, one derived ink weight, a declared palette)
and refuses to write one that breaks a rule in `assets/STYLE.md`. The game
embeds the `.ren` sources as text and parses them at startup, matching the
sibling games in this workspace, so a renamite minor release cannot silently
break the binary the way packed `.renb` bytes can.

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

## Platform contract

The sim never sees the SDK. `sim/platform.rs` queues intents
(`PlatformRequest`), `app/platform.rs` is the only file that talks to the
Playgama bridge, and the offline path resolves every request after a timeout so
a headless run exercises the same lifecycle: loading finished, gameplay
start/stop, commercial break before retry, rewarded break for the revive.
