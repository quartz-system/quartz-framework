//! Host adapter for the same chert image used by the native VirtIO provider.
use composition::{
    layout,
    store::{Disk, Sector, Store},
};
use std::{fs::File, io, os::unix::fs::FileExt};

struct Image(File, u64);

impl Disk for Image {
    fn sectors(&self) -> u64 {
        self.1
    }
    fn read(&mut self, n: u64) -> Option<Sector> {
        if n >= self.1 {
            return None;
        }
        let mut bytes = [0; 512];
        self.0.read_exact_at(&mut bytes, n * 512).ok()?;
        Some(bytes)
    }
    fn write(&mut self, n: u64, bytes: &Sector) -> Option<()> {
        if n >= self.1 {
            return None;
        }
        self.0.write_all_at(bytes, n * 512).ok()
    }
    fn flush(&mut self) -> Option<()> {
        self.0.sync_all().ok()
    }
}

pub fn run(path: &str, parts: &[&[u8]]) -> io::Result<u8> {
    if !parts[0].starts_with(b"QSESSION 1\ndirectory disk\n") {
        return Ok(20);
    }
    let file = File::options().read(true).write(true).open(path)?;
    let meta = file.metadata()?;
    if !meta.is_file() || meta.len() % 512 != 0 {
        return Ok(28);
    }
    file.try_lock().map_err(io::Error::from)?;
    let mut image = Image(file, meta.len() / 512);
    let mut bytes = [0; layout::META];
    let Some((mut store, len)) = Store::mount(&mut image, true, &mut bytes) else {
        return Ok(28);
    };
    let cache = std::sync::Mutex::new(composition::cache::Cache::new(image));
    let access = |id, bytes: Option<&Sector>| {
        Some(
            cache
                .lock()
                .unwrap()
                .access(id, bytes)
                .unwrap_or_else(|| std::process::exit(27)),
        )
    };
    let io = store
        .indexed()
        .then_some(&access as &composition::cache::Io);
    let mut buffer = if parts[0].starts_with(composition::LAUNCH) {
        vec![0; layout::PAYLOAD]
    } else {
        Vec::new()
    };
    let mut drafts = [[0; layout::META]; 2];
    Ok(composition::session(
        parts,
        Some(&bytes[..len]),
        io,
        &mut buffer,
        &mut drafts,
        super::run,
        |data| {
            if store
                .publish(&mut cache.lock().unwrap().disk, data)
                .is_none()
            {
                std::process::exit(27);
            }
            true
        },
    ))
}
