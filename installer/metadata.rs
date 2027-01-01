//! Read only the bounded Chert index, executable and desktop assets.
use super::*;
use composition::scan;
use std::os::unix::fs::{FileExt, OpenOptionsExt};

pub fn valid_id(id: &str) -> bool {
    id.len() <= 64
        && id.starts_with(|c: char| c.is_ascii_lowercase())
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        && !matches!(id, "gem" | "quartz-gem")
}

pub fn inspect(path: &Path) -> Option<App> {
    let name = path.file_name()?.to_str()?;
    let f = fs::OpenOptions::new()
        .read(true)
        .custom_flags(0x20000 | 0x800)
        .open(path)
        .ok()?; // O_NOFOLLOW | O_NONBLOCK
    let meta = f.metadata().ok()?;
    if !meta.is_file() {
        return None;
    }
    let mut index = [0; 16384];
    let n = scan::index(meta.len() as usize, &mut index[..], |pos, out| {
        f.read_exact_at(out, pos as u64).ok()
    })?;
    let find = |key| scan::find(&index[..n], "", key, false);
    let read = |key, limit| {
        let range = find(key)?;
        if range.len() > limit {
            return None;
        }
        let mut bytes = vec![0; range.len()];
        f.read_exact_at(&mut bytes, range.start as u64).ok()?;
        Some(bytes)
    };
    let main = read("main", composition::MAX_GEM)?;
    composition::Image::parse(&main).ok()?;
    // A legacy game has a mounted tree but no desktop record. The release
    // record supplies the title and artwork, including for thumbnail sandbox paths.
    if find("desktop").is_none()
        && find("assets/base.tree").is_some()
        && read("data.sha256", 65536)?.as_slice()
            == include_bytes!("../../recipes/xonotic/data.sha256")
    {
        let mut app = catalog().find(|app| app.id == "xonotic")?;
        app.file = name.into();
        return Some(app);
    }
    let info = String::from_utf8(read("desktop", 512)?).ok()?;
    let mut lines = info.lines();
    let id = lines.next()?;
    let title = lines.next()?;
    if !valid_id(id)
        || title.is_empty()
        || title.trim() != title
        || title.len() > 128
        || title.contains(['\\', '[', ']'])
        || title.chars().any(char::is_control)
        || lines.next().is_some()
    {
        return None;
    }
    let icon = read("icon.png", 512 * 1024).filter(|b| {
        b.starts_with(b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR")
            && b.len() >= 33
            && b[16..24]
                .chunks_exact(4)
                .all(|n| (1..=1024).contains(&u32::from_be_bytes(n.try_into().unwrap())))
    });
    let hash = match catalog().find(|app| app.id == id) {
        Some(app) if find("assets/base.tree").is_some() => app.hash,
        Some(_) => return None,
        None => "",
    };
    Some(App {
        id: id.into(),
        title: title.into(),
        file: name.into(),
        icon,
        hash,
    })
}
