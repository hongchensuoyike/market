//! The data directory and the one atomic-write helper the prefs file uses.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

#[cfg(all(not(test), not(target_os = "android")))]
pub fn data_dir() -> Option<PathBuf> {
    directories::ProjectDirs::from("", "", "market")
        .map(|dirs| dirs.data_dir().to_path_buf())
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
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let nonce = NEXT.fetch_add(1, Ordering::Relaxed);
    let temp = path.with_extension(format!("json.tmp-{nonce}"));
    fs::write(&temp, text)?;
    match fs::rename(&temp, path) {
        Ok(()) => Ok(()),
        Err(error) => {
            let _ = fs::remove_file(&temp);
            Err(error)
        }
    }
}
