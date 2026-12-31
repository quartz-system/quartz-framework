//! Install the Linux preview for the current user. No package manager or root.
use std::{env, fs, io, os::unix::fs::PermissionsExt, path::Path};

const FILES: [(&str, &[u8]); 5] = [
    (
        "gem",
        include_bytes!("../../quartz/target/proof/quartz-gem"),
    ),
    ("with-gpu", include_bytes!("../with-gpu")),
    (
        "folder.gem",
        include_bytes!("../../quartz/target/proof/folder.gem"),
    ),
    ("runner", include_bytes!("../../quartz/target/proof/runner")),
    ("gpu", include_bytes!("../../quartz/target/proof/gpu")),
];

fn install(dir: &Path) -> io::Result<()> {
    let parent = dir.parent().unwrap();
    fs::create_dir_all(parent)?;
    let bin = parent.parent().unwrap().join("bin");
    fs::create_dir_all(&bin)?;
    let collision = env::split_paths(&env::var_os("PATH").unwrap_or_default())
        .any(|p| p.join("gem").is_file())
        || bin.join("gem").symlink_metadata().is_ok();
    let name = if collision { "quartz-gem" } else { "gem" };
    let temp = parent.join(format!(".quartz-install-{}", std::process::id()));
    fs::create_dir(&temp)?;
    let result = (|| {
        for (name, bytes) in FILES {
            let path = temp.join(name);
            fs::write(&path, bytes)?;
            fs::set_permissions(
                path,
                fs::Permissions::from_mode(if name.ends_with(".gem") { 0o644 } else { 0o755 }),
            )?;
        }
        if dir.try_exists()? {
            return Err(io::Error::other("Destination already exists"));
        }
        fs::rename(&temp, dir)?;
        if let Err(e) = std::os::unix::fs::symlink(dir.join("gem"), bin.join(name)) {
            fs::rename(dir, &temp)?;
            return Err(e);
        }
        println!(
            "CLI installed at {}. Include ~/.local/bin in PATH.",
            bin.join(name).display()
        );
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_dir_all(temp);
    }
    result
}

fn main() -> io::Result<()> {
    let home = env::var_os("HOME").ok_or(io::Error::other("Missing HOME"))?;
    let dir = Path::new(&home).join(".local/lib/quartz");
    if !dir.is_absolute() {
        return Err(io::Error::other("Expected an absolute HOME"));
    }
    match env::args().skip(1).collect::<Vec<_>>().as_slice() {
        [arg] if arg == "install" => install(&dir)?,
        [arg] if arg == "check" => {
            for (name, bytes) in FILES {
                if fs::read(dir.join(name))? != bytes {
                    return Err(io::Error::other("Installed files differ"));
                }
            }
        }
        #[cfg(gui)]
        [] => {
            if !enamel::confirm(
                "Quartz framework",
                "Install the experimental Linux framework for this user?\nRunner and graphics helper in ~/.local/lib/quartz\nApplications and profiles stay separate.",
                "Install",
            )? {
                return Ok(());
            }
            let result = install(&dir);
            let msg = match &result {
                Ok(()) => "Installed in ~/.local/lib/quartz".to_owned(),
                Err(e) => format!("Installation failed\n{e}"),
            };
            enamel::confirm("Quartz framework", &msg, "Close")?;
            result?;
        }
        _ => {
            return Err(io::Error::other("Usage: quartz-install install | check"));
        }
    }
    println!("{}", dir.display());
    Ok(())
}
