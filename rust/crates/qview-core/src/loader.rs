use crate::{
    album::{Album, AlbumCache},
    decode::{self, DecodedImage},
};
use std::{
    collections::VecDeque,
    fs,
    path::PathBuf,
    sync::{Arc, Condvar, Mutex},
    thread,
    time::SystemTime,
};

const CACHE_BYTES: usize = 96 * 1024 * 1024;

struct Request {
    id: u64,
    path: PathBuf,
    max_side: u32,
    reload: bool,
}

pub struct Loaded {
    pub album: Album,
    pub image: Arc<DecodedImage>,
}

pub struct Completion {
    pub id: u64,
    pub path: PathBuf,
    pub result: Result<Loaded, String>,
}

#[derive(Default)]
struct State {
    pending: Option<Request>,
    completed: Option<Completion>,
    stopped: bool,
}
type Shared = Arc<(Mutex<State>, Condvar)>;

struct CacheEntry {
    path: PathBuf,
    modified: Option<SystemTime>,
    file_bytes: u64,
    image: Arc<DecodedImage>,
}

#[derive(Default)]
struct Cache {
    entries: VecDeque<CacheEntry>,
    bytes: usize,
}

impl Cache {
    fn get(&mut self, path: &PathBuf) -> Option<Arc<DecodedImage>> {
        let meta = fs::metadata(path).ok()?;
        let index = self.entries.iter().position(|e| {
            e.path == *path && e.file_bytes == meta.len() && e.modified == meta.modified().ok()
        })?;
        let entry = self.entries.remove(index)?;
        let image = entry.image.clone();
        self.entries.push_back(entry);
        Some(image)
    }

    fn insert(&mut self, path: PathBuf, image: Arc<DecodedImage>) {
        // Also remove stale versions of the same path.
        self.entries.retain(|e| e.path != path);
        self.bytes = self.entries.iter().map(|e| e.image.rgba.len()).sum();
        let cost = image.rgba.len();
        if cost > CACHE_BYTES {
            return;
        }
        while self.bytes + cost > CACHE_BYTES {
            if let Some(old) = self.entries.pop_front() {
                self.bytes -= old.image.rgba.len();
            }
        }
        self.bytes += cost;
        let modified = fs::metadata(&path).ok().and_then(|m| m.modified().ok());
        self.entries.push_back(CacheEntry {
            path,
            modified,
            file_bytes: image.file_bytes,
            image,
        });
    }
}

/// One owned worker, one replaceable pending request, and one replaceable result.
/// Closing a window never joins a slow decoder on the UI thread.
pub struct Loader {
    shared: Shared,
    latest_id: u64,
}

impl Loader {
    pub fn new(wake: impl Fn() + Send + Sync + 'static) -> Result<Self, String> {
        let shared = Shared::default();
        let worker = shared.clone();
        thread::Builder::new()
            .name("qview-image-loader".into())
            .spawn(move || {
                let mut cache = Cache::default();
                let mut albums = AlbumCache::default();
                loop {
                    let request = {
                        let (lock, ready) = &*worker;
                        let mut state = lock.lock().unwrap();
                        while state.pending.is_none() && !state.stopped {
                            state = ready.wait(state).unwrap();
                        }
                        if state.stopped {
                            return;
                        }
                        state.pending.take().unwrap()
                    };
                    let result = albums
                        .open(&request.path, request.reload)
                        .and_then(|album| {
                            let path = &album.files[album.index];
                            let cached = if request.reload {
                                None
                            } else {
                                cache.get(path)
                            };
                            let image = if let Some(image) = cached {
                                decode::validate_dimensions(
                                    image.width,
                                    image.height,
                                    request.max_side,
                                )?;
                                image
                            } else {
                                let image = decode::decode(path, request.max_side)?;
                                cache.insert(path.clone(), image.clone());
                                image
                            };
                            Ok(Loaded { album, image })
                        });
                    {
                        let mut state = worker.0.lock().unwrap();
                        if state.stopped {
                            return;
                        }
                        // A newer request supersedes this result before it reaches the renderer.
                        if state.pending.is_some() {
                            continue;
                        }
                        state.completed = Some(Completion {
                            id: request.id,
                            path: request.path,
                            result,
                        });
                    }
                    wake();
                }
            })
            .map_err(|e| format!("Cannot start image worker: {e}"))?;
        Ok(Self {
            shared,
            latest_id: 0,
        })
    }

    pub fn request(&mut self, path: PathBuf, max_side: u32, reload: bool) -> u64 {
        self.latest_id += 1;
        let mut state = self.shared.0.lock().unwrap();
        state.completed = None;
        state.pending = Some(Request {
            id: self.latest_id,
            path,
            max_side,
            reload,
        });
        self.shared.1.notify_one();
        self.latest_id
    }

    pub fn poll(&self) -> Option<Completion> {
        self.shared
            .0
            .lock()
            .unwrap()
            .completed
            .take()
            .filter(|c| c.id == self.latest_id)
    }
}

impl Drop for Loader {
    fn drop(&mut self) {
        let mut state = self.shared.0.lock().unwrap();
        state.stopped = true;
        state.pending = None;
        state.completed = None;
        self.shared.1.notify_one();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn latest_request_wins_and_reload_bypasses_cache() {
        let dir = tempfile::tempdir().unwrap();
        let a = dir.path().join("a.png");
        let b = dir.path().join("b.png");
        for path in [&a, &b] {
            image::RgbaImage::new(2, 3).save(path).unwrap();
        }
        let mut loader = Loader::new(|| {}).unwrap();
        loader.request(a, 4096, false);
        let id = loader.request(b.clone(), 4096, false);
        let completion = wait(&loader);
        assert_eq!(completion.id, id);
        let loaded = completion.result.unwrap();
        assert_eq!(
            loaded.album.files[loaded.album.index],
            fs::canonicalize(&b).unwrap()
        );
        image::RgbaImage::new(4, 5).save(&b).unwrap();
        loader.request(b, 4096, true);
        let loaded = wait(&loader).result.unwrap();
        assert_eq!((loaded.image.width, loaded.image.height), (4, 5));
    }

    fn wait(loader: &Loader) -> Completion {
        let start = std::time::Instant::now();
        loop {
            if let Some(c) = loader.poll() {
                return c;
            }
            assert!(start.elapsed() < std::time::Duration::from_secs(5));
            thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    #[test]
    fn cache_discards_stale_metadata() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.png");
        image::RgbaImage::new(2, 2).save(&path).unwrap();
        let image = decode::decode(&path, 4096).unwrap();
        let mut cache = Cache::default();
        cache.insert(path.clone(), image);
        assert!(cache.get(&path).is_some());
        fs::write(&path, b"changed").unwrap();
        assert!(cache.get(&path).is_none());
    }
}
