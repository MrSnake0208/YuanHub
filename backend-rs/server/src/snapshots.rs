use async_trait::async_trait;
use sha2::{Digest, Sha256};
use std::{fs, io::Read, path::Path, sync::{Arc, Mutex}};
use yuanhub_application::system::{ShareState, Snapshots};
use rustix::fs::{FlockOperation, OFlags, Mode, fcntl_lock, open};

// POSIX record locks are process-scoped. Closing *any* descriptor for this
// inode releases the lock, so open once and serialize last-close with entry.
static READERS: Mutex<(usize, Option<fs::File>)> = Mutex::new((0, None));
struct Lease;

fn regular(path: &Path) -> Option<fs::File> {
    let fd = open(path, OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC | OFlags::NONBLOCK, Mode::empty()).ok()?;
    let file = fs::File::from(fd);
    file.metadata().ok()?.is_file().then_some(file)
}

impl Lease {
    fn enter() -> Option<Self> {
        let mut readers = READERS.lock().ok()?;
        if readers.0 == 0 {
            let file = regular(Path::new("shared/state/share-content.lock"))?;
            fcntl_lock(&file, FlockOperation::NonBlockingLockShared).ok()?;
            readers.1 = Some(file);
        }
        readers.0 += 1;
        Some(Self)
    }
}

impl Drop for Lease {
    fn drop(&mut self) {
        let mut readers = READERS.lock().unwrap_or_else(|e| e.into_inner());
        readers.0 -= 1;
        if readers.0 == 0 { readers.1 = None; }
    }
}

pub enum StateStore {
    Local(ShareState),
    Managed(Arc<Mutex<Option<ShareState>>>),
}

fn read(dir: &Path, highest: &Mutex<Option<ShareState>>) -> Option<ShareState> {
    let mut previous = highest.lock().ok()?;
    let file = dir.join("share-content-epoch");
    let proof = dir.join("share-content.sha256");
    let lock = dir.join("share-content.lock");
    if !fs::symlink_metadata(lock).ok()?.is_file() { return None; }
    let mut bytes = Vec::new();
    let mut checksum = String::new();
    regular(&file)?.take(2049).read_to_end(&mut bytes).ok()?;
    regular(&proof)?.take(65).read_to_string(&mut checksum).ok()?;
    if bytes.len() > 2048 || !bytes.trim_ascii_start().starts_with(b"{")
        || hex::encode(Sha256::digest(&bytes)) != checksum
    {
        return None;
    }
    // Deserializing directly to the struct rejects duplicate fields and extra tokens.
    let state: ShareState = serde_json::from_slice(&bytes).ok()?;
    if !state.valid_after(*previous) {
        return None;
    }
    *previous = Some(state);
    Some(state)
}

#[async_trait]
impl Snapshots for StateStore {
    async fn enter(&self) -> Option<Box<dyn Send + Sync>> {
        match self {
            Self::Local(_) => Some(Box::new(())),
            Self::Managed(_) => Some(Box::new(tokio::task::spawn_blocking(Lease::enter).await.ok()??)),
        }
    }

    async fn snapshot(&self) -> Option<ShareState> {
        match self {
            Self::Local(state) => Some(*state),
            Self::Managed(highest) => {
                let highest = highest.clone();
                tokio::task::spawn_blocking(move || read(Path::new("shared/state"), &highest)).await.ok()?
            }
        }
    }
}
