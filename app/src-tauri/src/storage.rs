use crate::error::AppError;
use isideload::util::{keyring_storage::KeyringStorage, storage::SideloadingStorage};
use std::sync::{
    Mutex,
    atomic::{AtomicU64, Ordering},
};

pub const SERVICE: &str = "dev.iresign.desktop.v1";

static PROBE_LOCK: Mutex<()> = Mutex::new(());
static PROBE_SEQ: AtomicU64 = AtomicU64::new(0);

pub fn protected_storage() -> Result<Box<dyn SideloadingStorage>, AppError> {
    let _guard = PROBE_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let key = format!(
        "availability-probe-{}-{}",
        std::process::id(),
        PROBE_SEQ.fetch_add(1, Ordering::Relaxed)
    );
    let entry = keyring::Entry::new(SERVICE, &key).map_err(|_| AppError::storage())?;
    let expected = b"iReSign storage check";
    entry
        .set_secret(expected)
        .map_err(|_| AppError::storage())?;
    let actual = entry.get_secret();
    let deleted = entry.delete_credential();
    let actual = actual.map_err(|_| AppError::storage())?;
    deleted.map_err(|_| AppError::storage())?;
    if actual != expected {
        return Err(AppError::storage());
    }
    // No FsStorage feature or plaintext fallback. No upstream namespace is read.
    Ok(Box::new(KeyringStorage::new(SERVICE.to_string())))
}
