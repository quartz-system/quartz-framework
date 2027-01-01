//! Streaming adapter for the Linux preview. The signed inventory travels beside the gem.
use super::*;
use composition::{layout, scan};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::File,
    io::{Seek, Write},
    ops::Range,
    os::unix::fs::{FileExt, OpenOptionsExt},
    process::Stdio,
};
#[path = "../../quartz/userspace/gem/manage/resolution.rs"]
mod resolution;
type Map = BTreeMap<String, String>;
fn check(ok: bool, msg: &str) -> io::Result<()> {
    if ok {
        Ok(())
    } else {
        Err(io::Error::other(msg.to_owned()))
    }
}
fn open(path: &Path) -> io::Result<File> {
    let f = File::options()
        .read(true)
        .custom_flags(0x20800)
        .open(path)?;
    check(f.metadata()?.is_file(), "expected regular file")?;
    Ok(f)
}
fn hash(mut data: impl Read) -> io::Result<String> {
    let mut proc = Command::new("/usr/bin/sha256sum")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let copied = io::copy(&mut data, &mut proc.stdin.take().unwrap());
    let out = proc.wait_with_output()?;
    copied?;
    check(out.status.success(), "hashing failed")?;
    Ok(String::from_utf8_lossy(&out.stdout[..64]).into())
}
struct Tree {
    file: File,
    ranges: BTreeMap<String, Range<usize>>,
    hashes: Map,
    imports: String,
}
impl Tree {
    fn read(path: &Path) -> io::Result<Self> {
        let mut file = open(path)?;
        let mut index = [0; 16384];
        let len = scan::index(
            file.metadata()?.len() as usize,
            &mut index[..],
            |pos, out| file.read_exact_at(out, pos as u64).ok(),
        )
        .ok_or(io::Error::other("invalid gem index"))?;
        let mut headers = &index[..len];
        let mut pos = 16;
        let mut ranges = BTreeMap::new();
        let mut hashes = Map::new();
        let mut folders = BTreeSet::new();
        while !headers.is_empty() {
            let e = layout::header(headers).unwrap();
            headers = &headers[e.header.len()..];
            pos += e.header.len();
            folders.remove(layout::split(e.path).0);
            if e.folder {
                folders.insert(e.path);
                continue;
            }
            file.seek(io::SeekFrom::Start(pos as u64))?;
            hashes.insert(e.path.into(), hash((&file).take(e.len as u64))?);
            ranges.insert(e.path.to_owned(), pos..pos + e.len);
            pos += e.len;
        }
        check(folders.is_empty(), "empty directories need manual review")?;
        let r = ranges.get("main").ok_or(io::Error::other("missing main"))?;
        check(r.len() <= composition::MAX_GEM, "oversized main")?;
        let mut bytes = vec![0; r.len()];
        file.read_exact_at(&mut bytes, r.start as u64)?;
        let imports = composition::Image::parse(&bytes)
            .map(|i| i.imports().to_owned())
            .unwrap_or_default();
        Ok(Self {
            file,
            ranges,
            hashes,
            imports,
        })
    }
    fn copy(&self, path: &str, dest: &mut File) -> io::Result<()> {
        let r = &self.ranges[path];
        let mut f = &self.file;
        f.seek(io::SeekFrom::Start(r.start as u64))?;
        check(
            io::copy(&mut f.take(r.len() as u64), dest)? == r.len() as u64,
            "short read",
        )
    }
}
pub fn inventory(path: &Path, serial: u64) -> io::Result<()> {
    let tree = Tree::read(path)?;
    check(
        inspect(path).is_some_and(|a| a.id == "xonotic") && !tree.imports.is_empty(),
        "invalid Xonotic gem",
    )?;
    println!(
        "quartz xonotic 1 {serial} {} {}\nextend mods/",
        hash(open(path)?)?,
        hash(tree.imports.as_bytes())?
    );
    for (path, digest) in tree.hashes {
        check(
            !path.starts_with("mods/"),
            "mods is reserved for local additions",
        )?;
        println!("{digest} {path}");
    }
    Ok(())
}

struct Release {
    serial: u64,
    whole: String,
    imports: String,
    files: Map,
    mods: bool,
}
impl Release {
    fn read(path: &Path, lib: &Path) -> io::Result<Self> {
        let input = open(path)?;
        check(input.metadata()?.len() < 131072, "oversized inventory")?;
        let mut child = Command::new("/usr/bin/gpgv")
            .arg("--keyring")
            .arg(lib.join("release.gpg"))
            .args(["--output", "-", "-"])
            .stdin(input)
            .stdout(Stdio::piped())
            .spawn()?;
        let mut text = String::new();
        let result = child
            .stdout
            .take()
            .unwrap()
            .take(131073)
            .read_to_string(&mut text);
        check(
            child.wait()?.success() && result? <= 131072,
            "inventory signature rejected",
        )?;
        let mut rows = text.lines();
        let header = rows.next().unwrap_or("").split(' ').collect::<Vec<_>>();
        let ["quartz", "xonotic", "1", serial, whole, imports] = header.as_slice() else {
            return Err(io::Error::other("wrong inventory identity"));
        };
        let serial = serial.parse::<u64>().map_err(io::Error::other)?;
        let mut files = Map::new();
        let mut rows = rows.peekable();
        let mods = rows.next_if_eq(&"extend mods/").is_some();
        for row in rows {
            let (digest, path) = row
                .split_once(' ')
                .ok_or(io::Error::other("invalid inventory"))?;
            check(
                layout::valid(path)
                    && !path.starts_with("mods/")
                    && digest.len() == 64
                    && files.insert(path.into(), digest.into()).is_none(),
                "invalid inventory path",
            )?;
        }
        check(
            serial > 0 && files.contains_key("main") && files.contains_key("assets/base.tree"),
            "incomplete release",
        )?;
        Ok(Self {
            serial,
            whole: whole.to_string(),
            imports: imports.to_string(),
            files,
            mods,
        })
    }
    fn verify(&self, path: &Path) -> io::Result<Tree> {
        check(hash(open(path)?)? == self.whole, "wrong release digest")?;
        let tree = Tree::read(path)?;
        check(
            tree.hashes == self.files
                && hash(tree.imports.as_bytes())? == self.imports
                && inspect(path).is_some_and(|a| a.id == "xonotic"),
            "inventory mismatch",
        )?;
        Ok(tree)
    }
}
fn merge(
    local: &Tree,
    old: &Release,
    next: &Release,
    flags: &[String],
    stage: &Path,
    system: bool,
) -> io::Result<()> {
    let mut resolution = resolution::Resolution::new(flags)?;
    let mut expected = next.files.clone();
    let mut save = Vec::new();
    for k in old
        .files
        .keys()
        .chain(local.hashes.keys())
        .collect::<BTreeSet<_>>()
    {
        match resolution.decide(
            k,
            old.files.get(k).map(String::as_str),
            local.hashes.get(k).map(String::as_str),
            next.files.get(k).map(String::as_str),
            old.mods && next.mods,
        ) {
            "keep" => {
                if let Some(h) = local.hashes.get(k) {
                    expected.insert(k.clone(), h.clone());
                } else {
                    expected.remove(k);
                }
            }
            "save" => save.push(k),
            _ => (),
        }
    }
    resolution.finish()?;
    let game = stage.join("Xonotic.gem");
    download("Xonotic.gem", &game, system, 4294967296)?;
    let incoming = next.verify(&game)?;
    if expected != next.files {
        let tmp = stage.join("merged");
        let mut out = File::create_new(&tmp)?;
        out.write_all(b"QCHERT\x01\0")?;
        out.write_all(&[0; 8])?;
        let mut dirs = BTreeSet::new();
        for (k, h) in &expected {
            for (i, _) in k.match_indices('/') {
                if dirs.insert(&k[..i]) {
                    out.write_all(&[1, i as u8, 0, 0])?;
                    out.write_all(&k.as_bytes()[..i])?;
                }
            }
            let tree = if next.files.get(k) == Some(h) {
                &incoming
            } else {
                local
            };
            out.write_all(&[2, k.len() as u8])?;
            out.write_all(&(tree.ranges[k].len() as u32).to_le_bytes())?;
            out.write_all(k.as_bytes())?;
            tree.copy(k, &mut out)?;
        }
        out.write_all_at(&(out.metadata()?.len() - 16).to_le_bytes(), 8)?;
        out.sync_all()?;
        let merged = Tree::read(&tmp)?;
        check(
            merged.hashes == expected
                && hash(merged.imports.as_bytes())? == next.imports
                && inspect(&tmp).is_some_and(|a| a.id == "xonotic"),
            "invalid merge or changed imports",
        )?;
        fs::rename(tmp, game)?;
    }
    for (i, k) in save.into_iter().enumerate() {
        let name = format!("quartz-local-{i}");
        let mut out = File::create_new(&name)?;
        local.copy(k, &mut out)?;
        out.sync_all()?;
        println!("saved {k} to {name}");
    }
    Ok(())
}

pub fn audit(lib: &Path, file: &Path, manifest: &Path) -> io::Result<()> {
    Release::read(manifest, lib)?.verify(file).map(|_| ())
}
pub fn verify_download(lib: &Path, file: &Path, scope: &Scope, system: bool) -> io::Result<()> {
    let track = scope.apps.join(".xonotic.inventory");
    if file == scope.apps.join("Xonotic.gem") && track.try_exists()? {
        return audit(lib, file, &track);
    }
    let base = Release::read(&lib.join(MANIFEST), lib)?;
    if hash(open(file)?)? == base.whole {
        return Ok(());
    }
    let tmp = env::temp_dir().join(format!("quartz-verify-{}", std::process::id()));
    fs::create_dir(&tmp)?;
    let meta = tmp.join(MANIFEST);
    let result = download(MANIFEST, &meta, system, 131072).and_then(|_| audit(lib, file, &meta));
    let _ = fs::remove_dir_all(tmp);
    result
}
const MANIFEST: &str = "Xonotic.inventory.gpg";
pub fn run(
    lib: &Path,
    scope: &Scope,
    app: &App,
    op: &str,
    flags: &[String],
    system: bool,
) -> io::Result<()> {
    check(flags.is_empty() || op == "sync", "unexpected arguments")?;
    let dir = &scope.apps;
    if op == "install" {
        fs::create_dir_all(dir)?;
    }
    let lock = File::open(dir)?;
    lock.try_lock().map_err(io::Error::from)?;
    let file = dir.join(&app.file);
    let track = dir.join(".xonotic.inventory");
    let pin = dir.join(".xonotic.pin");
    let backup = dir.join(".xonotic.previous");
    // Backup cleanup must never recursively remove a directory supplied by the owner.
    if backup.try_exists()? {
        check(
            backup.symlink_metadata()?.is_dir()
                && backup.join("pair").is_file()
                && backup.join(MANIFEST).is_file()
                && backup.join(&app.file).is_file()
                && fs::read_dir(&backup)?.count() == 3,
            "unexpected rollback directory",
        )?;
    }
    let stage = dir.join(format!(".xonotic-{}", std::process::id()));
    fs::create_dir(&stage)?;
    let result = (|| {
        let game = stage.join(&app.file);
        let meta = stage.join(MANIFEST);
        let bootstrap = lib.join(MANIFEST);
        let attached = track.try_exists()?;
        let active = if attached { &track } else { &bootstrap };
        if op == "detach" {
            if attached {
                fs::remove_file(&track)?;
            }
            return Ok(());
        }
        if op == "uninstall" {
            check(
                inspect(&file).is_some_and(|a| a.id == app.id),
                "no installed Xonotic gem",
            )?;
            fs::remove_file(&file)?;
            if attached {
                fs::remove_file(&track)?;
            }
            if pin.try_exists()? {
                fs::remove_file(&pin)?;
            }
            if backup.try_exists()? {
                fs::remove_dir_all(&backup)?;
            }
            return Ok(());
        }
        if op == "install" && !file.try_exists()? {
            download(&app.file, &game, system, 4294967296)?;
            // Old mirrors can still serve the exact bootstrap release.
            if hash(open(&game)?)? == app.hash {
                fs::copy(&bootstrap, &meta)?;
            } else {
                download(MANIFEST, &meta, system, 131072)?;
            }
            Release::read(&meta, lib)?.verify(&game)?;
            fs::hard_link(&game, &file)?;
            fs::rename(meta, track)?;
            return Ok(());
        }
        let old = Release::read(active, lib)?;
        if op == "install" || op == "attach" || op == "verify" {
            if !attached && hash(open(&file)?)? != app.hash {
                download(MANIFEST, &meta, system, 131072)?;
                Release::read(&meta, lib)?.verify(&file)?;
            } else {
                old.verify(&file)?;
                fs::copy(active, &meta)?;
            }
            if op != "verify" {
                fs::rename(meta, track)?;
            }
            return Ok(());
        }
        if op == "status" {
            let tree = Tree::read(&file)?;
            let kind = if tree.hashes == old.files {
                "verified"
            } else if old.mods
                && old.files.iter().all(|(k, v)| tree.hashes.get(k) == Some(v))
                && tree
                    .hashes
                    .keys()
                    .all(|k| old.files.contains_key(k) || k.starts_with("mods/"))
            {
                "extended"
            } else {
                "modified"
            };
            println!(
                "{} {kind} {} {}",
                old.serial,
                if attached { "attached" } else { "detached" },
                if pin.try_exists()? { "pinned" } else { "" }
            );
            return Ok(());
        }
        check(attached, "detached, use attach xonotic")?;
        if op == "unpin" {
            return fs::remove_file(pin);
        }
        if op == "pin" {
            File::create_new(pin)?;
            return Ok(());
        }

        if op == "rollback" {
            let original = hash(open(&file)?)?;
            let prior = backup.join(MANIFEST);
            Release::read(&prior, lib)?;
            let previous = backup.join(&app.file);
            check(
                fs::read_to_string(backup.join("pair"))?
                    == format!("{original} {}", hash(open(&previous)?)?),
                "rollback mismatch or local edits",
            )?;
            if !pin.try_exists()? {
                File::create_new(pin)?;
            }
            fs::rename(previous, &file)?;
            fs::rename(prior, &track)?;
            return fs::remove_dir_all(backup);
        }
        check(
            op == "sync" && !pin.try_exists()?,
            "pinned or unknown action",
        )?;
        download(MANIFEST, &meta, system, 131072)?;
        let next = Release::read(&meta, lib)?;
        check(
            next.imports == old.imports,
            "imports changed, manual review required",
        )?;
        if next.serial == old.serial {
            return check(
                next.whole == old.whole
                    && next.files == old.files
                    && next.mods == old.mods
                    && flags.is_empty(),
                "changed release or stale choices",
            );
        }
        check(next.serial > old.serial, "release downgrade refused")?;
        check(
            inspect(&file).is_some_and(|a| a.id == app.id),
            "application identity changed",
        )?;
        let original = hash(open(&file)?)?;
        let local = Tree::read(&file)?;
        merge(&local, &old, &next, flags, &stage, system)?;
        if system {
            fs::set_permissions(&game, fs::Permissions::from_mode(0o644))?;
        }
        let history = stage.join("previous");
        fs::create_dir(&history)?;
        fs::hard_link(&file, history.join(&app.file))?;
        fs::copy(&track, history.join(MANIFEST))?;
        fs::write(
            history.join("pair"),
            format!("{} {original}", hash(open(&game)?)?),
        )?;
        open(&game)?.sync_all()?;
        open(&meta)?.sync_all()?;
        check(
            hash(open(&file)?)? == original
                && fs::read(&track)? == fs::read(history.join(MANIFEST))?,
            "installation changed during sync",
        )?;
        if backup.try_exists()? {
            fs::rename(&backup, stage.join("expired"))?;
        }
        fs::rename(history, backup)?;
        fs::rename(game, file)?;
        fs::rename(meta, track)?;
        lock.sync_all()
    })();
    let _ = fs::remove_dir_all(stage);
    result
}
