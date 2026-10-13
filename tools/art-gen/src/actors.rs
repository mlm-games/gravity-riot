use crate::style::{self, Actor};

/// Every arena enemy shares one construction so the series reads as a family,
/// and differs by hue, mass and one accessory. At the size an enemy occupies
/// on screen, hue and mass are what actually separate them, so those vary.
fn enemy(name: &str, body: &str, lit: &str, iris: &str, d: f64, weight: f64, crest: bool) -> Actor {
    let mut a = Actor::new(name, 44, 44);
    a.shadow(22.0, 34.5 + d * 0.05, 24.0, 6.0);
    a.ellipse("body", 22.0, 21.0, d, style::hex(body));
    a.ellipse("highlight", 16.0, 14.5, d * 0.47, style::hex(lit));
    if crest {
        a.pill(
            "crest",
            22.0,
            21.0 - d * 0.5,
            d * 0.34,
            d * 0.22,
            style::hex(lit),
        );
    }
    a.ring("outline", 22.0, 21.0, d, weight, style::hex(style::INK));
    let eye = d * 0.22;
    a.eye(
        "eye_l",
        22.0 - d * 0.15,
        20.2,
        eye,
        style::hex(iris),
        (-0.3, 0.3),
    );
    a.eye(
        "eye_r",
        22.0 + d * 0.15,
        20.2,
        eye,
        style::hex(iris),
        (-0.1, 0.3),
    );
    a.pill(
        "mouth",
        22.0,
        28.4,
        d * 0.27,
        d * 0.11,
        style::hex(style::INK),
    );
    a
}

/// The baseline chaser.
pub fn grunt() -> Actor {
    enemy(
        "grunt",
        style::BODY_TAN,
        style::TAN_LIT,
        style::RED,
        34.0,
        3.0,
        false,
    )
}

/// Slow and heavy: the one that survives a flip you did not aim well.
pub fn brute() -> Actor {
    enemy(
        "brute",
        style::CORAL,
        style::CORAL_LIT,
        style::CREAM,
        36.0,
        3.6,
        true,
    )
}

/// Quick and thin, so a swarm reads as mixed rather than uniform.
pub fn dasher() -> Actor {
    enemy(
        "dasher",
        style::CYAN,
        style::CYAN_LIT,
        style::INK,
        28.0,
        2.6,
        false,
    )
}

/// The bruiser you cannot outrun; you have to crush it.
pub fn toper() -> Actor {
    enemy(
        "toper",
        style::GOLD,
        style::GOLD,
        style::INK,
        38.0,
        4.0,
        true,
    )
}

/// Roams, so the floor is never a single colour.
pub fn sprig() -> Actor {
    enemy(
        "sprig",
        style::GREEN,
        style::GREEN_LIT,
        style::INK,
        30.0,
        2.8,
        false,
    )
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

/// The floor boss. Much larger canvas than anything else in the game so the
/// scale difference survives being drawn at the same on-screen size.
pub fn warden() -> Actor {
    let mut a = Actor::new("warden", 96, 96);
    a.shadow(48.0, 86.0, 62.0, 12.0);
    a.ellipse("body", 48.0, 56.0, 76.0, style::hex("#A87CFF"));
    a.ellipse("highlight", 34.0, 40.0, 32.0, style::hex("#D6C6FF"));
    a.ring("outline", 48.0, 56.0, 76.0, 5.5, style::hex(style::INK));
    for (i, x) in [33.0f64, 48.0, 63.0].into_iter().enumerate() {
        a.pill(
            &format!("crown_{i}"),
            x,
            16.0,
            12.0,
            22.0,
            style::hex("#C9B6FF"),
        );
    }
    a.pill("crown_band", 48.0, 27.0, 48.0, 9.0, style::hex("#8A6BFF"));
    a.eye("eye_l", 34.0, 54.0, 17.0, style::hex("#FFF3D0"), (0.0, 0.4));
    a.eye("eye_r", 62.0, 54.0, 17.0, style::hex("#FFF3D0"), (0.0, 0.4));
    style::smile(
        &mut a,
        "mouth",
        48.0,
        72.0,
        30.0,
        11.0,
        style::hex(style::INK),
        style::hex("#A87CFF"),
    );
    a
}

/// One spike tile. Tiled along a wall by the game, so a band of any length
/// costs a single rig.
pub fn spike() -> Actor {
    let mut a = Actor::new("spike", 30, 30);
    a.ellipse_xy("plate", 15.0, 26.0, 30.0, 8.0, style::hex(style::INK));
    a.filled_path(
        "tooth",
        style::triangle(15.0, 2.0, 12.5, 26.0),
        style::hex("#C9D8EE"),
    );
    a.filled_path(
        "shade",
        style::triangle(19.5, 10.0, 6.0, 26.0),
        style::hex("#9FB4D2"),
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
        ("brute", brute()),
        ("dasher", dasher()),
        ("toper", toper()),
        ("sprig", sprig()),
        ("blob", blob()),
        ("blob_pupils", blob_pupils()),
        ("bolt", bolt()),
        ("spike", spike()),
        ("warden", warden()),
    ]
}
