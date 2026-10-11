pub mod gravity;
pub mod platform;
pub mod rng;
pub mod save;
pub mod state;

use bevy_ecs::prelude::*;
use glam::Vec2;

use crate::sim::gravity::{Gravity, GravityDir};
use crate::sim::rng::Rng;
use crate::sim::state::{
    BURST_LIFE, CORE_R, CORE_SPAWN_LIFE, CRUSH_SPEED, Core, ENEMY_FRICTION, ENEMY_R, ENEMY_SPEED,
    EnemyBody, FlipLatch, GRAVITY_ACCEL, HURT_INVULN, InputState, JUMP_SPEED, LOOK_LERP,
    PLAYER_ACCEL, PLAYER_FRICTION, PLAYER_R, PendingFlip, PlayerBody, Pops, RunState, SfxCue,
    end_run, player_entity, queue_sfx,
};

pub fn build_schedule() -> Schedule {
    let mut s = Schedule::default();
    s.add_systems(
        (
            flip_system,
            player_system,
            enemy_system,
            gravity_system,
            integrate_system,
            walls_system,
            cores_system,
            pops_system,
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
    let keyed = input.consume_flips();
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
    let axis = input.dir.dot(tangent);
    let Some(entity) = player_entity(world) else {
        return;
    };
    let mut entity_mut = world.entity_mut(entity);
    let Some(mut player) = entity_mut.get_mut::<PlayerBody>() else {
        return;
    };
    player.vel += tangent * (axis * PLAYER_ACCEL * dt);
    if jump && player.grounded {
        let along_gravity = player.vel.dot(gravity.unit());
        player.vel -= gravity.unit() * along_gravity;
        player.vel += gravity.floor_normal() * JUMP_SPEED;
        player.grounded = false;
    }
    player.vel = damp_tangential(player.vel, gravity.unit(), PLAYER_FRICTION, dt);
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
        enemy.vel += tangent * (along * ENEMY_SPEED * 6.0 * dt);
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
        }
    }
    for mut enemy in world.query::<&mut EnemyBody>().iter_mut(world) {
        let step = enemy.vel * dt;
        enemy.pos += step;
    }
    for mut core in world.query::<&mut Core>().iter_mut(world) {
        core.age += dt;
    }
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
            player.grounded = delta.dot(pull) > 0.0;
        }
    }

    let mut crushed = Vec::new();
    for mut enemy in world.query::<&mut EnemyBody>().iter_mut(world) {
        let before = enemy.pos;
        enemy.pos = field.clamp_inside(enemy.pos, ENEMY_R);
        let delta = enemy.pos - before;
        if delta.length() <= f32::EPSILON {
            continue;
        }
        let impact = enemy.vel.dot(pull);
        enemy.vel -= pull * impact;
        if impact > CRUSH_SPEED {
            crushed.push(enemy.pos);
        }
    }
    let survivors = entity_ids::<EnemyBody>(world);
    let doomed: Vec<Entity> = survivors
        .into_iter()
        .filter(|entity| {
            world
                .get::<EnemyBody>(*entity)
                .is_some_and(|e| crushed.iter().any(|at| e.pos.distance(*at) < 0.5))
        })
        .collect();
    for entity in doomed {
        despawn(world, entity);
    }
    if !crushed.is_empty() {
        let count = crushed.len() as i32;
        for at in &crushed {
            world.spawn(Core { pos: *at, age: 0.0 });
            world.resource_mut::<Pops>().bursts.push((*at, BURST_LIFE));
        }
        {
            let mut run = world.resource_mut::<RunState>();
            run.score += 100 * count;
            run.slains += count as usize as i32;
        }
        queue_sfx(world, SfxCue::Crush);
    }

    touch_damage(world);
}

fn touch_damage(world: &mut World) {
    let Some(entity) = player_entity(world) else {
        return;
    };
    let player_pos = world.get::<PlayerBody>(entity).map(|p| p.pos);
    let Some(player_pos) = player_pos else {
        return;
    };
    let touching = world
        .query_filtered::<Entity, With<EnemyBody>>()
        .iter(world)
        .any(|e| {
            world
                .get::<EnemyBody>(e)
                .is_some_and(|e| e.pos.distance(player_pos) <= PLAYER_R + ENEMY_R)
        });
    if !touching {
        return;
    }
    let hurt = {
        let mut run = world.resource_mut::<RunState>();
        if run.invuln > 0.0 {
            return;
        }
        run.invuln = HURT_INVULN;
        run.score = (run.score - 50).max(0);
        run.hp -= 1;
        run.hp
    };
    queue_sfx(world, SfxCue::Hurt);
    if hurt <= 0 {
        queue_sfx(world, SfxCue::Death);
        end_run(world);
    } else if let Some(entity) = player_entity(world)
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
            world
                .resource_mut::<Pops>()
                .list
                .push((core.pos, CORE_SPAWN_LIFE));
            world.resource_mut::<RunState>().score += 25;
            queue_sfx(world, SfxCue::Pickup);
        }
        despawn(world, entity);
    }
    let stale: Vec<Entity> = world
        .query::<(Entity, &Core)>()
        .iter(world)
        .filter(|(_, core)| core.age > 30.0)
        .map(|(entity, _)| entity)
        .collect();
    for entity in stale {
        despawn(world, entity);
    }
}

fn pops_system(world: &mut World) {
    let dt = world.resource::<repame_sim::SimTime>().delta_secs;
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

fn keep_enemy_count(world: &mut World) {
    if !world.resource::<RunState>().playing() {
        return;
    }
    let missing =
        crate::sim::state::ENEMY_COUNT.saturating_sub(entity_ids::<EnemyBody>(world).len());
    if missing == 0 {
        return;
    }
    let mut rng = Rng::new(0x5EED_9999 ^ world.resource::<RunState>().score as u64);
    let field = *world.resource::<crate::sim::state::Field>();
    for _ in 0..missing {
        let spot = free_enemy_spot(&mut rng, world, field.width, field.height);
        world.spawn(EnemyBody {
            pos: spot,
            vel: Vec2::ZERO,
        });
    }
}

fn free_enemy_spot(rng: &mut Rng, world: &mut World, fw: f32, fh: f32) -> Vec2 {
    let margin = crate::sim::state::ENEMY_SPAWN_MARGIN;
    let taken: Vec<Vec2> = entity_ids::<EnemyBody>(world)
        .into_iter()
        .filter_map(|e| world.get::<EnemyBody>(e).map(|e| e.pos))
        .collect();
    let anchor = player_pos(world).unwrap_or(Vec2::new(fw * 0.5, fh * 0.5));
    for _ in 0..32 {
        let candidate = Vec2::new(
            rng.range(margin, fw - margin),
            rng.range(margin, fh - margin),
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
    fn the_wave_is_topped_back_up_to_full_strength() {
        let mut world = test_world();
        for entity in entity_ids::<EnemyBody>(&mut world) {
            despawn(&mut world, entity);
        }
        assert!(entity_ids::<EnemyBody>(&mut world).is_empty());
        run_arena(&mut world, 0.5, idle());
        assert_eq!(
            entity_ids::<EnemyBody>(&mut world).len(),
            crate::sim::state::ENEMY_COUNT,
            "the arena should restock itself"
        );
    }
}
