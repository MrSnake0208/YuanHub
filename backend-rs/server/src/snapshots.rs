use async_trait::async_trait;
use sha2::{Digest, Sha256};
use std::{fs, path::Path, sync::{Arc, Mutex}};
use yuanhub_application::system::{ShareState, Snapshots};

pub enum StateStore {
    Local(ShareState),
    Managed(Arc<Mutex<Option<ShareState>>>),
}

fn read(dir: &Path, highest: &Mutex<Option<ShareState>>) -> Option<ShareState> {
    let mut previous = highest.lock().ok()?;
    let file = dir.join("share-content-epoch");
    let proof = dir.join("share-content.sha256");
    let lock = dir.join("share-content.lock");
    let size = |path: &Path| {
        let meta = fs::symlink_metadata(path).ok()?;
        meta.is_file().then_some(meta.len())
    };
    if size(&file)? > 2048 || size(&proof)? != 64 {
        return None;
    }
    size(&lock)?;
    let bytes = fs::read(file).ok()?;
    if bytes.len() > 2048 || hex::encode(Sha256::digest(&bytes)) != fs::read_to_string(proof).ok()? {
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
