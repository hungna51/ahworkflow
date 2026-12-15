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
    pub fn parse(json: &str) -> Result<Manifest, UpdateError> {
        let bad = |m: String| UpdateError::BadManifest(m);
        let v: serde_json::Value =
            serde_json::from_str(json).map_err(|e| bad(format!("not JSON: {e}")))?;
        let obj = v
            .as_object()
            .ok_or_else(|| bad("not a JSON object".into()))?;
        let text = |name: &str| -> Result<String, UpdateError> {
            match obj.get(name).and_then(|x| x.as_str()) {
                Some(s) if !s.is_empty() => Ok(s.to_owned()),
                _ => Err(bad(format!("missing or empty field `{name}`"))),
            }
        };
        let sha256 = text("sha256")?.to_ascii_lowercase();
        if sha256.len() != 64 || !sha256.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(bad("field `sha256` is not 64 hex characters".into()));
        }
        Ok(Manifest {
            version: text("version")?,
            pub_date: obj
                .get("pub_date")
                .and_then(|x| x.as_str())
                .map(str::to_owned),
            notes: obj
                .get("notes")
                .and_then(|x| x.as_str())
                .unwrap_or_default()
                .to_owned(),
            url: text("url")?,
            sha256,
            signature: text("signature")?,
        })
    }
}

/// True when `latest` is strictly newer than `current` (SemVer, optional `v` prefix).
pub fn is_newer(current: &str, latest: &str) -> Result<bool, UpdateError> {
    let parse = |s: &str| {
        semver::Version::parse(s.strip_prefix('v').unwrap_or(s))
            .map_err(|_| UpdateError::BadVersion(s.to_owned()))
    };
    Ok(parse(latest)? > parse(current)?)
}

/// Fetches `url` (follows redirects) and returns the manifest when it is newer than `current`.
pub fn check(current: &str, url: &str, timeout: Duration) -> Result<Option<Manifest>, UpdateError> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .timeout_global(Some(timeout))
        .build()
        .into();
    let mut resp = agent.get(url).call().map_err(net_error)?;
    let status = resp.status().as_u16();
    if status != 200 {
        return Err(UpdateError::Http(status));
    }
    let text = resp.body_mut().read_to_string().map_err(net_error)?;
    let manifest = Manifest::parse(&text)?;
    Ok(is_newer(current, &manifest.version)?.then_some(manifest))
}

fn net_error(e: ureq::Error) -> UpdateError {
    UpdateError::Network(e.to_string())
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
