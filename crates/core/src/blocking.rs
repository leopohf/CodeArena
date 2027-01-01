//! Runs file work off the main thread so the window never freezes.

use crate::error::{AppError, AppResult};

/// Runs `work` on Tokio's blocking thread pool. On the main
/// thread, reading many exercises would freeze the window.
pub async fn run_blocking<T, F>(work: F) -> AppResult<T>
where
    T: Send + 'static,
    F: FnOnce() -> AppResult<T> + Send + 'static,
{
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|_| AppError::Config("la operación se interrumpió".to_string()))?
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::AppError;

    #[tokio::test]
    async fn run_blocking_returns_the_closure_result() {
        let ok = run_blocking(|| Ok(21 * 2)).await;
        assert_eq!(ok.unwrap(), 42);
        let err: AppResult<()> = run_blocking(|| Err(AppError::Validation("x".into()))).await;
        assert!(matches!(err, Err(AppError::Validation(m)) if m == "x"));
    }
}
