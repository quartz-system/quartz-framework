//! Temporary CLI access to serialized chert directories on Linux.
use super::{Dir, manage};
use crate::files::regular;
use crate::files::{Publication, stage};
use composition::{Image, MAX_GEM, archive, layout};
use std::{
    fs::{self, File},
    io::{self, Read, Seek, Write},
    os::unix::fs::FileExt,
    path::Path,
};

use crate::SNAPSHOT_LIMIT as LIMIT;
fn invalid() -> io::Error {
    io::Error::other("invalid or oversized chert archive")
}

pub fn read(path: &Path) -> io::Result<Vec<u8>> {
    let file = regular(path, false)?;
    let bytes = manage::bounded(file, LIMIT)?;
    archive::open(&bytes).ok_or_else(invalid)?;
    Ok(bytes)
}

struct Headers(Vec<u8>);

// The launcher supplies the helper. A guest can only request a single leaf name.
// Cache failures too, so repeated opens cannot trigger unlimited network requests.
struct Imports {
    helper: std::ffi::OsString,
    entries: [std::sync::OnceLock<(String, Option<Vec<u8>>)>; 4],
}
impl Imports {
    fn fetch(&self, name: &str) -> Option<Vec<u8>> {
        use std::process::{Command, Stdio};
        const LIMIT: u64 = 64 << 20;
        let mut child = Command::new("/usr/bin/timeout")
            .args(["-k", "1", "30"])
            .arg(&self.helper)
            .arg(name)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .spawn()
            .ok()?;
        let mut data = Vec::new();
        let result = child.stdout.take()?.take(LIMIT + 1).read_to_end(&mut data);
        if !child.wait().ok()?.success() || result.ok()? as u64 > LIMIT {
            return None;
        }
        Some(data)
    }
}
impl composition::cache::Imports for Imports {
    fn get(&self, name: &str) -> Option<&[u8]> {
        if !name.starts_with(|c: char| c.is_ascii_alphanumeric())
            || !name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
        {
            return None;
        }
        for slot in &self.entries {
            let (key, bytes) = slot.get_or_init(|| {
                let bytes = self.fetch(name);
                (name.to_owned(), bytes)
            });
            if key == name {
                return bytes.as_deref();
            }
        }
        None
    }
}
impl composition::scan::Headers for Headers {
    fn space(&mut self, len: usize) -> Option<&mut [u8]> {
        self.0.try_reserve(len.checked_sub(self.0.len())?).ok()?;
        self.0.resize(len, 0);
        Some(&mut self.0)
    }
}
pub struct Volume {
    pub(crate) file: File,
    pub(crate) headers: Vec<u8>,
}
impl Volume {
    pub fn open(path: &str) -> io::Result<Self> {
        Self::index(regular(Path::new(path), false)?)
    }
    fn index(file: File) -> io::Result<Self> {
        let meta = file.metadata()?;
        if !meta.is_file() {
            return Err(invalid());
        }
        let mut headers = Headers(Vec::new());
        composition::scan::index(meta.len() as usize, &mut headers, |pos, out| {
            file.read_exact_at(out, pos as u64).ok()
        })
        .ok_or_else(invalid)?;
        Ok(Self {
            file,
            headers: headers.0,
        })
    }
    pub fn entry(&self, prefix: &str, key: &str, limit: usize) -> io::Result<Vec<u8>> {
        let range =
            composition::scan::find(&self.headers, prefix, key, false).ok_or_else(invalid)?;
        if range.len() > limit {
            return Err(invalid());
        }
        let mut data = vec![0; range.len()];
        self.file.read_exact_at(&mut data, range.start as u64)?;
        Ok(data)
    }
    pub fn mount(&self, key: &str, path: &str, parts: &[&[u8]]) -> io::Result<u8> {
        let range =
            composition::scan::find(&self.headers, "assets/", key, false).ok_or_else(invalid)?;
        let read = |pos: usize, buf: &mut [u8]| {
            if pos.checked_add(buf.len())? > range.len() {
                return None;
            }
            self.file
                .read_exact_at(buf, (range.start + pos) as u64)
                .ok()
        };
        let mut headers = Headers(Vec::new());
        composition::scan::tree(range.len(), &mut headers, read).ok_or_else(invalid)?;
        let imports = std::env::var_os("QUARTZ_IMPORT_HELPER")
            .filter(|p| Path::new(p).is_absolute())
            .map(|helper| Imports {
                helper,
                entries: Default::default(),
            });
        let assets = composition::cache::Assets {
            imports: imports
                .as_ref()
                .map(|i| i as &dyn composition::cache::Imports),
            headers: &headers.0,
            read: &read,
        };
        crate::volume::run(path, parts, Some(&assets))
    }
    pub fn main(&self) -> io::Result<Vec<u8>> {
        let main = self.entry("", "main", MAX_GEM)?;
        let main = manage::linked(&main, |key| self.entry("assets/", key, MAX_GEM))?;
        Image::parse(&main).map_err(|_| invalid())?;
        Ok(main)
    }
}

fn append(dir: &Dir, prefix: &str, out: &mut File) -> io::Result<()> {
    let mut entries = Vec::new();
    for entry in fs::read_dir(dir.path("."))? {
        entries.push(entry?);
    }
    entries.sort_unstable_by_key(|e| e.file_name());
    for e in entries {
        let name = e.file_name().into_string().map_err(|_| invalid())?;
        let path = format!("{prefix}{name}");
        let folder = e.file_type()?.is_dir();
        if !folder && !e.file_type()?.is_file() {
            return Err(invalid());
        }
        if !layout::valid(&path) {
            return Err(invalid());
        }
        out.write_all(&[if folder { 1 } else { 2 }, path.len() as u8])?;
        if folder {
            out.write_all(&[0, 0])?;
            out.write_all(path.as_bytes())?;
            append(&Dir::open(&dir.path(&name))?, &format!("{path}/"), out)?;
        } else {
            let source = dir.file(&name)?;
            let size = u32::try_from(source.metadata()?.len()).map_err(|_| invalid())?;
            out.write_all(&size.to_le_bytes())?;
            out.write_all(path.as_bytes())?;
            if io::copy(&mut source.take(size as u64 + 1), out)? != size as u64 {
                return Err(invalid());
            }
        }
    }
    Ok(())
}

pub fn command(op: &str, args: &[String]) -> io::Result<()> {
    if let ("pack", [source, target]) = (op, args) {
        return stage(Path::new(target), Publication::Replace, |file| {
            file.write_all(archive::MAGIC)?;
            file.write_all(&[0; 8])?;
            append(&Dir::open(Path::new(source))?, "", file)?;
            let len = file.stream_position()? - 16;
            file.write_all_at(&len.to_le_bytes(), 8)?;
            let volume = Volume::index(file.try_clone()?)?;
            if target.ends_with(".gem") {
                volume.main()?;
            }
            Ok(())
        });
    }
    let dest = match (op, args) {
        ("contents", [_]) => None,
        ("unpack", [_, target]) => Some(target),
        _ => {
            return Err(io::Error::other(
                "pack DIR FILE | contents FILE | unpack FILE NEW_DIR",
            ));
        }
    };
    let mut volume = Volume::open(&args[0])?;
    let mut tree = volume.headers.as_slice();
    volume.file.seek(io::SeekFrom::Start(16))?;
    let root = if let Some(dest) = dest {
        fs::create_dir(dest)?;
        Some(Dir::open(Path::new(dest))?)
    } else {
        None
    };
    while !tree.is_empty() {
        let e = layout::header(tree).ok_or_else(invalid)?;
        tree = &tree[e.header.len()..];
        if let Some(root) = &root {
            volume.file.seek_relative(e.header.len() as i64)?;
            let (dir, name) = root.parent(e.path)?;
            let path = dir.path(name);
            if e.folder {
                fs::create_dir(path)?;
            } else {
                let mut target = File::create_new(path)?;
                if io::copy(&mut (&mut volume.file).take(e.len as u64), &mut target)?
                    != e.len as u64
                {
                    return Err(invalid());
                }
            }
        } else {
            writeln!(
                io::stdout().lock(),
                "{}{}",
                e.path,
                if e.folder { "/" } else { "" }
            )?;
        }
    }
    Ok(())
}

// Discovery is a hint. Validate the entire snapshot at launch.
pub fn candidate(path: &Path) -> bool {
    use std::io::Read;
    let mut header = [0; 16];
    let Ok(mut file) = regular(path, false) else {
        return false;
    };
    file.read_exact(&mut header).is_ok()
        && header.starts_with(archive::MAGIC)
        && file.metadata().is_ok_and(|m| {
            m.is_file()
                && m.len() >= 16
                && m.len() - 16 == u64::from_le_bytes(header[8..].try_into().unwrap())
        })
}
