//! Linux integration is derived from the Applications directories, never a registry.
use std::{
    env, fs,
    io::{self, Read},
    os::unix::{
        fs::{PermissionsExt, symlink},
        process::CommandExt,
    },
    path::{Path, PathBuf},
    process::Command,
};

mod metadata;
mod repository;
use metadata::{inspect, valid_id};
struct App {
    title: String,
    icon: Option<Vec<u8>>,
    id: String,
    file: String,
    hash: &'static str,
}
fn catalog() -> impl Iterator<Item = App> {
    include_str!("catalog").lines().map(|line| {
        let mut fields = line.split_whitespace();
        let id = fields.next().unwrap();
        let file = fields.next().unwrap();
        App {
            title: file.trim_end_matches(".gem").into(),
            icon: None,
            id: id.into(),
            file: file.into(),
            hash: fields.next().unwrap(),
        }
    })
}
struct Scope {
    apps: PathBuf,
    bin: PathBuf,
    menu: PathBuf,
}
fn absolute(key: &str, default: PathBuf) -> PathBuf {
    env::var_os(key)
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or(default)
}
fn personal() -> Scope {
    let home = env::home_dir().expect("missing home");
    Scope {
        apps: home.join("Applications"),
        bin: home.join(".local/bin"),
        menu: absolute("XDG_DATA_HOME", home.join(".local/share")).join("applications"),
    }
}
fn shared() -> Scope {
    Scope {
        apps: "/opt/quartz/Applications".into(),
        bin: "/usr/local/bin".into(),
        menu: "/usr/local/share/applications".into(),
    }
}
fn present(path: &Path) -> bool {
    let mut header = [0; 16];
    let Ok(meta) = path.symlink_metadata() else {
        return false;
    };
    meta.is_file()
        && fs::File::open(path)
            .and_then(|mut f| f.read_exact(&mut header))
            .is_ok()
        && &header[..8] == b"QCHERT\x01\0"
        && u64::from_le_bytes(header[8..].try_into().unwrap()).checked_add(16) == Some(meta.len())
}
fn link(path: &Path, target: &Path, enable: bool) -> io::Result<()> {
    if path.read_link().as_deref().ok() == Some(target) {
        if !enable {
            fs::remove_file(path)?;
        }
    } else if enable {
        fs::create_dir_all(path.parent().unwrap())?;
        symlink(target, path)?;
    }
    Ok(())
}
fn menu_path(scope: &Scope, app: &App) -> PathBuf {
    scope.menu.join(format!("org.quartz-os.{}.desktop", app.id))
}
fn sync(scope: &Scope, lib: &Path, app: &App, enabled: bool) -> io::Result<()> {
    let active = enabled;
    let exe = lib.join("gem");
    let cmd = scope.bin.join(&app.id);
    let path = menu_path(scope, app);
    let title = &app.title;
    let exe = exe
        .to_str()
        .ok_or(io::Error::other("non-UTF8 installation path"))?;
    if exe.contains(['\n', '\r', '"', '`', '$', '\\', '%']) {
        return Err(io::Error::other("unsupported desktop path"));
    }
    let cache = scope
        .menu
        .parent()
        .unwrap()
        .join("icons/hicolor/256x256/apps")
        .join(format!("org.quartz-os.{}.png", app.id));
    let legacy = !app.hash.is_empty();
    let icon = if app.icon.is_some() {
        cache.clone()
    } else if legacy {
        lib.join(&app.id).join("icon.png")
    } else {
        "application-x-executable".into()
    };
    let category = if legacy { "Game" } else { "Utility" };
    let desktop = format!(
        "[Desktop Entry]\nType=Application\nName={title}\nExec=\"{exe}\" run {}\nIcon={}\nTerminal={}\nCategories={category};\nX-Quartz-Managed=true\n",
        app.id,
        icon.display(),
        !legacy
    );
    let old = if path
        .symlink_metadata()
        .is_ok_and(|m| m.is_file() && m.len() < 8192)
    {
        fs::read_to_string(&path).unwrap_or_default()
    } else {
        String::new()
    };
    if active && !old.ends_with("X-Quartz-Managed=true\n") && cache.symlink_metadata().is_ok() {
        return Err(io::Error::other("unmanaged icon already exists"));
    }
    if old.ends_with("X-Quartz-Managed=true\n") && (!active || old != desktop) {
        fs::remove_file(&path)?;
    }
    if active && let Some(bytes) = &app.icon {
        use std::io::Write;
        fs::create_dir_all(cache.parent().unwrap())?;
        if !cache
            .symlink_metadata()
            .is_ok_and(|m| m.is_file() && m.len() == bytes.len() as u64)
            || fs::read(&cache).ok().as_ref() != Some(bytes)
        {
            let tmp = cache.with_extension(format!("tmp-{}", std::process::id()));
            fs::File::create_new(&tmp)?.write_all(bytes)?;
            fs::rename(tmp, &cache)?;
        }
    } else if old.ends_with("X-Quartz-Managed=true\n") && cache.is_file() {
        fs::remove_file(&cache)?;
    }
    if !active && scope.apps != shared().apps {
        let shortcut = scope
            .bin
            .parent()
            .unwrap()
            .join("share/quartz")
            .join(&app.id)
            .join("shortcut");
        if let Ok(dest) = shortcut.read_link() {
            if !path.exists() || !enabled || !present(&scope.apps.join(&app.file)) {
                link(&dest, &path, false)?;
                if !present(&shared().apps.join(&app.file)) || !enabled {
                    link(&dest, &menu_path(&shared(), app), false)?;
                }
                if dest.read_link().is_err() {
                    fs::remove_file(shortcut)?;
                }
            }
        }
    }
    if legacy {
        registration(
            &path,
            &desktop.replace("X-Quartz-Managed=true\n", ""),
            false,
        )?;
    }
    registration(&path, &desktop, active)?;
    if active
        && !legacy
        && env::split_paths(&env::var_os("PATH").unwrap_or_default()).any(|p| {
            p != scope.bin
                && p.join(&app.id).is_file()
                && p.join(&app.id).read_link().ok().as_deref() != Some(Path::new(exe))
        })
    {
        return Ok(());
    }
    link(&cmd, Path::new(exe), active)
}
fn registration(path: &Path, content: &str, enable: bool) -> io::Result<bool> {
    use std::io::Write;
    if enable && !path.try_exists()? {
        fs::create_dir_all(path.parent().unwrap())?;
        fs::File::create_new(path)?.write_all(content.as_bytes())?;
        return Ok(true);
    }
    if !enable
        && path
            .symlink_metadata()
            .is_ok_and(|m| m.is_file() && m.len() == content.len() as u64)
        && fs::read_to_string(path)? == content
    {
        fs::remove_file(path)?;
        return Ok(true);
    }
    Ok(false)
}

fn desktop_setup(scope: &Scope, lib: &Path, enable: bool) -> io::Result<()> {
    let exe = lib.join("gem");
    let alias = scope.bin.join("gem");
    let occupied = env::split_paths(&env::var_os("PATH").unwrap_or_default())
        .any(|p| p.join("gem").is_file() && p.join("gem") != alias);
    if alias.read_link().as_deref().ok() == Some(&exe) || alias.symlink_metadata().is_err() {
        link(&alias, &exe, enable && !occupied)?;
    }
    let data = scope.menu.parent().unwrap();
    let handler = format!(
        "[Desktop Entry]\nType=Application\nName=Quartz\nNoDisplay=true\nExec=\"{}\" open %f\nMimeType=application/x-quartz-xonotic;\n",
        exe.display()
    );
    // Remove only the exact preview 4/5 registrations. User files take
    // precedence over the package database on both desktops.
    if registration(
        &scope.menu.join("org.quartz-os.gem.desktop"),
        &handler,
        false,
    )? {
        let _ = Command::new("update-desktop-database")
            .arg(&scope.menu)
            .status();
        let mime = data.join("mime");
        if registration(
            &mime.join("packages/org.quartz-os.gem.xml"),
            include_str!("preview4.xml"),
            false,
        )? {
            let _ = Command::new("update-mime-database").arg(mime).status();
        }
        link(
            &data.join("icons/hicolor/256x256/mimetypes/application-x-quartz-xonotic.png"),
            &lib.join("xonotic/icon.png"),
            false,
        )?;
    }
    if lib == Path::new("/usr/lib/quartz") {
        return Ok(());
    }
    associations(data, lib, enable, false)
}

fn associations(data: &Path, lib: &Path, enable: bool, stage: bool) -> io::Result<()> {
    let exe = lib.join("gem");
    let exe = exe
        .to_str()
        .ok_or(io::Error::other("invalid launcher path"))?;
    if exe.contains(['\n', '\r', '"', '`', '$', '\\', '%']) {
        return Err(io::Error::other("unsupported desktop path"));
    }
    let menu = data.join("applications");
    // Match the tar glob's weight so the file contents decide between Ruby and Quartz.
    let xml = include_str!("gem.xml").to_owned();
    let thumb = format!(
        "[Thumbnailer Entry]\nTryExec={exe}\nExec=\"{exe}\" thumbnail %i %o\nMimeType=application/x-quartz-gem;\n"
    );
    registration(
        &data.join("thumbnailers/org.quartz-os.gem.thumbnailer"),
        &thumb,
        enable,
    )?;
    let mime = data.join("mime");
    let handler = format!(
        "[Desktop Entry]\nType=Application\nName=Quartz\nNoDisplay=true\nExec=\"{exe}\" open %f\nMimeType=application/x-quartz-gem;\n"
    );
    for (path, data, tool, dir) in [
        (
            mime.join("packages/org.quartz-os.gem.xml"),
            xml,
            "update-mime-database",
            &mime,
        ),
        (
            menu.join("org.quartz-os.gem.desktop"),
            handler,
            "update-desktop-database",
            &menu,
        ),
    ] {
        if registration(&path, &data, enable)?
            && !stage
            && !Command::new(tool)
                .arg(dir)
                .status()
                .is_ok_and(|s| s.success())
        {
            eprintln!("Desktop integration needs {tool}");
        }
    }
    Ok(())
}

fn installed(scope: &Scope) -> Vec<App> {
    let mut apps = Vec::new();
    if let Ok(dir) = fs::read_dir(&scope.apps) {
        for entry in dir.flatten() {
            let path = entry.path();
            if path.extension().is_some_and(|e| e == "gem")
                && let Some(app) = inspect(&path)
            {
                apps.push(app);
            }
        }
    }
    apps.sort_by(|a, b| a.file.cmp(&b.file));
    apps
}
fn refresh(scope: &Scope, lib: &Path, enabled: bool) -> io::Result<()> {
    if enabled
        && scope.apps.join(".xonotic.inventory").is_file()
        && let Ok(dir) = fs::File::open(&scope.apps)
        && dir.try_lock().is_ok()
        && !scope.apps.join("Xonotic.gem").try_exists()?
    {
        fs::remove_file(scope.apps.join(".xonotic.inventory"))?;
    }
    if scope.apps != shared().apps {
        desktop_setup(scope, lib, enabled)?;
    }
    let apps = if enabled {
        installed(scope)
    } else {
        Vec::new()
    };
    for entry in fs::read_dir(&scope.menu).into_iter().flatten().flatten() {
        let name = entry.file_name();
        let Some(id) = name
            .to_str()
            .and_then(|s| s.strip_prefix("org.quartz-os."))
            .and_then(|s| s.strip_suffix(".desktop"))
        else {
            continue;
        };
        if !valid_id(id) || apps.iter().any(|a| a.id == id) {
            continue;
        }
        let app = catalog().find(|a| a.id == id).unwrap_or_else(|| App {
            id: id.into(),
            title: String::new(),
            file: String::new(),
            hash: "",
            icon: None,
        });
        sync(scope, lib, &app, false)?;
    }
    let mut seen = std::collections::BTreeSet::new();
    let mut result = Ok(());
    for app in &apps {
        if seen.insert(&app.id)
            && let Err(e) = sync(scope, lib, app, true)
        {
            eprintln!("{}: {e}", app.id);
            result = Err(e);
        }
    }
    result
}
fn download(name: &str, path: &Path, system: bool, limit: u64) -> io::Result<()> {
    let base = "https://store.quartz-os.org/linux-preview-1";
    let mirror = if system {
        None
    } else {
        env::var("QUARTZ_DEPOT").ok()
    };
    if let Some(root) = mirror.as_deref().map(Path::new).filter(|p| p.is_absolute()) {
        let mut src = fs::File::open(root.join(name))?;
        if !src.metadata()?.is_file() || src.metadata()?.len() > limit {
            return Err(io::Error::other("invalid mirror file"));
        }
        return io::copy(&mut src, &mut fs::File::create_new(path)?).map(|_| ());
    }
    let url = format!("{}/{}", mirror.as_deref().unwrap_or(base), name);
    let ok = Command::new("/usr/bin/curl")
        .args([
            "-q",
            "-fS",
            "--progress-bar",
            "--proto",
            "=https",
            "--max-filesize",
            &limit.to_string(),
            "-o",
        ])
        .arg(path)
        .arg(url)
        .status()?;
    if !ok.success() {
        return Err(io::Error::other("download failed"));
    }

    if system {
        fs::set_permissions(path, fs::Permissions::from_mode(0o644))?;
    }
    Ok(())
}
fn main() -> io::Result<()> {
    let exe = env::current_exe()?;
    let lib = exe.parent().unwrap();
    let name = env::args().next().unwrap();
    let mut args: Vec<_> = env::args().skip(1).collect();
    let command = Path::new(&name)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("");
    if valid_id(command) {
        args.splice(0..0, ["run".into(), command.into()]);
    }
    if let [op, file, out] = args.as_slice()
        && op == "thumbnail"
    {
        use std::io::Write;
        let app = inspect(Path::new(file)).ok_or(io::Error::other("invalid gem"))?;
        let bytes = if !app.hash.is_empty() && app.icon.is_none() {
            fs::read(lib.join(app.id).join("icon.png"))?
        } else {
            app.icon.ok_or(io::Error::other("no icon"))?
        };
        return fs::File::create_new(out)?.write_all(&bytes);
    }
    if let [op, file] = args.as_slice()
        && op == "info"
    {
        let app = inspect(Path::new(file)).ok_or(io::Error::other("invalid gem"))?;
        println!("{}\n{}", app.id, app.title);
        return Ok(());
    }
    if let [op, root] = args.as_slice()
        && op == "stage-desktop"
    {
        return associations(Path::new(root), Path::new("/usr/lib/quartz"), true, true);
    }
    if let [op, path, inventory] = args.as_slice()
        && op == "audit-inventory"
    {
        return repository::audit(lib, Path::new(path), Path::new(inventory));
    }
    let system = args.get(1).is_some_and(|s| s == "--system");
    if system {
        if lib != Path::new("/usr/lib/quartz") {
            return Err(io::Error::other("use the system framework for --system"));
        }
        args.remove(1);
    }
    let scope = if system { shared() } else { personal() };
    if let [op] = args.as_slice() {
        match op.as_str() {
            "watch" => {
                while exe.exists() {
                    if let Err(e) = refresh(&scope, lib, true) {
                        eprintln!("{e}");
                    }
                    std::thread::sleep(std::time::Duration::from_secs(2));
                }
                return Ok(());
            }
            "sync" => return refresh(&scope, lib, true),
            "unlink" => return refresh(&scope, lib, false),
            _ => (),
        }
    }
    if let [op, path, serial] = args.as_slice()
        && op == "inventory"
    {
        return repository::inventory(Path::new(path), serial.parse().map_err(io::Error::other)?);
    }
    if let [op, id, flags @ ..] = args.as_slice()
        && id == "xonotic"
        && (op != "uninstall" || scope.apps.join("Xonotic.gem").try_exists()?)
        && matches!(
            op.as_str(),
            "install"
                | "sync"
                | "verify"
                | "status"
                | "attach"
                | "detach"
                | "rollback"
                | "pin"
                | "unpin"
                | "uninstall"
        )
    {
        let app = catalog().find(|a| a.id == *id).unwrap();
        repository::run(lib, &scope, &app, op, flags, system)?;
        if matches!(op.as_str(), "install" | "sync" | "rollback" | "uninstall") {
            refresh(&scope, lib, true)?;
        }
        return Ok(());
    }
    if let [op, input, rest @ ..] = args.as_slice()
        && (op == "run"
            || (matches!(op.as_str(), "open" | "uninstall" | "shortcut") && rest.is_empty()))
    {
        if op == "open" || op == "run" {
            let local = input.ends_with(".gem") || op == "open";
            let file = if local {
                PathBuf::from(input)
            } else {
                let find = |scope: &Scope| {
                    installed(scope)
                        .into_iter()
                        .find(|a| a.id == *input)
                        .map(|a| scope.apps.join(a.file))
                };
                find(&scope)
                    .or_else(|| find(&shared()))
                    .ok_or(io::Error::other("not installed"))?
            };
            let app = inspect(&file).ok_or(io::Error::other("invalid gem"))?;
            if app.hash.is_empty() {
                return Err(Command::new(lib.join("runner"))
                    .arg("--desktop")
                    .arg(file)
                    .exec());
            }
            if op == "open" {
                repository::verify_download(lib, &file, &scope, system)?;
            }
            return Err(Command::new(lib.join(app.id).join("run-linux.sh"))
                .env("QUARTZ_LIB", lib)
                .args(rest)
                .arg(file.canonicalize()?)
                .exec());
        }
        let app = {
            installed(&scope)
                .into_iter()
                .find(|a| a.id == *input)
                .or_else(|| {
                    if op == "shortcut" {
                        installed(&shared()).into_iter().find(|a| a.id == *input)
                    } else {
                        None
                    }
                })
        }
        .ok_or(io::Error::other("unknown application"))?;
        let file = scope.apps.join(&app.file);
        match op.as_str() {
            "shortcut" if !system => {
                let menu = menu_path(&scope, &app);
                let menu = if menu.exists() {
                    menu
                } else {
                    menu_path(&shared(), &app)
                };
                if !menu.is_file() {
                    return Err(io::Error::other("install the application first"));
                }
                let desktop = Command::new("xdg-user-dir").arg("DESKTOP").output()?;
                let path = PathBuf::from(String::from_utf8_lossy(&desktop.stdout).trim());
                if !desktop.status.success()
                    || !path.is_absolute()
                    || !path.is_dir()
                    || Some(&path) == env::home_dir().as_ref()
                {
                    return Err(io::Error::other("desktop directory unavailable"));
                }
                let dest = path.join(menu.file_name().unwrap());
                let marker = scope
                    .bin
                    .parent()
                    .unwrap()
                    .join("share/quartz")
                    .join(&app.id)
                    .join("shortcut");
                link(&dest, &menu, true)?;
                return link(&marker, &dest, true);
            }
            "uninstall" => {
                if !present(&file) {
                    return Err(io::Error::other("no installed gem"));
                }
                fs::remove_file(&file)?;
            }
            _ => return Err(io::Error::other("desktop shortcuts are personal")),
        }
        refresh(&scope, lib, true)?;
        println!("{}", file.display());
        return Ok(());
    }
    if args.is_empty() || system {
        return Err(io::Error::other(format!(
            "Usage: {} install|uninstall [--system] NAME | run NAME | shortcut NAME | sync [NAME] | status|verify|attach|detach|rollback|pin|unpin NAME | watch",
            Path::new(&name)
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
        )));
    }
    Err(Command::new(lib.join("runner"))
        .arg("gem")
        .args(args)
        .exec())
}
