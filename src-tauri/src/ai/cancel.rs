//! Cancellation of running generations. The frontend numbers each one.
#![allow(dead_code)] // `stream` is wired into the generation commands in a later task

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use tokio::sync::watch;

/// Clonable flag that wakes whoever waits on `cancelled()`.
#[derive(Debug, Clone)]
pub struct CancelToken {
    tx: Arc<watch::Sender<bool>>,
}

impl Default for CancelToken {
    fn default() -> Self {
        CancelToken {
            tx: Arc::new(watch::channel(false).0),
        }
    }
}

impl CancelToken {
    pub fn cancel(&self) {
        self.tx.send_replace(true);
    }

    /// Completes once `cancel()` has been called (immediately if it already was).
    pub async fn cancelled(&self) {
        let mut rx = self.tx.subscribe();
        // The sender lives in `self`, so the channel cannot close here.
        let _ = rx.wait_for(|c| *c).await;
    }
}

/// Running generations by the number the frontend gave them.
#[derive(Debug, Default)]
pub struct Generations(Mutex<HashMap<u32, CancelToken>>);

impl Generations {
    fn map(&self) -> std::sync::MutexGuard<'_, HashMap<u32, CancelToken>> {
        self.0.lock().unwrap_or_else(|p| p.into_inner())
    }

    #[allow(dead_code)] // used by the generation commands in a later task
    pub fn register(&self, generation: u32) -> CancelToken {
        let token = CancelToken::default();
        self.map().insert(generation, token.clone());
        token
    }

    #[allow(dead_code)] // used by the generation commands in a later task
    pub fn finish(&self, generation: u32) {
        self.map().remove(&generation);
    }

    pub fn cancel(&self, generation: u32) {
        if let Some(t) = self.map().get(&generation) {
            t.cancel();
        }
    }
}

#[tauri::command]
pub fn ai_cancel(generations: tauri::State<'_, Generations>, generation: u32) {
    generations.cancel(generation);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[tokio::test]
    async fn token_wakes_waiters_and_stays_cancelled() {
        let t = CancelToken::default();
        let t2 = t.clone();
        let waiter = tokio::spawn(async move { t2.cancelled().await });
        t.cancel();
        tokio::time::timeout(Duration::from_millis(500), waiter)
            .await
            .unwrap()
            .unwrap();
        // Already cancelled: completes at once.
        tokio::time::timeout(Duration::from_millis(100), t.cancelled())
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn registry_cancels_only_that_generation() {
        let g = Generations::default();
        let a = g.register(1);
        let b = g.register(2);
        g.cancel(1);
        tokio::time::timeout(Duration::from_millis(100), a.cancelled())
            .await
            .unwrap();
        assert!(
            tokio::time::timeout(Duration::from_millis(50), b.cancelled())
                .await
                .is_err()
        );
        g.finish(1);
        g.cancel(1); // unknown generation: no-op
    }
}
