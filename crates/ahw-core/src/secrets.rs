//! The key store (G5a plan.md §3): API keys saved in Windows Credential Manager, never in
//! a file. A model's key is its environment variable when set, else `model:<id>` in the
//! store ([`resolve_key`]).

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Mutex};

use crate::ai::models::ModelDef;
use crate::ai::provider::ProviderError;
use crate::context::{Context, Registration};

/// The Credential Manager service every key is saved under.
pub const SERVICE: &str = "AHWorkflow";

/// The store could not be read or written; the reason never holds a key.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("kho khóa báo lỗi: {0}")]
pub struct SecretError(pub String);

pub trait SecretStore: Send + Sync {
    fn get(&self, name: &str) -> Result<Option<String>, SecretError>;
    fn set(&self, name: &str, value: &str) -> Result<(), SecretError>;
    /// `true` when there was something to delete.
    fn delete(&self, name: &str) -> Result<bool, SecretError>;
}

/// Keys in memory only: tests, and `AHW_SECRETS=memory`.
#[derive(Default)]
pub struct MemStore(Mutex<HashMap<String, String>>);

impl SecretStore for MemStore {
    fn get(&self, name: &str) -> Result<Option<String>, SecretError> {
        Ok(self.0.lock().expect("poisoned").get(name).cloned())
    }

    fn set(&self, name: &str, value: &str) -> Result<(), SecretError> {
        let mut keys = self.0.lock().expect("poisoned");
        keys.insert(name.to_owned(), value.to_owned());
        Ok(())
    }

    fn delete(&self, name: &str) -> Result<bool, SecretError> {
        Ok(self.0.lock().expect("poisoned").remove(name).is_some())
    }
}

/// Windows Credential Manager, the current Windows account, service [`SERVICE`].
pub struct WinStore;

impl WinStore {
    fn entry(name: &str) -> Result<keyring::Entry, SecretError> {
        keyring::Entry::new(SERVICE, name).map_err(fail)
    }
}

fn fail(e: keyring::Error) -> SecretError {
    SecretError(e.to_string())
}

impl SecretStore for WinStore {
    fn get(&self, name: &str) -> Result<Option<String>, SecretError> {
        match Self::entry(name)?.get_password() {
            Ok(v) => Ok(Some(v)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(fail(e)),
        }
    }

    fn set(&self, name: &str, value: &str) -> Result<(), SecretError> {
        Self::entry(name)?.set_password(value).map_err(fail)
    }

    fn delete(&self, name: &str) -> Result<bool, SecretError> {
        match Self::entry(name)?.delete_credential() {
            Ok(()) => Ok(true),
            Err(keyring::Error::NoEntry) => Ok(false),
            Err(e) => Err(fail(e)),
        }
    }
}

/// [`WinStore`], or a [`MemStore`] when `AHW_SECRETS=memory` (tests that run `ahw`).
pub fn default_store() -> Arc<dyn SecretStore> {
    if std::env::var("AHW_SECRETS").as_deref() == Ok("memory") {
        Arc::new(MemStore::default())
    } else {
        Arc::new(WinStore)
    }
}

/// Provides `store` as the `secrets` service.
pub fn provide(ctx: &Context, store: Arc<dyn SecretStore>) -> Registration {
    ctx.provide("secrets", store)
}

/// The `secrets` service, if one is registered.
pub fn store(ctx: &Context) -> Option<Arc<dyn SecretStore>> {
    ctx.service::<Arc<dyn SecretStore>>("secrets")
        .map(|s| Arc::clone(&*s))
}

/// The store name of a model's key.
pub fn key_name(model_id: &str) -> String {
    format!("model:{model_id}")
}

/// A key. It has no `Display` and its `Debug` is `***`, so it cannot be printed by mistake.
#[derive(Clone, PartialEq, Eq)]
pub struct Secret(String);

impl Secret {
    pub fn new(key: String) -> Self {
        Self(key)
    }

    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("***")
    }
}

/// The key of `def`: its variable when set and not empty (G4), else the stored
/// `model:<id>`. Neither: `MissingKey` naming the variable, or `None` when `def` names no
/// variable (a local endpoint sends no key, as in G4).
pub fn resolve_key(
    def: &ModelDef,
    env: impl Fn(&str) -> Option<String>,
    store: Option<&dyn SecretStore>,
) -> Result<Option<Secret>, ProviderError> {
    let from_env = (!def.key_env.is_empty())
        .then(|| env(&def.key_env))
        .flatten()
        .filter(|v| !v.is_empty());
    if let Some(v) = from_env {
        return Ok(Some(Secret(v)));
    }
    let stored = match store {
        Some(s) => s
            .get(&key_name(&def.id))
            .map_err(|e| ProviderError::Secrets(e.0))?,
        None => None,
    };
    match stored.filter(|v| !v.is_empty()) {
        Some(v) => Ok(Some(Secret(v))),
        None if def.key_env.is_empty() => Ok(None),
        None => Err(ProviderError::MissingKey(def.key_env.clone())),
    }
}
