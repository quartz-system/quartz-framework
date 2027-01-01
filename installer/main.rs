//! Install the Linux preview for the current user. No package manager or root.
use std::{env, fs, io, os::unix::fs::PermissionsExt, path::Path};

const FILES: [(&str, &[u8]); 14] = [
    ("release.gpg", include_bytes!("release.gpg")),
    (
        "Xonotic.inventory.gpg",
        include_bytes!("Xonotic.inventory.gpg"),
    ),
    (
        "gem",
        include_bytes!("../../quartz/target/proof/quartz-gem"),
    ),
    (
        "xonotic/run-linux.sh",
        include_bytes!("../../recipes/xonotic/run-linux.sh"),
    ),
    (
        "xonotic/map.py",
        include_bytes!("../../recipes/xonotic/map.py"),
    ),
    (
        "xonotic/masters.py",
        include_bytes!("../../recipes/xonotic/masters.py"),
    ),
    (
        "xonotic/display.py",
        include_bytes!("../../recipes/xonotic/display.py"),
    ),
    (
        "xonotic/icon.png",
        include_bytes!("../../website/store/apps/xonotic/icon.png"),
    ),
    ("quartz-apps.path", include_bytes!("quartz-apps.path")),
    ("quartz-apps.service", include_bytes!("quartz-apps.service")),
    ("with-gpu", include_bytes!("../with-gpu")),
    (
        "folder.gem",
        include_bytes!("../../quartz/target/proof/folder.gem"),
    ),
    ("runner", include_bytes!("../../quartz/target/proof/runner")),
    ("gpu", include_bytes!("../../quartz/target/proof/gpu")),
];

fn payload(dir: &Path) -> io::Result<()> {
    for (name, bytes) in FILES {
        let path = dir.join(name);
        fs::create_dir_all(path.parent().unwrap())?;
        fs::write(&path, bytes)?;
        let exec = matches!(
            name,
            "runner" | "gpu" | "with-gpu" | "gem" | "xonotic/run-linux.sh" | "xonotic/map.py"
        );
        fs::set_permissions(
            path,
            fs::Permissions::from_mode(if exec { 0o755 } else { 0o644 }),
        )?;
    }
    Ok(())
}

fn integrate(dir: &Path, on: bool) -> io::Result<()> {
    use std::process::Command;
    let mut ctl = Command::new("systemctl");
    ctl.args(["--user", if on { "enable" } else { "disable" }, "--now"]);
    for unit in ["quartz-apps.path", "quartz-apps.service"] {
        if on {
            ctl.arg(dir.join(unit));
        } else {
            ctl.arg(unit);
        }
    }
    if env::var_os("QUARTZ_NO_SYSTEMD").is_none() && !ctl.status().is_ok_and(|s| s.success()) {
        eprintln!("User systemd unavailable. Run the gem watch command for live updates.");
    }
    if !Command::new(dir.join("gem"))
        .arg(if on { "sync" } else { "unlink" })
        .status()?
        .success()
    {
        return Err(io::Error::other("launcher registration failed"));
    }
    Ok(())
}
fn uninstall(dir: &Path) -> io::Result<()> {
    let bin = dir.parent().unwrap().parent().unwrap().join("bin");
    if !["gem", "quartz-gem"]
        .iter()
        .any(|n| bin.join(n).read_link().ok() == Some(dir.join("gem")))
    {
        return Err(io::Error::other("no managed installation"));
    }
    if dir.join("xonotic").is_symlink() {
        return Err(io::Error::other("unexpected launcher symlink"));
    }
    if dir.join("quartz-apps.path").is_file() {
        integrate(dir, false)?;
    }
    for name in ["gem", "quartz-gem"] {
        let link = bin.join(name);
        if link.read_link().ok() == Some(dir.join("gem")) {
            fs::remove_file(link)?;
        }
    }
    for (name, _) in FILES {
        let path = dir.join(name);
        if path.is_file() {
            fs::remove_file(path)?;
        }
    }
    let _ = fs::remove_dir(dir.join("xonotic"));
    if fs::remove_dir(dir).is_err() {
        eprintln!("Preserved extra files under {}", dir.display());
    }
    Ok(())
}

fn install(dir: &Path) -> io::Result<()> {
    let parent = dir.parent().unwrap();
    fs::create_dir_all(parent)?;
    let bin = parent.parent().unwrap().join("bin");
    fs::create_dir_all(&bin)?;
    if bin.join("quartz-gem").symlink_metadata().is_ok() {
        return Err(io::Error::other("quartz-gem command already exists"));
    }
    let name = "quartz-gem";
    let temp = parent.join(format!(".quartz-install-{}", std::process::id()));
    fs::create_dir(&temp)?;
    let result = (|| {
        payload(&temp)?;
        if dir.try_exists()? {
            return Err(io::Error::other("Destination already exists"));
        }
        fs::rename(&temp, dir)?;
        if let Err(e) = std::os::unix::fs::symlink(dir.join("gem"), bin.join(name)) {
            fs::rename(dir, &temp)?;
            return Err(e);
        }
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_dir_all(temp);
    }
    result?;
    integrate(dir, true)?;
    let command = if bin.join("gem").read_link().ok() == Some(dir.join("gem")) {
        "gem"
    } else {
        name
    };
    println!("Use {command} to install applications. Include ~/.local/bin in PATH.");
    Ok(())
}

fn main() -> io::Result<()> {
    let home = env::var_os("HOME").ok_or(io::Error::other("Missing HOME"))?;
    let dir = Path::new(&home).join(".local/lib/quartz");
    if !dir.is_absolute() {
        return Err(io::Error::other("Expected an absolute HOME"));
    }
    match env::args().skip(1).collect::<Vec<_>>().as_slice() {
        [arg, path] if arg == "stage" => {
            fs::create_dir(path)?;
            payload(Path::new(path))?;
            return Ok(());
        }
        [arg] if arg == "upgrade" => {
            let bin = dir.parent().unwrap().parent().unwrap().join("bin");
            let backup = dir.with_file_name("quartz.previous");
            if backup.try_exists()?
                || !["gem", "quartz-gem"]
                    .iter()
                    .any(|n| bin.join(n).read_link().ok() == Some(dir.join("gem")))
            {
                return Err(io::Error::other(
                    "expected an installed preview and no quartz.previous backup",
                ));
            }
            if !bin.join("quartz-gem").is_symlink() && bin.join("quartz-gem").try_exists()? {
                return Err(io::Error::other("quartz-gem already exists"));
            }
            let staged = dir.with_file_name(format!("quartz.new-{}", std::process::id()));
            fs::create_dir(&staged)?;
            payload(&staged)?;
            fs::rename(&dir, &backup)?;
            if let Err(e) = fs::rename(&staged, &dir) {
                fs::rename(&backup, &dir)?;
                return Err(e);
            }
            if !bin.join("quartz-gem").is_symlink() {
                std::os::unix::fs::symlink(dir.join("gem"), bin.join("quartz-gem"))?;
            }
            integrate(&dir, true)?;
            println!("Previous installation preserved in {}", backup.display());
        }
        [arg] if arg == "uninstall" => uninstall(&dir)?,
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
            return Err(io::Error::other(
                "Usage: quartz-install install | upgrade | check | uninstall",
            ));
        }
    }
    println!("{}", dir.display());
    Ok(())
}
