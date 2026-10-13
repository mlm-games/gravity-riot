mod actors;
mod style;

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

fn main() -> anyhow::Result<()> {
    let dir = rigs_dir();
    std::fs::create_dir_all(&dir)?;

    for (name, actor) in actors::all() {
        write_rig(&dir, name, &actor)?;
        println!("built {name}");
    }

    for name in ["backdrop", "blob_pupils_legacy", "coin", "burst"] {
        if dir.join(format!("{name}.ren")).exists() {
            repack(&dir, name)?;
            println!("repacked {name}");
        }
    }
    Ok(())
}
