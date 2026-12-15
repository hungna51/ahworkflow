//! Self-update: read `latest.json`, compare versions, download, verify, build
//! the install command. No UI here; the app wires it up.
//! See `docs/specs/G6-cap-nhat-tu-dong/plan.md` sections 1 to 3.
//!
//! G6 step 7: every body is `todo!()` so the locked tests (`tests/u*.rs`) compile and fail.

use std::fmt;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// What `latest.json` says about the newest release.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Manifest {
    pub version: String,
    /// RFC 3339 date, if the file has one.
    pub pub_date: Option<String>,
    pub notes: String,
    pub url: String,
    /// 64 hex characters, lower case.
    pub sha256: String,
    /// Content of the `.minisig` file.
    pub signature: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateError {
    /// `latest.json` is broken; the text names the field or the problem.
    BadManifest(String),
    /// A version string is not SemVer.
    BadVersion(String),
    /// No connection, timeout, or a broken transfer.
    Network(String),
    /// The server answered with this status.
    Http(u16),
    Io(String),
    HashMismatch,
    BadSignature,
}

impl fmt::Display for UpdateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for UpdateError {}

impl Manifest {
    /// Reads `latest.json`. Unknown fields are ignored; `notes` and `pub_date` are optional.
    pub fn parse(_json: &str) -> Result<Manifest, UpdateError> {
        todo!("G6 T2")
    }
}

/// True when `latest` is strictly newer than `current` (SemVer, optional `v` prefix).
pub fn is_newer(_current: &str, _latest: &str) -> Result<bool, UpdateError> {
    todo!("G6 T2")
}

/// Fetches `url` (follows redirects) and returns the manifest when it is newer than `current`.
pub fn check(
    _current: &str,
    _url: &str,
    _timeout: Duration,
) -> Result<Option<Manifest>, UpdateError> {
    todo!("G6 T2")
}

/// Downloads `manifest.url` into `dir` (created if missing). On any error no file is left behind.
pub fn download(_manifest: &Manifest, _dir: &Path) -> Result<PathBuf, UpdateError> {
    todo!("G6 T3")
}

/// A downloaded file whose SHA-256 and minisign signature were both checked.
/// Cannot be built from a bare path: only [`verify`] makes one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Verified {
    path: PathBuf,
}

impl Verified {
    pub fn path(&self) -> &Path {
        &self.path
    }
}

/// Checks the SHA-256 first, then the minisign signature against `pubkey`
/// (the base64 line of the public key).
pub fn verify(_file: &Path, _manifest: &Manifest, _pubkey: &str) -> Result<Verified, UpdateError> {
    todo!("G6 T3")
}

/// The detached command that installs `file` silently and then starts `exe` again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallCommand {
    pub program: String,
    pub args: Vec<String>,
}

pub fn install_command(_file: &Verified, _exe: &Path) -> InstallCommand {
    todo!("G6 T3")
}
