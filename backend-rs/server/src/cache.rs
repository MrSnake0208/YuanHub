use indexmap::IndexMap;
use std::{future::Future, sync::Mutex, time::{Duration, Instant}};

struct Entries<T> {
    generation: u64,
    rows: IndexMap<String, (Instant, T)>,
}

// Only for reads outside a transaction. Invalidation fences earlier in-flight loads.
pub struct Cache<T> {
    ttl: Duration,
    capacity: usize,
    entries: Mutex<Entries<T>>,
}

impl<T: Clone> Cache<T> {
    pub fn new(seconds: i64, capacity: usize) -> Self {
        Self {
            ttl: Duration::from_secs(seconds.max(0) as u64), capacity,
            entries: Mutex::new(Entries { generation: 0, rows: IndexMap::new() }),
        }
    }

    fn lock_entries(&self) -> std::sync::MutexGuard<'_, Entries<T>> {
        self.entries.lock().unwrap_or_else(|error| {
            // Discard partially updated rows and fence any outstanding loads.
            let mut entries = error.into_inner();
            entries.generation = entries.generation.wrapping_add(1);
            entries.rows.clear();
            self.entries.clear_poison();
            entries
        })
    }

    pub async fn get<E>(&self, key: &str, load: impl Future<Output = Result<T, E>>) -> Result<T, E> {
        if self.ttl.is_zero() { return load.await; }
        let generation = {
            let entries = self.lock_entries();
            if let Some((at, value)) = entries.rows.get(key) && at.elapsed() < self.ttl {
                return Ok(value.clone());
            }
            entries.generation
        };
        let loaded = load.await?;
        let mut entries = self.lock_entries();
        if generation == entries.generation {
            if entries.rows.len() >= self.capacity { entries.rows.swap_remove_index(0); }
            entries.rows.insert(key.into(), (Instant::now(), loaded.clone()));
        }
        Ok(loaded)
    }

    pub fn invalidate(&self, key: Option<&str>) {
        let mut entries = self.lock_entries();
        entries.generation = entries.generation.wrapping_add(1);
        if let Some(k) = key { entries.rows.swap_remove(k); } else { entries.rows.clear(); }
    }
}
