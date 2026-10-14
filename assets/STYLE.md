# Vector style bible

These are not suggestions. `tools/art-gen` asserts every rule in the "Enforced"
column and refuses to write a rig that breaks one, so a generated asset either
satisfies all of these or does not exist.

Regenerate everything with:

    cd tools/art-gen && cargo run

## What "flat vector" means here

Negative prompts exist because a diffusion model is trained mostly on
photographs and drifts toward realism, depth and texture. A vector-native
generator has no such prior, so the same exclusions are applied as assertions
on the built document instead. This list is the equivalent of:

```
gradients, drop shadows, bevels, 3d render, photorealism, photographic textures,
texture, grain, noise, blur, watercolor, oil painting, sketchy, hand-drawn texture,
complex shadows, light reflections, lens flare, depth of field, vignette,
cluttered background, text, watermarks, signatures, logos, duplicate subjects,
cropped, bad proportions, incorrect perspective, extra limbs, distorted faces,
cinematic lighting, volumetric lighting
```

## The rules

| rule | enforced as |
|---|---|
| solid fills only | no `StylePaint::Gradient` anywhere |
| no baked light | one drop shadow per rig, a single offset shape — never a stack |
| no photography | at most 8 distinct colours in one rig |
| no texture | no `Image` nodes, no texture assets |
| no typography | no `Text` nodes |
| nothing cropped | silhouette bbox stays inside the canvas |
| one view | one camera per rig |
| one ink weight | derived from canvas size, identical across every stroke in a rig |
| no duplicated subjects | two actors may not share a silhouette part set |
| declared palette | every paint value is in `style.rs`, or pure white |

## Derived, never chosen

Two things are computed so they cannot drift between assets:

- **Ink weight** — `ink_weight(canvas) = canvas * 0.068`, to one decimal. A 44px
  rig gets 3.0, a 62px rig 4.2, a 96px rig 6.5. Never hand-set this.
- **Palette** — add a colour to `style.rs` and give it a name. An inline hex in
  `actors.rs` is a failure, not a shortcut.

## Drawing order

Back to front, and the order is load-bearing:

1. `shadow`
2. `body`
3. `highlight`
4. `outline` — the ink ring, drawn *after* the highlight so the highlight can
   bleed past the body edge without ever crossing the line
5. accessories — drawn last so they actually read rather than sitting behind
   the body
6. eyes and mouth

## Silhouettes

Hue and mass alone are not enough to tell actors apart. Five enemies that
differ only in colour read as one enemy recoloured, which is the `duplicate
subjects` failure and the loudest consistency tell in a flat set. Every enemy
carries a distinct mark: ears, crest, fin, horns, leaf.

## Reading an existing asset

Compare a new rig against an approved one at 1:1 **and** at the size the game
actually draws it (`ENEMY_R * 2.4` for enemies). If they do not feel like the
same game at that size, the asset fails regardless of how it looks in isolation.

## Honest limits

- Vector rigs do not drift frame to frame, so the whole family of
  animation-consistency problems that plague generated sprites does not apply.
- There is no seed to lock. The equivalent guarantee is the derived ink weight
  and the enforced palette.
- Author at the size the game draws. These rigs are authored at their artboard
  size and scaled by the renderer; a rig authored at 44px and blown up to a
  boss has not had the right amount of detail put into it.