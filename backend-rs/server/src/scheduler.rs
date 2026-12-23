use chrono::Utc;
use std::{sync::Arc, time::Duration};
use tokio::{sync::watch, time::{Instant, sleep_until}};
use yuanhub_application::{account, beta, notification, system::System};
use yuanhub_server::media::Storage;

pub struct Scheduler {
    pub closure: Arc<yuanhub_server::closure::Lifecycle>,
    pub account_closure_paused: bool,
    pub accounts: Arc<account::Service>,
    pub notifications: Arc<notification::Service>,
    pub beta: Arc<beta::Service>,
    pub system: Arc<System>,
    pub media: Arc<Storage>,
    pub media_cleanup_paused: bool,
}

#[derive(Debug)]
enum Job {
    Account,
    Notification,
    Beta,
    Versions,
    Closure,
    Diagnostics,
    Contributions,
}

impl Job {
    fn enabled(&self, media_cleanup_paused: bool) -> bool {
        !media_cleanup_paused || !matches!(self, Self::Diagnostics | Self::Contributions)
    }
}

impl Scheduler {
    // Spring's default scheduler runs one callback at a time. A stop request
    // cancels pending timers but lets the current transaction finish.
    pub async fn run(&self, mut stop: watch::Receiver<bool>) {
        let start = Instant::now();
        // Only the explicitly built X4 fixture accelerates timers, never business timestamps.
        #[cfg(feature = "parity-clock")]
        let accelerated = std::env::var("PARITY_SUITE").as_deref() == Ok("runtime");
        #[cfg(not(feature = "parity-clock"))]
        let accelerated = false;
        let delay = |seconds| Duration::from_secs(seconds) / if accelerated { 3 } else { 1 };
        let mut jobs = [
            (Job::Account, start, 15),
            (Job::Notification, start, 15),
            (Job::Beta, start + delay(30), 30),
            (Job::Versions, start + delay(60), 60),
            (Job::Closure, start + delay(60), 60),
            (Job::Diagnostics, start + delay(60), 3600),
            (Job::Contributions, start + delay(60), 3600),
        ];
        if self.media_cleanup_paused {
            tracing::info!("scheduled diagnostic and contribution cleanup paused");
        }
        while let Some((job, due, interval)) = jobs.iter_mut()
            .filter(|(job, _, _)| job.enabled(self.media_cleanup_paused)).min_by_key(|entry| entry.1) {
            tokio::select! {
                biased;
                _ = stop.changed() => return,
                _ = sleep_until(*due) => {}
            }
            if accelerated { eprintln!("X4 start {job:?} {}", start.elapsed().as_millis()); }
            match job {
                Job::Account => self.accounts.keep_alive().await,
                Job::Notification => self.notifications.events.keep_alive(),
                Job::Beta => self.beta.maintain().await,
                Job::Versions => self.system.clients.flush(Utc::now()).await,
                Job::Closure => self.closure.sweep(self.account_closure_paused).await,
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
            if accelerated { eprintln!("X4 end {job:?} {}", start.elapsed().as_millis()); }
            *due = Instant::now() + delay(*interval);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Job;

    #[test]
    fn media_pause_preserves_other_jobs() {
        for job in [Job::Diagnostics, Job::Contributions] {
            assert!(job.enabled(false));
            assert!(!job.enabled(true));
        }
        for job in [Job::Account, Job::Notification, Job::Beta, Job::Versions, Job::Closure] {
            assert!(job.enabled(false) && job.enabled(true));
        }
    }
}
