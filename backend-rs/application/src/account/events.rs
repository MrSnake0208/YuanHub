use super::{Account, Service};
use serde_json::Value;
use std::{collections::HashMap, sync::{Arc, Mutex}};
use tokio::sync::broadcast;
use uuid::Uuid;

type Key = (String, String);
#[derive(Default)]
struct Registry {
    channels: HashMap<Key, broadcast::Sender<String>>,
    count: usize,
    closed: bool,
}

#[derive(Default)]
pub struct Events(Mutex<Registry>);

pub struct Subscription {
    events: Arc<Events>,
    key: Key,
    receiver: Option<broadcast::Receiver<String>>,
}

impl Events {
    pub fn disconnect(&self, user: &str) {
        if let Ok(mut registry) = self.0.lock() { registry.channels.retain(|(id, _), _| id != user); }
    }

    pub fn close(&self) {
        if let Ok(mut registry) = self.0.lock() {
            registry.closed = true;
            registry.channels.clear();
        }
    }

    pub fn subscribe(self: &Arc<Self>, user: &str, account: &str) -> Option<Subscription> {
        let mut registry = self.0.lock().ok()?;
        if registry.closed || registry.count >= 4096 { return None; }
        let key = (user.into(), account.into());
        let channel = registry.channels.entry(key.clone()).or_insert_with(|| broadcast::channel(64).0);
        if channel.receiver_count() >= 8 { return None; }
        let receiver = channel.subscribe();
        registry.count += 1;
        Some(Subscription { events: self.clone(), key, receiver: Some(receiver) })
    }
}

impl Drop for Subscription {
    fn drop(&mut self) {
        let mut registry = self.events.0.lock().unwrap_or_else(|e| e.into_inner());
        drop(self.receiver.take());
        registry.count -= 1;
        if registry.channels.get(&self.key).is_some_and(|s| s.receiver_count() == 0) {
            registry.channels.remove(&self.key);
        }
    }
}

impl Subscription {
    pub async fn recv(&mut self) -> Option<String> {
        self.receiver.as_mut()?.recv().await.ok()
    }

    pub async fn allowed(&self, app: &Service) -> bool {
        app.authorize_events(&self.key.0, &self.key.1).await
            && self.receiver.as_ref().is_some_and(|rx| !rx.is_closed())
    }
}

pub fn frame(name: &str, id: &str, data: &Value) -> Option<String> {
    if [name, id].iter().any(|v| v.is_empty() || v.contains(['\n', '\r', '\0'])) { return None; }
    Some(format!("id:{id}\nevent:{name}\ndata:{data}\n\n"))
}

impl Service {
    pub async fn keep_alive(&self) {
        let keys = self.events.0.lock().map(|r| r.channels.keys().cloned().collect::<Vec<_>>())
            .unwrap_or_default();
        for (user, account) in keys {
            if self.authorize_events(&user, &account).await
                && let Ok(registry) = self.events.0.lock()
                && let Some(sender) = registry.channels.get(&(user, account))
            {
                let _ = sender.send(":keepalive\n\n".into());
            }
        }
    }

    pub async fn authorize_events(&self, user: &str, account: &str) -> bool {
        if self.beta.require_access(user).await.is_ok() { return true; }
        if let Ok(Some(row)) = self.users.store.profile(user).await
            && row.id == user && row.status > 0 && self.store.recruitment(user).await.unwrap_or(false)
        { return true; }
        if let Ok(mut registry) = self.events.0.lock() {
            registry.channels.remove(&(user.into(), account.into()));
        }
        false
    }

    pub async fn publish(&self, user: &str, account: &str, name: &str, id: &str, data: Value) {
        let key = (user.to_owned(), account.to_owned());
        if !self.events.0.lock().is_ok_and(|r| r.channels.contains_key(&key)) { return; }
        if self.authorize_events(user, account).await
            && let Some(frame) = frame(name, id, &data)
            && let Ok(registry) = self.events.0.lock()
            && let Some(sender) = registry.channels.get(&key)
        { let _ = sender.send(frame); }
    }

    pub async fn publish_change(&self, row: &Account, name: &str, mut detail: Value) {
        detail["account_id"] = Value::String(row.account.clone());
        self.publish(&row.user, &row.account, name, &Uuid::new_v4().to_string(), detail).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn event_bytes() {
        assert_eq!(frame("account_updated", "id", &serde_json::json!({"account_id":"a"})).unwrap(),
            "id:id\nevent:account_updated\ndata:{\"account_id\":\"a\"}\n\n");
        assert!(frame("bad\n", "id", &Value::Null).is_none());
    }
}
