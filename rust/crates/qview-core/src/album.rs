use std::{
    cmp::Ordering,
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant, SystemTime},
};

pub const EXTENSIONS: &[&str] = &[
    "png", "jpg", "jpeg", "jpe", "jfif", "gif", "webp", "bmp", "tif", "tiff", "ico",
];

#[derive(Clone, Debug)]
pub struct Album {
    pub files: Arc<[PathBuf]>,
    pub index: usize,
}

pub fn is_supported(path: &Path) -> bool {
    path.extension()
        .and_then(|s| s.to_str())
        .is_some_and(|extension| EXTENSIONS.iter().any(|e| extension.eq_ignore_ascii_case(e)))
}

impl Album {
    /// All filesystem work happens on the loader thread, including scanning.
    pub fn open(path: &Path) -> Result<Self, String> {
        let path =
            fs::canonicalize(path).map_err(|e| format!("Cannot open {}: {e}", path.display()))?;
        let is_dir = path.is_dir();
        let directory = if is_dir {
            path.as_path()
        } else {
            path.parent().ok_or("File has no parent directory")?
        };
        let entries = fs::read_dir(directory)
            .map_err(|e| format!("Cannot read {}: {e}", directory.display()))?;
        let mut files = Vec::new();
        for entry in entries {
            let entry = entry.map_err(|e| format!("Cannot read directory entry: {e}"))?;
            let candidate = entry.path();
            let name = entry.file_name();
            let hidden = name.to_string_lossy().starts_with('.');
            // Explicitly selected files remain accessible even if hidden or extensionless.
            if !hidden && is_supported(&candidate) && {
                let kind = entry
                    .file_type()
                    .map_err(|e| format!("Cannot read file type: {e}"))?;
                kind.is_file() || (kind.is_symlink() && candidate.is_file())
            } {
                files.push(candidate);
            }
        }
        if !is_dir && !files.contains(&path) {
            files.push(path.clone());
        }
        files.sort_by(|a, b| {
            natural_cmp(
                &a.file_name().unwrap_or_default().to_string_lossy(),
                &b.file_name().unwrap_or_default().to_string_lossy(),
            )
        });
        if files.is_empty() {
            return Err(format!("No supported images in {}", directory.display()));
        }
        let index = if is_dir {
            0
        } else {
            files.iter().position(|p| p == &path).unwrap_or(0)
        };
        Ok(Self {
            files: files.into(),
            index,
        })
    }

    pub fn step(&mut self, delta: isize, wrap: bool) -> Option<PathBuf> {
        if self.files.is_empty() {
            return None;
        }
        let len = self.files.len() as isize;
        let next = self.index as isize + delta;
        self.index = if wrap {
            next.rem_euclid(len) as usize
        } else {
            next.clamp(0, len - 1) as usize
        };
        self.files.get(self.index).cloned()
    }

    pub fn edge(&mut self, last: bool) -> Option<PathBuf> {
        self.index = if last {
            self.files.len().checked_sub(1)?
        } else {
            0
        };
        self.files.get(self.index).cloned()
    }
}

/// A worker-owned directory snapshot. Cloning an Album shares its immutable paths.
/// Directory metadata detects additions/removals; the age bound also covers filesystems
/// whose directory timestamp granularity or update behavior is coarse.
#[derive(Default)]
pub(crate) struct AlbumCache {
    snapshot: Option<Snapshot>,
}

struct Snapshot {
    directory: PathBuf,
    modified: SystemTime,
    scanned: Instant,
    album: Album,
    indices: HashMap<PathBuf, usize>,
}

impl AlbumCache {
    pub(crate) fn open(&mut self, path: &Path, force: bool) -> Result<Album, String> {
        let path =
            fs::canonicalize(path).map_err(|e| format!("Cannot open {}: {e}", path.display()))?;
        let is_directory = path.is_dir();
        let directory = if is_directory {
            path.as_path()
        } else {
            path.parent().ok_or("File has no parent directory")?
        };
        let modified = fs::metadata(directory)
            .ok()
            .and_then(|meta| meta.modified().ok());
        if !force
            && !is_directory
            && let Some(snapshot) = &self.snapshot
            && snapshot.directory == directory
            && Some(snapshot.modified) == modified
            && snapshot.scanned.elapsed() < Duration::from_secs(3)
            && let Some(&index) = snapshot.indices.get(&path)
        {
            return Ok(Album {
                files: snapshot.album.files.clone(),
                index,
            });
        }
        let album = Album::open(&path)?;
        self.snapshot = modified.map(|modified| Snapshot {
            directory: directory.to_owned(),
            modified,
            scanned: Instant::now(),
            indices: album
                .files
                .iter()
                .cloned()
                .enumerate()
                .map(|(index, path)| (path, index))
                .collect(),
            album: album.clone(),
        });
        Ok(album)
    }
}

/// Compare ASCII digit runs without parsing integers, including arbitrarily long numbers.
/// Non-numeric text uses Unicode lowercase ordering, not locale-specific collation.
pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    let lower_a = a.to_lowercase();
    let lower_b = b.to_lowercase();
    let a_bytes = lower_a.as_bytes();
    let b_bytes = lower_b.as_bytes();
    let (mut i, mut j) = (0, 0);
    while i < a_bytes.len() && j < b_bytes.len() {
        if a_bytes[i].is_ascii_digit() && b_bytes[j].is_ascii_digit() {
            let (start_i, start_j) = (i, j);
            while i < a_bytes.len() && a_bytes[i].is_ascii_digit() {
                i += 1;
            }
            while j < b_bytes.len() && b_bytes[j].is_ascii_digit() {
                j += 1;
            }
            let a_num = lower_a[start_i..i].trim_start_matches('0');
            let b_num = lower_b[start_j..j].trim_start_matches('0');
            let order = a_num.len().cmp(&b_num.len()).then_with(|| a_num.cmp(b_num));
            if order != Ordering::Equal {
                return order;
            }
        } else {
            let order = a_bytes[i].cmp(&b_bytes[j]);
            if order != Ordering::Equal {
                return order;
            }
            i += 1;
            j += 1;
        }
    }
    (a_bytes.len() - i)
        .cmp(&(b_bytes.len() - j))
        .then_with(|| a.cmp(b))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn numeric_order_handles_large_numbers_and_ties() {
        assert!(natural_cmp("image2.png", "image10.png").is_lt());
        assert!(natural_cmp("a99999999999999999999", "a100000000000000000000").is_lt());
        assert!(natural_cmp("a02", "a2").is_lt());
        assert_ne!(natural_cmp("A.png", "a.png"), Ordering::Equal);
        assert!(natural_cmp("图2.png", "图10.png").is_lt());
    }
    #[test]
    fn navigation_wraps_or_stops_and_handles_empty() {
        let mut album = Album {
            files: vec!["a".into(), "b".into()].into(),
            index: 0,
        };
        assert_eq!(album.step(-1, false), Some("a".into()));
        assert_eq!(album.step(-1, true), Some("b".into()));
        assert_eq!(album.step(1, true), Some("a".into()));
        assert_eq!(album.edge(true), Some("b".into()));
        let mut empty = Album {
            files: vec![].into(),
            index: 0,
        };
        assert_eq!(empty.step(1, true), None);
        assert_eq!(empty.edge(true), None);
    }
    #[test]
    fn directory_filters_and_sorts_but_keeps_explicit_files() {
        let dir = tempfile::tempdir().unwrap();
        for name in [
            "图10.PNG",
            "图2.jpg",
            ".hidden.png",
            "._metadata.png",
            "notes.txt",
        ] {
            fs::write(dir.path().join(name), b"fixture").unwrap();
        }
        fs::create_dir(dir.path().join("directory.png")).unwrap();
        let album = Album::open(dir.path()).unwrap();
        assert_eq!(album.files.len(), 2);
        assert_eq!(album.files[0].file_name().unwrap(), "图2.jpg");
        let explicit = Album::open(&dir.path().join(".hidden.png")).unwrap();
        assert_eq!(
            explicit.files[explicit.index].file_name().unwrap(),
            ".hidden.png"
        );
        let explicit = Album::open(&dir.path().join("notes.txt")).unwrap();
        assert_eq!(
            explicit.files[explicit.index].file_name().unwrap(),
            "notes.txt"
        );
    }
    #[test]
    fn empty_or_missing_directories_return_errors() {
        let dir = tempfile::tempdir().unwrap();
        assert!(Album::open(dir.path()).is_err());
        assert!(Album::open(&dir.path().join("missing")).is_err());
    }

    #[test]
    fn snapshots_share_paths_but_keep_independent_selection() {
        let dir = tempfile::tempdir().unwrap();
        let a = dir.path().join("a.png");
        let b = dir.path().join("b.png");
        fs::write(&a, b"a").unwrap();
        fs::write(&b, b"b").unwrap();
        let mut cache = AlbumCache::default();
        let first = cache.open(&a, false).unwrap();
        let second = cache.open(&b, false).unwrap();
        assert!(Arc::ptr_eq(&first.files, &second.files));
        assert_ne!(first.index, second.index);
    }

    #[test]
    fn snapshots_refresh_on_change_timeout_or_explicit_reload() {
        let dir = tempfile::tempdir().unwrap();
        let a = dir.path().join("a.png");
        fs::write(&a, b"a").unwrap();
        let mut cache = AlbumCache::default();
        let first = cache.open(&a, false).unwrap();
        fs::write(dir.path().join("b.png"), b"b").unwrap();
        // Inject a known-old timestamp to make invalidation independent of the
        // filesystem's directory timestamp resolution during this test.
        cache.snapshot.as_mut().unwrap().modified = SystemTime::UNIX_EPOCH;
        let changed = cache.open(&a, false).unwrap();
        assert_eq!(changed.files.len(), 2);
        assert!(!Arc::ptr_eq(&first.files, &changed.files));
        cache.snapshot.as_mut().unwrap().scanned = Instant::now() - Duration::from_secs(4);
        let expired = cache.open(&a, false).unwrap();
        assert!(!Arc::ptr_eq(&changed.files, &expired.files));
        let forced = cache.open(&a, true).unwrap();
        assert!(!Arc::ptr_eq(&expired.files, &forced.files));
        fs::remove_file(&a).unwrap();
        assert!(cache.open(&a, false).is_err());
    }
}
