use renamite_animation::Animated;
use renamite_geometry::{Anchor, VectorPath};
use renamite_model::{
    Color, Document, FillRule, Node, NodeKind, Parent, ShapeKind, StrokeCap, StrokeJoin, StyleKind,
};

pub const INK: &str = "#1E2A4A";
pub const CREAM: &str = "#FFF8EA";
pub const BODY_TAN: &str = "#EDE3D1";
pub const TAN_LIT: &str = "#FBF6EC";
pub const RED: &str = "#E0523D";
pub const SKY: &str = "#45C7F5";
pub const SKY_LIT: &str = "#8FDCFB";
pub const SKY_DEEP: &str = "#2F9CCB";
pub const GOLD_DEEP: &str = "#E39A16";
pub const PINK: &str = "#FF9EB1";
pub const SHADOW_ALPHA: f64 = 0.13;
pub const GOLD_LIT: &str = "#FFE79A";
pub const VIOLET: &str = "#A87CFF";
pub const VIOLET_LIT: &str = "#D6C6FF";
pub const VIOLET_DEEP: &str = "#8A6BFF";
pub const SPARK_CREAM: &str = "#FFF3D0";
pub const STEEL: &str = "#C9D8EE";
pub const STEEL_DEEP: &str = "#9FB4D2";

/// Flat vector caps a single asset at a handful of colours; more than this in
/// one rig means gradient-style blending crept in.
pub const MAX_COLOURS_PER_RIG: usize = 8;

/// The one ink weight, derived from canvas size instead of chosen per actor.
/// Deriving it is what stops outline weight drifting between actors, which is
/// the loudest consistency tell in a flat set.
pub fn ink_weight(canvas: f64) -> f64 {
    ((canvas * 0.068) * 10.0).round() / 10.0
}

pub fn hex_string(rgb: [u8; 3]) -> String {
    format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2])
}
pub const GOLD: &str = "#FFC93C";
pub const CORAL: &str = "#F4716A";
pub const CORAL_LIT: &str = "#F98A84";
pub const GREEN: &str = "#7BD88F";
pub const GREEN_LIT: &str = "#A9E8B6";
pub const CYAN: &str = "#46C8F5";
pub const CYAN_LIT: &str = "#8FDFFB";

/// A filled smile, built from two ellipses: the mouth, then a body-coloured
/// lid over its upper half. Bezier tangents on an open arc render as a cusp
/// once the exporter normalises them, and a flat slot does not read as an
/// expression, so the lens is composed from primitives instead.
pub fn smile(a: &mut Actor, name: &str, cx: f64, cy: f64, w: f64, h: f64, fill: Color, lid: Color) {
    a.ellipse_xy(name, cx, cy + h * 0.22, w, h, fill);
    a.ellipse_xy(
        &format!("{name}_lid"),
        cx,
        cy - h * 0.62,
        w * 0.98,
        h * 1.05,
        lid,
    );
}

/// An isoceles triangle path: spikes are the one shape the game genuinely
/// needs, and a rect cannot make one.
pub fn triangle(cx: f64, tip_y: f64, half_w: f64, base_y: f64) -> VectorPath {
    let top = glam::DVec2::new(cx, tip_y);
    let left = glam::DVec2::new(cx - half_w, base_y);
    let right = glam::DVec2::new(cx + half_w, base_y);
    VectorPath {
        anchors: vec![
            Anchor::corner(top),
            Anchor::corner(left),
            Anchor::corner(right),
        ],
        closed: true,
    }
}

/// An n-point star, or one shard when called through a single wedge. All
/// anchors are corners: a flat star with soft curves stops reading as an
/// impact at the sizes props are drawn.
pub fn star(cx: f64, cy: f64, outer: f64, inner: f64, points: usize, rotate: f64) -> VectorPath {
    let step = std::f64::consts::TAU / (2 * points) as f64;
    let mut anchors = Vec::with_capacity(2 * points);
    for i in 0..(2 * points) {
        let r = if i % 2 == 0 { outer } else { inner };
        let angle = rotate + step * i as f64;
        anchors.push(Anchor::corner(glam::DVec2::new(
            cx + r * angle.cos(),
            cy + r * angle.sin(),
        )));
    }
    VectorPath {
        anchors,
        closed: true,
    }
}

pub fn hex(value: &str) -> Color {
    let h = value.trim_start_matches('#');
    let part = |i: usize| {
        u8::from_str_radix(&h[i..i + 2], 16).expect("hex colour must be two digits") as f64 / 255.0
    };
    Color::rgba(part(0), part(2), part(4), 1.0)
}

pub fn rgb(colour: Color) -> [f64; 3] {
    [colour.r, colour.g, colour.b]
}

pub fn rgba(value: &str, alpha: f64) -> Color {
    let mut c = hex(value);
    c.a = alpha;
    c
}

fn v2(x: f64, y: f64) -> Animated<glam::DVec2> {
    Animated::new(glam::DVec2::new(x, y))
}

fn num(x: f64) -> Animated<f64> {
    Animated::new(x)
}

/// A rig being drawn back to front. The house style depends on this order:
/// a highlight may bleed past the body edge only because the ink outline is
/// re-stroked after it, so every actor is built through this order.
pub struct Actor {
    pub doc: Document,
    /// Overlays are drawn on top of another rig and carry no ink of their own.
    pub is_overlay: bool,
}

impl Actor {
    pub fn new(name: &str, width: u32, height: u32) -> Self {
        let mut doc = Document::empty();
        if let Some(composition) = doc.main_composition_mut() {
            composition.name = name.to_string();
            composition.size = (width, height);
        }
        Self {
            doc,
            is_overlay: false,
        }
    }

    pub fn overlay(name: &str, width: u32, height: u32) -> Self {
        let mut actor = Self::new(name, width, height);
        actor.is_overlay = true;
        actor
    }

    /// Index 0 is the top of the z-order stack, so a later shape covers an
    /// earlier one. Authoring back to front therefore means each new node is
    /// pushed onto the front.
    fn push(&mut self, node: Node) -> renamite_model::NodeId {
        let id = self.doc.create_node(node);
        let comp = self.doc.main;
        self.doc
            .attach(id, Parent::Comp(comp), 0)
            .expect("composition accepts a new child");
        id
    }

    fn unparented(&mut self, node: Node) -> renamite_model::NodeId {
        self.doc.create_node(node)
    }

    pub fn ellipse(&mut self, name: &str, cx: f64, cy: f64, d: f64, fill: Color) {
        let id = self.push(Node::new(
            name,
            NodeKind::Shape(ShapeKind::Ellipse {
                pos: v2(cx, cy),
                size: v2(d, d),
            }),
        ));
        self.fill(id, fill);
    }

    pub fn ellipse_xy(&mut self, name: &str, cx: f64, cy: f64, w: f64, h: f64, fill: Color) {
        let id = self.push(Node::new(
            name,
            NodeKind::Shape(ShapeKind::Ellipse {
                pos: v2(cx, cy),
                size: v2(w, h),
            }),
        ));
        self.fill(id, fill);
    }

    pub fn pill(&mut self, name: &str, cx: f64, cy: f64, w: f64, h: f64, fill: Color) {
        let id = self.push(Node::new(
            name,
            NodeKind::Shape(ShapeKind::Rect {
                pos: v2(cx, cy),
                size: v2(w, h),
                rounded: num(h * 0.5),
            }),
        ));
        self.fill(id, fill);
    }

    /// Stroke-only ellipse drawn on top of a filled one: this is the ink ring.
    pub fn ring(&mut self, name: &str, cx: f64, cy: f64, d: f64, width: f64, ink: Color) {
        let id = self.push(Node::new(
            name,
            NodeKind::Shape(ShapeKind::Ellipse {
                pos: v2(cx, cy),
                size: v2(d, d),
            }),
        ));
        self.stroke(id, width, ink);
    }

    pub fn ring_xy(
        &mut self,
        name: &str,
        cx: f64,
        cy: f64,
        w: f64,
        h: f64,
        width: f64,
        ink: Color,
    ) {
        let id = self.push(Node::new(
            name,
            NodeKind::Shape(ShapeKind::Ellipse {
                pos: v2(cx, cy),
                size: v2(w, h),
            }),
        ));
        self.stroke(id, width, ink);
    }

    pub fn filled_path(&mut self, name: &str, path: VectorPath, fill: Color) {
        let id = self.push(Node::new(
            name,
            NodeKind::Shape(ShapeKind::Path(Animated::new(path))),
        ));
        self.fill(id, fill);
    }

    fn fill(&mut self, shape: renamite_model::NodeId, color: Color) {
        let style = self.unparented(Node::new(
            "Fill",
            NodeKind::Style(StyleKind::Fill {
                paint: renamite_model::StylePaint::solid(color),
                rule: FillRule::NonZero,
            }),
        ));
        self.doc
            .attach(style, Parent::Node(shape), usize::MAX)
            .expect("shape accepts a fill child");
    }

    fn stroke(&mut self, shape: renamite_model::NodeId, width: f64, color: Color) {
        let style = self.unparented(Node::new(
            "Stroke",
            NodeKind::Style(StyleKind::Stroke {
                paint: renamite_model::StylePaint::solid(color),
                width: num(width),
                cap: StrokeCap::Round,
                join: StrokeJoin::Round,
                dash: None,
                miter_limit: num(4.0),
                profile: None,
            }),
        ));
        self.doc
            .attach(style, Parent::Node(shape), usize::MAX)
            .expect("shape accepts a stroke child");
    }

    /// The grounding shadow every actor in this series sits on.
    pub fn shadow(&mut self, cx: f64, base_y: f64, w: f64, h: f64) {
        self.ellipse_xy(
            "shadow",
            cx,
            base_y + h * 0.35,
            w,
            h,
            rgba(INK, SHADOW_ALPHA),
        );
    }

    /// An eye with a pupil and a catchlight, which is what makes a flat face
    /// read. `gaze` nudges the pupil off-centre so a face is not symmetrical.
    pub fn eye(&mut self, name: &str, cx: f64, cy: f64, d: f64, iris: Color, gaze: (f64, f64)) {
        self.ellipse(name, cx, cy, d, iris);
        let (gx, gy) = gaze;
        let px = cx + gx * d * 0.16;
        let py = cy + gy * d * 0.16;
        self.ellipse(&format!("{name}_pupil"), px, py, d * 0.47, hex(INK));
        self.ellipse_xy(
            &format!("{name}_spark"),
            px - d * 0.15,
            py - d * 0.16,
            d * 0.22,
            d * 0.22,
            Color::rgba(1.0, 1.0, 1.0, 1.0),
        );
    }
}
