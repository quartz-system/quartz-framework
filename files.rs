//! Linux regular file access and atomic publication for the broker.
use std::fs::{self, File};
use std::io::{self, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

pub const NOFOLLOW: i32 = 0x20000;
const NONBLOCK: i32 = 0x800;

pub fn regular(path: &Path, write: bool) -> io::Result<File> {
    let file = File::options()
        .read(true)
        .write(write)
        .custom_flags(NOFOLLOW | NONBLOCK)
        .open(path)?;
    if !file.metadata()?.is_file() {
        return Err(io::Error::other("expected regular file"));
    }
    Ok(file)
}

// Only the broker knows the host path. Never truncate the previous file.
pub fn publish(path: &Path, bytes: &[u8]) -> io::Result<()> {
    stage(path, Publication::Replace, |file| file.write_all(bytes))
}

#[derive(PartialEq)]
pub enum Publication {
    Create,
    Replace,
}

pub fn stage(
    path: &Path,
    mode: Publication,
    write: impl FnOnce(&mut File) -> io::Result<()>,
) -> io::Result<()> {
    let replace = mode == Publication::Replace;
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let directory = fs::File::open(parent)?;
    let tmp = parent.join(format!(".quartz-{}.tmp", std::process::id()));
    if path.file_name().is_none() || tmp.file_name() == path.file_name() {
        return Err(io::Error::other("reserved temporary path"));
    }
    match path.symlink_metadata() {
        Ok(_) if !replace => return Err(io::ErrorKind::AlreadyExists.into()),
        Ok(meta) if !meta.is_file() => {
            return Err(io::Error::other("destination must be a regular file"));
        }
        Err(err) if err.kind() != io::ErrorKind::NotFound => return Err(err),
        _ => (),
    }
    let mut file = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&tmp)?;
    let result = write(&mut file)
        .and_then(|_| file.sync_all())
        .and_then(|_| {
            if replace {
                fs::rename(&tmp, path)
            } else {
                fs::hard_link(&tmp, path)
            }
        });
    if !replace || result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result?;
    // Rename is the visibility boundary. A later sync error cannot undo it.
    if let Err(err) = directory.sync_all() {
        eprintln!("Published but directory sync failed: {err}");
    }
    Ok(())
}
