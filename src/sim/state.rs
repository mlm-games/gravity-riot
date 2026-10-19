use bevy_ecs::prelude::*;
use glam::Vec2;
use repame_sim::rng::{Rng as _, SimRng};

pub use super::gravity::{Gravity, GravityDir};
use super::platform::Platform;
use super::save::SaveGame;

pub const WORLD: [f32; 2] = [960.0, 540.0];
/// Poki's published target is a core loop of about three minutes, not a
/// one-minute attempt: a loop under that never clears the engagement gate, and
/// the session is several loops long. A run is therefore a climb through
/// several floors, with each clear banking time back.
pub const RUN_SECONDS: f32 = 120.0;
pub const REVIVE_SECONDS: f32 = 25.0;

/// A run is a climb: clear every enemy in a room to bank time and move up.
/// Clearing the last one wins the run, so there is a finish line to chase
/// rather than only a clock running down.
pub const ROOMS: usize = 8;
pub const ROOM_BONUS: f32 = 12.0;
pub const ROOM_SCORE: i32 = 250;
pub const ROOM_STEP: usize = 2;

/// The last third of a run is where the clock starts biting.
pub const RUSH_AT: f32 = 45.0;

pub const PLAYER_R: f32 = 16.0;
pub const PLAYER_SPEED: f32 = 300.0;
pub const PLAYER_ACCEL: f32 = 2600.0;
pub const PLAYER_FRICTION: f32 = 9.0;
pub const JUMP_SPEED: f32 = 520.0;
pub const MAX_HP: i32 = 3;
pub const HURT_INVULN: f32 = 1.2;

pub const GRAVITY_ACCEL: f32 = 1500.0;
pub const ENEMY_FRICTION: f32 = 6.0;
pub const FLIP_COOLDOWN: f32 = 0.30;
pub const FLIP_BOOST: f32 = 150.0;

pub const ENEMY_R: f32 = 14.0;
pub const ENEMY_SPEED: f32 = 175.0;
pub const ENEMY_COUNT: usize = 5;
pub const ENEMY_SPAWN_MARGIN: f32 = 64.0;
pub const CRUSH_SPEED: f32 = 430.0;

pub const SHOT_R: f32 = 7.0;
pub const SHOT_SPEED: f32 = 620.0;
pub const SHOT_LIFE: f32 = 2.4;
/// Impact feedback timing: how fast a shake drains and how long a landing
/// squash holds before the body springs back.
pub const SHAKE_FADE: f32 = 2.2;
pub const ARENA_LAND_FADE: f32 = 4.0;
pub const FIRE_COOLDOWN: f32 = 0.22;
pub const SHOT_PULL: f32 = 0.55;
pub const SHOT_KICK: f32 = 0.4;

#[derive(Component, Clone, Copy, Debug)]
pub struct Shot {
    pub pos: Vec2,
    pub vel: Vec2,
    pub life: f32,
}

#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct Weapon {
    pub cooldown: f32,
}

/// A wall-mounted striker that races along one wall, taller than a jump.
/// `wall` is the floor it hugs and `dir` is which way along the wall it
/// travels; both are frozen at spawn, so it keeps sweeping the wall it was
/// born on even if gravity moves. Changing walls is the dodge.
#[derive(Component, Clone, Copy, Debug)]
pub struct Sweep {
    pub pos: Vec2,
    pub wall: GravityDir,
    pub dir: f32,
    pub warn: f32,
}

pub const SWEEP_HEIGHT: f32 = 122.0;
pub const SWEEP_THICK: f32 = 26.0;
pub const SWEEP_SPEED: f32 = 700.0;
pub const SWEEP_WARN: f32 = 0.9;
pub const SWEEP_PERIOD: f32 = 6.5;
pub const SWEEP_FIRST: f32 = 3.4;
/// The bolt has to travel at least this much of the way the plate faces for
/// the hit to count as landing behind it. Zero would let a bolt clipping the
/// plate edge count as a kill.
pub const PLATE_BITE: f32 = 0.15;

#[derive(Resource, Clone, Copy, Debug)]
pub struct SweepClock {
    pub next: f32,
}

impl Default for SweepClock {
    fn default() -> Self {
        Self { next: SWEEP_FIRST }
    }
}

pub const CORE_R: f32 = 9.0;
pub const CORE_SPAWN_LIFE: f32 = 0.26;
pub const CORE_LIFE: f32 = 30.0;
pub const POP_LIFE: f32 = 0.7;
pub const BURST_LIFE: f32 = 0.32;
pub const LOOK_LERP: f32 = 14.0;
pub const MAX_REVIVES: i32 = 1;

pub const PLACEMENT_GAME_OVER: &str = "game_over";
pub const PLACEMENT_REVIVE: &str = "revive";

#[derive(Resource, Clone, Copy, Debug)]
pub struct Field {
    pub width: f32,
    pub height: f32,
}

impl Field {
    pub fn new(width: f32, height: f32) -> Self {
        Self { width, height }
    }

    pub fn clamp_inside(&self, pos: Vec2, r: f32) -> Vec2 {
        pos.clamp(Vec2::splat(r), Vec2::new(self.width - r, self.height - r))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Menu,
    Playing,
    Break(BreakThen),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BreakThen {
    GameOver,
    Revive,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Panel {
    Main,
    Death,
    None,
}

#[derive(Resource, Clone, Debug)]
pub struct RunState {
    pub phase: Phase,
    pub panel: Panel,
    pub paused: bool,
    pub run_time_left: f32,
    pub score: i32,
    pub best: i32,
    pub record: bool,
    pub revives_left: i32,
    pub transition: bool,
    pub revive_pending: bool,
    pub break_t: f32,
    pub hp: i32,
    pub invuln: f32,
    pub slains: i32,
    pub room: usize,
    pub won: bool,
    pub shake: f32,
    pub shake_t: f32,
}

impl RunState {
    pub fn room_enemies(&self) -> usize {
        if is_boss_room(self.room) {
            return 0;
        }
        (ENEMY_COUNT + self.room * ROOM_STEP).min(ENEMY_COUNT * 4)
    }
}

impl Default for RunState {
    fn default() -> Self {
        Self {
            phase: Phase::Menu,
            panel: Panel::Main,
            paused: false,
            run_time_left: RUN_SECONDS,
            score: 0,
            best: 0,
            record: false,
            revives_left: MAX_REVIVES,
            transition: false,
            revive_pending: false,
            break_t: 0.0,
            hp: MAX_HP,
            invuln: 0.0,
            slains: 0,
            room: 0,
            won: false,
            shake: 0.0,
            shake_t: 0.0,
        }
    }
}

impl RunState {
    pub fn playing(&self) -> bool {
        self.phase == Phase::Playing && !self.paused
    }

    /// Impacts accumulate so a moment that lands two hits at once shakes
    /// once, harder; the renderer decays the sum.
    pub fn add_shake(&mut self, amount: f32) {
        self.shake = (self.shake + amount).min(1.6);
    }

    pub fn transitional(&self) -> bool {
        self.modal() || self.transition
    }

    pub fn modal(&self) -> bool {
        matches!(self.phase, Phase::Break(_)) || self.revive_pending
    }
}

#[derive(Component, Clone, Copy, Debug)]
pub struct PlayerBody {
    pub pos: Vec2,
    pub vel: Vec2,
    pub look: Vec2,
    pub grounded: bool,
    pub land_pop: f32,
}

/// A spike band pinned to one arena wall. Flipping is what puts you against a
/// wall, so the bands are what make a flip a decision instead of a free move.
#[derive(Clone, Copy, Debug)]
pub struct Band {
    pub center: Vec2,
    pub half: Vec2,
}

impl Band {
    /// Shrunk by `inset` so brushing a spike does not read as a wall clip.
    pub fn hits(&self, at: Vec2, r: f32, inset: f32) -> bool {
        let lo = self.center - self.half + Vec2::splat(inset);
        let hi = self.center + self.half - Vec2::splat(inset);
        at.x + r > lo.x && at.x - r < hi.x && at.y + r > lo.y && at.y - r < hi.y
    }
}

pub const SPIKE_BAND: f32 = 30.0;
pub const SPIKE_R: f32 = 15.0;
pub const SPIKE_INSET: f32 = 11.0;

/// Two walls per room, rotating so no two rooms punish the same flip.
pub fn hazards_for(room: usize, field: &Field) -> Vec<Band> {
    let (w, h) = (field.width, field.height);
    let half = SPIKE_BAND * 0.5;
    let vertical = |x: f32| Band {
        center: Vec2::new(x, h * 0.5),
        half: Vec2::new(half, h * 0.5),
    };
    let horizontal = |y: f32| Band {
        center: Vec2::new(w * 0.5, y),
        half: Vec2::new(w * 0.5, half),
    };
    match room % 4 {
        0 => vec![vertical(half), vertical(w - half)],
        1 => vec![horizontal(half), horizontal(h - half)],
        2 => vec![vertical(half), horizontal(h - half)],
        _ => vec![vertical(w - half), horizontal(half)],
    }
}

/// The name for a floor's hazard layout. Shown for the floor the player has not
/// reached yet, because a run with nothing to aim at is a run they leave.
pub fn floor_name(room: usize) -> &'static str {
    match room % 4 {
        0 => "SIDE WALLS",
        1 => "CEILING + FLOOR",
        2 => "LEFT + FLOOR",
        _ => "RIGHT + CEILING",
    }
}

#[derive(Resource, Clone, Debug, Default)]
pub struct Hazards {
    pub bands: Vec<Band>,
}

/// The floor boss. It holds the last room, so the run has a climax rather than
/// a sixth identical arena.
pub const BOSS_HP: i32 = 9;
pub const BOSS_R: f32 = 34.0;
pub const BOSS_SPEED: f32 = 120.0;
pub const BOSS_SLAM: f32 = 3.2;
pub const BOSS_SLAM_RANGE: f32 = 74.0;
pub const BOSS_HIT_SCORE: i32 = 150;

#[derive(Component, Clone, Copy, Debug)]
pub struct Boss {
    pub pos: Vec2,
    pub vel: Vec2,
    pub hp: i32,
    pub slam_t: f32,
}

impl Boss {
    pub fn alive(&self) -> bool {
        self.hp > 0
    }
}

/// The last floor is the boss rather than a wave.
pub fn is_boss_room(room: usize) -> bool {
    room + 1 >= ROOMS
}

#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct BossState {
    pub engaged: bool,
}

pub fn spawn_boss(world: &mut World) {
    if world.query::<&Boss>().iter(world).next().is_some() {
        return;
    }
    let field = *world.resource::<Field>();
    world.spawn(Boss {
        pos: Vec2::new(field.width * 0.5, field.height - BOSS_R),
        vel: Vec2::ZERO,
        hp: BOSS_HP,
        slam_t: BOSS_SLAM,
    });
    world.resource_mut::<BossState>().engaged = true;
    queue_sfx(world, SfxCue::Death);
}

pub fn clear_boss(world: &mut World) {
    for entity in marked_entities::<Boss>(world) {
        world.entity_mut(entity).despawn();
    }
    world.resource_mut::<BossState>().engaged = false;
}

impl Hazards {
    pub fn set_for(&mut self, room: usize, field: &Field) {
        self.bands = hazards_for(room, field);
    }
}

#[derive(Component, Clone, Copy, Debug)]
pub struct EnemyBody {
    pub pos: Vec2,
    pub vel: Vec2,
    pub kind: EnemyKind,
    pub age: f32,
}

/// The roster. Each kind pairs a rig with a chase speed and a body radius, so
/// a wave reads as mixed rather than as one enemy stamped five times.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum EnemyKind {
    #[default]
    Grunt,
    Brute,
    Dasher,
    Toper,
    Sprig,
}

impl EnemyKind {
    pub const ALL: [Self; 5] = [
        Self::Grunt,
        Self::Brute,
        Self::Dasher,
        Self::Toper,
        Self::Sprig,
    ];

    /// The face the steel plate covers. A bolt only bites an armoured enemy
    /// when it travels the way the plate faces, so the plate decides which
    /// wall the enemy has to be pinned against: plates out of the bolt's
    /// axis are the reason to flip. `None` is the unarmoured runner the
    /// player can always fall back on.
    pub fn plate(self) -> Option<GravityDir> {
        match self {
            Self::Grunt => Some(GravityDir::Down),
            Self::Brute => Some(GravityDir::Up),
            Self::Dasher => Some(GravityDir::Left),
            Self::Toper => Some(GravityDir::Right),
            Self::Sprig => None,
        }
    }

    pub fn speed_scale(self) -> f32 {
        match self {
            Self::Grunt => 1.0,
            Self::Brute => 0.70,
            Self::Dasher => 1.45,
            Self::Toper => 0.50,
            Self::Sprig => 0.90,
        }
    }

    pub fn size_scale(self) -> f32 {
        match self {
            Self::Grunt => 1.0,
            Self::Brute => 1.10,
            Self::Dasher => 0.85,
            Self::Toper => 1.20,
            Self::Sprig => 0.95,
        }
    }

    pub fn radius(self) -> f32 {
        ENEMY_R * self.size_scale()
    }

    pub fn rig(self) -> &'static str {
        match self {
            Self::Grunt => "grunt",
            Self::Brute => "brute",
            Self::Dasher => "dasher",
            Self::Toper => "toper",
            Self::Sprig => "sprig",
        }
    }

    pub fn pick(rng: &mut SimRng) -> Self {
        let n = Self::ALL.len();
        Self::ALL[((rng.unit_f32() * n as f32) as usize).min(n - 1)]
    }
}

#[derive(Component, Clone, Copy, Debug)]
pub struct Core {
    pub pos: Vec2,
    pub age: f32,
}

#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct InputState {
    pub dir: Vec2,
    pub jump: bool,
    pub fire: bool,
    pub rotate_cw: bool,
    pub rotate_ccw: bool,
    pub set_gravity: Option<GravityDir>,
}

#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct FlipLatch {
    pub cw: bool,
    pub ccw: bool,
}

#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct JumpLatch {
    pub held: bool,
}

#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct FireLatch {
    pub held: bool,
}

#[derive(Resource, Clone, Debug)]
pub struct SpawnRng {
    pub rng: SimRng,
    pub counter: u64,
}

impl Default for SpawnRng {
    fn default() -> Self {
        Self {
            rng: SimRng::seeded(0x5EED_1234),
            counter: 0,
        }
    }
}

#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct PendingFlip {
    pub cw: bool,
    pub ccw: bool,
    pub absolute: Option<GravityDir>,
}

impl InputState {
    pub fn rotation_edges(&self) -> (bool, bool) {
        (self.rotate_cw, self.rotate_ccw)
    }

    pub fn is_empty(&self) -> bool {
        self.dir == glam::Vec2::ZERO
            && !self.jump
            && !self.fire
            && !self.rotate_cw
            && !self.rotate_ccw
            && self.set_gravity.is_none()
    }
}

#[derive(Resource, Clone, Debug, Default)]
pub struct Transition {
    pub phase: TransitionPhase,
    pub t: f32,
    pub pending: Option<PendingAction>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TransitionPhase {
    #[default]
    None,
    Filling,
    Holding,
    Revealing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PendingAction {
    Start,
    Menu,
    NextRoom,
}

pub const FILL_TIME: f32 = 0.22;
pub const HOLD_TIME: f32 = 0.08;
pub const REVEAL_TIME: f32 = 0.35;

impl Transition {
    pub fn running(&self) -> bool {
        self.phase != TransitionPhase::None
    }

    pub fn disc(&self) -> Option<f32> {
        match self.phase {
            TransitionPhase::None => None,
            TransitionPhase::Filling => Some((self.t / FILL_TIME).clamp(0.0, 1.0)),
            TransitionPhase::Holding => Some(1.0),
            TransitionPhase::Revealing => Some(1.0 - (self.t / REVEAL_TIME).clamp(0.0, 1.0)),
        }
    }
}

pub fn begin(world: &mut World, action: PendingAction) {
    {
        let mut transition = world.resource_mut::<Transition>();
        transition.phase = TransitionPhase::Filling;
        transition.t = 0.0;
        transition.pending = Some(action);
    }
    world.resource_mut::<RunState>().transition = true;
}

pub fn transition_system(world: &mut World) {
    let phase = world.resource::<Transition>().phase;
    if phase == TransitionPhase::None {
        return;
    }
    let dt = world.resource::<repame_sim::SimTime>().delta_secs;
    let action = {
        let mut transition = world.resource_mut::<Transition>();
        transition.t += dt;
        let mut covered = false;
        match phase {
            TransitionPhase::Filling if transition.t >= FILL_TIME => {
                transition.phase = TransitionPhase::Holding;
                transition.t = 0.0;
                covered = true;
            }
            TransitionPhase::Holding if transition.t >= HOLD_TIME => {
                transition.phase = TransitionPhase::Revealing;
                transition.t = 0.0;
            }
            TransitionPhase::Revealing if transition.t >= REVEAL_TIME => {
                transition.phase = TransitionPhase::None;
                transition.t = 0.0;
            }
            _ => {}
        }
        if covered {
            transition.pending.take()
        } else {
            None
        }
    };
    world.resource_mut::<RunState>().transition = world.resource::<Transition>().running();
    match action {
        Some(PendingAction::Start) => start_run(world),
        Some(PendingAction::Menu) => to_menu(world),
        Some(PendingAction::NextRoom) => next_room(world),
        None => {}
    }
}

#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct Intents {
    pub play: bool,
    pub retry: bool,
    pub revive: bool,
    pub menu: bool,
    pub toggle_pause: bool,
    pub toggle_mute: bool,
}

impl Intents {
    pub fn is_empty(self) -> bool {
        self == Self::default()
    }
}

#[derive(Resource, Clone, Debug, Default)]
pub struct Pops {
    pub list: Vec<(Vec2, f32)>,
    pub bursts: Vec<(Vec2, f32)>,
}

#[derive(Resource, Clone, Debug, Default)]
pub struct SfxQueue {
    pub events: Vec<SfxCue>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SfxCue {
    Pickup,
    Ui,
    Death,
    Revive,
    Flip,
    Crush,
    Hurt,
    Shoot,
    Clang,
    Alarm,
}

pub fn start_run(world: &mut World) {
    {
        let mut run = world.resource_mut::<RunState>();
        run.phase = Phase::Playing;
        run.panel = Panel::None;
        run.paused = false;
        run.run_time_left = RUN_SECONDS;
        run.score = 0;
        run.record = false;
        run.revives_left = MAX_REVIVES;
        run.revive_pending = false;
        run.hp = MAX_HP;
        run.invuln = 0.0;
        run.slains = 0;
        run.room = 0;
        run.won = false;
    }
    *world.resource_mut::<Gravity>() = Gravity::default();
    world.resource_mut::<Pops>().list.clear();
    world.resource_mut::<Pops>().bursts.clear();
    world.resource_mut::<Platform>().gameplay_start();
    clear_actors(world);
    spawn_world(world);
    let field = *world.resource::<Field>();
    world.resource_mut::<Hazards>().set_for(0, &field);
    queue_sfx(world, SfxCue::Ui);
}

pub fn end_run(world: &mut World) {
    let score = world.resource::<RunState>().score;
    let best = {
        let mut save = world.resource_mut::<SaveGame>();
        save.data.best_score = save.data.best_score.max(score);
        save.save_data();
        save.data.best_score
    };
    {
        let mut run = world.resource_mut::<RunState>();
        run.record = score > 0 && score >= best;
        run.best = best;
        run.paused = false;
        run.revive_pending = false;
    }
    world
        .resource_mut::<Platform>()
        .commercial_break(PLACEMENT_GAME_OVER);
    let mut run = world.resource_mut::<RunState>();
    run.phase = Phase::Break(BreakThen::GameOver);
    run.break_t = crate::sim::platform::BreakKind::Interstitial.timeout();
}

pub fn request_revive(world: &mut World) {
    let run = world.resource::<RunState>();
    if run.phase != Phase::Menu
        || run.panel != Panel::Death
        || run.revive_pending
        || run.revives_left <= 0
    {
        return;
    }
    if !world
        .resource_mut::<Platform>()
        .rewarded_break(PLACEMENT_REVIVE)
    {
        return;
    }
    let mut run = world.resource_mut::<RunState>();
    run.revive_pending = true;
    run.phase = Phase::Break(BreakThen::Revive);
    run.break_t = crate::sim::platform::BreakKind::Rewarded.timeout();
}

fn apply_revive(world: &mut World) {
    world.resource_mut::<Platform>().gameplay_start();
    {
        let mut run = world.resource_mut::<RunState>();
        run.phase = Phase::Playing;
        run.panel = Panel::None;
        run.run_time_left = REVIVE_SECONDS;
        run.revives_left -= 1;
        run.revive_pending = false;
        run.hp = MAX_HP;
        run.invuln = 1.5;
    }
    clear_enemies(world);
    *world.resource_mut::<Gravity>() = Gravity::default();
    if let Some(entity) = player_entity(world) {
        let field = *world.resource::<Field>();
        let mut entity_mut = world.entity_mut(entity);
        let Some(mut player) = entity_mut.get_mut::<PlayerBody>() else {
            return;
        };
        player.pos = Vec2::new(field.width * 0.5, field.height * 0.5);
        player.vel = Vec2::ZERO;
        player.grounded = false;
    }
    queue_sfx(world, SfxCue::Revive);
}

/// Bank the clear and open the next room, or end the run if that was the last.
pub fn next_room(world: &mut World) {
    let finished = {
        let run = world.resource::<RunState>();
        run.room + 1 >= ROOMS
    };
    {
        let mut run = world.resource_mut::<RunState>();
        run.room += 1;
        run.score = run.score.saturating_add(ROOM_SCORE);
        if finished {
            run.won = true;
        } else {
            run.run_time_left += ROOM_BONUS;
        }
    }
    if finished {
        queue_sfx(world, SfxCue::Revive);
        end_run(world);
        return;
    }
    queue_sfx(world, SfxCue::Ui);
    clear_enemies(world);
    world.resource_mut::<Pops>().bursts.clear();
    let field = *world.resource::<Field>();
    if let Some(entity) = player_entity(world) {
        let mut entity_mut = world.entity_mut(entity);
        if let Some(mut player) = entity_mut.get_mut::<PlayerBody>() {
            player.pos = Vec2::new(field.width * 0.5, field.height * 0.5);
            player.vel = Vec2::ZERO;
            player.grounded = false;
        }
    }
    spawn_enemy_wave(world, world.resource::<RunState>().room_enemies());
    let room = world.resource::<RunState>().room;
    if is_boss_room(room) {
        spawn_boss(world);
    }
    world.resource_mut::<Hazards>().set_for(room, &field);
}

fn deny_revive(world: &mut World) {
    let mut run = world.resource_mut::<RunState>();
    run.phase = Phase::Menu;
    run.panel = Panel::Death;
    run.revives_left = 0;
    run.revive_pending = false;
}

pub fn to_menu(world: &mut World) {
    world.resource_mut::<Platform>().gameplay_stop();
    clear_actors(world);
    spawn_world(world);
    let mut run = world.resource_mut::<RunState>();
    run.phase = Phase::Menu;
    run.panel = Panel::Main;
    run.paused = false;
    run.revive_pending = false;
}

fn to_death_panel(world: &mut World) {
    world.resource_mut::<Platform>().gameplay_stop();
    world.resource_mut::<Pops>().list.clear();
    let mut run = world.resource_mut::<RunState>();
    run.phase = Phase::Menu;
    run.panel = Panel::Death;
    run.paused = false;
    run.revive_pending = false;
}

pub fn apply_intents(world: &mut World) {
    let intents = *world.resource::<Intents>();
    if intents.is_empty() {
        return;
    }
    *world.resource_mut::<Intents>() = Intents::default();
    let phase = world.resource::<RunState>().phase;
    let panel = world.resource::<RunState>().panel;
    if intents.toggle_pause && phase == Phase::Playing && !world.resource::<RunState>().modal() {
        world.resource_mut::<RunState>().paused ^= true;
        queue_sfx(world, SfxCue::Ui);
    }
    if intents.toggle_mute {
        let muted = {
            let mut save = world.resource_mut::<SaveGame>();
            save.data.muted = !save.data.muted;
            save.save_data();
            save.data.muted
        };
        log::info!("gravity-riot: muted {muted}");
    }
    let transitioning = world.resource::<Transition>().running();
    if intents.play && phase == Phase::Menu && panel != Panel::None && !transitioning {
        begin(world, PendingAction::Start);
    }
    if intents.retry && phase == Phase::Menu && !transitioning {
        begin(world, PendingAction::Start);
    }
    if intents.revive && !transitioning {
        request_revive(world);
    }
    if intents.menu && (phase != Phase::Menu || panel == Panel::Death) && !transitioning {
        begin(world, PendingAction::Menu);
    }
}

pub fn player_entity(world: &mut World) -> Option<Entity> {
    let mut q = world.query_filtered::<Entity, With<PlayerBody>>();
    q.iter(world).next()
}

pub fn clear_actors(world: &mut World) {
    if let Some(entity) = player_entity(world) {
        world.entity_mut(entity).despawn();
    }
    for entity in marked_entities::<EnemyBody>(world) {
        world.entity_mut(entity).despawn();
    }
    for entity in marked_entities::<Core>(world) {
        world.entity_mut(entity).despawn();
    }
    for entity in marked_entities::<Shot>(world) {
        world.entity_mut(entity).despawn();
    }
    for entity in marked_entities::<Sweep>(world) {
        world.entity_mut(entity).despawn();
    }
    world.init_resource::<SweepClock>();
    *world.resource_mut::<SweepClock>() = SweepClock::default();
    clear_boss(world);
}

fn clear_enemies(world: &mut World) {
    for entity in marked_entities::<EnemyBody>(world) {
        world.entity_mut(entity).despawn();
    }
    for entity in marked_entities::<Shot>(world) {
        world.entity_mut(entity).despawn();
    }
    for entity in marked_entities::<Sweep>(world) {
        world.entity_mut(entity).despawn();
    }
}

fn marked_entities<M: Component>(world: &mut World) -> Vec<Entity> {
    let mut q = world.query_filtered::<Entity, With<M>>();
    q.iter(world).collect()
}

pub fn spawn_world(world: &mut World) {
    let field = *world.resource::<Field>();
    world.spawn(PlayerBody {
        pos: Vec2::new(field.width * 0.5, field.height * 0.5),
        vel: Vec2::ZERO,
        look: Vec2::ZERO,
        grounded: false,
        land_pop: 0.0,
    });
    spawn_enemy_wave(world, ENEMY_COUNT);
    world.resource_mut::<BossState>().engaged = false;
}

pub fn spawn_enemy_wave(world: &mut World, count: usize) {
    world.init_resource::<SpawnRng>();
    let field = *world.resource::<Field>();
    for _ in 0..count {
        let mut rng = {
            let mut spawner = world.resource_mut::<SpawnRng>();
            spawner.counter = spawner.counter.wrapping_add(1);
            let seed = 0x5EED_1234 ^ spawner.counter.wrapping_mul(0x9E37_79B9);
            spawner.rng = SimRng::seeded(seed);
            spawner.rng.clone()
        };
        let pos = free_spot_raw(&mut rng, world, field.width, field.height);
        world.spawn(EnemyBody {
            pos,
            vel: Vec2::ZERO,
            kind: EnemyKind::pick(&mut rng),
            age: 0.0,
        });
    }
}

pub fn enemy_entities(world: &mut World) -> Vec<Entity> {
    marked_entities::<EnemyBody>(world)
}

pub fn core_entities(world: &mut World) -> Vec<Entity> {
    marked_entities::<Core>(world)
}

fn free_spot_raw(rng: &mut SimRng, world: &mut World, fw: f32, fh: f32) -> Vec2 {
    let mut taken = world
        .query::<&EnemyBody>()
        .iter(world)
        .map(|e| e.pos)
        .collect::<Vec<_>>();
    if let Some(entity) = player_entity(world)
        && let Some(player) = world.get::<PlayerBody>(entity)
    {
        taken.push(player.pos);
    }
    for _ in 0..32 {
        let candidate = Vec2::new(
            rng.random_range(ENEMY_SPAWN_MARGIN..fw - ENEMY_SPAWN_MARGIN),
            rng.random_range(ENEMY_SPAWN_MARGIN..fh - ENEMY_SPAWN_MARGIN),
        );
        if taken
            .iter()
            .all(|pos| pos.distance(candidate) > ENEMY_R * 6.0)
        {
            return candidate;
        }
        taken.push(candidate);
    }
    Vec2::new(fw * 0.5, fh * 0.5)
}

pub fn queue_sfx(world: &mut World, cue: SfxCue) {
    world.resource_mut::<SfxQueue>().events.push(cue);
}

pub fn break_system(world: &mut World) {
    let wall = world.resource::<repame_sim::SimTime>().delta_secs;
    let (phase, break_t) = {
        let run = world.resource::<RunState>();
        (run.phase, run.break_t)
    };
    let Phase::Break(then) = phase else {
        return;
    };
    let still_pending = world
        .get_resource::<Platform>()
        .and_then(Platform::pending)
        .is_some();
    if !still_pending {
        resolve_break(world, then);
        return;
    }
    if break_t - wall <= 0.0 {
        world.resource_mut::<Platform>().break_finished();
        resolve_break(world, then);
        return;
    }
    world.resource_mut::<RunState>().break_t = break_t - wall;
}

fn resolve_break(world: &mut World, then: BreakThen) {
    let granted = world.resource::<Platform>().reward_granted();
    {
        let mut run = world.resource_mut::<RunState>();
        run.break_t = 0.0;
        run.revive_pending = false;
        run.phase = Phase::Menu;
        run.panel = Panel::Main;
        run.paused = false;
    }
    match then {
        BreakThen::GameOver => to_death_panel(world),
        BreakThen::Revive => {
            if granted {
                apply_revive(world);
            } else {
                deny_revive(world);
            }
        }
    }
}

#[cfg(test)]
mod wipe_tests {
    use super::*;

    fn test_world() -> World {
        let mut world = World::new();
        world.init_resource::<Transition>();
        world.init_resource::<RunState>();
        world.init_resource::<Pops>();
        world.init_resource::<Platform>();
        world.init_resource::<SaveGame>();
        world.init_resource::<SfxQueue>();
        world.init_resource::<repame_sim::SimTime>();
        world.init_resource::<Intents>();
        world.insert_resource(Field::new(WORLD[0], WORLD[1]));
        world.insert_resource(Gravity::default());
        world.init_resource::<Hazards>();
        world.init_resource::<crate::sim::state::BossState>();
        world
    }

    fn advance(world: &mut World, secs: f32) {
        world.resource_mut::<repame_sim::SimTime>().delta_secs = secs;
        transition_system(world);
    }

    #[test]
    fn the_scene_swaps_on_the_tick_the_disc_closes() {
        let mut world = test_world();
        begin(&mut world, PendingAction::Start);
        assert!(world.resource::<RunState>().transitional());

        advance(&mut world, FILL_TIME * 0.5);
        assert_eq!(world.resource::<RunState>().phase, Phase::Menu);
        assert!(world.resource::<Transition>().running());

        advance(&mut world, FILL_TIME * 0.5);
        let transition = world.resource::<Transition>();
        assert_eq!(transition.phase, TransitionPhase::Holding);
        assert_eq!(transition.disc(), Some(1.0));

        advance(&mut world, HOLD_TIME);
        assert_eq!(world.resource::<RunState>().phase, Phase::Playing);
        assert!(world.resource::<Transition>().pending.is_none());

        advance(&mut world, REVEAL_TIME * 0.5);
        let mid = world.resource::<Transition>().disc().unwrap();
        assert!(
            mid > 0.0 && mid < 1.0,
            "disc should be half open, got {mid}"
        );

        advance(&mut world, REVEAL_TIME * 0.5);
        assert_eq!(world.resource::<Transition>().disc(), None);
        assert!(!world.resource::<RunState>().transitional());
    }

    #[test]
    fn the_swap_is_never_visible() {
        let mut world = test_world();
        world.resource_mut::<RunState>().phase = Phase::Playing;
        begin(&mut world, PendingAction::Menu);

        advance(&mut world, FILL_TIME * 0.9);
        assert_eq!(
            world.resource::<Transition>().phase,
            TransitionPhase::Filling
        );
        assert_eq!(world.resource::<RunState>().phase, Phase::Playing);

        advance(&mut world, FILL_TIME * 0.1);
        assert_eq!(
            world.resource::<Transition>().phase,
            TransitionPhase::Holding
        );
        assert_eq!(world.resource::<Transition>().disc(), Some(1.0));
        assert_eq!(world.resource::<RunState>().phase, Phase::Menu);
        assert_eq!(world.resource::<RunState>().panel, Panel::Main);
    }

    #[test]
    fn intents_wait_for_the_wipe_instead_of_restarting_it() {
        let mut world = test_world();
        begin(&mut world, PendingAction::Start);
        world.resource_mut::<Intents>().retry = true;
        apply_intents(&mut world);
        advance(&mut world, FILL_TIME);
        assert_eq!(world.resource::<RunState>().phase, Phase::Playing);
        assert_eq!(
            world.resource::<Transition>().phase,
            TransitionPhase::Holding
        );
    }

    #[test]
    fn a_start_spawns_the_player_and_a_full_wave() {
        let mut world = test_world();
        start_run(&mut world);
        assert!(player_entity(&mut world).is_some());
        assert_eq!(enemy_entities(&mut world).len(), ENEMY_COUNT);
        assert_eq!(world.resource::<RunState>().hp, MAX_HP);
        assert_eq!(world.resource::<Gravity>().dir, GravityDir::Down);
    }

    #[test]
    fn restarting_never_leaks_actors() {
        let mut world = test_world();
        start_run(&mut world);
        world.spawn(EnemyBody {
            pos: Vec2::new(10.0, 10.0),
            vel: Vec2::ZERO,
            kind: EnemyKind::Grunt,
            age: 0.0,
        });
        world.spawn(Core {
            pos: Vec2::new(20.0, 20.0),
            age: 0.0,
        });
        start_run(&mut world);
        assert_eq!(enemy_entities(&mut world).len(), ENEMY_COUNT);
        assert!(core_entities(&mut world).is_empty());
        assert_eq!(
            world
                .query_filtered::<Entity, With<PlayerBody>>()
                .iter(&world)
                .count(),
            1
        );
    }

    #[test]
    fn pausing_toggles_and_survives_a_repeat() {
        let mut world = test_world();
        start_run(&mut world);
        assert!(!world.resource::<RunState>().paused);
        world.resource_mut::<Intents>().toggle_pause = true;
        apply_intents(&mut world);
        assert!(world.resource::<RunState>().paused);
        world.resource_mut::<Intents>().toggle_pause = true;
        apply_intents(&mut world);
        assert!(!world.resource::<RunState>().paused);
    }
}
