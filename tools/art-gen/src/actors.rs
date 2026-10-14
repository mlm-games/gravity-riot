use crate::style::{self, Actor};

/// How each enemy breaks its own silhouette. Hue and mass alone are not enough:
/// five enemies that differ only in colour read as one enemy recoloured, which
/// is the `duplicate subjects` failure. Accessories are drawn after the ink
/// ring so they actually read.
#[derive(Clone, Copy)]
enum Mark {
    Ears,
    Crest,
    Fin,
    Horns,
    Leaf,
}

impl Mark {
    /// Accessories straddle the body edge but must stay inside the canvas, so
    /// every placement is clamped to the 44x44 artboard rather than derived
    /// from the body diameter, which would push them off the top.
    fn place(self, a: &mut Actor, d: f64, tint: &str) {
        let c = 22.0;
        let clamp_x = |x: f64, w: f64| x.clamp(w * 0.5 + 1.0, c * 2.0 - w * 0.5 - 1.0);
        let clamp_y = |y: f64, h: f64| y.clamp(h * 0.5 + 1.0, c * 2.0 - h * 0.5 - 1.0);
        let tint = style::hex(tint);
        let (w, h) = (d * 0.15, d * 0.30);
        match self {
            Self::Ears => {
                a.pill(
                    "ear_l",
                    clamp_x(c - d * 0.30, w),
                    clamp_y(7.0, h),
                    w,
                    h,
                    tint,
                );
                a.pill(
                    "ear_r",
                    clamp_x(c + d * 0.30, w),
                    clamp_y(7.0, h),
                    w,
                    h,
                    tint,
                );
            }
            Self::Crest => {
                let (w, h) = (d * 0.40, d * 0.24);
                a.pill("crest", clamp_x(c, w), clamp_y(7.0, h), w, h, tint);
            }
            Self::Fin => {
                let (w, h) = (d * 0.30, d * 0.14);
                a.pill(
                    "fin",
                    clamp_x(c + d * 0.42, w),
                    clamp_y(20.0, h),
                    w,
                    h,
                    tint,
                );
            }
            Self::Horns => {
                let (w, h) = (d * 0.13, d * 0.34);
                a.pill(
                    "horn_l",
                    clamp_x(c - d * 0.34, w),
                    clamp_y(9.0, h),
                    w,
                    h,
                    tint,
                );
                a.pill(
                    "horn_r",
                    clamp_x(c + d * 0.34, w),
                    clamp_y(9.0, h),
                    w,
                    h,
                    tint,
                );
            }
            Self::Leaf => {
                let (w, h) = (d * 0.22, d * 0.36);
                a.pill("leaf", clamp_x(c, w), clamp_y(9.0, h), w, h, tint);
            }
        }
    }
}

/// Every arena enemy shares one construction so the series reads as a family,
/// and differs by mass, mark and ink weight derived from canvas size.
fn enemy(name: &str, body: &str, lit: &str, iris: &str, d: f64, mark: Mark) -> Actor {
    let mut a = Actor::new(name, 44, 44);
    let ink = style::ink_weight(44.0);
    a.shadow(22.0, 34.5 + d * 0.05, 24.0, 6.0);
    a.ellipse("body", 22.0, 21.0, d, style::hex(body));
    a.ellipse("highlight", 16.0, 14.5, d * 0.47, style::hex(lit));
    a.ring("outline", 22.0, 21.0, d, ink, style::hex(style::INK));
    mark.place(&mut a, d, lit);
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
        31.0,
        Mark::Ears,
    )
}

/// Slow and heavy: the one that survives a flip you did not aim well.
pub fn brute() -> Actor {
    enemy(
        "brute",
        style::CORAL,
        style::CORAL_LIT,
        style::CREAM,
        33.0,
        Mark::Crest,
    )
}

/// Quick and thin, with a leading fin, so a swarm reads as mixed.
pub fn dasher() -> Actor {
    enemy(
        "dasher",
        style::CYAN,
        style::CYAN_LIT,
        style::INK,
        26.0,
        Mark::Fin,
    )
}

/// The bruiser you cannot outrun; you have to crush it.
pub fn toper() -> Actor {
    enemy(
        "toper",
        style::GOLD,
        style::GOLD,
        style::INK,
        35.0,
        Mark::Horns,
    )
}

/// Roams, so the floor is never a single colour.
pub fn sprig() -> Actor {
    enemy(
        "sprig",
        style::GREEN,
        style::GREEN_LIT,
        style::INK,
        28.0,
        Mark::Leaf,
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
    a.ring(
        "outline",
        31.0,
        31.0,
        54.0,
        style::ink_weight(62.0),
        style::hex(style::INK),
    );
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
    a.ellipse("body", 48.0, 56.0, 76.0, style::hex(style::VIOLET));
    a.ellipse("highlight", 34.0, 40.0, 32.0, style::hex(style::VIOLET_LIT));
    a.ring(
        "outline",
        48.0,
        56.0,
        76.0,
        style::ink_weight(96.0),
        style::hex(style::INK),
    );
    for (i, x) in [33.0f64, 48.0, 63.0].into_iter().enumerate() {
        a.pill(
            &format!("crown_{i}"),
            x,
            16.0,
            12.0,
            22.0,
            style::hex(style::VIOLET_LIT),
        );
    }
    a.pill(
        "crown_band",
        48.0,
        27.0,
        48.0,
        9.0,
        style::hex(style::VIOLET_DEEP),
    );
    a.eye(
        "eye_l",
        34.0,
        54.0,
        17.0,
        style::hex(style::SPARK_CREAM),
        (0.0, 0.4),
    );
    a.eye(
        "eye_r",
        62.0,
        54.0,
        17.0,
        style::hex(style::SPARK_CREAM),
        (0.0, 0.4),
    );
    style::smile(
        &mut a,
        "mouth",
        48.0,
        72.0,
        30.0,
        11.0,
        style::hex(style::INK),
        style::hex(style::VIOLET),
    );
    a
}

/// One spike tile. Tiled along a wall by the game, so a band of any length
/// costs a single rig.
pub fn spike() -> Actor {
    let mut a = Actor::new("spike", 30, 30);
    a.ellipse_xy("plate", 15.0, 26.0, 30.0, 8.0, style::hex(style::INK));
    a.ring_xy(
        "plate_ink",
        15.0,
        26.0,
        25.0,
        5.0,
        style::ink_weight(30.0),
        style::hex(style::VIOLET_DEEP),
    );
    a.filled_path(
        "tooth",
        style::triangle(15.0, 2.0, 12.5, 26.0),
        style::hex(style::STEEL),
    );
    a.filled_path(
        "shade",
        style::triangle(19.5, 10.0, 6.0, 26.0),
        style::hex(style::STEEL_DEEP),
    );
    a
}

/// The projectile: a bolt that carries the current pull, so flipping gravity
/// mid-flight bends its path. That coupling is the reason the weapon exists
/// instead of a plain gun.
pub fn bolt() -> Actor {
    let mut a = Actor::new("bolt", 26, 26);
    a.ellipse("body", 13.0, 13.0, 17.0, style::hex(style::GOLD));
    a.ellipse("highlight", 9.6, 9.6, 6.4, style::hex(style::GOLD_LIT));
    a.ring(
        "outline",
        13.0,
        13.0,
        17.0,
        style::ink_weight(26.0),
        style::hex(style::INK),
    );
    a
}

/// Drawn separately over the player so the sim can slide it with the look
/// vector; it must stay aligned to the eye centres above.
pub fn blob_pupils() -> Actor {
    let mut a = Actor::overlay("blob_pupils", 62, 62);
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
