//! `Context`: services by key plus the event bus. Every registration returns
//! a `Registration`; dropping it unregisters (decisions.md, Harness model).

use std::any::Any;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, Weak};

use crate::events::Event;

type Listener = Arc<dyn Fn(&Event) + Send + Sync>;
type Service = Arc<dyn Any + Send + Sync>;

#[derive(Default)]
struct Inner {
    next_id: u64,
    listeners: HashMap<u64, Listener>,
    services: HashMap<String, (u64, Service)>,
}

/// Shared host state. Cheap to clone; clones share the same registrations.
#[derive(Clone, Default)]
pub struct Context {
    inner: Arc<Mutex<Inner>>,
}

impl Context {
    pub fn new() -> Self {
        Self::default()
    }

    /// Subscribes `listener` to every event emitted after this call.
    pub fn listen(&self, listener: impl Fn(&Event) + Send + Sync + 'static) -> Registration {
        let mut inner = self.lock();
        let id = inner.take_id();
        inner.listeners.insert(id, Arc::new(listener));
        self.registration(id, Slot::Listener)
    }

    /// Provides `service` under `key`, replacing any earlier provider.
    pub fn provide<T: Any + Send + Sync>(&self, key: &str, service: T) -> Registration {
        let mut inner = self.lock();
        let id = inner.take_id();
        inner
            .services
            .insert(key.to_owned(), (id, Arc::new(service)));
        self.registration(id, Slot::Service(key.to_owned()))
    }

    /// The service under `key`, if one is registered with type `T`.
    pub fn service<T: Any + Send + Sync>(&self, key: &str) -> Option<Arc<T>> {
        let service = self.lock().services.get(key)?.1.clone();
        service.downcast().ok()
    }

    /// Calls every current listener with `event`.
    pub fn emit(&self, event: &Event) {
        // Snapshot first so a listener may register or drop registrations.
        let listeners: Vec<Listener> = self.lock().listeners.values().cloned().collect();
        for listener in listeners {
            listener(event);
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        // A panicking listener runs outside the lock, so poisoning only means
        // a panic mid-insert/remove; the maps stay usable.
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn registration(&self, id: u64, slot: Slot) -> Registration {
        Registration {
            ctx: Arc::downgrade(&self.inner),
            id,
            slot,
        }
    }
}

impl Inner {
    fn take_id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }
}

enum Slot {
    Listener,
    Service(String),
}

/// Keeps a listener or service registered; drop it to unregister.
#[must_use = "dropping a Registration unregisters immediately"]
pub struct Registration {
    ctx: Weak<Mutex<Inner>>,
    id: u64,
    slot: Slot,
}

impl Drop for Registration {
    fn drop(&mut self) {
        let Some(inner) = self.ctx.upgrade() else {
            return;
        };
        let mut inner = inner.lock().unwrap_or_else(|e| e.into_inner());
        match &self.slot {
            Slot::Listener => {
                inner.listeners.remove(&self.id);
            }
            Slot::Service(key) => {
                // Only remove our own provider, not one that replaced it.
                if inner
                    .services
                    .get(key)
                    .is_some_and(|(id, _)| *id == self.id)
                {
                    inner.services.remove(key);
                }
            }
        }
    }
}
