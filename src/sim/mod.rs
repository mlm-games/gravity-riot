pub mod gravity;
pub mod platform;
pub mod save;
pub mod state;

use bevy_ecs::prelude::*;
use glam::Vec2;

use crate::sim::gravity::{Gravity, GravityDir};
use crate::sim::state::{
    ARENA_LAND_FADE, BOSS_HIT_SCORE, BOSS_R, BOSS_SLAM, BOSS_SLAM_RANGE, BOSS_SPEED, BURST_LIFE,
    CORE_LIFE, CORE_R, CRUSH_SPEED, Core, ENEMY_FRICTION, ENEMY_R, ENEMY_SPEED, EnemyBody,
    FIRE_COOLDOWN, FireLatch, FlipLatch, GRAVITY_ACCEL, HURT_INVULN, Hazards, InputState,
    JUMP_SPEED, JumpLatch, LOOK_LERP, PLATE_BITE, PLAYER_ACCEL, PLAYER_FRICTION, PLAYER_R,
    PLAYER_SPEED, POP_LIFE, PendingFlip, PlayerBody, Pops, RunState, SHAKE_FADE, SHOT_KICK,
    SHOT_LIFE, SHOT_PULL, SHOT_R, SHOT_SPEED, SPIKE_INSET, SWEEP_HEIGHT, SWEEP_PERIOD, SWEEP_SPEED,
    SWEEP_THICK, SWEEP_WARN, SfxCue, Shot, SpawnRng, Sweep, SweepClock, Weapon, end_run,
    player_entity, queue_sfx,
};
use crate::sim::state::{Boss, clear_boss};
use repame_sim::rng::{Rng as _, SimRng};

pub fn build_schedule() -> Schedule {
    let mut s = Schedule::default();
    s.add_systems(
        (
            flip_system,
            player_system,
            fire_system,
            enemy_system,
            gravity_system,
            integrate_system,
            walls_system,
            sweep_system,
            shots_system,
            cores_system,
            pops_system,
            room_clear_system,
            boss_system,
            boss_hits,
            keep_enemy_count,
            run_clock,
        )
            .chain(),
    );
    s
}

fn flip_system(world: &mut World) {
    if !world.resource::<RunState>().playing() {
        return;
    }
    let input = *world.resource::<InputState>();
    let tap = *world.resource::<PendingFlip>();
    let keyed = input.rotation_edges();
    let pressed = (keyed.0 || tap.cw, keyed.1 || tap.ccw);
    {
        let mut latch = world.resource_mut::<FlipLatch>();
        let edge = (pressed.0 && !latch.cw, pressed.1 && !latch.ccw);
        latch.cw = pressed.0;
        latch.ccw = pressed.1;
        world.resource_mut::<PendingFlip>().cw = false;
        world.resource_mut::<PendingFlip>().ccw = false;
        let current = gravity_dir(world);
        let target = if tap.absolute.is_some_and(|d| d != current) {
            tap.absolute
        } else if input.set_gravity.is_some_and(|d| d != current) {
            input.set_gravity
        } else if edge.0 {
            Some(current.rotated_cw())
        } else if edge.1 {
            Some(current.rotated_ccw())
        } else {
            None
        };
        let Some(target) = target else {
            return;
        };
        if !world.resource::<Gravity>().ready() {
            return;
        }
        let dir = {
            let mut gravity = world.resource_mut::<Gravity>();
            gravity.dir = target;
            gravity.cooldown = crate::sim::state::FLIP_COOLDOWN;
            gravity.dir
        };
        if let Some(entity) = player_entity(world) {
            let mut entity_mut = world.entity_mut(entity);
            if let Some(mut player) = entity_mut.get_mut::<PlayerBody>() {
                player.vel += dir.unit() * crate::sim::state::FLIP_BOOST;
                player.grounded = false;
            }
        }
        queue_sfx(world, SfxCue::Flip);
    }
}

fn gravity_dir(world: &World) -> GravityDir {
    world
        .get_resource::<Gravity>()
        .map_or(GravityDir::Down, |g| g.dir)
}

fn player_system(world: &mut World) {
    if !world.resource::<RunState>().playing() {
        return;
    }
    let dt = world.resource::<repame_sim::SimTime>().delta_secs;
    let gravity = gravity_dir(world);
    let tangent = gravity.floor_tangent();
    let input = *world.resource::<InputState>();
    let jump = input.jump;
    let jump_pressed = jump && !world.resource::<JumpLatch>().held;
    world.resource_mut::<JumpLatch>().held = jump;
    let axis = input.dir.dot(tangent);
    let Some(entity) = player_entity(world) else {
        return;
    };
    let mut entity_mut = world.entity_mut(entity);
    let Some(mut player) = entity_mut.get_mut::<PlayerBody>() else {
        return;
    };
    player.vel += tangent * (axis * PLAYER_ACCEL * dt);
    if jump_pressed && player.grounded {
        let along_gravity = player.vel.dot(gravity.unit());
        player.vel -= gravity.unit() * along_gravity;
        player.vel += gravity.floor_normal() * JUMP_SPEED;
        player.grounded = false;
    }
    player.vel = damp_tangential(player.vel, gravity.unit(), PLAYER_FRICTION, dt);
    let along_tangent = player.vel.dot(tangent);
    if along_tangent.abs() > PLAYER_SPEED {
        player.vel += tangent * (PLAYER_SPEED * along_tangent.signum() - along_tangent);
    }
    let target = tangent * axis;
    let blend = (1.0 - (-LOOK_LERP * dt).exp()).clamp(0.0, 1.0);
    player.look = player.look.lerp(target, blend);
}

fn enemy_system(world: &mut World) {
    if !world.resource::<RunState>().playing() {
        return;
    }
    let dt = world.resource::<repame_sim::SimTime>().delta_secs;
    let gravity = gravity_dir(world);
    let tangent = gravity.floor_tangent();
    let Some(anchor) = player_pos(world) else {
        return;
    };
    for mut enemy in world.query::<&mut EnemyBody>().iter_mut(world) {
        let to_player = anchor - enemy.pos;
        let along = to_player.dot(tangent).clamp(-1.0, 1.0);
        let push = along * ENEMY_SPEED * enemy.kind.speed_scale() * 6.0 * dt;
        enemy.vel += tangent * push;
        enemy.vel = damp_tangential(enemy.vel, gravity.unit(), ENEMY_FRICTION, dt);
    }
}

/// Bleed the floor-parallel part of a velocity and leave the fall untouched.
/// Damping the whole vector caps the fall at a terminal speed, which puts a
/// ceiling under `CRUSH_SPEED`: nothing can ever slam hard enough to die.
fn damp_tangential(vel: Vec2, pull: Vec2, rate: f32, dt: f32) -> Vec2 {
    let k = (-rate * dt).exp();
    let along = vel.dot(pull);
    (vel - pull * along) * k + pull * along
}

fn gravity_system(world: &mut World) {
    if !world.resource::<RunState>().playing() {
        return;
    }
    let dt = world.resource::<repame_sim::SimTime>().delta_secs;
    let pull = gravity_dir(world).unit() * (GRAVITY_ACCEL * dt);
    if let Some(entity) = player_entity(world)
        && let Some(mut player) = world.entity_mut(entity).get_mut::<PlayerBody>()
    {
        player.vel += pull;
    }
    for mut enemy in world.query::<&mut EnemyBody>().iter_mut(world) {
        enemy.vel += pull;
    }
}

fn integrate_system(world: &mut World) {
    if !world.resource::<RunState>().playing() {
        return;
    }
    let dt = world.resource::<repame_sim::SimTime>().delta_secs;
    if let Some(entity) = player_entity(world) {
        let mut entity_mut = world.entity_mut(entity);
        if let Some(mut player) = entity_mut.get_mut::<PlayerBody>() {
            let step = player.vel * dt;
            player.pos += step;
            player.land_pop = (player.land_pop - dt * ARENA_LAND_FADE).max(0.0);
        }
    }
    for mut enemy in world.query::<&mut EnemyBody>().iter_mut(world) {
        let step = enemy.vel * dt;
        enemy.pos += step;
        enemy.age += dt;
    }
    for mut core in world.query::<&mut Core>().iter_mut(world) {
        core.age += dt;
    }
}

/// A bolt leaves along the floor, then keeps falling. Flipping gravity while it
/// is in flight is how you bend its path onto a target, which is the whole
/// reason the weapon exists.
fn fire_system(world: &mut World) {
    if !world.resource::<RunState>().playing() {
        return;
    }
    let dt = world.resource::<repame_sim::SimTime>().delta_secs;
    let fire = world.resource::<InputState>().fire;
    let pressed = fire && !world.resource::<FireLatch>().held;
    world.resource_mut::<FireLatch>().held = fire;
    let cooled = {
        let mut weapon = world.resource_mut::<Weapon>();
        weapon.cooldown = (weapon.cooldown - dt).max(0.0);
        weapon.cooldown <= 0.0
    };
    if !pressed || !cooled {
        return;
    }
    let gravity = gravity_dir(world);
    let tangent = gravity.floor_tangent();
    let Some(entity) = player_entity(world) else {
        return;
    };
    let (pos, look, vel) = {
        let Some(player) = world.get::<PlayerBody>(entity) else {
            return;
        };
        (player.pos, player.look, player.vel)
    };
    let facing = if tangent.dot(look) < 0.0 { -1.0 } else { 1.0 };
    world.resource_mut::<Weapon>().cooldown = FIRE_COOLDOWN;
    world.spawn(Shot {
        pos: pos + tangent * (facing * (PLAYER_R + SHOT_R)),
        vel: tangent * (facing * SHOT_SPEED) + vel * SHOT_KICK,
        life: SHOT_LIFE,
    });
    queue_sfx(world, SfxCue::Shoot);
}

fn shots_system(world: &mut World) {
    if !world.resource::<RunState>().playing() {
        return;
    }
    let dt = world.resource::<repame_sim::SimTime>().delta_secs;
    let pull = gravity_dir(world).unit() * (GRAVITY_ACCEL * SHOT_PULL * dt);
    let field = *world.resource::<crate::sim::state::Field>();
    let spent: Vec<Entity> = world
        .query::<(Entity, &Shot)>()
        .iter(world)
        .filter(|(_, shot)| {
            shot.life - dt <= 0.0
                || shot.pos.x < -SHOT_R
                || shot.pos.y < -SHOT_R
                || shot.pos.x > field.width + SHOT_R
                || shot.pos.y > field.height + SHOT_R
        })
        .map(|(entity, _)| entity)
        .collect();
    for entity in &spent {
        let at = world.get::<Shot>(*entity).map(|s| s.pos);
        if let Some(at) = at {
            world.resource_mut::<Pops>().bursts.push((at, BURST_LIFE));
        }
        despawn(world, *entity);
    }

    for mut shot in world.query::<&mut Shot>().iter_mut(world) {
        shot.vel += pull;
        let step = shot.vel * dt;
        shot.pos += step;
        shot.life -= dt;
    }

    let hits: Vec<(Entity, Entity, Vec2)> = {
        let bolts: Vec<(Entity, Vec2)> = world
            .query::<(Entity, &Shot)>()
            .iter(world)
            .map(|(entity, shot)| (entity, shot.pos))
            .collect();
        let mut hits = Vec::new();
        for (bolt, at) in bolts {
            for (id, enemy) in world.query::<(Entity, &EnemyBody)>().iter(world) {
                if at.distance(enemy.pos) <= SHOT_R + enemy.kind.radius() {
                    hits.push((bolt, id, at));
                    break;
                }
            }
        }
        hits
    };

    let mut killed = false;
    for (bolt, enemy, at) in &hits {
        let kind = world
            .get::<EnemyBody>(*enemy)
            .map(|e| e.kind)
            .unwrap_or_default();
        let vel = world.get::<Shot>(*bolt).map(|s| s.vel).unwrap_or_default();
        // The plate turns a hit into a clang unless the bolt is coming from
        // behind it: travelling the way the plate faces is what counts, and
        // the plate's fixed world direction is what makes flipping the aim.
        let blocked = kind
            .plate()
            .is_some_and(|plate| vel.normalize_or_zero().dot(plate.unit()) < PLATE_BITE);
        if blocked {
            despawn(world, *bolt);
            world.resource_mut::<Pops>().list.push((*at, POP_LIFE));
            if let Some(mut enemy) = world.get_mut::<EnemyBody>(*enemy) {
                enemy.vel += vel.normalize_or_zero() * 60.0;
            }
            world.resource_mut::<RunState>().add_shake(0.10);
            queue_sfx(world, SfxCue::Clang);
            continue;
        }
        despawn(world, *bolt);
        despawn(world, *enemy);
        world.resource_mut::<Pops>().bursts.push((*at, BURST_LIFE));
        let mut run = world.resource_mut::<RunState>();
        run.score = run.score.saturating_add(75);
        run.slains = run.slains.saturating_add(1);
        run.add_shake(0.25);
        killed = true;
    }
    if killed {
        queue_sfx(world, SfxCue::Crush);
    }
}

/// Chases along the floor and slams on a timer; the slam only bites a player
/// who is grounded and close, so being airborne is the answer to it.
fn boss_system(world: &mut World) {
    if !world.resource::<RunState>().playing() {
        return;
    }
    let dt = world.resource::<repame_sim::SimTime>().delta_secs;
    let gravity = gravity_dir(world);
    let pull = gravity.unit();
    let tangent = gravity.floor_tangent();
    let field = *world.resource::<crate::sim::state::Field>();
    let anchor = player_pos(world);
    let mut slamming: Vec<Option<(Vec2, Vec2)>> = Vec::new();

    for mut boss in world.query::<&mut Boss>().iter_mut(world) {
        if !boss.alive() {
            continue;
        }
        if let Some(anchor) = anchor {
            let to_player = anchor - boss.pos;
            let along = to_player.dot(tangent).clamp(-1.0, 1.0);
            let push = along * BOSS_SPEED * 4.0 * dt;
            boss.vel += tangent * push;
        }
        boss.vel = damp_tangential(boss.vel, pull, ENEMY_FRICTION, dt);
        boss.vel += pull * (GRAVITY_ACCEL * dt);
        let step = boss.vel * dt;
        boss.pos += step;

        let before = boss.pos;
        boss.pos = field.clamp_inside(boss.pos, BOSS_R);
        let delta = boss.pos - before;
        if delta.length() > f32::EPSILON {
            let impact = boss.vel.dot(pull);
            boss.vel -= pull * impact;
        }

        boss.slam_t -= dt;
        if boss.slam_t <= 0.0 {
            boss.slam_t = BOSS_SLAM;
            slamming.push(anchor.map(|at| (at, boss.pos)));
        }
    }
    for (anchor, from) in slamming.drain(..).flatten() {
        let grounded = player_grounded(world);
        if grounded && anchor.distance(from) <= BOSS_SLAM_RANGE {
            hurt_player(world, true);
        }
        queue_sfx(world, SfxCue::Crush);
    }
}

fn player_grounded(world: &mut World) -> bool {
    player_entity(world)
        .and_then(|entity| world.get::<PlayerBody>(entity).map(|p| p.grounded))
        .unwrap_or(false)
}

/// Bolts damage the boss instead of killing outright, and its death ends the run.
fn boss_hits(world: &mut World) {
    let bolts: Vec<(Entity, Vec2)> = world
        .query::<(Entity, &Shot)>()
        .iter(world)
        .map(|(entity, shot)| (entity, shot.pos))
        .collect();
    let mut landed = Vec::new();
    for (bolt, at) in bolts {
        for mut boss in world.query::<&mut Boss>().iter_mut(world) {
            if !boss.alive() {
                continue;
            }
            if at.distance(boss.pos) <= SHOT_R + BOSS_R {
                boss.hp -= 1;
                landed.push(at);
                despawn(world, bolt);
                break;
            }
        }
    }
    for at in &landed {
        world.resource_mut::<Pops>().bursts.push((*at, BURST_LIFE));
        let mut run = world.resource_mut::<RunState>();
        run.score = run.score.saturating_add(BOSS_HIT_SCORE);
        run.add_shake(0.30);
    }

    let dead = world.query::<&Boss>().iter(world).any(|boss| !boss.alive());
    if !dead || landed.is_empty() {
        return;
    }
    clear_boss(world);
    let at = player_pos(world).unwrap_or(Vec2::ZERO);
    world
        .resource_mut::<Pops>()
        .bursts
        .push((at, BURST_LIFE * 6.0));
    {
        let mut run = world.resource_mut::<RunState>();
        run.won = true;
        run.score = run.score.saturating_add(1_000);
        run.add_shake(0.60);
    }
    queue_sfx(world, SfxCue::Revive);
    end_run(world);
}

fn walls_system(world: &mut World) {
    if !world.resource::<RunState>().playing() {
        return;
    }
    let field = *world.resource::<crate::sim::state::Field>();
    let gravity = gravity_dir(world);
    let pull = gravity.unit();

    if let Some(entity) = player_entity(world) {
        let mut entity_mut = world.entity_mut(entity);
        if let Some(mut player) = entity_mut.get_mut::<PlayerBody>() {
            let before = player.pos;
            player.pos = field.clamp_inside(player.pos, PLAYER_R);
            let delta = player.pos - before;
            if delta.length() > f32::EPSILON {
                let along_gravity = player.vel.dot(pull);
                player.vel -= pull * along_gravity;
            }
            let was = player.grounded;
            player.grounded = delta.dot(pull) > 0.0;
            if player.grounded && !was {
                player.land_pop = 1.0;
            }
        }
    }

    let mut crushed: Vec<Entity> = Vec::new();
    let mut crush_sites: Vec<Vec2> = Vec::new();
    for (entity, mut enemy) in world.query::<(Entity, &mut EnemyBody)>().iter_mut(world) {
        let before = enemy.pos;
        let reach = enemy.kind.radius();
        enemy.pos = field.clamp_inside(enemy.pos, reach);
        let delta = enemy.pos - before;
        if delta.length() <= f32::EPSILON {
            continue;
        }
        let impact = enemy.vel.dot(pull);
        enemy.vel -= pull * impact;
        if impact > CRUSH_SPEED {
            crushed.push(entity);
            crush_sites.push(enemy.pos);
        }
    }
    for entity in &crushed {
        despawn(world, *entity);
    }
    if !crushed.is_empty() {
        let count = crushed.len() as i32;
        for at in &crush_sites {
            world.spawn(Core { pos: *at, age: 0.0 });
            world.resource_mut::<Pops>().bursts.push((*at, BURST_LIFE));
        }
        {
            let mut run = world.resource_mut::<RunState>();
            run.score = run.score.saturating_add(100 * count);
            run.slains = run.slains.saturating_add(count);
            run.add_shake((0.20 + 0.15 * count as f32).min(0.60));
        }
        queue_sfx(world, SfxCue::Crush);
    }

    touch_damage(world);
    spike_damage(world);
}

/// A wall striker. It warns on the wall it was born on, then races along that
/// wall at a height no jump can clear, so the only dodge is standing on a
/// different wall when it passes: the second rule that makes flipping the
/// answer instead of the option. It keeps hugging its wall if gravity moves.
fn sweep_system(world: &mut World) {
    if !world.resource::<RunState>().playing() {
        return;
    }
    if world.resource::<crate::sim::state::Transition>().running() {
        return;
    }
    let dt = world.resource::<repame_sim::SimTime>().delta_secs;
    let field = *world.resource::<crate::sim::state::Field>();

    if !crate::sim::state::is_boss_room(world.resource::<RunState>().room) {
        let due = {
            let mut clock = {
                world.init_resource::<SweepClock>();
                world.resource_mut::<SweepClock>()
            };
            clock.next -= dt;
            if clock.next <= 0.0 {
                clock.next = SWEEP_PERIOD;
                true
            } else {
                false
            }
        };
        if due {
            let wall = gravity_dir(world);
            let (center, span) = wall_span(wall, &field);
            let tangent = wall.floor_tangent();
            world.init_resource::<SpawnRng>();
            let mut spawner = world.resource_mut::<SpawnRng>();
            spawner.counter = spawner.counter.wrapping_add(1);
            let seed = 0x5EED_7777 ^ spawner.counter.wrapping_mul(0x9E37_79B9);
            spawner.rng = SimRng::seeded(seed);
            let dir = if spawner.rng.unit_f32() < 0.5 {
                -1.0
            } else {
                1.0
            };
            let entry = center - tangent * (span * 0.5 + SWEEP_THICK) * dir;
            world.spawn(Sweep {
                pos: entry,
                wall,
                dir,
                warn: SWEEP_WARN,
            });
            queue_sfx(world, SfxCue::Alarm);
        }
    }

    let player = player_pos(world);
    let mut spent: Vec<Entity> = Vec::new();
    let mut struck = false;
    for (entity, mut sweep) in world.query::<(Entity, &mut Sweep)>().iter_mut(world) {
        let (center, span) = wall_span(sweep.wall, &field);
        let tangent = sweep.wall.floor_tangent();
        if sweep.warn > 0.0 {
            sweep.warn -= dt;
            continue;
        }
        let step = tangent * (sweep.dir * SWEEP_SPEED * dt);
        sweep.pos += step;
        let travelled = (sweep.pos - center).dot(tangent) * sweep.dir;
        if travelled > span * 0.5 + SWEEP_THICK * 1.5 {
            spent.push(entity);
            continue;
        }
        let Some(player) = player else {
            continue;
        };
        let along = (player - sweep.pos).dot(tangent).abs();
        let depth = player.dot(-sweep.wall.unit());
        if along < SWEEP_THICK * 0.5 + PLAYER_R && depth < SWEEP_HEIGHT + PLAYER_R {
            struck = true;
        }
    }
    for entity in spent {
        despawn(world, entity);
    }
    if struck {
        hurt_player(world, true);
    }
}

/// The midpoint of a wall and its length along its own tangent. The striker
/// enters from one end and leaves past the other.
fn wall_span(wall: GravityDir, field: &crate::sim::state::Field) -> (Vec2, f32) {
    match wall {
        GravityDir::Down => (Vec2::new(field.width * 0.5, 0.0), field.width),
        GravityDir::Up => (Vec2::new(field.width * 0.5, field.height), field.width),
        GravityDir::Left => (Vec2::new(0.0, field.height * 0.5), field.height),
        GravityDir::Right => (Vec2::new(field.width, field.height * 0.5), field.height),
    }
}

fn touch_damage(world: &mut World) {
    let Some(entity) = player_entity(world) else {
        return;
    };
    let Some(player_pos) = world.get::<PlayerBody>(entity).map(|p| p.pos) else {
        return;
    };
    let touching = world
        .query::<&EnemyBody>()
        .iter(world)
        .any(|e| e.pos.distance(player_pos) <= PLAYER_R + e.kind.radius());
    if touching {
        hurt_player(world, true);
    }
}

fn spike_damage(world: &mut World) {
    if world
        .get_resource::<Hazards>()
        .is_none_or(|h| h.bands.is_empty())
    {
        return;
    }
    let Some(entity) = player_entity(world) else {
        return;
    };
    let Some(player_pos) = world.get::<PlayerBody>(entity).map(|p| p.pos) else {
        return;
    };
    let struck = world
        .resource::<Hazards>()
        .bands
        .iter()
        .any(|band| band.hits(player_pos, PLAYER_R, SPIKE_INSET));
    if struck {
        hurt_player(world, true);
    }
}

/// One damage path for every source, so spikes and enemies share the
/// invulnerability window and the knockback.
fn hurt_player(world: &mut World, knockback: bool) {
    let remaining = {
        let mut run = world.resource_mut::<RunState>();
        if run.invuln > 0.0 {
            return;
        }
        run.invuln = HURT_INVULN;
        run.score = run.score.saturating_sub(50).max(0);
        run.hp -= 1;
        run.add_shake(0.55);
        run.hp
    };
    queue_sfx(world, SfxCue::Hurt);
    if remaining <= 0 {
        queue_sfx(world, SfxCue::Death);
        end_run(world);
        return;
    }
    if knockback
        && let Some(entity) = player_entity(world)
        && let Some(mut player) = world.entity_mut(entity).get_mut::<PlayerBody>()
    {
        player.vel *= -0.4;
    }
}

fn cores_system(world: &mut World) {
    let reach = PLAYER_R + CORE_R;
    let anchor = player_pos(world);
    let Some(anchor) = anchor else {
        return;
    };
    let collected: Vec<Entity> = world
        .query::<(Entity, &Core)>()
        .iter(world)
        .filter(|(_, core)| core.pos.distance(anchor) <= reach)
        .map(|(entity, _)| entity)
        .collect();
    for entity in collected {
        if let Some(core) = world.get::<Core>(entity).copied() {
            world.resource_mut::<Pops>().list.push((core.pos, POP_LIFE));
            world.resource_mut::<RunState>().score =
                world.resource::<RunState>().score.saturating_add(25);
            queue_sfx(world, SfxCue::Pickup);
        }
        despawn(world, entity);
    }
    let stale: Vec<Entity> = world
        .query::<(Entity, &Core)>()
        .iter(world)
        .filter(|(_, core)| core.age > CORE_LIFE)
        .map(|(entity, _)| entity)
        .collect();
    for entity in stale {
        despawn(world, entity);
    }
}

fn pops_system(world: &mut World) {
    let dt = world.resource::<repame_sim::SimTime>().delta_secs;
    {
        let mut run = world.resource_mut::<RunState>();
        run.shake_t += dt;
        run.shake = (run.shake - dt * SHAKE_FADE).max(0.0);
    }
    {
        let mut pops = world.resource_mut::<Pops>();
        for pop in pops.list.iter_mut() {
            pop.1 -= dt;
        }
        pops.list.retain(|pop| pop.1 > 0.0);
        for burst in pops.bursts.iter_mut() {
            burst.1 -= dt;
        }
        pops.bursts.retain(|burst| burst.1 > 0.0);
    }
}

fn run_clock(world: &mut World) {
    if !world.resource::<RunState>().playing() {
        return;
    }
    let dt = world.resource::<repame_sim::SimTime>().delta_secs;
    {
        let mut gravity = world.resource_mut::<Gravity>();
        gravity.cooldown = (gravity.cooldown - dt).max(0.0);
    }
    {
        let mut run = world.resource_mut::<RunState>();
        run.invuln = (run.invuln - dt).max(0.0);
        let left = run.run_time_left - dt;
        if left > 0.0 {
            run.run_time_left = left;
            return;
        }
        run.run_time_left = 0.0;
    }
    queue_sfx(world, SfxCue::Death);
    end_run(world);
}

fn player_pos(world: &mut World) -> Option<Vec2> {
    let entity = player_entity(world)?;
    world.get::<PlayerBody>(entity).map(|p| p.pos)
}

fn entity_ids<M: Component>(world: &mut World) -> Vec<Entity> {
    let mut q = world.query_filtered::<Entity, With<M>>();
    q.iter(world).collect()
}

fn despawn(world: &mut World, entity: Entity) {
    world.entity_mut(entity).despawn();
}

/// An empty room is a cleared room: bank it behind the wipe so the swap is
/// hidden, and so it cannot fire twice in the same tick.
fn room_clear_system(world: &mut World) {
    if !world.resource::<RunState>().playing()
        || world.resource::<crate::sim::state::Transition>().running()
    {
        return;
    }
    let live = world
        .query_filtered::<Entity, With<EnemyBody>>()
        .iter(world)
        .count();
    let boss = world
        .query::<&crate::sim::state::Boss>()
        .iter(world)
        .any(|b| b.alive());
    if live > 0 || boss {
        return;
    }
    crate::sim::state::begin(world, crate::sim::state::PendingAction::NextRoom);
}

fn keep_enemy_count(world: &mut World) {
    if !world.resource::<RunState>().playing()
        || world.resource::<crate::sim::state::Transition>().running()
    {
        return;
    }
    world.init_resource::<SpawnRng>();
    let have = world
        .query_filtered::<Entity, With<EnemyBody>>()
        .iter(world)
        .count();
    let missing = world
        .resource::<RunState>()
        .room_enemies()
        .saturating_sub(have);
    if missing == 0 {
        return;
    }
    let field = *world.resource::<crate::sim::state::Field>();
    for _ in 0..missing {
        let mut rng = {
            let mut spawner = world.resource_mut::<SpawnRng>();
            spawner.counter = spawner.counter.wrapping_add(1);
            let seed = 0x5EED_9999 ^ spawner.counter.wrapping_mul(0x9E37_79B9);
            spawner.rng = SimRng::seeded(seed);
            spawner.rng.clone()
        };
        let spot = free_enemy_spot(&mut rng, world, field.width, field.height);
        world.spawn(EnemyBody {
            pos: spot,
            vel: Vec2::ZERO,
            kind: crate::sim::state::EnemyKind::pick(&mut rng),
            age: 0.0,
        });
    }
}

fn free_enemy_spot(rng: &mut SimRng, world: &mut World, fw: f32, fh: f32) -> Vec2 {
    let margin = crate::sim::state::ENEMY_SPAWN_MARGIN;
    let taken: Vec<Vec2> = entity_ids::<EnemyBody>(world)
        .into_iter()
        .filter_map(|e| world.get::<EnemyBody>(e).map(|e| e.pos))
        .collect();
    let anchor = player_pos(world).unwrap_or(Vec2::new(fw * 0.5, fh * 0.5));
    for _ in 0..32 {
        let candidate = Vec2::new(
            rng.random_range(margin..fw - margin),
            rng.random_range(margin..fh - margin),
        );
        if taken.iter().all(|p| p.distance(candidate) > ENEMY_R * 5.0)
            && candidate.distance(anchor) > PLAYER_R * 5.0
        {
            return candidate;
        }
    }
    Vec2::new(fw * 0.5, fh * 0.5)
}

#[cfg(test)]
mod arena_tests {
    use super::*;
    use crate::sim::state::{Intents, Phase, player_entity};
    use crate::ui::SharedUi;

    fn run_arena(world: &mut World, seconds: f32, input: InputState) {
        world.resource_mut::<repame_sim::SimTime>().delta_secs = seconds;
        *world.resource_mut::<InputState>() = input;
        crate::sim::state::apply_intents(world);
        build_schedule().run(world);
    }

    fn idle() -> InputState {
        InputState::default()
    }

    fn test_world() -> World {
        let mut world = World::new();
        world.init_resource::<repame_sim::SimTime>();
        world.init_resource::<Intents>();
        world.init_resource::<InputState>();
        world.init_resource::<FlipLatch>();
        world.init_resource::<crate::sim::state::JumpLatch>();
        world.init_resource::<crate::sim::state::FireLatch>();
        world.init_resource::<Weapon>();
        world.init_resource::<crate::sim::state::Transition>();
        world.init_resource::<Hazards>();
        world.init_resource::<crate::sim::state::BossState>();
        world.init_resource::<crate::sim::state::SpawnRng>();
        world.init_resource::<PendingFlip>();
        world.init_resource::<Pops>();
        world.insert_resource(Gravity::default());
        world.insert_resource(crate::sim::state::Field::new(
            crate::sim::state::WORLD[0],
            crate::sim::state::WORLD[1],
        ));
        world.insert_resource(crate::sim::state::RunState {
            phase: crate::sim::state::Phase::Playing,
            panel: crate::sim::state::Panel::None,
            ..Default::default()
        });
        world.init_resource::<crate::sim::platform::Platform>();
        world.init_resource::<crate::sim::state::SfxQueue>();
        world.init_resource::<crate::sim::save::SaveGame>();
        crate::sim::state::start_run(&mut world);
        world
    }

    fn place_player(world: &mut World, pos: Vec2) {
        let entity = player_entity(world).expect("player");
        let mut entity_mut = world.entity_mut(entity);
        let mut player = entity_mut.get_mut::<PlayerBody>().expect("player");
        player.pos = pos;
        player.vel = Vec2::ZERO;
    }

    fn player_pos(world: &mut World) -> Vec2 {
        let mut q = world.query::<&PlayerBody>();
        q.iter(world).next().map(|p| p.pos).expect("player")
    }

    fn gravity_of(world: &World) -> GravityDir {
        world
            .get_resource::<Gravity>()
            .map_or(GravityDir::Down, |g| g.dir)
    }

    fn one_enemy(world: &mut World) -> Entity {
        world
            .query_filtered::<Entity, With<EnemyBody>>()
            .iter(world)
            .next()
            .expect("enemy")
    }

    fn park_enemy(world: &mut World, entity: Entity, pos: Vec2, vel: Vec2) {
        let mut entity_mut = world.entity_mut(entity);
        let mut body = entity_mut.get_mut::<EnemyBody>().expect("enemy");
        body.pos = pos;
        body.vel = vel;
    }

    #[test]
    fn gravity_pulls_the_player_into_the_floor() {
        let mut world = test_world();
        place_player(&mut world, Vec2::new(480.0, 270.0));
        run_arena(&mut world, 0.25, idle());
        assert!(player_pos(&mut world).y < 270.0, "should fall downward");
    }

    #[test]
    fn flipping_pulls_the_player_toward_the_new_floor() {
        let mut world = test_world();
        place_player(&mut world, Vec2::new(480.0, 270.0));
        run_arena(
            &mut world,
            1.0 / 60.0,
            InputState {
                rotate_ccw: true,
                ..idle()
            },
        );
        assert_eq!(gravity_of(&world), GravityDir::Right);
        run_arena(&mut world, 0.4, idle());
        assert!(player_pos(&mut world).x > 480.0, "should fall right");
    }

    #[test]
    fn a_digit_selects_an_exact_direction() {
        let mut world = test_world();
        run_arena(
            &mut world,
            1.0 / 60.0,
            InputState {
                set_gravity: Some(GravityDir::Up),
                ..idle()
            },
        );
        assert_eq!(gravity_of(&world), GravityDir::Up);
    }

    #[test]
    fn holding_a_flip_key_rotates_once_not_every_frame() {
        let mut world = test_world();
        let held = InputState {
            rotate_cw: true,
            ..idle()
        };
        run_arena(&mut world, 1.0 / 60.0, held);
        assert_eq!(gravity_of(&world), GravityDir::Left);
        run_arena(&mut world, 0.9, held);
        assert_eq!(
            gravity_of(&world),
            GravityDir::Left,
            "a held key must not keep rotating"
        );
    }

    #[test]
    fn releasing_and_pressing_again_rotates_a_second_time() {
        let mut world = test_world();
        let held = InputState {
            rotate_cw: true,
            ..idle()
        };
        run_arena(&mut world, 1.0 / 60.0, held);
        assert_eq!(gravity_of(&world), GravityDir::Left);
        run_arena(&mut world, 0.9, held);
        run_arena(&mut world, 1.0 / 60.0, idle());
        run_arena(&mut world, 1.0 / 60.0, held);
        assert_eq!(gravity_of(&world), GravityDir::Up);
    }

    #[test]
    fn a_tap_from_the_on_screen_button_rotates_once() {
        let mut world = test_world();
        world.resource_mut::<PendingFlip>().cw = true;
        run_arena(&mut world, 1.0 / 60.0, idle());
        assert_eq!(gravity_of(&world), GravityDir::Left);
        run_arena(&mut world, 0.5, idle());
        assert_eq!(gravity_of(&world), GravityDir::Left);
    }

    #[test]
    fn the_flip_cooldown_blocks_a_second_rotation() {
        let mut world = test_world();
        let step = 1.0 / 60.0;
        run_arena(
            &mut world,
            step,
            InputState {
                rotate_cw: true,
                ..idle()
            },
        );
        let first = gravity_of(&world);
        assert_eq!(first, GravityDir::Left);
        run_arena(
            &mut world,
            step,
            InputState {
                rotate_cw: true,
                ..idle()
            },
        );
        assert_eq!(gravity_of(&world), first, "cooldown should block");
    }

    #[test]
    fn a_resting_enemy_on_the_floor_is_not_crushed() {
        let mut world = test_world();
        for entity in entity_ids::<EnemyBody>(&mut world) {
            despawn(&mut world, entity);
        }
        let enemy = world
            .spawn(EnemyBody {
                pos: Vec2::new(480.0, ENEMY_R),
                vel: Vec2::ZERO,
                kind: crate::sim::state::EnemyKind::Grunt,
                age: 0.0,
            })
            .id();
        place_player(&mut world, Vec2::new(120.0, 500.0));
        for _ in 0..40 {
            run_arena(&mut world, 1.0 / 60.0, idle());
        }
        assert!(
            world.get::<EnemyBody>(enemy).is_some(),
            "a settled enemy must survive"
        );
    }

    #[test]
    fn falling_body_speed_is_not_capped_by_friction() {
        let fall = |friction: f32| {
            let pull = Vec2::new(0.0, -1.0);
            let tick = 1.0 / 60.0;
            let mut vel = Vec2::ZERO;
            let mut peak = 0.0_f32;
            for _ in 0..40 {
                vel = damp_tangential(vel, pull, friction, tick);
                vel += pull * (GRAVITY_ACCEL * tick);
                peak = peak.max(vel.length());
            }
            peak
        };
        let damped = fall(6.0);
        let free = fall(0.0);
        assert!(
            (damped - free).abs() < 1.0,
            "friction must not touch a straight fall: {damped} vs {free}"
        );
        assert!(
            damped > CRUSH_SPEED,
            "a 40-tick fall must out-speed CRUSH_SPEED ({CRUSH_SPEED}), got {damped}"
        );
    }

    #[test]
    fn a_swarm_dropped_from_the_ceiling_actually_crushes() {
        let mut world = test_world();
        for entity in entity_ids::<EnemyBody>(&mut world) {
            despawn(&mut world, entity);
        }
        for _ in 0..crate::sim::state::ENEMY_COUNT {
            world.spawn(EnemyBody {
                pos: Vec2::new(480.0, 500.0),
                vel: Vec2::ZERO,
                kind: crate::sim::state::EnemyKind::Grunt,
                age: 0.0,
            });
        }
        place_player(&mut world, Vec2::new(40.0, 20.0));
        let before = world.resource::<RunState>().slains;
        for _ in 0..120 {
            run_arena(&mut world, 1.0 / 60.0, idle());
        }
        let slained = world.resource::<RunState>().slains - before;
        assert!(
            slained > 0,
            "a real 500px drop must out-speed CRUSH_SPEED and kill something"
        );
    }

    #[test]
    fn an_enemy_launched_into_a_wall_is_crushed_and_drops_a_core() {
        let mut world = test_world();
        let enemy = one_enemy(&mut world);
        park_enemy(
            &mut world,
            enemy,
            Vec2::new(480.0, 270.0),
            Vec2::new(0.0, -4000.0),
        );
        place_player(&mut world, Vec2::new(60.0, 480.0));
        let before = world.resource::<RunState>().score;
        run_arena(&mut world, 0.5, idle());
        assert!(world.get::<EnemyBody>(enemy).is_none(), "should be crushed");
        assert!(world.resource::<RunState>().score > before, "should score");
        assert!(
            world.query::<&Core>().iter(&world).next().is_some(),
            "a crush should drop a core"
        );
    }

    #[test]
    fn touching_an_enemy_costs_health_once_per_window() {
        let mut world = test_world();
        let enemy = one_enemy(&mut world);
        park_enemy(&mut world, enemy, Vec2::new(480.0, 500.0), Vec2::ZERO);
        place_player(&mut world, Vec2::new(480.0, 500.0));
        let hp = world.resource::<RunState>().hp;
        run_arena(&mut world, 0.05, idle());
        let after = world.resource::<RunState>().hp;
        assert!(after < hp, "contact should hurt, {hp} -> {after}");
        run_arena(&mut world, 0.05, idle());
        assert_eq!(
            world.resource::<RunState>().hp,
            after,
            "invulnerability should absorb the second hit"
        );
    }

    #[test]
    fn losing_all_health_ends_the_run() {
        let mut world = test_world();
        {
            let mut run = world.resource_mut::<RunState>();
            run.hp = 1;
            run.invuln = 0.0;
        }
        let enemy = one_enemy(&mut world);
        park_enemy(&mut world, enemy, Vec2::new(480.0, 500.0), Vec2::ZERO);
        place_player(&mut world, Vec2::new(480.0, 500.0));
        run_arena(&mut world, 0.05, idle());
        assert_eq!(world.resource::<RunState>().hp, 0);
        assert_ne!(world.resource::<RunState>().phase, Phase::Playing);
    }

    #[test]
    fn firing_spawns_a_bolt_that_travels() {
        let mut world = test_world();
        place_player(&mut world, Vec2::new(120.0, 500.0));
        run_arena(
            &mut world,
            1.0 / 60.0,
            InputState {
                fire: true,
                ..idle()
            },
        );
        assert_eq!(
            world.query::<&Shot>().iter(&world).count(),
            1,
            "a fresh press should launch exactly one bolt"
        );
        let start = {
            let mut q = world.query::<&Shot>();
            q.iter(&world).next().expect("bolt").pos
        };
        run_arena(&mut world, 0.1, idle());
        let end = {
            let mut q = world.query::<&Shot>();
            q.iter(&world).next().expect("bolt").pos
        };
        assert!(
            end.distance(start) > 10.0,
            "the bolt should travel, moved {}",
            end.distance(start)
        );
    }

    #[test]
    fn holding_fire_does_not_empty_the_magazine() {
        let mut world = test_world();
        place_player(&mut world, Vec2::new(120.0, 500.0));
        let held = InputState {
            fire: true,
            ..idle()
        };
        run_arena(&mut world, 1.0 / 60.0, held);
        let first = world.query::<&Shot>().iter(&world).count();
        for _ in 0..20 {
            run_arena(&mut world, 0.1, held);
        }
        let live = world.query::<&Shot>().iter(&world).count();
        assert!(
            live <= first + 1,
            "a held key is one trigger pull, not a stream: {first} then {live}"
        );
    }

    #[test]
    fn a_bolt_kills_what_it_hits_and_scores() {
        let mut world = test_world();
        world.init_resource::<Weapon>();
        world.init_resource::<FireLatch>();
        for entity in entity_ids::<EnemyBody>(&mut world) {
            despawn(&mut world, entity);
        }
        // The sprig is the unarmoured runner, so a plain bolt always bites it.
        let enemy = world
            .spawn(EnemyBody {
                pos: Vec2::new(280.0, 500.0),
                vel: Vec2::ZERO,
                kind: crate::sim::state::EnemyKind::Sprig,
                age: 0.0,
            })
            .id();
        place_player(&mut world, Vec2::new(120.0, 500.0));
        let before = world.resource::<RunState>().score;
        run_arena(
            &mut world,
            1.0 / 60.0,
            InputState {
                fire: true,
                dir: Vec2::new(1.0, 0.0),
                ..idle()
            },
        );
        for _ in 0..30 {
            run_arena(&mut world, 1.0 / 60.0, idle());
        }
        assert!(
            world.get::<EnemyBody>(enemy).is_none(),
            "the bolt should have connected"
        );
        assert!(world.resource::<RunState>().score > before);
    }

    /// The plate is the redesign's aim rule: a level bolt into the armoured
    /// side clangs and dies, and only a bolt travelling the way the plate
    /// faces gets behind it. If this ever regresses, the flip stops being the
    /// game's aiming verb.
    #[test]
    fn a_plate_clangs_and_the_back_of_the_plate_kills() {
        let mut world = test_world();
        for entity in entity_ids::<EnemyBody>(&mut world) {
            despawn(&mut world, entity);
        }
        let enemy = world
            .spawn(EnemyBody {
                pos: Vec2::new(480.0, 270.0),
                vel: Vec2::ZERO,
                kind: crate::sim::state::EnemyKind::Grunt,
                age: 0.0,
            })
            .id();
        // Grunt's plate faces down (sim -y), and default gravity's bolts run
        // level, so this one can only clang.
        world.spawn(Shot {
            pos: Vec2::new(450.0, 270.0),
            vel: Vec2::new(600.0, 0.0),
            life: 5.0,
        });
        for _ in 0..6 {
            run_arena(&mut world, 1.0 / 60.0, idle());
        }
        assert!(
            world.get::<EnemyBody>(enemy).is_some(),
            "a level bolt must not bite a down-facing plate"
        );
        assert_eq!(
            world.query::<&Shot>().iter(&world).count(),
            0,
            "the clang should consume the bolt"
        );
        // Down the plate's own axis is behind it.
        world.spawn(Shot {
            pos: Vec2::new(480.0, 320.0),
            vel: Vec2::new(0.0, -600.0),
            life: 5.0,
        });
        for _ in 0..12 {
            run_arena(&mut world, 1.0 / 60.0, idle());
        }
        assert!(
            world.get::<EnemyBody>(enemy).is_none(),
            "a bolt down the plate's axis should get behind it"
        );
    }

    /// Five idle runners in the far corner: enough to keep the room open and
    /// too far to reach the player inside a test's tick window.
    fn park_squad(world: &mut World) {
        for i in 0..5 {
            world.spawn(EnemyBody {
                pos: Vec2::new(860.0 + i as f32 * 18.0, 20.0),
                vel: Vec2::ZERO,
                kind: crate::sim::state::EnemyKind::Sprig,
                age: 0.0,
            });
        }
    }

    /// The sweep is the redesign's dodge rule: it hugs the wall it spawned on
    /// and is taller than a jump, so the only out is standing somewhere else.
    #[test]
    fn a_sweep_hurts_the_wall_it_hugs_and_a_flip_survives() {
        let mut world = test_world();
        for entity in entity_ids::<EnemyBody>(&mut world) {
            despawn(&mut world, entity);
        }
        // An empty room starts a transition, which pauses the sweep system,
        // and a partial room gets backfilled. Park the full quota far away:
        // too far to reach either player spot inside the assertion window.
        park_squad(&mut world);
        place_player(&mut world, Vec2::new(400.0, 40.0));
        // dir -1 enters at the low-x end and travels +x, so it crosses the
        // player's spot; the entry convention matches sweep_system's spawn.
        world.spawn(Sweep {
            pos: Vec2::new(80.0, 0.0),
            wall: GravityDir::Down,
            dir: -1.0,
            warn: 0.0,
        });
        let before = world.resource::<RunState>().hp;
        for _ in 0..70 {
            run_arena(&mut world, 1.0 / 60.0, idle());
        }
        assert!(
            world.resource::<RunState>().hp < before,
            "the striker must bite a player standing on its wall"
        );

        // Same striker, same wall, but the player lives on the left wall: the
        // sweep passes underneath and misses.
        let mut world = test_world();
        for entity in entity_ids::<EnemyBody>(&mut world) {
            despawn(&mut world, entity);
        }
        park_squad(&mut world);
        // Room 0's spike bands sit on the left and right walls, so the safe
        // dodge wall to test is the ceiling.
        world.resource_mut::<Gravity>().dir = GravityDir::Up;
        place_player(&mut world, Vec2::new(600.0, 500.0));
        world.spawn(Sweep {
            pos: Vec2::new(80.0, 0.0),
            wall: GravityDir::Down,
            dir: -1.0,
            warn: 0.0,
        });
        let before = world.resource::<RunState>().hp;
        for _ in 0..70 {
            run_arena(&mut world, 1.0 / 60.0, idle());
        }
        assert_eq!(
            world.resource::<RunState>().hp,
            before,
            "living on another wall must be the dodge"
        );
    }

    #[test]
    fn gravity_bends_a_bolt_in_flight() {
        let mut world = test_world();
        place_player(&mut world, Vec2::new(120.0, 500.0));
        world.spawn(Shot {
            pos: Vec2::new(300.0, 300.0),
            vel: Vec2::new(300.0, 0.0),
            life: 5.0,
        });
        let straight = {
            let mut q = world.query::<&Shot>();
            q.iter(&world).next().expect("bolt").vel
        };
        for _ in 0..20 {
            run_arena(&mut world, 1.0 / 60.0, idle());
        }
        let bent = {
            let mut q = world.query::<&Shot>();
            q.iter(&world).next().expect("bolt").vel
        };
        assert!(
            bent.y < straight.y - 1.0,
            "the bolt should sag toward the floor: {straight} -> {bent}"
        );
    }

    #[test]
    fn clearing_a_room_banks_time_and_opens_a_harder_one() {
        let mut world = test_world();
        world.init_resource::<crate::sim::state::Transition>();
        let first = world.resource::<RunState>().room_enemies();
        for entity in entity_ids::<EnemyBody>(&mut world) {
            despawn(&mut world, entity);
        }
        let before = world.resource::<RunState>().run_time_left;
        run_arena(&mut world, 1.0 / 60.0, idle());
        assert!(
            world.resource::<crate::sim::state::Transition>().running(),
            "an empty room should trigger the wipe"
        );
        for _ in 0..80 {
            run_arena(&mut world, 1.0 / 60.0, idle());
            crate::sim::state::transition_system(&mut world);
        }
        let run = world.resource::<RunState>();
        assert_eq!(run.room, 1, "the run should have advanced a floor");
        assert!(
            run.run_time_left > before,
            "a clear should bank time: {} vs {before}",
            run.run_time_left
        );
        assert!(run.room_enemies() > first, "later rooms should be busier");
    }

    #[test]
    fn clearing_the_last_room_wins_the_run() {
        let mut world = test_world();
        world.init_resource::<crate::sim::state::Transition>();
        {
            let mut run = world.resource_mut::<RunState>();
            run.room = crate::sim::state::ROOMS - 1;
        }
        for entity in entity_ids::<EnemyBody>(&mut world) {
            despawn(&mut world, entity);
        }
        for _ in 0..80 {
            run_arena(&mut world, 1.0 / 60.0, idle());
            crate::sim::state::transition_system(&mut world);
        }
        assert!(world.resource::<RunState>().won, "the run should be won");
        assert_ne!(
            world.resource::<RunState>().phase,
            Phase::Playing,
            "a win ends the run"
        );
    }

    #[test]
    fn a_spike_band_costs_health() {
        let mut world = test_world();
        world.init_resource::<Hazards>();
        world.init_resource::<crate::sim::state::BossState>();
        world.resource_mut::<Intents>();
        for entity in entity_ids::<EnemyBody>(&mut world) {
            despawn(&mut world, entity);
        }
        let field = *world.resource::<crate::sim::state::Field>();
        world.resource_mut::<Hazards>().set_for(0, &field);
        let band = world.resource::<Hazards>().bands[0];
        place_player(&mut world, band.center);
        let hp = world.resource::<RunState>().hp;
        run_arena(&mut world, 0.05, idle());
        assert!(world.resource::<RunState>().hp < hp, "spikes should hurt");
    }

    #[test]
    fn the_centre_spawn_is_never_inside_a_spike() {
        let field = crate::sim::state::Field::new(960.0, 540.0);
        let centre = Vec2::new(field.width * 0.5, field.height * 0.5);
        for room in 0..8 {
            for band in crate::sim::state::hazards_for(room, &field) {
                assert!(
                    !band.hits(
                        centre,
                        crate::sim::state::PLAYER_R,
                        crate::sim::state::SPIKE_INSET
                    ),
                    "room {room} spawns the player inside a spike"
                );
            }
        }
    }

    #[test]
    fn each_room_arms_a_different_pair_of_walls() {
        let field = crate::sim::state::Field::new(960.0, 540.0);
        let mut seen = std::collections::HashSet::new();
        for room in 0..crate::sim::state::ROOMS {
            let bands = crate::sim::state::hazards_for(room, &field);
            assert_eq!(bands.len(), 2, "every room arms two walls");
            seen.insert((
                bands[0].center.x.to_bits(),
                bands[0].center.y.to_bits(),
                bands[1].center.x.to_bits(),
                bands[1].center.y.to_bits(),
            ));
        }
        assert!(
            seen.len() >= 3,
            "rooms should not all punish the same flip: {} distinct",
            seen.len()
        );
    }

    #[test]
    fn a_clean_run_lasts_about_three_minutes() {
        let budget = crate::sim::state::RUN_SECONDS
            + crate::sim::state::ROOM_BONUS * (crate::sim::state::ROOMS - 1) as f32;
        assert!(
            (150.0..=230.0).contains(&budget),
            "a full climb should sit near poki's three-minute loop, got {budget}s"
        );
        let opening = crate::sim::state::RUN_SECONDS;
        assert!(
            (90.0..=150.0).contains(&opening),
            "the opening budget must hold a session, not a single attempt, got {opening}s"
        );
    }

    #[test]
    fn clearing_a_floor_teases_the_next_one() {
        for room in 0..crate::sim::state::ROOMS - 1 {
            let name = crate::sim::state::floor_name(room + 1);
            assert!(!name.is_empty(), "floor {room} tease is blank");
            assert_ne!(
                name, "",
                "a blank tease tells the player nothing about what they are buying"
            );
        }
    }

    #[test]
    fn the_clock_warns_before_it_decides_the_run() {
        let mut world = test_world();
        world.init_resource::<crate::sim::state::Transition>();
        world.resource_mut::<RunState>().run_time_left = crate::sim::state::RUSH_AT + 5.0;
        let mut ui = crate::ui::SharedUi::default();
        crate::ui::sync_shared_ui(&mut world, &mut ui);
        assert!(!ui.rushing, "a comfortable clock must not read as a rush");

        world.resource_mut::<RunState>().run_time_left = crate::sim::state::RUSH_AT - 5.0;
        crate::ui::sync_shared_ui(&mut world, &mut ui);
        assert!(ui.rushing, "the last stretch should be flagged");
    }

    #[test]
    fn the_boss_reports_its_health_so_the_margin_is_visible() {
        let mut world = test_world();
        world.init_resource::<crate::sim::state::BossState>();
        crate::sim::state::spawn_boss(&mut world);
        let mut ui = crate::ui::SharedUi::default();
        crate::ui::sync_shared_ui(&mut world, &mut ui);
        let (hp, max) = ui
            .boss_hp
            .expect("an engaged boss should show a health bar");
        assert_eq!(max, crate::sim::state::BOSS_HP);
        assert_eq!(hp, crate::sim::state::BOSS_HP);

        for mut b in world
            .query::<&mut crate::sim::state::Boss>()
            .iter_mut(&mut world)
        {
            b.hp = 2;
        }
        crate::ui::sync_shared_ui(&mut world, &mut ui);
        assert_eq!(ui.boss_hp.expect("still engaged").0, 2);
    }

    #[test]
    fn a_phone_in_portrait_is_asked_to_rotate() {
        let ui = |x, y| SharedUi {
            viewport: Vec2::new(x, y),
            ..Default::default()
        };
        assert!(ui(390.0, 844.0).rotate_hint(), "phone portrait");
        assert!(
            !ui(820.0, 1180.0).rotate_hint(),
            "a tablet keeps a 0.85 ui scale, which is readable, so it plays portrait"
        );
        assert!(!ui(844.0, 390.0).rotate_hint(), "phone landscape");
        assert!(!ui(1280.0, 720.0).rotate_hint(), "desktop");
    }

    #[test]
    fn the_last_floor_is_a_boss_and_not_a_wave() {
        assert!(crate::sim::state::is_boss_room(
            crate::sim::state::ROOMS - 1
        ));
        assert!(!crate::sim::state::is_boss_room(0));
        let run = RunState {
            room: crate::sim::state::ROOMS - 1,
            ..Default::default()
        };
        assert_eq!(run.room_enemies(), 0, "no adds on the boss floor");
    }

    #[test]
    fn the_boss_takes_several_hits_and_only_then_loses() {
        let mut world = test_world();
        world.init_resource::<crate::sim::state::BossState>();
        for entity in entity_ids::<EnemyBody>(&mut world) {
            despawn(&mut world, entity);
        }
        crate::sim::state::spawn_boss(&mut world);
        place_player(&mut world, Vec2::new(480.0, 500.0));
        let slam = crate::sim::state::BOSS_SLAM;
        let hp_at = |world: &mut World| {
            let mut q = world.query::<&crate::sim::state::Boss>();
            q.iter(world).next().map(|b| b.hp)
        };
        let start = hp_at(&mut world).expect("boss");
        let mut fired = 0;
        while hp_at(&mut world).is_some_and(|hp| hp > 0) && fired < 60 {
            for mut b in world
                .query::<&mut crate::sim::state::Boss>()
                .iter_mut(&mut world)
            {
                b.slam_t = slam;
            }
            world.resource_mut::<RunState>().invuln = 99.0;
            run_arena(
                &mut world,
                1.0 / 60.0,
                InputState {
                    fire: true,
                    dir: Vec2::ZERO,
                    ..idle()
                },
            );
            fired += 1;
            let standing = hp_at(&mut world).is_some_and(|hp| hp > 0);
            assert!(
                !standing || !world.resource::<RunState>().won,
                "the run must not be won while the boss still stands"
            );
            for _ in 0..20 {
                world.resource_mut::<RunState>().invuln = 99.0;
                run_arena(&mut world, 1.0 / 60.0, idle());
            }
        }
        assert!(
            fired > 1,
            "the boss should take more than one hit: {start} hp, {fired} volleys"
        );
        assert!(world.resource::<RunState>().won, "killing it wins the run");
    }

    #[test]
    fn a_restarted_run_leaves_no_boss_behind() {
        let mut world = test_world();
        world.init_resource::<crate::sim::state::BossState>();
        crate::sim::state::spawn_boss(&mut world);
        assert!(
            world
                .query::<&crate::sim::state::Boss>()
                .iter(&world)
                .next()
                .is_some()
        );
        crate::sim::state::start_run(&mut world);
        assert!(
            world
                .query::<&crate::sim::state::Boss>()
                .iter(&world)
                .next()
                .is_none(),
            "a new run must not inherit the boss"
        );
    }

    #[test]
    fn the_roster_covers_every_kind_and_keeps_them_distinct() {
        let mut rng = SimRng::seeded(99);
        let mut seen = std::collections::HashSet::new();
        for _ in 0..400 {
            seen.insert(crate::sim::state::EnemyKind::pick(&mut rng));
        }
        assert_eq!(
            seen.len(),
            crate::sim::state::EnemyKind::ALL.len(),
            "every kind should turn up in a normal run"
        );
        for kind in crate::sim::state::EnemyKind::ALL {
            assert!(kind.speed_scale() > 0.0 && kind.speed_scale().is_finite());
            assert!(kind.radius() > 0.0);
            assert!(
                kind.rig().ends_with(".renb") || !kind.rig().is_empty(),
                "every kind needs its own rig"
            );
        }
    }

    #[test]
    fn a_faster_kind_closes_the_gap_sooner() {
        let closing = |kind| {
            let mut world = test_world();
            for entity in entity_ids::<EnemyBody>(&mut world) {
                despawn(&mut world, entity);
            }
            world.spawn(EnemyBody {
                pos: Vec2::new(800.0, 20.0),
                vel: Vec2::ZERO,
                kind,
                age: 0.0,
            });
            place_player(&mut world, Vec2::new(100.0, 20.0));
            for _ in 0..40 {
                run_arena(&mut world, 1.0 / 60.0, idle());
            }
            let enemy = {
                let mut q = world.query::<&EnemyBody>();
                q.iter(&world).next().expect("enemy").pos
            };
            800.0 - enemy.x
        };
        assert!(
            closing(crate::sim::state::EnemyKind::Dasher)
                > closing(crate::sim::state::EnemyKind::Toper) + 20.0,
            "a dasher should outrun a toper"
        );
    }

    #[test]
    fn a_wounded_room_is_topped_back_up_to_its_quota() {
        let mut world = test_world();
        for entity in entity_ids::<EnemyBody>(&mut world) {
            despawn(&mut world, entity);
        }
        for _ in 0..2 {
            world.spawn(EnemyBody {
                pos: Vec2::new(200.0, 540.0 - crate::sim::state::ENEMY_R),
                vel: Vec2::ZERO,
                kind: crate::sim::state::EnemyKind::Grunt,
                age: 0.0,
            });
        }
        run_arena(&mut world, 0.5, idle());
        assert_eq!(
            entity_ids::<EnemyBody>(&mut world).len(),
            world.resource::<RunState>().room_enemies(),
            "a room that still has enemies should refill to its quota"
        );
        assert_eq!(
            world.resource::<RunState>().room,
            0,
            "a room is only cleared when it is empty"
        );
    }
}
