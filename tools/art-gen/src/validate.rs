//! The vector negative prompt, enforced.
//!
//! Text-to-image models need to be told what to avoid because their prior pulls
//! toward realism. A vector-native generator has no such prior, so the same
//! discipline is applied as assertions on the built document: every rule here
//! corresponds to a term on the negative list in `assets/STYLE.md`, and a
//! violation fails the generation rather than producing a file nobody notices.

use std::collections::BTreeSet;

use renamite_model::{Color, Document, NodeKind, ShapeKind, StyleKind};

use crate::style;

/// Node names that are part of a face rather than a silhouette.
const FACE: [&str; 6] = ["eye_l", "eye_r", "mouth", "pupil_l", "pupil_r", "spark"];
/// Paints that carry no silhouette information.
const NON_SILHOUETTE: [&str; 3] = ["shadow", "highlight", "shade"];

/// Colours a rig may use beyond the master palette: only pure white for the
/// catchlights, and the shadow's alpha-blended ink.
fn is_allowed_extra(colour: Color, palette: &BTreeSet<[u8; 3]>) -> bool {
    let rgb = [colour.r, colour.g, colour.b];
    let white = rgb == [1.0, 1.0, 1.0];
    white || palette.contains(&quantize(rgb))
}

fn quantize(rgb: [f64; 3]) -> [u8; 3] {
    [
        (rgb[0] * 255.0).round().clamp(0.0, 255.0) as u8,
        (rgb[1] * 255.0).round().clamp(0.0, 255.0) as u8,
        (rgb[2] * 255.0).round().clamp(0.0, 255.0) as u8,
    ]
}

pub fn master_palette() -> BTreeSet<[u8; 3]> {
    [
        style::INK,
        style::CREAM,
        style::BODY_TAN,
        style::TAN_LIT,
        style::RED,
        style::SKY,
        style::SKY_LIT,
        style::SKY_DEEP,
        style::PINK,
        style::GOLD,
        style::GOLD_LIT,
        style::GOLD_DEEP,
        style::CORAL,
        style::CORAL_LIT,
        style::GREEN,
        style::GREEN_LIT,
        style::CYAN,
        style::CYAN_LIT,
        style::VIOLET,
        style::VIOLET_LIT,
        style::VIOLET_DEEP,
        style::SPARK_CREAM,
        style::STEEL,
        style::STEEL_DEEP,
    ]
    .iter()
    .map(|hex| quantize(style::rgb(style::hex(hex))))
    .collect()
}

pub struct Report {
    pub rig: String,
    pub violations: Vec<String>,
    /// Silhouette parts that are neither the body, the ring, nor a face. Two
    /// actors with an identical set read as one actor recoloured.
    pub accessories: BTreeSet<String>,
}

pub fn check(name: &str, doc: &Document, is_overlay: bool) -> Report {
    let palette = master_palette();
    let mut v = Vec::new();
    let mut strokes: Vec<(String, f64)> = Vec::new();
    let mut shadows = 0;
    let mut accessories: Vec<String> = Vec::new();
    let mut colours: BTreeSet<[u8; 3]> = BTreeSet::new();
    let (mut min_x, mut min_y) = (f64::MAX, f64::MAX);
    let (mut max_x, mut max_y) = (f64::MIN, f64::MIN);

    let Some(comp) = doc.main_composition() else {
        return Report {
            rig: name.to_string(),
            violations: vec!["document has no composition".into()],
            accessories: BTreeSet::new(),
        };
    };
    let (w, h) = (f64::from(comp.size.0), f64::from(comp.size.1));

    for (id, node) in doc.nodes.iter() {
        match &node.kind {
            NodeKind::Text(_) => v.push(format!("node `{}` is text", node.name)),
            NodeKind::Image(_) => v.push(format!("node `{}` is an image", node.name)),
            NodeKind::Style(style) => {
                if let StyleKind::Fill { paint, .. } | StyleKind::Stroke { paint, .. } = style
                    && let renamite_model::StylePaint::Gradient(_) = paint
                {
                    v.push(format!("node `{}` uses a gradient", node.name));
                }
                for colour in node.children.iter().filter_map(|c| doc.nodes.get(*c)) {
                    let _ = colour;
                }
            }
            NodeKind::Shape(shape) => {
                let (x0, y0, x1, y1) = bounds(shape);
                min_x = min_x.min(x0);
                min_y = min_y.min(y0);
                max_x = max_x.max(x1);
                max_y = max_y.max(y1);
                if node.name == "shadow" {
                    shadows += 1;
                }
                let silhouette = !NON_SILHOUETTE.contains(&node.name.as_str())
                    && !FACE.contains(&node.name.as_str())
                    && !node.name.ends_with("_pupil")
                    && !node.name.ends_with("_spark");
                if silhouette && node.name != "outline" && node.name != "body" {
                    accessories.push(node.name.clone());
                }
                if let ShapeKind::Ellipse { size, .. } | ShapeKind::Rect { size, .. } = shape {
                    let _ = size;
                }
                let _ = id;
            }
            _ => {}
        }

        for child in &node.children {
            let Some(style) = doc.nodes.get(*child) else {
                continue;
            };
            if let NodeKind::Style(StyleKind::Fill { paint, .. })
            | NodeKind::Style(StyleKind::Stroke { paint, .. }) = &style.kind
                && let renamite_model::StylePaint::Solid { color } = paint
            {
                let colour = color.base;
                let rgb = quantize(style::rgb(colour));
                colours.insert(rgb);
                if !is_allowed_extra(colour, &palette) {
                    v.push(format!(
                        "node `{}` paints {} which is not in the master palette",
                        node.name,
                        style::hex_string(rgb)
                    ));
                }
            }
            if let NodeKind::Style(StyleKind::Stroke { width, .. }) = &style.kind {
                strokes.push((node.name.clone(), width.base));
            }
        }
    }

    if shadows > 1 {
        v.push(format!(
            "{shadows} drop shadows; flat vector allows one offset shape, not a stack"
        ));
    }

    if let Some((first, weight)) = strokes.first().cloned() {
        for (name, other) in strokes.iter().skip(1) {
            if (other - weight).abs() > 0.05 {
                v.push(format!(
                    "stroke on `{first}` is {weight} but `{name}` is {other}; \
                     one rig carries one ink weight"
                ));
            }
        }
        let expected = style::ink_weight(w.min(h));
        if strokes.len() == 1 && (weight - expected).abs() > 0.05 {
            v.push(format!(
                "ink weight {weight} does not match the derived {expected} for this canvas"
            ));
        }
    } else if !is_overlay {
        v.push("rig has no ink line at all".into());
    }

    if colours.len() > style::MAX_COLOURS_PER_RIG {
        v.push(format!(
            "{} colours; flat vector caps a rig at {}",
            colours.len(),
            style::MAX_COLOURS_PER_RIG
        ));
    }

    if min_x < -0.5 || min_y < -0.5 || max_x > w + 0.5 || max_y > h + 0.5 {
        v.push(format!(
            "silhouette runs outside the {w:.0}x{h:.0} canvas: \
             ({min_x:.1},{min_y:.1})-({max_x:.1},{max_y:.1})"
        ));
    }

    let mut crown = 0;
    for name in &accessories {
        if name.starts_with("crown_") {
            crown += 1;
        }
    }
    let mut silhouette = accessories
        .into_iter()
        .filter(|n| !n.starts_with("crown_"))
        .collect::<BTreeSet<_>>();
    if crown > 1 {
        silhouette.insert("crown".to_string());
    }
    Report {
        rig: name.to_string(),
        violations: v,
        accessories: silhouette,
    }
}

fn bounds(shape: &ShapeKind) -> (f64, f64, f64, f64) {
    match shape {
        ShapeKind::Ellipse { pos, size } | ShapeKind::Rect { pos, size, .. } => {
            let (p, s) = (pos.base, size.base);
            (
                p.x - s.x * 0.5,
                p.y - s.y * 0.5,
                p.x + s.x * 0.5,
                p.y + s.y * 0.5,
            )
        }
        ShapeKind::Path(path) => {
            let mut out = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
            for anchor in &path.base.anchors {
                out.0 = out.0.min(anchor.pos.x);
                out.1 = out.1.min(anchor.pos.y);
                out.2 = out.2.max(anchor.pos.x);
                out.3 = out.3.max(anchor.pos.y);
            }
            if out.0 > out.2 {
                return (0.0, 0.0, 0.0, 0.0);
            }
            out
        }
        _ => (f64::MAX, f64::MAX, f64::MIN, f64::MIN),
    }
}
