use crate::style::{self, Actor};

/// The arena enemy. Canvas 44 keeps the on-screen footprint identical to the
/// SVG import it replaces.
pub fn grunt() -> Actor {
    let mut a = Actor::new("grunt", 44, 44);
    a.shadow(22.0, 35.5, 26.0, 6.5);
    a.ellipse("body", 22.0, 21.0, 34.0, style::hex(style::BODY_TAN));
    a.ellipse("highlight", 16.0, 14.5, 16.0, style::hex(style::TAN_LIT));
    a.ring("outline", 22.0, 21.0, 34.0, 3.0, style::hex(style::INK));
    a.eye(
        "eye_l",
        17.0,
        20.0,
        7.6,
        style::hex(style::RED),
        (-0.3, 0.3),
    );
    a.eye(
        "eye_r",
        27.0,
        20.0,
        7.6,
        style::hex(style::RED),
        (-0.1, 0.3),
    );
    a.pill("mouth", 22.0, 28.6, 9.0, 3.6, style::hex(style::INK));
    a
}

/// The player. Eye centres here are the contract the pupil overlay matches:
/// change one and the other has to change with it.
pub const PUPIL_L: (f64, f64) = (23.0, 28.0);
pub const PUPIL_R: (f64, f64) = (39.0, 28.0);
pub const PUPIL_D: f64 = 14.0;

pub fn blob() -> Actor {
    let mut a = Actor::new("blob", 62, 62);
    a.shadow(31.0, 53.5, 40.0, 9.0);
    a.ellipse("body", 31.0, 31.0, 54.0, style::hex(style::SKY));
    a.ellipse("highlight", 20.0, 17.0, 13.0, style::hex(style::SKY_LIT));
    a.ring("outline", 31.0, 31.0, 54.0, 4.0, style::hex(style::INK));
    a.ellipse(
        "eye_l",
        PUPIL_L.0,
        PUPIL_L.1,
        PUPIL_D,
        style::hex(style::CREAM),
    );
    a.ellipse(
        "eye_r",
        PUPIL_R.0,
        PUPIL_R.1,
        PUPIL_D,
        style::hex(style::CREAM),
    );
    style::smile(
        &mut a,
        "mouth",
        31.0,
        43.0,
        18.0,
        8.0,
        style::hex(style::PINK),
        style::hex(style::SKY),
    );
    a
}

/// The projectile: a bolt that carries the current pull, so flipping gravity
/// mid-flight bends its path. That coupling is the reason the weapon exists
/// instead of a plain gun.
pub fn bolt() -> Actor {
    let mut a = Actor::new("bolt", 26, 26);
    a.ellipse("body", 13.0, 13.0, 17.0, style::hex(style::GOLD));
    a.ellipse("highlight", 9.6, 9.6, 6.4, style::hex("#FFE79A"));
    a.ring("outline", 13.0, 13.0, 17.0, 3.2, style::hex(style::INK));
    a
}

/// Drawn separately over the player so the sim can slide it with the look
/// vector; it must stay aligned to the eye centres above.
pub fn blob_pupils() -> Actor {
    let mut a = Actor::new("blob_pupils", 62, 62);
    for (name, at) in [("pupil_l", PUPIL_L), ("pupil_r", PUPIL_R)] {
        a.ellipse(name, at.0, at.1, PUPIL_D * 0.56, style::hex(style::INK));
    }
    a.ellipse(
        "spark_l",
        PUPIL_L.0 - 2.2,
        PUPIL_L.1 - 2.6,
        3.0,
        style::hex("#FFFFFF"),
    );
    a.ellipse(
        "spark_r",
        PUPIL_R.0 - 2.2,
        PUPIL_R.1 - 2.6,
        2.6,
        style::hex("#FFFFFF"),
    );
    a
}

pub fn all() -> Vec<(&'static str, Actor)> {
    vec![
        ("grunt", grunt()),
        ("blob", blob()),
        ("blob_pupils", blob_pupils()),
        ("bolt", bolt()),
    ]
}
