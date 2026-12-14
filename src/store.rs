//! The data directory and the one atomic-write helper the prefs file uses.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

#[cfg(all(not(test), not(target_os = "android"), not(target_os = "ios")))]
pub fn data_dir() -> Option<PathBuf> {
    dirs::data_dir().map(|dir| dir.join("market"))
}

/// iOS has no XDG base directory: the app container's Application Support folder is where the
/// system expects an app's data and where an overwrite install of the same bundle id keeps it.
#[cfg(all(not(test), target_os = "ios"))]
pub fn data_dir() -> Option<PathBuf> {
    let base = std::env::var_os("HOME")
        .map(PathBuf::from)
        .map(|home| home.join("Library").join("Application Support"))
        .unwrap_or_else(std::env::temp_dir);
    Some(base.join("market"))
}

/// Android's private sandbox: `/data/user/0/<package>/files/market`.
#[cfg(all(not(test), target_os = "android"))]
pub fn data_dir() -> Option<PathBuf> {
    let package = std::fs::read("/proc/self/cmdline")
        .ok()
        .and_then(|raw| {
            raw.split(|byte| *byte == 0)
                .next()
                .map(|name| String::from_utf8_lossy(name).into_owned())
        })
        .filter(|name| !name.is_empty())?;
    let package = package.split(':').next().unwrap_or(&package);
    Some(PathBuf::from(format!("/data/user/0/{package}/files/market")))
}

#[cfg(test)]
pub fn data_dir() -> Option<PathBuf> {
    None
}

pub fn write_atomic(path: &Path, text: &str) -> io::Result<()> {
    write_bytes(path, text.as_bytes())
}

/// The same write for a file that is not text: Android's sealed token.
#[cfg(target_os = "android")]
pub fn write_atomic_bytes(path: &Path, bytes: &[u8]) -> io::Result<()> {
    write_bytes(path, bytes)
}

fn write_bytes(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let nonce = NEXT.fetch_add(1, Ordering::Relaxed);
    let temp = path.with_extension(format!("json.tmp-{nonce}"));
    fs::write(&temp, bytes)?;
    match fs::rename(&temp, path) {
        Ok(()) => Ok(()),
        Err(error) => {
            let _ = fs::remove_file(&temp);
            Err(error)
        }
    }
}
