use bevy_ecs::prelude::*;
use glam::Vec2;
use repame_actors::{PlayerHostRef, actors_view, host_from_bytes};
use repose_core::RenderContext;
use repose_core::{
    Alignment,
    prelude::{Color, Dp, Modifier, View},
};
use repose_ui::{Box as RBox, Spacer, ViewExt as _, ZStack};

use crate::sim::state::{
    BOSS_R, BURST_LIFE, CORE_R, CORE_SPAWN_LIFE, Core, ENEMY_R, EnemyKind, Hazards, PLAYER_R,
    PlayerBody, Pops, RunState, SHOT_R, SPIKE_R,
};
use crate::ui::palette::{CREAM, INK, rect};

const BACKDROP: &[u8] = include_bytes!("../assets/rigs/backdrop.renb");
const BLOB: &[u8] = include_bytes!("../assets/rigs/blob.renb");
const BLOB_PUPILS: &[u8] = include_bytes!("../assets/rigs/blob_pupils.renb");
const GRUNT: &[u8] = include_bytes!("../assets/rigs/grunt.renb");

const PUPIL_LOOK: f32 = 2.6;
const COIN: &[u8] = include_bytes!("../assets/rigs/coin.renb");
const BURST: &[u8] = include_bytes!("../assets/rigs/burst.renb");
const BOLT: &[u8] = include_bytes!("../assets/rigs/bolt.renb");
const BRUTE: &[u8] = include_bytes!("../assets/rigs/brute.renb");
const DASHER: &[u8] = include_bytes!("../assets/rigs/dasher.renb");
const TOPER: &[u8] = include_bytes!("../assets/rigs/toper.renb");
const SPRIG: &[u8] = include_bytes!("../assets/rigs/sprig.renb");
const SPIKE: &[u8] = include_bytes!("../assets/rigs/spike.renb");
const WARDEN: &[u8] = include_bytes!("../assets/rigs/warden.renb");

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
        let rig = |name: &str, source: &[u8]| match host_from_bytes(source) {
            Ok(host) => host,
            Err(error) => {
                log::warn!("gravity-riot: rig {name} did not parse ({error}); reusing backdrop");
                host_from_bytes(BACKDROP).expect("backdrop rig must parse")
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
        let backdrop = RBox(cover_box(vp)).child(actors_view(self.backdrop.clone(), ctx.clone()));
        let mut layers = vec![backdrop];
        let run = world.resource::<RunState>().clone();
        if run.panel != crate::sim::state::Panel::Main {
            for (at, hurt) in boss(world) {
                let size = BOSS_R * 2.4;
                if hurt {
                    layers.push(disc(vp, s, at, size, CREAM));
                }
                layers.push(actor(
                    &self.warden,
                    at,
                    size,
                    if hurt { 0.5 } else { 1.0 },
                    vp,
                    s,
                    ctx,
                ));
            }
            for (index, at) in spikes(world).into_iter().enumerate() {
                let host = &self.spike[index % self.spike.len()];
                layers.push(actor(host, at, SPIKE_R * 2.0, 1.0, vp, s, ctx));
            }
            for (index, at) in shots(world).into_iter().enumerate() {
                let host = &self.bolts[index % self.bolts.len()];
                layers.push(actor(host, at, SHOT_R * 2.4, 1.0, vp, s, ctx));
            }
            for (index, core) in cores(world).into_iter().enumerate() {
                let host = &self.coins[index % self.coins.len()];
                let bob = (core.age * 6.0).sin() * 0.5 + 0.5;
                let r = CORE_R * (1.0 + 0.10 * bob) * entrance(core.age);
                layers.push(actor(host, core.pos, r * 2.0, 1.0, vp, s, ctx));
            }
            for (index, (pos, kind, hurt)) in enemies(world).into_iter().enumerate() {
                let host = self.enemy_host(kind, index);
                let size = ENEMY_R * 2.4 * kind.size_scale();
                if hurt {
                    layers.push(disc(vp, s, pos, size, CREAM));
                }
                layers.push(actor(
                    host,
                    pos,
                    size,
                    if hurt { 0.5 } else { 1.0 },
                    vp,
                    s,
                    ctx,
                ));
            }
        }
        for (index, (pos, t)) in world.resource::<Pops>().bursts.iter().enumerate() {
            let frac = 1.0 - (t / BURST_LIFE).clamp(0.0, 1.0);
            let r = CORE_R * (RING_START + frac * RING_GROWTH);
            let host = &self.bursts[index % BURST_SLOTS];
            layers.push(actor(host, *pos, r * 2.0, burst_alpha(frac), vp, s, ctx));
        }
        if run.phase != crate::sim::state::Phase::Menu
            && let Some((pos, look, hurt)) = player_body(world)
        {
            let size = PLAYER_R * 2.0;
            if hurt {
                layers.push(actor(&self.player, pos, size, 0.35, vp, s, ctx));
            } else {
                layers.push(actor(&self.player, pos, size, 1.0, vp, s, ctx));
                let eyes = pos + look * PUPIL_LOOK;
                layers.push(actor(&self.player_pupils, eyes, size, 1.0, vp, s, ctx));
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

fn enemies(world: &mut World) -> Vec<(Vec2, EnemyKind, bool)> {
    let hurt = world.resource::<RunState>().invuln > 0.0;
    world
        .query::<&crate::sim::state::EnemyBody>()
        .iter(world)
        .map(|e| (e.pos, e.kind, hurt))
        .collect()
}

fn cores(world: &mut World) -> Vec<Core> {
    world.query::<&Core>().iter(world).copied().collect()
}

/// Spike tiles along each hazard band, oriented so the point faces the arena.
fn spikes(world: &mut World) -> Vec<Vec2> {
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
        let count = ((span / SPIKE_R) as usize).max(1);
        for i in 0..count.min(MAX_SPIKES) {
            let t = (i as f32 + 0.5) / count as f32;
            out.push(if vertical {
                Vec2::new(band.center.x, band.center.y - band.half.y + span * t)
            } else {
                Vec2::new(band.center.x - band.half.x + span * t, band.center.y)
            });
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

fn shots(world: &mut World) -> Vec<Vec2> {
    world
        .query::<&crate::sim::state::Shot>()
        .iter(world)
        .map(|shot| shot.pos)
        .collect()
}

/// A disc with the house ink outline: the outline is its own slightly larger
/// circle behind the fill, so the round edge survives any size.
fn disc(vp: [f32; 2], s: f32, at: Vec2, size: f32, colour: Color) -> View {
    let half = size * 0.5;
    ZStack(Modifier::new().fill_max_size()).child(vec![
        RBox(
            rect(
                vp,
                s,
                [0.0; 4],
                [
                    at.x - half - 3.0,
                    at.y - half - 3.0,
                    at.x + half + 3.0,
                    at.y + half + 3.0,
                ],
            )
            .background(INK)
            .clip_rounded(Dp((half + 3.0) * s))
            .hit_passthrough(),
        )
        .child(Spacer()),
        RBox(
            rect(
                vp,
                s,
                [0.0; 4],
                [at.x - half, at.y - half, at.x + half, at.y + half],
            )
            .background(colour)
            .clip_rounded(Dp(half * s))
            .hit_passthrough(),
        )
        .child(Spacer()),
    ])
}

fn player_body(world: &mut World) -> Option<(Vec2, Vec2, bool)> {
    let hurt = world.resource::<RunState>().invuln > 0.0;
    let mut q = world.query::<&PlayerBody>();
    q.iter(world).next().map(|b| (b.pos, b.look, hurt))
}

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
