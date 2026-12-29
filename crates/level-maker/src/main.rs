//! `just make-levels`: every level of ours written again into `assets/levels/`, from its code. `just level-pictures <folder>`:
//! each seen from above (`picture`), nothing written but the pictures.

use std::path::Path;

fn main() -> std::io::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [] => write_levels(),
        ["--pictures", folder] => write_pictures(Path::new(folder)),
        _ => {
            eprintln!("usage: level-maker [--pictures <folder>]");
            std::process::exit(2);
        }
    }
}

fn write_levels() -> std::io::Result<()> {
    let levels = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/levels");
    for level_maker::Entry { name, make, .. } in level_maker::LEVELS {
        let folder = levels.join(name);
        std::fs::create_dir_all(&folder)?;
        for (file, bytes) in make().files() {
            std::fs::write(folder.join(&file), bytes)?;
            println!("{name}/{file}");
        }
    }
    Ok(())
}

fn write_pictures(folder: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(folder)?;
    for level_maker::Entry { name, make, .. } in level_maker::LEVELS {
        let file = folder.join(format!("{name}.png"));
        std::fs::write(&file, level_maker::picture::of(&make().level).to_png())?;
        println!("{}", file.display());
    }
    Ok(())
}
