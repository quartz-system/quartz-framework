//! CLI adapter for an ordinary Linux Applications directory.
use composition::gem::candidate;
use std::{
    fs::{self, File},
    io::{self, Write},
    os::unix::fs::OpenOptionsExt,
    path::Path,
};

fn scan(root: &Path) -> io::Result<Vec<String>> {
    let mut names = Vec::new();
    for entry in fs::read_dir(root)? {
        let entry = entry?;
        if let Ok(name) = entry.file_name().into_string()
            && candidate(&name)
            && entry.file_type()?.is_dir()
        {
            names.push(name);
        }
    }
    names.sort_unstable();
    Ok(names)
}

pub fn list(root: &Path, watch: bool) -> io::Result<()> {
    let mut previous = None;
    loop {
        let current = match scan(root) {
            Ok(names) => Some(names),
            Err(e) if watch => {
                if previous != Some(None) {
                    eprintln!("{} unavailable: {e}", root.display());
                }
                None
            }
            Err(e) => return Err(e),
        };
        if previous.as_ref() != Some(&current) {
            let mut out = io::stdout().lock();
            if let Some(names) = &current {
                for name in names {
                    writeln!(out, "{name}")?;
                }
                if watch {
                    writeln!(out)?;
                }
            }
            out.flush()?;
            previous = Some(current);
        }
        if !watch {
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
}

use composition::{Image, MAX_GEM, gem as name};
use std::os::fd::AsRawFd;
use std::path::PathBuf;
#[path = "../quartz/userspace/gem/manage.rs"]
mod manage;
pub use manage::{admin, build::rebuild, manifest};

const DIRECTORY: i32 = 0x10000;
const NOFOLLOW: i32 = 0x20000;
const NONBLOCK: i32 = 0x800;

// Pin each directory and refuse symlinks inside the selected root.
pub struct Dir(File);
impl Dir {
    fn open(path: &Path) -> io::Result<Self> {
        File::options()
            .read(true)
            .custom_flags(DIRECTORY | NOFOLLOW)
            .open(path)
            .map(Self)
    }
    fn path(&self, name: &str) -> PathBuf {
        PathBuf::from(format!("/proc/self/fd/{}/{name}", self.0.as_raw_fd()))
    }
    pub fn asset(&self, key: &str) -> io::Result<File> {
        if !name::asset(key) {
            return Err(io::Error::other("invalid asset path"));
        }
        let path = format!("assets/{key}");
        let (dir, file) = self.parent(&path)?;
        dir.file(file)
    }
    pub fn file(&self, name: &str) -> io::Result<File> {
        let f = File::options()
            .read(true)
            .custom_flags(NOFOLLOW | NONBLOCK)
            .open(self.path(name))?;
        if !f.metadata()?.is_file() {
            return Err(io::Error::other("expected regular file"));
        }
        Ok(f)
    }
    fn parent<'a>(&self, path: &'a str) -> io::Result<(Self, &'a str)> {
        let mut dir = Self(self.0.try_clone()?);
        let mut parts = path.split('/');
        let last = parts.next_back().unwrap();
        for part in parts {
            dir = Self::open(&dir.path(part))?;
        }
        Ok((dir, last))
    }
}

pub fn open(path: &Path) -> io::Result<Dir> {
    if !path
        .file_name()
        .and_then(|s| s.to_str())
        .is_some_and(candidate)
    {
        return Err(io::Error::other("expected a .gem directory"));
    }
    let dir = Dir::open(path)?;
    match dir.file("current") {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(dir),
        Err(e) => Err(e),
        Ok(file) => {
            let data = manage::bounded(file, name::STATE_LIMIT)?;
            let id = name::selection(&data)
                .ok_or(io::Error::other("invalid release selection"))?
                .active;
            Dir::open(&dir.path(id))
        }
    }
}

impl manage::Files for Dir {
    fn exists(&self, app: &str) -> io::Result<bool> {
        match self.path(app).symlink_metadata() {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
            other => other.map(|_| true),
        }
    }
    fn mkdir(&self, path: &str) -> io::Result<()> {
        let (dir, last) = self.parent(path)?;
        fs::create_dir(dir.path(last))?;
        dir.0.sync_all()
    }
    fn read(&self, path: &str) -> io::Result<Vec<u8>> {
        let (dir, last) = self.parent(path)?;
        manage::bounded(dir.file(last)?, manage::BUNDLE_LIMIT)
    }
    fn write(&self, path: &str, data: &[u8]) -> io::Result<()> {
        let (dir, last) = self.parent(path)?;
        super::publish(&dir.path(last), data)?;
        dir.0.sync_all()
    }
    fn publish(&self, from: &str, to: &str) -> io::Result<()> {
        use std::ffi::{CString, c_char};
        unsafe extern "C" {
            fn renameat2(a: i32, from: *const c_char, b: i32, to: *const c_char, flags: u32)
            -> i32;
        }
        let fd = self.0.as_raw_fd();
        let from = CString::new(from)?;
        let to = CString::new(to)?;
        const NO_REPLACE: u32 = 1;
        if unsafe { renameat2(fd, from.as_ptr(), fd, to.as_ptr(), NO_REPLACE) } != 0 {
            return Err(io::Error::last_os_error());
        }
        self.0.sync_all()
    }
}

pub fn change(root: &str, op: &str, args: &[String]) -> io::Result<()> {
    let dir = Dir::open(Path::new(root))?;
    dir.0.try_lock().map_err(io::Error::from)?;
    manage::run(
        &dir,
        op,
        args,
        Path::new("."),
        &manage::host,
        manage::select,
    )
}

pub fn verified(
    plan: &str,
    app: &str,
    id: &str,
    policy: &str,
    docs: &[String],
) -> io::Result<Vec<Vec<u8>>> {
    let dir = open(Path::new(app))?;
    manage::snapshot(
        &dir,
        ".",
        id,
        Path::new(policy),
        Path::new(plan),
        docs,
        Path::new("."),
    )
}
