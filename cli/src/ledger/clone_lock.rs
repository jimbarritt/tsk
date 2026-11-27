use std::collections::HashMap;
use std::fs::{File, OpenOptions};
use std::os::unix::io::AsRawFd;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub const LOCK_WAIT_VAR: &str = "TSK_PUSH_LOCK_SECS";
const DEFAULT_LOCK_WAIT_SECS: u64 = 60;
pub const LOCK_FILE: &str = "push.lock";

static READER: AtomicBool = AtomicBool::new(false);
static INHERITED: AtomicBool = AtomicBool::new(false);

struct Held {
    _file: File,
    count: usize,
}

static HELD: Mutex<Option<HashMap<PathBuf, Held>>> = Mutex::new(None);

pub fn set_reader() {
    READER.store(true, Ordering::SeqCst);
}

pub fn is_writer() -> bool {
    !READER.load(Ordering::SeqCst)
}

pub fn set_inherited() {
    INHERITED.store(true, Ordering::SeqCst);
}

pub fn lock_path(db: &Path) -> PathBuf {
    db.parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."))
        .join(LOCK_FILE)
}

#[derive(Debug)]
pub struct CloneLock {
    path: Option<PathBuf>,
}

impl Drop for CloneLock {
    fn drop(&mut self) {
        let Some(path) = self.path.take() else {
            return;
        };
        let mut held = HELD.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(map) = held.as_mut() {
            if let Some(entry) = map.get_mut(&path) {
                entry.count -= 1;
                if entry.count == 0 {
                    map.remove(&path);
                }
            }
        }
    }
}

fn open(path: &Path) -> Result<File, String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)
            .map_err(|e| format!("error: could not create {}: {}", dir.display(), e))?;
    }
    OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(false)
        .open(path)
        .map_err(|e| format!("error: could not open {}: {}", path.display(), e))
}

fn try_flock(file: &File) -> bool {
    unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) == 0 }
}

fn wait_secs() -> u64 {
    std::env::var(LOCK_WAIT_VAR)
        .ok()
        .and_then(|v| v.trim().parse::<u64>().ok())
        .unwrap_or(DEFAULT_LOCK_WAIT_SECS)
}

#[cfg(test)]
pub fn holds(db: &Path) -> bool {
    if INHERITED.load(Ordering::SeqCst) {
        return true;
    }
    let held = HELD.lock().unwrap_or_else(|e| e.into_inner());
    held.as_ref()
        .is_some_and(|map| map.contains_key(&lock_path(db)))
}

pub fn take(db: &Path) -> Result<CloneLock, String> {
    if INHERITED.load(Ordering::SeqCst) {
        return Ok(CloneLock { path: None });
    }
    take_file(&lock_path(db))
}

pub fn take_file(path: &Path) -> Result<CloneLock, String> {
    let path = path.to_path_buf();
    {
        let mut held = HELD.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(entry) = held.get_or_insert_with(HashMap::new).get_mut(&path) {
            entry.count += 1;
            return Ok(CloneLock { path: Some(path) });
        }
    }
    let file = open(&path)?;
    let end = Instant::now() + Duration::from_secs(wait_secs());
    let mut pause = Duration::from_millis(2);
    while !try_flock(&file) {
        if Instant::now() >= end {
            return Err(format!(
                "error: another tsk process (a push or a write, say) holds {}.\n       Try again when it ends",
                path.display()
            ));
        }
        std::thread::sleep(pause);
        pause = (pause * 2).min(Duration::from_millis(20));
    }
    let mut held = HELD.lock().unwrap_or_else(|e| e.into_inner());
    held.get_or_insert_with(HashMap::new).insert(
        path.clone(),
        Held {
            _file: file,
            count: 1,
        },
    );
    Ok(CloneLock { path: Some(path) })
}

pub fn held_fd(db: &Path) -> Option<i32> {
    let held = HELD.lock().unwrap_or_else(|e| e.into_inner());
    held.as_ref()
        .and_then(|map| map.get(&lock_path(db)))
        .map(|entry| entry._file.as_raw_fd())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store_in(dir: &Path) -> PathBuf {
        let db = dir.join("ledger-db");
        std::fs::create_dir_all(&db).unwrap();
        db
    }

    fn free_to_another_descriptor(db: &Path) -> bool {
        let file = open(&lock_path(db)).unwrap();
        try_flock(&file)
    }

    #[test]
    fn a_hold_excludes_another_descriptor_until_it_drops() {
        let dir = tempfile::tempdir().unwrap();
        let db = store_in(dir.path());
        let lock = take(&db).unwrap();
        assert!(holds(&db));
        assert!(!free_to_another_descriptor(&db));
        drop(lock);
        assert!(!holds(&db));
        assert!(free_to_another_descriptor(&db));
    }

    #[test]
    fn the_lock_is_reentrant_and_ends_with_the_last_hold() {
        let dir = tempfile::tempdir().unwrap();
        let db = store_in(dir.path());
        let outer = take(&db).unwrap();
        let inner = take(&db).unwrap();
        drop(outer);
        assert!(holds(&db));
        assert!(!free_to_another_descriptor(&db));
        drop(inner);
        assert!(free_to_another_descriptor(&db));
    }

    #[test]
    fn a_file_lock_is_shared_by_two_stores_that_name_the_same_file() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("migrate.lock");
        let first = take_file(&file).unwrap();
        let again = take_file(&file).unwrap();
        let other = open(&file).unwrap();
        assert!(!try_flock(&other));
        drop(first);
        assert!(!try_flock(&other));
        drop(again);
        assert!(try_flock(&other));
    }

    #[test]
    fn two_clones_of_one_home_share_one_lock() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path().join("ledgers").join("work-api");
        let a = home.join("ledger-db");
        std::fs::create_dir_all(&a).unwrap();
        let b = home.join("..").join("work-api").join("ledger-db");
        let lock = take(&a).unwrap();
        let other = open(&lock_path(&b)).unwrap();
        assert!(!try_flock(&other));
        drop(lock);
        let deadline = Instant::now() + Duration::from_secs(5);
        while !try_flock(&other) {
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    #[test]
    fn the_lock_file_is_the_push_lock_beside_the_store() {
        let dir = tempfile::tempdir().unwrap();
        let db = store_in(dir.path());
        assert_eq!(lock_path(&db), dir.path().join("push.lock"));
    }
}
