//! `just make-levels`: every level of ours written again into `assets/levels/`, from its code.

use std::path::Path;

fn main() -> std::io::Result<()> {
    let levels = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/levels");
    for (name, make) in level_maker::LEVELS {
        let folder = levels.join(name);
        std::fs::create_dir_all(&folder)?;
        for (file, bytes) in make().files() {
            std::fs::write(folder.join(&file), bytes)?;
            println!("{name}/{file}");
        }
    }
    Ok(())
}
