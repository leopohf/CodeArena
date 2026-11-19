//! Runs file work off the main thread so the window never freezes.

use crate::error::{AppError, AppResult};

/// Runs `work` on Tauri's blocking thread pool. Synchronous commands run on
/// the main thread, where reading many exercises would freeze the window.
pub async fn run_blocking<T, F>(work: F) -> AppResult<T>
where
    T: Send + 'static,
    F: FnOnce() -> AppResult<T> + Send + 'static,
{
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|_| AppError::Config("la operación se interrumpió".to_string()))?
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::AppError;

    #[test]
    fn run_blocking_returns_the_closure_result() {
        let ok = tauri::async_runtime::block_on(run_blocking(|| Ok(21 * 2)));
        assert_eq!(ok.unwrap(), 42);
        let err: AppResult<()> =
            tauri::async_runtime::block_on(run_blocking(|| Err(AppError::Validation("x".into()))));
        assert!(matches!(err, Err(AppError::Validation(m)) if m == "x"));
    }
}
