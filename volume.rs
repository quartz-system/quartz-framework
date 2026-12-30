//! Host adapter for the same chert image used by the native VirtIO provider.
use composition::store::{Disk, Sector, Store};
use std::{fs::File, io, os::unix::fs::FileExt};

pub(crate) struct Image(pub File, pub u64);
impl Image {
    pub fn open(path: &str, write: bool) -> io::Result<Self> {
        let file = crate::files::regular(path.as_ref(), write)?;
        let meta = file.metadata()?;
        if meta.len() % 512 != 0 {
            return Err(io::Error::other("expected a sector-aligned regular image"));
        }
        file.try_lock().map_err(io::Error::from)?;
        Ok(Self(file, meta.len() / 512))
    }
}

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

pub fn run(
    path: &str,
    parts: &[&[u8]],
    assets: Option<&composition::cache::Assets>,
) -> io::Result<u8> {
    if !parts[0].starts_with(b"QSESSION 1\ndirectory disk\n") {
        return Ok(20);
    }
    let mut image = match Image::open(path, true) {
        Ok(image) => image,
        Err(err) => {
            eprintln!("{err}");
            return Ok(28);
        }
    };
    let Some(size) = composition::store::capacity(&mut image) else {
        return Ok(28);
    };
    let mut bytes = vec![0; size];
    let Some((mut store, len)) = Store::mount(&mut image, true, &mut bytes) else {
        return Ok(28);
    };
    let cache = std::sync::Mutex::new(composition::cache::Cache::new(image, store.checked));
    let access = |id, bytes: Option<&Sector>| {
        Some(
            cache
                .lock()
                .unwrap()
                .access(id, bytes)
                .unwrap_or_else(|| std::process::exit(27)),
        )
    };
    let backing = composition::cache::Io {
        assets,
        access: &access,
        large: store.large,
    };
    let io = store.indexed().then_some(&backing);
    let mut buffer = if parts[0].starts_with(composition::LAUNCH)
        || parts[0].starts_with(b"QSESSION 1\ndirectory disk\nmount ")
        || parts[0].starts_with(b"QSESSION 1\ndirectory disk\nexec ")
    {
        vec![0; composition::MAX_GEM + size.max(composition::layout::DEFAULT_INDEX)]
    } else {
        Vec::new()
    };
    let size = if store.indexed() && !store.checked {
        size - 4
    } else {
        size
    };
    let mut drafts = [vec![0; size], vec![0; size]];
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
