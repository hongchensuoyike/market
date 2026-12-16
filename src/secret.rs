//! The platform's credential store: where the R2 token lives between launches.
//!
//! The data directory holds the account, the revision and the dirty flag and nothing else, so a
//! copy of it is not a copy of the token. The two S3 keys go here instead: Windows Credential
//! Manager (a per-user, DPAPI-encrypted vault), the Keychain on macOS and iOS, the Secret Service
//! (GNOME Keyring, KWallet) on Linux, and the Android Keystore on Android, where `android` seals
//! the bytes with a key the Keystore never hands out and keeps the result in the app's private
//! sandbox beside `r2.json`.
//!
//! Every call blocks and the store can show a system prompt. The one read is part of startup
//! (`sync::load`, before the window exists); a write and the delete run on a worker. A headless
//! run and a test never reach the person's store: Rune hands a headless process an in-memory
//! store, and a test gets `Credentials::memory` through the seam below.

#[cfg(not(target_os = "android"))]
use std::io;

use serde::{Deserialize, Serialize};

#[cfg(target_os = "android")]
mod android;
#[cfg(target_os = "android")]
pub use android::{forget, load, save};
#[cfg(all(target_os = "macos", not(test)))]
mod macos;

/// One credential, one service: the account name beside it is the Cloudflare account id, which
/// is what a credential manager shows for the entry.
pub const SERVICE: &str = "dev.market.r2";

/// The token half of the saved config: the two S3 keys. `Debug` never shows either of them.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Token {
    pub access_key: String,
    pub secret: String,
}

impl std::fmt::Debug for Token {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Token")
            .field("access_key", &"<redacted>")
            .field("secret", &"<redacted>")
            .finish()
    }
}

/// The platform's store: Credential Manager, Keychain or Secret Service.
#[cfg(all(not(test), not(target_os = "android")))]
fn store() -> rune::credentials::Credentials {
    rune::credentials::Credentials::system()
}

/// A test gets a store of its own: `cargo test` builds Rune without `cfg(test)`, so its
/// `Credentials::system()` would be the person's real vault.
#[cfg(all(test, not(target_os = "android")))]
fn store() -> rune::credentials::Credentials {
    static TEST: std::sync::OnceLock<rune::credentials::Credentials> = std::sync::OnceLock::new();
    TEST.get_or_init(rune::credentials::Credentials::memory).clone()
}

/// The stored token, or `None` when the entry is missing or unreadable.
#[cfg(not(target_os = "android"))]
pub fn load() -> Option<Token> {
    let found = store().read(SERVICE).ok().flatten()?;
    // A test uses the in-memory store and must never raise a system prompt.
    #[cfg(all(target_os = "macos", not(test)))]
    if !macos::confirm_access() {
        return None;
    }
    serde_json::from_slice(found.secret()).ok()
}

/// Keep the token for `account`. A failed write leaves whatever the service held before.
#[cfg(not(target_os = "android"))]
pub fn save(account: &str, token: &Token) -> io::Result<()> {
    let json = serde_json::to_vec(token).map_err(io::Error::other)?;
    store().write(SERVICE, account, &json).map_err(failed)
}

/// Drop the entry. Another device's copy is untouched; this only forgets this device's.
#[cfg(not(target_os = "android"))]
pub fn forget() -> io::Result<()> {
    store().delete(SERVICE).map(|_| ()).map_err(failed)
}

#[cfg(not(target_os = "android"))]
fn failed(error: rune::credentials::CredentialError) -> io::Error {
    io::Error::other(error.to_string())
}

/// The Android half: `JNI_OnLoad` hands `on_load` the Java VM before Rune sees the same load, so
/// the Kotlin helper behind the Keystore can be bound while the app's class loader is current.
#[cfg(target_os = "android")]
pub fn android_on_load(vm: *mut std::ffi::c_void) {
    android::on_load(vm);
}
