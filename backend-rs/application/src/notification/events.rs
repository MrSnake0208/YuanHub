use std::{collections::HashMap, sync::{Arc, Mutex}};
use tokio::sync::{broadcast, watch};

const PER_USER: usize = 8;
const TOTAL: usize = 4096;
const CAPACITY: usize = 64;

pub struct Created {
    pub user: String,
    pub id: String,
}

#[derive(Default)]
struct Registry {
    senders: HashMap<String, broadcast::Sender<String>>,
    count: usize,
    closed: bool,
}

#[derive(Default)]
pub struct Events(Mutex<Registry>, watch::Sender<()>);

pub struct Subscription {
    owner: Arc<Events>,
    user: String,
    receiver: Option<broadcast::Receiver<String>>,
}

impl Events {
    pub fn disconnect(&self, user: &str) {
        if let Ok(mut registry) = self.0.lock() { registry.senders.remove(user); }
    }

    pub fn close(&self) {
        if let Ok(mut registry) = self.0.lock() {
            registry.closed = true;
            registry.senders.clear();
        }
    }

    pub fn subscribe(self: &Arc<Self>, user: &str) -> Option<Subscription> {
        let mut registry = self.0.lock().ok()?;
        if registry.closed || registry.count >= TOTAL { return None; }
        let sender = registry.senders.entry(user.into()).or_insert_with(|| broadcast::channel(CAPACITY).0);
        if sender.receiver_count() >= PER_USER { return None; }
        let receiver = sender.subscribe();
        registry.count += 1;
        Some(Subscription { owner: self.clone(), user: user.into(), receiver: Some(receiver) })
    }

    pub fn keep_alive(&self) {
        self.1.send_replace(());
    }

    pub fn heartbeats(&self) -> watch::Receiver<()> {
        self.1.subscribe()
    }

    pub fn publish(&self, created: Created) {
        if let Ok(registry) = self.0.lock()
            && let Some(sender) = registry.senders.get(&created.user)
        {
            let _ = sender.send(created.id);
        }
    }
}

impl Subscription {
    /// Lagged subscribers reconnect and recover from the list, without retaining a backlog.
    pub async fn recv(&mut self) -> Option<String> {
        self.receiver.as_mut()?.recv().await.ok()
    }
}

impl Drop for Subscription {
    fn drop(&mut self) {
        let mut registry = self.owner.0.lock().unwrap_or_else(|e| e.into_inner());
        // Drop the receiver under the same lock as subscribe and last-user removal.
        drop(self.receiver.take());
        registry.count -= 1;
        if registry.senders.get(&self.user).is_some_and(|s| s.receiver_count() == 0) {
            registry.senders.remove(&self.user);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subscriptions_are_bounded_isolated_and_removed_on_drop() {
        let bus = Arc::new(Events::default());
        let mut tabs: Vec<_> = (0..PER_USER).map(|_| bus.subscribe("a").unwrap()).collect();
        assert!(bus.subscribe("a").is_none());
        let mut other = bus.subscribe("b").unwrap();
        bus.publish(Created { user: "a".into(), id: "ntf_one".into() });
        for tab in &mut tabs {
            assert_eq!(tab.receiver.as_mut().unwrap().try_recv().unwrap(), "ntf_one");
        }
        assert!(matches!(other.receiver.as_mut().unwrap().try_recv(), Err(broadcast::error::TryRecvError::Empty)));
        for _ in 0..=CAPACITY { bus.publish(Created { user: "b".into(), id: "ntf_two".into() }); }
        assert!(matches!(other.receiver.as_mut().unwrap().try_recv(), Err(broadcast::error::TryRecvError::Lagged(1))));
        drop(tabs);
        assert!(!bus.0.lock().unwrap().senders.contains_key("a"));
        drop(other);
        assert_eq!(bus.0.lock().unwrap().count, 0);
    }

    #[test]
    fn global_limit_does_not_create_an_extra_key() {
        let bus = Arc::new(Events::default());
        let mut tabs: Vec<_> = (0..TOTAL).map(|n| bus.subscribe(&n.to_string()).unwrap()).collect();
        assert!(bus.subscribe("excess").is_none());
        assert_eq!(bus.0.lock().unwrap().senders.len(), TOTAL);
        tabs.pop();
        assert!(bus.subscribe("replacement").is_some());
        drop(tabs);
        assert!(bus.0.lock().unwrap().senders.is_empty());
    }
}
