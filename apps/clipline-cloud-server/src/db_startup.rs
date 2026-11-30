//! Startup database connection that waits out a database which is still coming up.
//!
//! One-click hosts such as Railway start the app and a brand-new Postgres at the same time. Until
//! Postgres finishes initializing, its private hostname may not resolve and it refuses or drops
//! connections. Exiting on the first such error leaves the deploy crash-looping, so startup keeps
//! retrying transient errors for a bounded window and still fails fast on configuration mistakes.

use std::{future::Future, time::Duration};

use clipline_cloud_db::{Database, DbResult};
use tokio::time::{sleep, Instant};
use tracing::{info, warn};

/// How long startup keeps retrying a database that is not reachable yet. Railway's default
/// health-check window is 300 seconds, so this leaves room for the first readiness checks.
const STARTUP_RETRY_WINDOW: Duration = Duration::from_secs(120);
const INITIAL_RETRY_DELAY: Duration = Duration::from_secs(1);
const MAX_RETRY_DELAY: Duration = Duration::from_secs(10);

pub(crate) async fn connect_and_migrate(database_url: &str) -> DbResult<Database> {
    retry_transient(STARTUP_RETRY_WINDOW, || {
        Database::connect_and_migrate(database_url)
    })
    .await
}

async fn retry_transient<T, F, Fut>(window: Duration, mut attempt: F) -> DbResult<T>
where
    F: FnMut() -> Fut,
    Fut: Future<Output = DbResult<T>>,
{
    let started = Instant::now();
    let mut delay = INITIAL_RETRY_DELAY;
    let mut attempts: u32 = 1;
    loop {
        match attempt().await {
            Ok(value) => {
                if attempts > 1 {
                    info!(event = "database.connect_recovered", attempts);
                }
                return Ok(value);
            }
            Err(error)
                if error.is_transient_startup_error() && started.elapsed() + delay <= window =>
            {
                warn!(
                    event = "database.connect_retry",
                    attempt = attempts,
                    retry_in_seconds = delay.as_secs(),
                    error = %error,
                    message = "Database is not reachable yet; retrying"
                );
                sleep(delay).await;
                delay = (delay * 2).min(MAX_RETRY_DELAY);
                attempts += 1;
            }
            Err(error) => return Err(error),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{
        io,
        sync::atomic::{AtomicU32, Ordering},
    };

    use clipline_cloud_db::DbError;

    use super::*;

    fn unreachable() -> DbError {
        DbError::Sqlx(sqlx::Error::Io(io::Error::other(
            "failed to lookup address information",
        )))
    }

    #[tokio::test(start_paused = true)]
    async fn waits_for_a_database_that_comes_up_later() {
        let attempts = AtomicU32::new(0);
        let result = retry_transient(STARTUP_RETRY_WINDOW, || async {
            if attempts.fetch_add(1, Ordering::SeqCst) < 4 {
                Err(unreachable())
            } else {
                Ok("connected")
            }
        })
        .await;
        assert_eq!(result.unwrap(), "connected");
        assert_eq!(attempts.load(Ordering::SeqCst), 5);
    }

    #[tokio::test(start_paused = true)]
    async fn configuration_errors_fail_on_the_first_attempt() {
        let attempts = AtomicU32::new(0);
        let started = Instant::now();
        let result: DbResult<()> = retry_transient(STARTUP_RETRY_WINDOW, || async {
            attempts.fetch_add(1, Ordering::SeqCst);
            Err(DbError::UnsupportedDatabaseUrl("mysql://db".to_string()))
        })
        .await;
        assert!(matches!(result, Err(DbError::UnsupportedDatabaseUrl(_))));
        assert_eq!(attempts.load(Ordering::SeqCst), 1);
        assert_eq!(started.elapsed(), Duration::ZERO);
    }

    #[tokio::test(start_paused = true)]
    async fn gives_up_once_the_retry_window_is_spent() {
        let attempts = AtomicU32::new(0);
        let started = Instant::now();
        let result: DbResult<()> = retry_transient(STARTUP_RETRY_WINDOW, || async {
            attempts.fetch_add(1, Ordering::SeqCst);
            Err(unreachable())
        })
        .await;
        assert!(result.unwrap_err().is_transient_startup_error());
        assert!(started.elapsed() <= STARTUP_RETRY_WINDOW);
        assert!(started.elapsed() >= STARTUP_RETRY_WINDOW - MAX_RETRY_DELAY);
        // 1s, 2s, 4s, 8s, then 10s steps: a bounded number of attempts, not a hot loop.
        assert!((10..=20).contains(&attempts.load(Ordering::SeqCst)));
    }
}
