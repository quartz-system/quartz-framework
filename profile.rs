//! A profile backup is an ordinary chert archive. Never replace a live profile.
use super::{gem::portable::Volume, volume::Image};
use crate::files::{Publication, stage};
use composition::{
    archive, layout,
    store::{self, Store},
};
use std::{
    fs::File,
    io::{self, Seek, Write},
    os::unix::fs::FileExt,
    path::Path,
};

fn invalid() -> io::Error {
    io::Error::other("invalid profile, storage error or volume full")
}

pub fn command(args: &[String]) -> io::Result<()> {
    match args {
        [op, path, dirs @ ..] if op == "init" => {
            let mut headers = Vec::new();
            for name in dirs {
                if !layout::valid(name) || name.contains('/') {
                    return Err(invalid());
                }
                headers.extend([1, name.len() as u8, 0, 0]);
                headers.extend(name.as_bytes());
            }
            create(path, &headers, None)
        }
        [op, source, path] if op == "import" => {
            let volume = Volume::open(source)?;
            create(path, &volume.headers, Some(&volume.file))
        }
        [op, source, path] if op == "export" || op == "recover" => {
            let mut disk = Image::open(source, false)?;
            let mut buf = vec![0; store::capacity(&mut disk).ok_or_else(invalid)?];
            let (store, n) =
                Store::select(&mut disk, true, &mut buf, op == "recover").ok_or_else(invalid)?;
            if !store.indexed() {
                return Err(invalid());
            }
            stage(Path::new(path), Publication::Create, |file| {
                export(file, &mut disk, &buf[..n], store.checked)
            })
        }
        _ => Err(io::Error::other(
            "profile init IMAGE [DIR ...] | export|recover IMAGE FILE.profile | import FILE.profile NEW_IMAGE",
        )),
    }
}

// Only used on a fresh image. Allocate sequentially and publish once.
fn create(path: &str, mut headers: &[u8], source: Option<&File>) -> io::Result<()> {
    stage(Path::new(path), Publication::Create, |file| {
        let extra = (headers.len() * 2 + 2 * layout::LIVE).saturating_sub(layout::DEFAULT_INDEX);
        let sectors = store::LARGE_SECTORS + 2 * extra.div_ceil(512) as u64;
        file.set_len(sectors * 512)?;
        for block in store::initial_large() {
            file.write_all(&block)?;
        }
        let mut disk = Image(file.try_clone()?, sectors);
        let mut index = Vec::new();
        let mut pos = 16;
        let mut id = 0usize;
        while !headers.is_empty() {
            let e = layout::header(headers).ok_or_else(invalid)?;
            headers = &headers[e.header.len()..];
            pos += e.header.len() as u64;
            if e.folder {
                index.extend(e.header);
                continue;
            }
            let count = e.len.div_ceil(layout::CLUSTER * 512);
            if id + count > layout::LIVE {
                return Err(invalid());
            }
            index.extend([3, e.path.len() as u8]);
            index.extend((e.len as u32).to_le_bytes());
            index.extend(e.path.as_bytes());
            for cluster in id..id + count {
                index.extend((cluster as u16).to_le_bytes());
            }
            let mut remaining = e.len;
            let mut sector = store::SECTORS + (id * layout::CLUSTER) as u64;
            while remaining > 0 {
                let mut block = [0; 512];
                let n = remaining.min(512);
                source
                    .ok_or_else(invalid)?
                    .read_exact_at(&mut block[..n], pos)?;
                store::payload(&mut disk, sector, Some(&block), true).ok_or_else(invalid)?;
                sector += 1;
                pos += n as u64;
                remaining -= n;
            }
            id += count;
        }
        let (mut store, _) =
            Store::mount(&mut disk, true, &mut [0; layout::META]).ok_or_else(invalid)?;
        store.publish(&mut disk, &index).ok_or_else(invalid)
    })
}

fn export(file: &mut File, disk: &mut Image, mut tree: &[u8], checked: bool) -> io::Result<()> {
    file.write_all(archive::MAGIC)?;
    file.write_all(&[0; 8])?;
    while !tree.is_empty() {
        let entry = layout::record(&mut tree, true).ok_or_else(invalid)?;
        if entry.folder {
            file.write_all(entry.header)?;
            continue;
        }
        file.write_all(&[2, entry.path.len() as u8])?;
        file.write_all(&(entry.len as u32).to_le_bytes())?;
        file.write_all(entry.path.as_bytes())?;
        let mut left = entry.len;
        for &pair in entry.data.as_chunks::<2>().0 {
            let sectors = entry.unit() / 512;
            let start = store::SECTORS + u16::from_le_bytes(pair) as u64 * sectors as u64;
            for i in 0..sectors.min(left.div_ceil(512)) {
                let block =
                    store::payload(disk, start + i as u64, None, checked).ok_or_else(invalid)?;
                let n = left.min(512);
                file.write_all(&block[..n])?;
                left -= n;
            }
        }
    }
    let len = file.stream_position()? - 16;
    file.write_all_at(&len.to_le_bytes(), 8)
}
