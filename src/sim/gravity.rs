use bevy_ecs::prelude::*;
use glam::Vec2;

#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct Gravity {
    pub dir: GravityDir,
    pub cooldown: f32,
}

impl Gravity {
    pub fn ready(&self) -> bool {
        self.cooldown <= 0.0
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Hash)]
pub enum GravityDir {
    #[default]
    Down,
    Left,
    Up,
    Right,
}

impl GravityDir {
    pub const ALL: [Self; 4] = [Self::Down, Self::Left, Self::Up, Self::Right];

    pub const fn unit(self) -> Vec2 {
        match self {
            Self::Down => Vec2::new(0.0, -1.0),
            Self::Left => Vec2::new(-1.0, 0.0),
            Self::Up => Vec2::new(0.0, 1.0),
            Self::Right => Vec2::new(1.0, 0.0),
        }
    }

    pub const fn floor_normal(self) -> Vec2 {
        let u = self.unit();
        Vec2::new(-u.x, -u.y)
    }

    pub const fn floor_tangent(self) -> Vec2 {
        let n = self.floor_normal();
        Vec2::new(-n.y, n.x)
    }

    pub const fn rotated_cw(self) -> Self {
        match self {
            Self::Down => Self::Left,
            Self::Left => Self::Up,
            Self::Up => Self::Right,
            Self::Right => Self::Down,
        }
    }

    pub const fn rotated_ccw(self) -> Self {
        match self {
            Self::Down => Self::Right,
            Self::Right => Self::Up,
            Self::Up => Self::Left,
            Self::Left => Self::Down,
        }
    }

    pub const fn opposite(self) -> Self {
        self.rotated_cw().rotated_cw()
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Down => "DOWN",
            Self::Left => "LEFT",
            Self::Up => "UP",
            Self::Right => "RIGHT",
        }
    }

    pub const fn glyph(self) -> &'static str {
        match self {
            Self::Down => "v",
            Self::Left => "<",
            Self::Up => "^",
            Self::Right => ">",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tangent_is_perpendicular_to_gravity() {
        for dir in GravityDir::ALL {
            assert!(dir.unit().dot(dir.floor_tangent()).abs() < f32::EPSILON);
        }
    }

    #[test]
    fn floor_normal_opposes_gravity() {
        for dir in GravityDir::ALL {
            let sum = dir.unit() + dir.floor_normal();
            assert!(sum.length() < f32::EPSILON);
        }
    }

    #[test]
    fn four_clockwise_turns_restore_direction() {
        for dir in GravityDir::ALL {
            let turned = (0..4).fold(dir, |d, _| d.rotated_cw());
            assert_eq!(turned, dir);
        }
    }

    #[test]
    fn counterclockwise_is_the_inverse_of_clockwise() {
        for dir in GravityDir::ALL {
            assert_eq!(dir.rotated_cw().rotated_ccw(), dir);
            assert_eq!(dir.rotated_ccw().rotated_cw(), dir);
        }
    }

    #[test]
    fn opposite_is_involutory_and_distinct() {
        for dir in GravityDir::ALL {
            assert_eq!(dir.opposite().opposite(), dir);
            assert_ne!(dir.opposite(), dir);
        }
    }
}
