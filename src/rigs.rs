use bevy_ecs::prelude::*;
use glam::Vec2;
use repame_view2d::{PlayerHostRef, actors_view, host_from_str};
use repose_core::RenderContext;
use repose_core::{
    Alignment,
    prelude::{Color, Dp, Modifier, View},
};
use repose_ui::{Box as RBox, Spacer, ViewExt as _, ZStack};

use crate::sim::state::{
    BOSS_R, BURST_LIFE, CORE_R, CORE_SPAWN_LIFE, Core, ENEMY_R, EnemyKind, Gravity, GravityDir,
    Hazards, JUMP_SPEED, PLAYER_R, PlayerBody, Pops, RunState, SHOT_R, SHOT_SPEED, SPIKE_R,
    SWEEP_HEIGHT, SWEEP_THICK, Sweep,
};
use crate::ui::palette::{ARENA, ARENA_DARK, CORAL, CREAM, INK, STEEL, rect, ring};

const BACKDROP: &str = include_str!("../assets/rigs/backdrop.ren");
const BLOB: &str = include_str!("../assets/rigs/blob.ren");
const BLOB_PUPILS: &str = include_str!("../assets/rigs/blob_pupils.ren");
const GRUNT: &str = include_str!("../assets/rigs/grunt.ren");

const PUPIL_LOOK: f32 = 2.6;
const COIN: &str = include_str!("../assets/rigs/coin.ren");
const BURST: &str = include_str!("../assets/rigs/burst.ren");
const BOLT: &str = include_str!("../assets/rigs/bolt.ren");
const BRUTE: &str = include_str!("../assets/rigs/brute.ren");
const DASHER: &str = include_str!("../assets/rigs/dasher.ren");
const TOPER: &str = include_str!("../assets/rigs/toper.ren");
const SPRIG: &str = include_str!("../assets/rigs/sprig.ren");
const SPIKE: &str = include_str!("../assets/rigs/spike.ren");
const WARDEN: &str = include_str!("../assets/rigs/warden.ren");

const BURST_SLOTS: usize = 12;
const MAX_BOLTS: usize = 16;
const MAX_SPIKES: usize = 64;
const MAX_CORES: usize = 64;
const MAX_ENEMIES: usize = crate::sim::state::ENEMY_COUNT;

pub struct Rigs {
    backdrop: PlayerHostRef,
    player: PlayerHostRef,
    player_pupils: PlayerHostRef,
    grunts: Vec<PlayerHostRef>,
    brutes: Vec<PlayerHostRef>,
    dashers: Vec<PlayerHostRef>,
    topers: Vec<PlayerHostRef>,
    sprigs: Vec<PlayerHostRef>,
    coins: Vec<PlayerHostRef>,
    bursts: Vec<PlayerHostRef>,
    bolts: Vec<PlayerHostRef>,
    spike: Vec<PlayerHostRef>,
    warden: PlayerHostRef,
}

impl Default for Rigs {
    fn default() -> Self {
        Self::new()
    }
}

impl Rigs {
    pub fn new() -> Self {
        let rig = |name: &str, source: &str| match host_from_str(source) {
            Ok(host) => host,
            Err(error) => {
                log::warn!("gravity-riot: rig {name} did not parse ({error}); reusing backdrop");
                host_from_str(BACKDROP).expect("backdrop rig must parse")
            }
        };
        Self {
            backdrop: rig("backdrop", BACKDROP),
            player: rig("blob", BLOB),
            player_pupils: rig("blob_pupils", BLOB_PUPILS),
            grunts: (0..MAX_ENEMIES).map(|_| rig("grunt", GRUNT)).collect(),
            brutes: (0..MAX_ENEMIES).map(|_| rig("brute", BRUTE)).collect(),
            dashers: (0..MAX_ENEMIES).map(|_| rig("dasher", DASHER)).collect(),
            topers: (0..MAX_ENEMIES).map(|_| rig("toper", TOPER)).collect(),
            sprigs: (0..MAX_ENEMIES).map(|_| rig("sprig", SPRIG)).collect(),
            coins: (0..MAX_CORES).map(|_| rig("coin", COIN)).collect(),
            bursts: (0..BURST_SLOTS).map(|_| rig("burst", BURST)).collect(),
            bolts: (0..MAX_BOLTS).map(|_| rig("bolt", BOLT)).collect(),
            spike: (0..MAX_SPIKES).map(|_| rig("spike", SPIKE)).collect(),
            warden: rig("warden", WARDEN),
        }
    }

    fn enemy_host(&self, kind: EnemyKind, slot: usize) -> &PlayerHostRef {
        let pool = match kind {
            EnemyKind::Grunt => &self.grunts,
            EnemyKind::Brute => &self.brutes,
            EnemyKind::Dasher => &self.dashers,
            EnemyKind::Toper => &self.topers,
            EnemyKind::Sprig => &self.sprigs,
        };
        &pool[slot % pool.len()]
    }

    pub fn tick(&mut self, steps: u32) {
        if steps == 0 {
            return;
        }
        let dt = f64::from(steps) / 60.0;
        for host in [&self.backdrop, &self.player, &self.player_pupils]
            .into_iter()
            .chain(&self.grunts)
            .chain(&self.brutes)
            .chain(&self.dashers)
            .chain(&self.topers)
            .chain(&self.sprigs)
            .chain(&self.coins)
            .chain(&self.bursts)
            .chain(&self.bolts)
            .chain(&self.spike)
            .chain([&self.warden])
        {
            host.borrow_mut().tick_playback_fixed(dt);
        }
    }

    pub fn world_view(&self, world: &mut World, ctx: &RenderContext, vp: [f32; 2]) -> View {
        let s = grid_scale(vp);
        let field = field_size(vp);
        let to_screen = |p: Vec2| Vec2::new(p.x, field[1] - p.y);
        let shake = shake_offset(world, s);
        let backdrop = RBox(cover_box(vp)).child(actors_view(self.backdrop.clone(), ctx.clone()));
        let mut layers = vec![backdrop];
        layers.push(arena_frame(vp, s, field));
        let run = world.resource::<RunState>().clone();
        if run.panel != crate::sim::state::Panel::Main {
            for (at, telegraph) in boss(world) {
                let size = BOSS_R * 2.4;
                if telegraph {
                    let alarm = (world.resource::<RunState>().shake_t * 10.0).sin().abs();
                    let r = size * 0.5 + 8.0 + 18.0 * alarm;
                    layers.push(ring(vp, s, to_screen(at) + shake, r, 4.5, CREAM));
                }
                layers.push(actor(
                    &self.warden,
                    to_screen(at) + shake,
                    size,
                    1.0,
                    vp,
                    s,
                    ctx,
                ));
            }
            for (index, (at, angle)) in spikes(world, field).into_iter().enumerate() {
                let host = &self.spike[index % self.spike.len()];
                layers.push(actor_pulsed(
                    host,
                    to_screen(at) + shake,
                    SPIKE_R * 2.0,
                    angle,
                    1.0,
                    1.0,
                    1.0,
                    vp,
                    s,
                    ctx,
                ));
            }
            for (index, (at, speed, spin)) in shots(world).into_iter().enumerate() {
                let host = &self.bolts[index % self.bolts.len()];
                let pulse = 1.0 + bolt_stretch(speed);
                layers.push(actor_pulsed(
                    host,
                    to_screen(at) + shake,
                    SHOT_R * 2.4,
                    spin,
                    1.0,
                    pulse,
                    pulse,
                    vp,
                    s,
                    ctx,
                ));
            }
            for (index, core) in cores(world).into_iter().enumerate() {
                let host = &self.coins[index % self.coins.len()];
                let bob = (core.age * 6.0).sin() * 0.5 + 0.5;
                let r = CORE_R * (1.0 + 0.10 * bob) * entrance(core.age / CORE_SPAWN_LIFE);
                layers.push(actor(
                    host,
                    to_screen(core.pos) + shake,
                    r * 2.0,
                    1.0,
                    vp,
                    s,
                    ctx,
                ));
            }
            for (index, (pos, kind, hurt, age)) in enemies(world).into_iter().enumerate() {
                let host = self.enemy_host(kind, index);
                let size = ENEMY_R * 2.4 * kind.size_scale() * entrance(age / ENEMY_ENTER);
                let dim = if hurt { 0.72 } else { 1.0 };
                let at = to_screen(pos) + shake;
                layers.push(actor(host, at, size, dim, vp, s, ctx));
                // The plate faces a fixed world direction, so its screen spot
                // moves with the flip the same way the hit test does.
                if let Some(plate) = kind.plate() {
                    let face = plate.unit();
                    let spot = to_screen(pos + face * (size * 0.44)) + shake;
                    let (pw, ph) = if face.x != 0.0 {
                        (size * 0.24, size * 0.74)
                    } else {
                        (size * 0.74, size * 0.24)
                    };
                    layers.push(plate_box(vp, s, spot, pw + 3.5, ph + 3.5, INK));
                    layers.push(plate_box(vp, s, spot, pw, ph, STEEL));
                }
            }
            let phase = world.resource::<RunState>().shake_t;
            for (pos, wall, dir, warn) in sweeps(world) {
                layers.push(sweep_layer(
                    vp, s, field, pos, wall, dir, warn, phase, shake,
                ));
            }
        }
        for (index, (pos, t)) in world.resource::<Pops>().bursts.iter().enumerate() {
            let frac = 1.0 - (t / BURST_LIFE).clamp(0.0, 1.0);
            let r = CORE_R * (RING_START + frac * RING_GROWTH);
            let host = &self.bursts[index % BURST_SLOTS];
            layers.push(actor(
                host,
                to_screen(*pos) + shake,
                r * 2.0,
                burst_alpha(frac),
                vp,
                s,
                ctx,
            ));
        }
        if run.phase != crate::sim::state::Phase::Menu
            && let Some((pos, look, invuln, vel, grounded, pop)) = player_body(world)
        {
            let size = PLAYER_R * 2.0;
            let blink = if invuln > 0.0 {
                1.0 - 0.72 * (0.5 + 0.5 * (invuln * ARENA_BLINK).sin())
            } else {
                1.0
            };
            let (angle, sx, sy) = player_pose(world, vel, grounded, pop);
            let at = to_screen(pos) + shake;
            layers.push(actor_pulsed(
                &self.player,
                at,
                size,
                angle,
                blink,
                sx,
                sy,
                vp,
                s,
                ctx,
            ));
            if blink > 0.25 {
                let gaze = Vec2::new(look.x, -look.y);
                let eyes = at + gaze * PUPIL_LOOK;
                layers.push(actor_pulsed(
                    &self.player_pupils,
                    eyes,
                    size,
                    angle,
                    blink,
                    sx,
                    sy,
                    vp,
                    s,
                    ctx,
                ));
            }
        }
        ZStack(
            Modifier::new()
                .fill_max_size()
                .content_alignment(Alignment::Center),
        )
        .child(layers)
    }
}

fn actor(
    host: &PlayerHostRef,
    pos: Vec2,
    size: f32,
    alpha: f32,
    vp: [f32; 2],
    s: f32,
    ctx: &RenderContext,
) -> View {
    let half = size * 0.5;
    let mut box_modifier = rect(
        vp,
        s,
        [0.0; 4],
        [pos.x - half, pos.y - half, pos.x + half, pos.y + half],
    );
    if alpha < 1.0 {
        box_modifier = box_modifier.alpha(alpha.clamp(0.0, 1.0));
    }
    RBox(box_modifier).child(actors_view(host.clone(), ctx.clone()))
}

/// The arena bounds, drawn as a band around the field. Without it the actors
/// float on the backdrop: there is no floor line and no wall, so a flip reads
/// as sliding into nothing. Drawn in world units so it hugs the field the
/// layout picked, whatever the viewport.
fn arena_frame(vp: [f32; 2], s: f32, field: [f32; 2]) -> View {
    const THICK: f32 = 15.0;
    const LIP: f32 = 4.0;
    let (w, h) = (field[0], field[1]);
    let mut bands = Vec::with_capacity(8);
    let band = |at: [f32; 4], colour: Color| {
        RBox(
            rect(vp, s, [0.0; 4], at)
                .background(colour)
                .hit_passthrough(),
        )
    };
    let bands_def: [([f32; 4], Color); 4] = [
        ([0.0, 0.0, w, THICK], ARENA),
        ([0.0, h - THICK, w, h], ARENA),
        ([0.0, 0.0, THICK, h], ARENA),
        ([w - THICK, 0.0, w, h], ARENA),
    ];
    let lips: [([f32; 4], Color); 4] = [
        ([0.0, THICK, w, THICK + LIP], ARENA_DARK),
        ([0.0, h - THICK - LIP, w, h - THICK], ARENA_DARK),
        ([THICK, 0.0, THICK + LIP, h], ARENA_DARK),
        ([w - THICK - LIP, 0.0, w - THICK, h], ARENA_DARK),
    ];
    for (at, colour) in bands_def {
        bands.push(band(at, colour));
    }
    for (at, colour) in lips {
        bands.push(band(at, colour));
    }
    ZStack(Modifier::new().fill_max_size()).child(bands)
}

/// Contain, not cover. Covering makes the field *smaller* than the design
/// canvas on the tighter axis, which on a phone in portrait leaves a 250px-wide
/// arena and on an ultrawide collapses it to a 270px sliver. Containing grows
/// the field instead, so the arena is always at least 960x540 and the mapping
/// stays exact.
pub fn grid_scale(vp: [f32; 2]) -> f32 {
    (vp[0] / crate::ui::DESIGN[0])
        .min(vp[1] / crate::ui::DESIGN[1])
        .max(1e-6)
}

pub fn field_size(vp: [f32; 2]) -> [f32; 2] {
    let s = grid_scale(vp);
    [vp[0] / s, vp[1] / s]
}

fn cover_box(vp: [f32; 2]) -> Modifier {
    let aspect = crate::ui::DESIGN[0] / crate::ui::DESIGN[1];
    let w = vp[0].max(vp[1] * aspect);
    let h = vp[1].max(vp[0] / aspect);
    Modifier::new().size(Dp(w), Dp(h))
}

fn entrance(age: f32) -> f32 {
    let t = (age / CORE_SPAWN_LIFE).clamp(0.0, 1.0);
    const C1: f32 = 1.70158;
    const C3: f32 = C1 + 1.0;
    let u = t - 1.0;
    1.0 + C3 * u * u * u + C1 * u * u
}

const RING_START: f32 = 1.35;
const RING_GROWTH: f32 = 1.15;

fn burst_alpha(frac: f32) -> f32 {
    const FADE_START: f32 = 0.45;
    if frac <= FADE_START {
        return 1.0;
    }
    let u = (frac - FADE_START) / (1.0 - FADE_START);
    (1.0 - u * u).clamp(0.0, 1.0)
}

fn enemies(world: &mut World) -> Vec<(Vec2, EnemyKind, bool, f32)> {
    let hurt = world.resource::<RunState>().invuln > 0.0;
    world
        .query::<&crate::sim::state::EnemyBody>()
        .iter(world)
        .map(|e| (e.pos, e.kind, hurt, e.age))
        .collect()
}

fn cores(world: &mut World) -> Vec<Core> {
    world.query::<&Core>().iter(world).copied().collect()
}

/// Spike tiles along each hazard band, with the angle that points the tooth
/// into the arena. The rig's tooth faces up, so a band on any other wall is
/// the same rig turned a quarter or half turn: one tile, four walls.
fn spikes(world: &mut World, field: [f32; 2]) -> Vec<(Vec2, f32)> {
    let bands = world
        .get_resource::<Hazards>()
        .map(|h| h.bands.clone())
        .unwrap_or_default();
    let mut out = Vec::new();
    for band in bands {
        let vertical = band.half.y > band.half.x;
        let span = if vertical {
            band.half.y * 2.0
        } else {
            band.half.x * 2.0
        };
        let angle = if vertical {
            if band.center.x < field[0] * 0.5 {
                std::f32::consts::FRAC_PI_2
            } else {
                -std::f32::consts::FRAC_PI_2
            }
        } else if band.center.y > field[1] * 0.5 {
            // The world draws bottom-up, so a band at high y is the screen's
            // top wall and its teeth have to point down into the arena.
            std::f32::consts::PI
        } else {
            0.0
        };
        let count = ((span / SPIKE_R) as usize).max(1);
        for i in 0..count.min(MAX_SPIKES) {
            let t = (i as f32 + 0.5) / count as f32;
            out.push((
                if vertical {
                    Vec2::new(band.center.x, band.center.y - band.half.y + span * t)
                } else {
                    Vec2::new(band.center.x - band.half.x + span * t, band.center.y)
                },
                angle,
            ));
        }
    }
    out
}

fn boss(world: &mut World) -> Vec<(Vec2, bool)> {
    world
        .query::<&crate::sim::state::Boss>()
        .iter(world)
        .filter(|b| b.alive())
        .map(|b| (b.pos, b.slam_t < 0.55))
        .collect()
}

fn sweeps(world: &mut World) -> Vec<(Vec2, GravityDir, f32, f32)> {
    world
        .query::<&Sweep>()
        .iter(world)
        .map(|s| (s.pos, s.wall, s.dir, s.warn))
        .collect()
}

/// The striker as a blade standing off its wall: ink shell, coral body, cream
/// core. Axis-aligned walls mean the screen box is axis-aligned too, so this
/// is four rectangles, not a transformed quad.
#[allow(clippy::too_many_arguments)]
fn sweep_layer(
    vp: [f32; 2],
    s: f32,
    field: [f32; 2],
    pos: Vec2,
    wall: GravityDir,
    _dir: f32,
    warn: f32,
    phase: f32,
    shake: Vec2,
) -> View {
    let at = Vec2::new(pos.x, field[1] - pos.y) + shake;
    let half = SWEEP_THICK * 0.5;
    let (x0, x1, y0, y1) = match wall {
        GravityDir::Down | GravityDir::Up => {
            let rise = if wall == GravityDir::Down {
                -SWEEP_HEIGHT
            } else {
                SWEEP_HEIGHT
            };
            (
                at.x - half,
                at.x + half,
                at.y.min(at.y + rise),
                at.y.max(at.y + rise),
            )
        }
        GravityDir::Left | GravityDir::Right => {
            let push = if wall == GravityDir::Left {
                SWEEP_HEIGHT
            } else {
                -SWEEP_HEIGHT
            };
            (
                at.x.min(at.x + push),
                at.x.max(at.x + push),
                at.y - half,
                at.y + half,
            )
        }
    };
    let alpha = if warn > 0.0 {
        0.40 + 0.35 * (phase * 15.0).sin().abs()
    } else {
        1.0
    };
    let mut boxes = Vec::with_capacity(3);
    boxes.push(plain_box(
        vp,
        s,
        [x0 - 2.5, y0 - 2.5, x1 + 2.5, y1 + 2.5],
        INK,
        alpha,
    ));
    boxes.push(plain_box(vp, s, [x0, y0, x1, y1], CORAL, alpha));
    let (cx0, cx1, cy0, cy1) = if wall == GravityDir::Down || wall == GravityDir::Up {
        ((x0 + x1) * 0.5 - 3.0, (x0 + x1) * 0.5 + 3.0, y0, y1)
    } else {
        (x0, x1, (y0 + y1) * 0.5 - 3.0, (y0 + y1) * 0.5 + 3.0)
    };
    boxes.push(plain_box(vp, s, [cx0, cy0, cx1, cy1], CREAM, alpha));
    ZStack(Modifier::new().fill_max_size()).child(boxes)
}

fn plain_box(vp: [f32; 2], s: f32, at: [f32; 4], colour: Color, alpha: f32) -> View {
    let mut m = rect(vp, s, [0.0; 4], at).background(colour);
    if alpha < 1.0 {
        m = m.alpha(alpha.clamp(0.0, 1.0));
    }
    RBox(m.clip_rounded(Dp(5.0 * s)).hit_passthrough()).child(Spacer())
}

fn plate_box(vp: [f32; 2], s: f32, at: Vec2, w: f32, h: f32, colour: Color) -> View {
    let (half_w, half_h) = (w * 0.5, h * 0.5);
    RBox(
        rect(
            vp,
            s,
            [0.0; 4],
            [at.x - half_w, at.y - half_h, at.x + half_w, at.y + half_h],
        )
        .background(colour)
        .clip_rounded(Dp(half_w.min(half_h) * s))
        .hit_passthrough(),
    )
    .child(Spacer())
}

fn shots(world: &mut World) -> Vec<(Vec2, f32, f32)> {
    world
        .query::<&crate::sim::state::Shot>()
        .iter(world)
        .map(|shot| {
            (
                shot.pos,
                shot.vel.length(),
                (crate::sim::state::SHOT_LIFE - shot.life) * 9.0,
            )
        })
        .collect()
}

fn player_body(world: &mut World) -> Option<(Vec2, Vec2, f32, Vec2, bool, f32)> {
    let invuln = world.resource::<RunState>().invuln.max(0.0);
    let mut q = world.query::<&PlayerBody>();
    q.iter(world)
        .next()
        .map(|b| (b.pos, b.look, invuln, b.vel, b.grounded, b.land_pop))
}

/// Squash and stretch for the player body. A landing compresses along
/// gravity and bulges along the floor; an airborne body stretches along its
/// own motion. Both are axis-aligned or velocity-aligned, so the pose needs
/// no knowledge of screen orientation.
fn player_pose(world: &World, vel: Vec2, grounded: bool, pop: f32) -> (f32, f32, f32) {
    if pop > 0.02 {
        let squash = 0.30 * pop.min(1.0);
        let gravity = world
            .get_resource::<Gravity>()
            .map_or(GravityDir::Down, |g| g.dir);
        return match gravity {
            GravityDir::Left | GravityDir::Right => (0.0, 1.0 + squash, 1.0 - squash),
            GravityDir::Down | GravityDir::Up => (0.0, 1.0 - squash, 1.0 + squash),
        };
    }
    if !grounded {
        let kick = (vel.length() / JUMP_SPEED).clamp(0.0, 1.0) * 0.16;
        if kick > 0.01 {
            // Screen-frame velocity: the world draws bottom-up.
            return ((-vel.y).atan2(vel.x), 1.0 + kick, 1.0 - kick * 0.6);
        }
    }
    (0.0, 1.0, 1.0)
}

fn actor_pulsed(
    host: &PlayerHostRef,
    pos: Vec2,
    size: f32,
    angle: f32,
    alpha: f32,
    sx: f32,
    sy: f32,
    vp: [f32; 2],
    s: f32,
    ctx: &RenderContext,
) -> View {
    let half = size * 0.5;
    let mut m = rect(
        vp,
        s,
        [0.0; 4],
        [pos.x - half, pos.y - half, pos.x + half, pos.y + half],
    );
    if alpha < 1.0 {
        m = m.alpha(alpha.clamp(0.0, 1.0));
    }
    if angle != 0.0 {
        m = m.rotate(angle);
    }
    if sx != 1.0 || sy != 1.0 {
        m = m.scale2(sx, sy).transform_origin(0.5, 0.5);
    }
    RBox(m).child(actors_view(host.clone(), ctx.clone()))
}

/// Impact feedback shared by every layer above the backdrop: a decaying
/// jitter around the biggest recent hit. The backdrop stays put so the
/// shake reads as motion of the arena, not as motion of the camera.
fn shake_offset(world: &mut World, s: f32) -> Vec2 {
    let run = world.resource::<RunState>();
    if run.shake < 0.01 {
        return Vec2::ZERO;
    }
    let a = run.shake_t * 47.0;
    Vec2::new(a.sin(), a.cos() * 0.6) * run.shake * 11.0 * s
}

/// Stretch amount for a bolt at `speed`: faster than ~75% of muzzle speed and
/// the pulse starts to bite, so a coasting bolt stays round while a kicked
/// one swells.
fn bolt_stretch(speed: f32) -> f32 {
    ((speed / SHOT_SPEED) - 0.75).clamp(0.0, 1.0) * 0.45
}

/// Enemy entrance time and the player's hurt-blink frequency: both are the
/// game's own cadence, not the backdrop's.
const ENEMY_ENTER: f32 = 0.30;
const ARENA_BLINK: f32 = 22.0;

#[cfg(test)]
mod layout_tests {
    use super::*;

    /// The arena must never fall below the design canvas on either axis, or a
    /// phone in portrait gets a 250px-wide playfield.
    #[test]
    fn the_field_is_never_smaller_than_the_design_canvas() {
        let cases: [([f32; 2], &str); 5] = [
            ([1280.0, 720.0], "desktop"),
            ([390.0, 844.0], "phone portrait"),
            ([844.0, 390.0], "phone landscape"),
            ([820.0, 1180.0], "tablet portrait"),
            ([2560.0, 720.0], "ultrawide"),
        ];
        for (vp, name) in cases {
            let field = field_size(vp);
            assert!(
                field[0] >= crate::ui::DESIGN[0] - 0.5 && field[1] >= crate::ui::DESIGN[1] - 0.5,
                "{name}: field {field:?} is smaller than {:?}",
                crate::ui::DESIGN
            );
        }
    }

    /// The world mapping has to stay exact, or actors drift from the sim.
    #[test]
    fn the_field_maps_exactly_onto_the_viewport() {
        for vp in [[1280.0f32, 720.0], [390.0, 844.0], [2560.0, 720.0]] {
            let field = field_size(vp);
            let s = grid_scale(vp);
            assert!((field[0] * s - vp[0]).abs() < 0.01);
            assert!((field[1] * s - vp[1]).abs() < 0.01);
        }
    }
}

#[cfg(test)]
mod rig_tests {
    use super::*;

    /// Every rig is embedded as packed bytes, so a stale or truncated `.renb`
    /// only shows up when the host tries to parse it. Build them all here.
    #[test]
    fn every_packed_rig_loads() {
        let rigs = Rigs::new();
        assert_eq!(rigs.grunts.len(), MAX_ENEMIES);
        assert_eq!(rigs.coins.len(), MAX_CORES);
        assert_eq!(rigs.bursts.len(), BURST_SLOTS);
    }
}
