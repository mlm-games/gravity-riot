# Rig assets

## Generated

`grunt.ren`, `blob.ren` and `blob_pupils.ren` are generated, not drawn by hand.
Rebuild them with:

    cd tools/art-gen && cargo run

`tools/art-gen/src/style.rs` holds the house style (palette, shadow, highlight,
ink weight); `actors.rs` holds the actors. Change a colour once there and every
rig follows. Each rig is written twice: `.ren` is the source of truth and
`.renb` is the packed form the game embeds via `host_from_bytes`.

`blob.ren` and `blob_pupils.ren` are a matched pair. The sim draws the pupils
separately so it can slide them with the look vector, so the eye centres in one
have to match the other.

## Repacked

`backdrop.ren`, `coin.ren` and `burst.ren` are SVG imports, but the generator
re-emits them as `.renb` too so the game embeds bytes instead of RON text.

## Sourced elsewhere

`grunt.ren` and the blob art started life as the shared placeholder rigs in the
repame web game template. They are placeholder art in the same sense the
template uses the word: replace them before shipping commercially.