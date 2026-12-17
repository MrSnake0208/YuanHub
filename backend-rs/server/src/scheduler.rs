use chrono::Utc;
use std::{sync::Arc, time::Duration};
use tokio::{sync::watch, time::{Instant, sleep_until}};
use yuanhub_application::{account, beta, notification, system::System};
use yuanhub_server::media::Storage;

pub struct Scheduler {
    pub accounts: Arc<account::Service>,
    pub notifications: Arc<notification::Service>,
    pub beta: Arc<beta::Service>,
    pub system: Arc<System>,
    pub media: Arc<Storage>,
}

enum Job {
    Account,
    Notification,
    Beta,
    Versions,
    Diagnostics,
    Contributions,
}

impl Scheduler {
    // Spring's default scheduler runs one callback at a time. A stop request
    // cancels pending timers but lets the current transaction finish.
    pub async fn run(&self, mut stop: watch::Receiver<bool>) {
        let start = Instant::now();
        let mut jobs = [
            (Job::Account, start, 15),
            (Job::Notification, start, 15),
            (Job::Beta, start + Duration::from_secs(30), 30),
            (Job::Versions, start + Duration::from_secs(60), 60),
            (Job::Diagnostics, start + Duration::from_secs(60), 3600),
            (Job::Contributions, start + Duration::from_secs(60), 3600),
        ];
        while let Some((job, due, interval)) = jobs.iter_mut().min_by_key(|entry| entry.1) {
            tokio::select! {
                biased;
                _ = stop.changed() => return,
                _ = sleep_until(*due) => {}
            }
            match job {
                Job::Account => self.accounts.keep_alive().await,
                Job::Notification => self.notifications.events.keep_alive(),
                Job::Beta => self.beta.maintain().await,
                Job::Versions => self.system.clients.flush(Utc::now()).await,
                Job::Diagnostics => {
                    if self.media.cleanup_diagnostics(Utc::now()).await.is_err() {
                        tracing::warn!("diagnostic cleanup failed, will retry");
                    }
                }
                Job::Contributions => {
                    if self.media.cleanup_contribution_uploads().await.is_err() {
                        tracing::warn!("contribution cleanup failed, will retry");
                    }
                }
            }
            *due = Instant::now() + Duration::from_secs(*interval);
        }
    }
}
