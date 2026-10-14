mod actors;
mod style;
mod validate;

use std::path::{Path, PathBuf};

use renamite_io_ren::RenFile;

fn rigs_dir() -> PathBuf {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("art-gen lives at <repo>/tools/art-gen");
    root.join("assets/rigs")
}

fn write_rig(dir: &Path, name: &str, actor: &style::Actor) -> anyhow::Result<()> {
    let file = RenFile::new(actor.doc.clone(), name);
    let text = renamite_io_ren::save(&file)?;
    std::fs::write(dir.join(format!("{name}.ren")), text)?;
    let packed = renamite_io_ren::save_binary(&file)?;
    std::fs::write(dir.join(format!("{name}.renb")), packed)?;
    Ok(())
}

/// Repack a rig this tool did not author (the SVG imports) so the game can
/// embed bytes instead of kilobytes of RON text.
fn repack(dir: &Path, name: &str) -> anyhow::Result<()> {
    let path = dir.join(format!("{name}.ren"));
    let text = std::fs::read_to_string(&path)?;
    let mut file = renamite_io_ren::open(&text)?;
    file.normalize();
    let packed = renamite_io_ren::save_binary(&file)?;
    std::fs::write(dir.join(format!("{name}.renb")), packed)?;
    Ok(())
}

/// `duplicate subjects`: two actors built from the same parts read as one
/// actor recoloured. Only actors that claim a family share this check.
fn duplicates(reports: &[validate::Report]) -> Vec<String> {
    let mut out = Vec::new();
    for (i, a) in reports.iter().enumerate() {
        for b in reports.iter().skip(i + 1) {
            if !a.accessories.is_empty() && a.accessories == b.accessories {
                out.push(format!(
                    "`{}` and `{}` have the same silhouette parts {:?}",
                    a.rig, b.rig, a.accessories
                ));
            }
        }
    }
    out
}

fn main() -> anyhow::Result<()> {
    let dir = rigs_dir();
    std::fs::create_dir_all(&dir)?;

    let built = actors::all();
    for (name, actor) in &built {
        write_rig(&dir, name, actor)?;
        println!("built {name}");
    }

    let reports: Vec<validate::Report> = built
        .iter()
        .map(|(name, actor)| validate::check(name, &actor.doc, actor.is_overlay))
        .collect();

    let mut failures: Vec<String> = reports
        .iter()
        .filter(|r| !r.violations.is_empty())
        .map(|r| {
            r.violations
                .iter()
                .map(|v| format!("{}: {v}", r.rig))
                .collect::<Vec<_>>()
                .join("\n    ")
        })
        .collect();
    failures.extend(duplicates(&reports));

    if !failures.is_empty() {
        anyhow::bail!(
            "vector style violations (see assets/STYLE.md):\n  - {}",
            failures.join("\n  - ")
        );
    }

    for name in ["backdrop", "coin", "burst"] {
        if dir.join(format!("{name}.ren")).exists() {
            repack(&dir, name)?;
            println!("repacked {name}");
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_authored_rig_satisfies_the_style_rules() {
        let mut failures = Vec::new();
        let built = actors::all();
        for (name, actor) in &built {
            for v in validate::check(name, &actor.doc, actor.is_overlay).violations {
                failures.push(format!("{name}: {v}"));
            }
        }
        let reports: Vec<validate::Report> = built
            .iter()
            .map(|(name, actor)| validate::check(name, &actor.doc, actor.is_overlay))
            .collect();
        failures.extend(duplicates(&reports));
        assert!(failures.is_empty(), "\n{}", failures.join("\n"));
    }

    #[test]
    fn the_ink_weight_is_derived_not_chosen() {
        assert_eq!(style::ink_weight(44.0), 3.0);
        assert_eq!(style::ink_weight(26.0), 1.8);
    }

    #[test]
    fn an_undeclared_colour_is_caught() {
        let mut a = style::Actor::new("bad", 44, 44);
        a.ellipse("body", 22.0, 21.0, 30.0, style::hex("#123456"));
        a.ring(
            "outline",
            22.0,
            21.0,
            30.0,
            style::ink_weight(44.0),
            style::hex(style::INK),
        );
        let report = validate::check("bad", &a.doc, false);
        assert!(
            report
                .violations
                .iter()
                .any(|v| v.contains("master palette")),
            "{:?}",
            report.violations
        );
    }

    #[test]
    fn a_rig_with_no_ink_is_caught() {
        let mut a = style::Actor::new("bare", 44, 44);
        a.ellipse("body", 22.0, 21.0, 30.0, style::hex(style::BODY_TAN));
        let report = validate::check("bare", &a.doc, false);
        assert!(
            report.violations.iter().any(|v| v.contains("ink line")),
            "{:?}",
            report.violations
        );
    }

    #[test]
    fn a_rig_running_off_the_canvas_is_caught() {
        let mut a = style::Actor::new("wide", 44, 44);
        a.ellipse("body", 22.0, 21.0, 30.0, style::hex(style::BODY_TAN));
        a.ring(
            "outline",
            22.0,
            21.0,
            30.0,
            style::ink_weight(44.0),
            style::hex(style::INK),
        );
        a.ellipse("highlight", 2.0, 2.0, 26.0, style::hex(style::TAN_LIT));
        let report = validate::check("wide", &a.doc, false);
        assert!(
            report.violations.iter().any(|v| v.contains("outside")),
            "{:?}",
            report.violations
        );
    }

    #[test]
    fn two_actors_with_the_same_parts_are_caught_as_duplicates() {
        let built = actors::all();
        let reports: Vec<validate::Report> = built
            .iter()
            .map(|(name, actor)| validate::check(name, &actor.doc, actor.is_overlay))
            .collect();
        assert!(
            duplicates(&reports).is_empty(),
            "the shipped roster must not repeat a silhouette"
        );

        let clone = actors::grunt();
        let twin = validate::check("grunt_twin", &clone.doc, false);
        let original = validate::check("grunt", &actors::grunt().doc, false);
        assert!(
            duplicates(&[original, twin]).len() == 1,
            "a copy of an actor must be rejected as a duplicate"
        );
    }
}
