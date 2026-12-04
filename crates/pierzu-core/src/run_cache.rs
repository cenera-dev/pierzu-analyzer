//! What metrics work out once per run from all the files and share.

use std::any::{Any, TypeId};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

/// One value of each type per run, built by the first metric that asks for it from that run's files.
#[derive(Debug, Default)]
pub struct RunCache {
    slots: Mutex<HashMap<TypeId, Arc<dyn Any + Send + Sync>>>,
}

impl RunCache {
    /// The slot that holds this run's `T`: `get_or_init` builds it once, and other threads wait for it.
    pub fn slot<T: Any + Send + Sync>(&self) -> Arc<OnceLock<T>> {
        let mut slots = self.slots.lock().unwrap_or_else(PoisonError::into_inner);
        let slot = slots
            .entry(TypeId::of::<T>())
            .or_insert_with(|| Arc::new(OnceLock::<T>::new()));
        Arc::clone(slot).downcast().unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_type_is_built_once() {
        let cache = RunCache::default();
        let mut builds = 0;
        for _ in 0..3 {
            cache.slot::<String>().get_or_init(|| {
                builds += 1;
                "index".to_owned()
            });
        }
        assert_eq!(builds, 1);
        assert_eq!(
            cache.slot::<String>().get().map(String::as_str),
            Some("index")
        );
        assert!(cache.slot::<Vec<u8>>().get().is_none());
    }
}
