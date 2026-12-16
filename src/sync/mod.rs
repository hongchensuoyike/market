//! The watchlist on Cloudflare R2: one JSON object, signed into the bucket's S3 endpoint.
//!
//! Every write uploads the whole list with a new random revision. Every read compares the
//! object's revision with the one this device last wrote or adopted; a different one is
//! downloaded over the local list, so the last writer wins and every device converges on it.
//! The bucket and the object are created the first time a device connects.
//!
//! `r2.json` holds the account, the revision and the dirty flag. The token itself is a secret and
//! lives in the platform's credential store (`crate::secret`), never in the data directory.
//!
//! # Who writes, who reads, and which upload wins
//!
//! Both devices compare the revision in `R2Config::rev` — this device's copy of the object's
//! random suffix — with the object's own:
//!
//! - **Local change** (add, remove, clear, reorder): with a token saved, the app marks `dirty`
//!   in memory and in `r2.json`, takes a push slot (`claim_push`) and queues `Push`. The job
//!   uploads the whole list under `new_rev()`; the answer's revision becomes this device's
//!   `rev` and clears `dirty`.
//! - **Periodic check** (`State::schedule_sync`, every `PERIOD`): `Push` when `dirty` is set (a
//!   change still not uploaded), otherwise `Read`. A `Read` whose revision differs from the
//!   saved `rev` downloads the object and replaces the local list; an equal revision changes
//!   nothing. An object that is missing (or a bucket that went away) is created and this
//!   device's list written into it.
//! - **Connect** (`SyncOp::Connect`): like a `Read`, then stores the token only after R2
//!   answered and the platform store accepted it.
//!
//! Ordering invariants:
//!
//! - `PUSH_SEQ` + `WRITE_LOCK` in `execute`: only the newest queued `Push` may write, so an
//!   older body can never land after a newer one; a superseded job returns `Ok(None)` and the
//!   app changes nothing for it.
//! - `SAVE_SEQ` + `FILE_LOCK` in `save`/`forget`: only the newest `r2.json` mutation reaches
//!   disk, so a queued save cannot bring the file back after a delete.
//! - `dirty` is persisted before the push; a failed push leaves it set, so the next run uploads
//!   before its first read instead of reading over the unsent change.

pub mod sigv4;

use std::fs;
use std::hash::{BuildHasher, Hasher};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use ureq::{Agent, Body};

use crate::model::Watched;
use crate::store;

/// The bucket the app owns. It is not a setting: one build points every device at one place,
/// and the first connection creates it. R2 accepts only lowercase letters, digits and dashes.
pub const BUCKET: &str = "market";
/// The one object in it: the whole watchlist.
pub const OBJECT_KEY: &str = "watchlist.json";
/// How often an idle device asks R2 whether another one wrote.
pub const PERIOD: f64 = 30.0;
/// R2 signs with region `auto`; the service is always `s3`.
const REGION: &str = "auto";
/// A watchlist object is a few kilobytes; this only stops a foreign object from filling memory.
const MAX_BODY: u64 = 2 * 1024 * 1024;
/// More rows than any watchlist has; a hostile object cannot make the list unbounded.
const MAX_ROWS: usize = 5_000;

/// What the settings form asks for and what the app keeps afterwards. The revision is this
/// device's copy of the random suffix the object carries. The token half is in memory here and in
/// the platform's credential store on disk; `r2.json` carries only the rest (`Saved`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct R2Config {
    pub account: String,
    pub access_key: String,
    pub secret: String,
    pub rev: String,
    /// Set when the local list changed but was not uploaded yet — a failed push, or the app
    /// closing mid-change. The next run uploads before it reads, so a change never sits local.
    pub dirty: bool,
}

impl R2Config {
    /// Trim what the user pasted.
    pub fn tidy(mut self) -> Self {
        self.account = self.account.trim().to_ascii_lowercase();
        self.access_key = self.access_key.trim().to_string();
        self.secret = self.secret.trim().to_string();
        self
    }

    /// Whether the three fields could be a real R2 token. Checked before a request, so a blank
    /// or truncated paste says so at once instead of after a round trip.
    pub fn is_complete(&self) -> bool {
        self.account.len() == 32
            && self.account.bytes().all(|b| b.is_ascii_hexdigit())
            && !self.access_key.is_empty()
            && self.access_key.bytes().all(|b| b.is_ascii_graphic())
            && !self.secret.is_empty()
            && self.secret.bytes().all(|b| b.is_ascii_graphic())
    }

    /// The credentials alone: what a request is signed with.
    fn token(&self) -> (String, String, String) {
        (self.account.clone(), self.access_key.clone(), self.secret.clone())
    }
}

/// What a queued job does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SyncOp {
    /// Prove the form's token and keep it. R2 answers first, then the token reaches the
    /// platform's credential store, so a token this device cannot keep is never called saved.
    Connect,
    /// Read the object — on every tick. When it is not there (a fresh account, or a bucket
    /// someone deleted) the bucket is created and this device's list is uploaded into it, so the
    /// first run needs no separate setup step.
    Read,
    /// A local change: upload the whole list under a new revision.
    Push,
}

/// What R2 answered. `Ok(None)` is a push another, newer one made pointless: nothing was
/// written and nothing should land.
pub struct SyncOutcome {
    pub op: SyncOp,
    /// The credentials the job ran with, carrying the revision it started from.
    pub config: R2Config,
    pub result: Result<Option<Remote>, R2Error>,
}

/// The object's contents, as this device reads them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Remote {
    pub rev: String,
    pub rows: Vec<Watched>,
}

#[derive(Serialize, Deserialize)]
struct Document {
    /// The random suffix: a new value on every upload.
    rev: String,
    watched: Vec<Watched>,
}

/// The object's bytes for one upload.
pub fn encode(rev: &str, rows: &[Watched]) -> Result<Vec<u8>, R2Error> {
    let document = Document {
        rev: rev.to_string(),
        watched: rows.to_vec(),
    };
    serde_json::to_vec(&document).map_err(|_| R2Error::Parse)
}

/// Read one downloaded object, or say why it is not one of ours.
pub fn decode(bytes: &[u8]) -> Result<Remote, R2Error> {
    let document: Document = serde_json::from_slice(bytes).map_err(|_| R2Error::Parse)?;
    if document.rev.is_empty() || document.watched.len() > MAX_ROWS {
        return Err(R2Error::Parse);
    }
    Ok(Remote {
        rev: document.rev,
        rows: document.watched,
    })
}

/// Why a request did not do what it was asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum R2Error {
    /// The four fields cannot be a token.
    Fields,
    /// 401/403: wrong key, or a token without access to this bucket.
    Auth,
    /// The object or bucket is not there (only ever a step in a retry, never a final answer).
    Missing,
    /// 409: the bucket already exists, which is what a create wanted anyway.
    Exists,
    /// The object is not a watchlist this build can read.
    Parse,
    /// The platform's credential store would not take the token, so it could not be saved.
    Store,
    Timeout,
    Rate,
    Network,
    Http(u16),
}

impl R2Error {
    pub fn text(self) -> String {
        match self {
            R2Error::Fields => crate::t!("sync.error.fields").to_string(),
            R2Error::Auth => crate::t!("sync.error.auth").to_string(),
            R2Error::Missing => crate::tf!("error.http", &[("code", &404)]),
            R2Error::Exists => crate::tf!("error.http", &[("code", &409)]),
            R2Error::Parse => crate::t!("sync.error.parse").to_string(),
            R2Error::Store => crate::t!("sync.error.store").to_string(),
            R2Error::Timeout => crate::t!("error.timeout").to_string(),
            R2Error::Rate => crate::t!("error.rate").to_string(),
            R2Error::Network => crate::t!("error.network").to_string(),
            R2Error::Http(code) => {
                crate::tf!("error.http", &[("code", &code)])
            }
        }
    }
}

fn path() -> Option<PathBuf> {
    store::data_dir().map(|dir| dir.join("r2.json"))
}

/// What `r2.json` holds: enough for a restart to find the token in the platform's store and to
/// compare this device's revision. The two S3 keys are not part of it, so a copy of the data
/// directory is not a copy of the token.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Saved {
    account: String,
    #[serde(default)]
    rev: String,
    #[serde(default)]
    dirty: bool,
}

/// The exact bytes `r2.json` holds for one config.
pub(crate) fn file_text(config: &R2Config) -> Result<String, serde_json::Error> {
    serde_json::to_string_pretty(&Saved {
        account: config.account.clone(),
        rev: config.rev.clone(),
        dirty: config.dirty,
    })
}

/// The saved credentials, or `None` when the form is still to be filled in. A file whose token
/// the store no longer has is the form again: there is nothing to sign a request with.
pub fn load() -> Option<R2Config> {
    let path = path()?;
    let text = fs::read_to_string(&path).ok()?;
    let Ok(saved) = serde_json::from_str::<Saved>(&text) else {
        // An older file carried the token itself, in plaintext, and a corrupt one is no better.
        // Neither gets a decoder: the file is dropped and the form filled in again.
        let _ = fs::remove_file(&path);
        return None;
    };
    let token = crate::secret::load()?;
    let config = R2Config {
        account: saved.account,
        access_key: token.access_key,
        secret: token.secret,
        rev: saved.rev,
        dirty: saved.dirty,
    };
    config.is_complete().then_some(config)
}

/// Serializes every `r2.json` mutation, so a save that lost the race cannot undo a delete.
static FILE_LOCK: Mutex<()> = Mutex::new(());
/// The newest r2.json mutation. A save or a delete that finds a newer one does nothing.
static SAVE_SEQ: AtomicU64 = AtomicU64::new(0);

/// Reserve the newest slot for an `r2.json` mutation about to be queued.
pub fn claim_save() -> u64 {
    SAVE_SEQ.fetch_add(1, Ordering::SeqCst) + 1
}

/// Write the file, unless a later mutation (a delete, or another save) took the slot while this
/// one waited. Only the newest mutation reaches the disk.
pub fn save(config: &R2Config, seq: u64) -> std::io::Result<()> {
    let _file = FILE_LOCK.lock().unwrap_or_else(|poison| poison.into_inner());
    if SAVE_SEQ.load(Ordering::SeqCst) != seq {
        return Ok(());
    }
    let Some(path) = path() else {
        return Ok(());
    };
    let text = file_text(config)
        .map_err(|error| std::io::Error::new(std::io::ErrorKind::InvalidData, error))?;
    store::write_atomic(&path, &text)
}

/// Put the token in the platform's credential store. Only the connect job calls this, after R2
/// answered: the token reaches the store once it is known to work, and the card is only drawn
/// once the store took it.
pub fn save_token(config: &R2Config) -> std::io::Result<()> {
    if path().is_none() {
        return Ok(());
    }
    crate::secret::save(
        &config.account,
        &crate::secret::Token {
            access_key: config.access_key.clone(),
            secret: config.secret.clone(),
        },
    )
}

/// Drop the saved credentials, from the store and from the data directory. The object stays on
/// R2: other devices still read it, and refilling the form adopts it back.
pub fn forget(seq: u64) -> std::io::Result<()> {
    let _file = FILE_LOCK.lock().unwrap_or_else(|poison| poison.into_inner());
    if SAVE_SEQ.load(Ordering::SeqCst) != seq {
        return Ok(());
    }
    let Some(path) = path() else {
        return Ok(());
    };
    // The entry goes even when the file is already gone: a token nothing can reach is the one
    // thing this must not leave behind.
    let stored = crate::secret::forget();
    let removed = match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    };
    stored.and(removed)
}

/// A fresh random revision: 128 bits from the hasher's operating-system seed, so two uploads
/// never share one and no clock or counter has to be trusted.
pub fn new_rev() -> String {
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let seq = SEQ.fetch_add(1, Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_nanos() as u64);
    let mut first = std::collections::hash_map::RandomState::new().build_hasher();
    first.write_u64(nanos);
    first.write_u64(seq);
    let mut second = std::collections::hash_map::RandomState::new().build_hasher();
    second.write_u64(seq);
    second.write_u64(nanos);
    format!("{:016x}{:016x}", first.finish(), second.finish())
}

#[cfg(test)]
mod saved_tests {
    use super::Saved;

    #[test]
    fn a_file_that_still_carries_the_token_is_not_read_as_the_saved_shape() {
        let old = r#"{"account":"0123456789abcdef0123456789abcdef","access_key":"AKIAIOSFODNN7EXAMPLE","secret":"wJalrXUtnFEMI","rev":"2f1c8a","dirty":false}"#;
        assert!(
            serde_json::from_str::<Saved>(old).is_err(),
            "the plaintext file is reset, never decoded"
        );
        let saved: Saved = serde_json::from_str(
            r#"{"account":"0123456789abcdef0123456789abcdef","rev":"2f1c8a","dirty":true}"#,
        )
        .unwrap();
        assert_eq!(saved.rev, "2f1c8a");
        assert!(saved.dirty);
    }
}

/// Which upload is the newest. An upload that lost the race does not write at all, so an old
/// body can never land after a newer one and leave R2 behind this device.
static PUSH_SEQ: AtomicU64 = AtomicU64::new(0);
static WRITE_LOCK: Mutex<()> = Mutex::new(());

/// Claim the newest slot for an upload about to be queued.
pub fn claim_push() -> u64 {
    PUSH_SEQ.fetch_add(1, Ordering::SeqCst) + 1
}

/// Run one job off the UI thread.
pub fn run(op: SyncOp, config: R2Config, rows: Vec<Watched>, seq: u64) -> SyncOutcome {
    let result = execute(op, &config, &rows, seq);
    SyncOutcome {
        op,
        config,
        result,
    }
}

fn execute(
    op: SyncOp,
    config: &R2Config,
    rows: &[Watched],
    seq: u64,
) -> Result<Option<Remote>, R2Error> {
    let r2 = R2::new(config);
    let remote = match op {
        SyncOp::Connect | SyncOp::Read => match r2.read()? {
            Some(remote) => remote,
            // Nothing there yet, or the bucket itself went away: this device puts its list back.
            None => {
                r2.ensure_bucket()?;
                r2.write(&new_rev(), rows)?
            }
        },
        SyncOp::Push => {
            // One write at a time, and only the newest queued upload may be that write.
            let _write = WRITE_LOCK.lock().unwrap_or_else(|poison| poison.into_inner());
            if PUSH_SEQ.load(Ordering::SeqCst) != seq {
                return Ok(None);
            }
            match r2.write(&new_rev(), rows) {
                Err(R2Error::Missing) => {
                    r2.ensure_bucket()?;
                    r2.write(&new_rev(), rows)?
                }
                other => other?,
            }
        }
    };
    if op == SyncOp::Connect {
        // Last, and only for a connect: the token is proven and the store took it, or the form
        // keeps the token and says why it was not kept.
        save_token(config).map_err(|_| R2Error::Store)?;
    }
    Ok(Some(remote))
}

/// Read the object exactly as it is, without creating anything: the manual check
/// (`live_r2_answers`) uses this, and it must never write.
#[cfg(test)]
pub fn peek(config: &R2Config) -> Result<Option<Remote>, R2Error> {
    R2::new(config).read()
}

/// The bucket's S3 endpoint, one object key.
struct R2 {
    host: String,
    access_key: String,
    secret: String,
}

impl R2 {
    fn new(config: &R2Config) -> Self {
        let (account, access_key, secret) = config.token();
        Self {
            host: format!("{account}.r2.cloudflarestorage.com"),
            access_key,
            secret,
        }
    }

    fn object_path(&self) -> String {
        format!("/{BUCKET}/{OBJECT_KEY}")
    }

    /// Create the bucket when it is not there. An existing one (409) is the same answer.
    fn ensure_bucket(&self) -> Result<(), R2Error> {
        let path = format!("/{BUCKET}");
        match self.send("HEAD", &path, &[], None) {
            Ok(_) => Ok(()),
            Err(R2Error::Missing) => match self.send("PUT", &path, &[], None) {
                Ok(_) | Err(R2Error::Exists) => Ok(()),
                Err(error) => Err(error),
            },
            Err(error) => Err(error),
        }
    }

    fn read(&self) -> Result<Option<Remote>, R2Error> {
        let mut response = match self.send("GET", &self.object_path(), &[], None) {
            Ok(response) => response,
            Err(R2Error::Missing) => return Ok(None),
            Err(error) => return Err(error),
        };
        let text = response
            .body_mut()
            .with_config()
            .limit(MAX_BODY)
            .read_to_string()
            .map_err(|_| R2Error::Network)?;
        decode(text.as_bytes()).map(Some)
    }

    fn write(&self, rev: &str, rows: &[Watched]) -> Result<Remote, R2Error> {
        let body = encode(rev, rows)?;
        self.send(
            "PUT",
            &self.object_path(),
            &body,
            Some("application/json; charset=utf-8"),
        )?;
        Ok(Remote {
            rev: rev.to_string(),
            rows: rows.to_vec(),
        })
    }

    fn send(
        &self,
        method: &str,
        path: &str,
        body: &[u8],
        content_type: Option<&str>,
    ) -> Result<ureq::http::Response<Body>, R2Error> {
        let url = format!("https://{}{}", self.host, path);
        let signed = sigv4::sign(&sigv4::Request {
            method,
            path,
            payload: body,
            host: &self.host,
            region: REGION,
            headers: &[],
            access_key: &self.access_key,
            secret: &self.secret,
            at_ms: now_ms(),
        });
        let mut builder = ureq::http::Request::builder()
            .method(method)
            .uri(&url)
            .header("x-amz-content-sha256", &signed.payload_hash)
            .header("x-amz-date", &signed.amz_date)
            .header("authorization", &signed.authorization);
        if let Some(content_type) = content_type {
            builder = builder.header("content-type", content_type);
        }
        // A body-less request carries no body at all; a PUT carries the object.
        let response = if method == "PUT" {
            let request = builder.body(body).map_err(|_| R2Error::Network)?;
            agent().run(request)
        } else {
            let request = builder.body(()).map_err(|_| R2Error::Network)?;
            agent().run(request)
        };
        response.map_err(map_ureq)
    }
}

/// The one connection pool the sync shares; the feed has its own.
fn agent() -> &'static Agent {
    static AGENT: OnceLock<Agent> = OnceLock::new();
    AGENT.get_or_init(|| {
        let mut builder = Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(20)))
            .user_agent("market/0.1 (personal)");
        if let Some(proxy) = crate::exchanges::proxy_from_env() {
            builder = builder.proxy(Some(proxy));
        }
        builder.build().new_agent()
    })
}

fn map_ureq(error: ureq::Error) -> R2Error {
    match error {
        ureq::Error::StatusCode(401 | 403) => R2Error::Auth,
        ureq::Error::StatusCode(404) => R2Error::Missing,
        ureq::Error::StatusCode(409) => R2Error::Exists,
        ureq::Error::StatusCode(429) => R2Error::Rate,
        ureq::Error::StatusCode(code) => R2Error::Http(code),
        ureq::Error::Timeout(_) => R2Error::Timeout,
        _ => R2Error::Network,
    }
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_millis() as u64)
}
