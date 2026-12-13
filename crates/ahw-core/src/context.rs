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
        let replaced = inner
            .services
            .insert(key.to_owned(), (id, Arc::new(service)));
        // Drop the old provider outside the lock: it may own a Registration.
        drop(inner);
        drop(replaced);
        self.registration(id, Slot::Service(key.to_owned()))
    }

    /// Provides `service` under `key` only if no provider holds that key.
    pub fn provide_new<T: Any + Send + Sync>(&self, key: &str, service: T) -> Option<Registration> {
        let mut inner = self.lock();
        if inner.services.contains_key(key) {
            return None;
        }
        let id = inner.take_id();
        inner
            .services
            .insert(key.to_owned(), (id, Arc::new(service)));
        drop(inner);
        Some(self.registration(id, Slot::Service(key.to_owned())))
    }

    /// Keys of every service whose key starts with `prefix`, sorted.
    pub fn service_keys(&self, prefix: &str) -> Vec<String> {
        let mut keys: Vec<String> = self
            .lock()
            .services
            .keys()
            .filter(|k| k.starts_with(prefix))
            .cloned()
            .collect();
        keys.sort();
        keys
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

    /// A handle that does not keep the context alive: a block runner stored in the
    /// context holds this, not a `Context`, so the two never own each other.
    pub fn downgrade(&self) -> WeakContext {
        WeakContext(Arc::downgrade(&self.inner))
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

/// See [`Context::downgrade`].
#[derive(Clone)]
pub struct WeakContext(Weak<Mutex<Inner>>);

impl WeakContext {
    /// The context, or `None` once every `Context` clone is gone.
    pub fn upgrade(&self) -> Option<Context> {
        self.0.upgrade().map(|inner| Context { inner })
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
        // Held until after the guard is released: the removed value may own a
        // Registration of this Context, whose drop locks again.
        let removed: Option<Box<dyn Any>> = match &self.slot {
            Slot::Listener => inner
                .listeners
                .remove(&self.id)
                .map(|l| Box::new(l) as Box<dyn Any>),
            // Only remove our own provider, not one that replaced it.
            Slot::Service(key) => match inner.services.get(key) {
                Some((id, _)) if *id == self.id => inner
                    .services
                    .remove(key)
                    .map(|s| Box::new(s) as Box<dyn Any>),
                _ => None,
            },
        };
        drop(inner);
        drop(removed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Plugin {
        _reg: Registration,
    }

    #[test]
    fn dropping_service_that_owns_a_registration_does_not_deadlock() {
        let ctx = Context::new();
        let svc = ctx.provide(
            "plugin",
            Plugin {
                _reg: ctx.listen(|_| {}),
            },
        );
        drop(svc);
        assert!(ctx.service::<Plugin>("plugin").is_none());
        assert!(ctx.lock().listeners.is_empty());
    }

    #[test]
    fn replacing_provider_that_owns_a_registration_does_not_deadlock() {
        let ctx = Context::new();
        let _old = ctx.provide(
            "plugin",
            Plugin {
                _reg: ctx.listen(|_| {}),
            },
        );
        let _new = ctx.provide("plugin", 1u32);
        assert_eq!(ctx.service::<u32>("plugin").as_deref(), Some(&1));
        assert!(ctx.lock().listeners.is_empty());
    }

    #[test]
    fn dropping_listener_that_owns_a_registration_does_not_deadlock() {
        let ctx = Context::new();
        let inner = ctx.listen(|_| {});
        let outer = ctx.listen(move |_| {
            let _ = &inner;
        });
        drop(outer);
        assert!(ctx.lock().listeners.is_empty());
    }
}
