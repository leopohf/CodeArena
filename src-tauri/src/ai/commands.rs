//! Commands for the API keys and AI settings. The key only goes in.

use std::sync::Arc;

use serde::Serialize;
use tauri::State;

use super::provider::test_connection;
use super::secrets::{validate_key, SecretStore};
use super::settings::{validate_ai, AiConfig, Provider};
use crate::blocking::run_blocking;
use crate::config::{save, Config};
use crate::error::AppResult;
use crate::state::AppState;

/// Which providers have a key saved; never the key itself.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct KeyStatus {
    pub anthropic: bool,
    pub openai: bool,
}

pub fn key_status(store: &dyn SecretStore) -> AppResult<KeyStatus> {
    Ok(KeyStatus {
        anthropic: store.get(Provider::Anthropic.id())?.is_some(),
        openai: store.get(Provider::Openai.id())?.is_some(),
    })
}

#[tauri::command]
pub async fn ai_key_set(
    store: State<'_, Arc<dyn SecretStore>>,
    provider: Provider,
    key: String,
) -> AppResult<()> {
    let key = validate_key(&key)?;
    let store = store.inner().clone();
    run_blocking(move || store.set(provider.id(), &key)).await
}

#[tauri::command]
pub async fn ai_key_delete(
    store: State<'_, Arc<dyn SecretStore>>,
    provider: Provider,
) -> AppResult<()> {
    let store = store.inner().clone();
    run_blocking(move || store.delete(provider.id())).await
}

#[tauri::command]
pub async fn ai_key_status(store: State<'_, Arc<dyn SecretStore>>) -> AppResult<KeyStatus> {
    let store = store.inner().clone();
    run_blocking(move || key_status(store.as_ref())).await
}

#[tauri::command]
pub async fn config_set_ai(state: State<'_, AppState>, ai: AiConfig) -> AppResult<Config> {
    let ai = validate_ai(&ai)?;
    let config = state.update_config(|c| c.ai = ai);
    let dir = state.config_dir.clone();
    let saved = config.clone();
    run_blocking(move || save(&dir, &saved)).await?;
    Ok(config)
}

/// Checks the saved settings and key against the provider (no tokens spent).
#[tauri::command]
pub async fn ai_test_connection(
    state: State<'_, AppState>,
    store: State<'_, Arc<dyn SecretStore>>,
) -> AppResult<String> {
    let ai = state.config().ai;
    let store = store.inner().clone();
    let account = ai.provider.id();
    let key = run_blocking(move || store.get(account)).await?;
    test_connection(&ai, key).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::secrets::MemoryStore;

    #[test]
    fn key_status_never_contains_the_key() {
        let s = MemoryStore::default();
        s.set("anthropic", "sk-ant-SECRET123").unwrap();
        let st = key_status(&s).unwrap();
        assert_eq!(
            st,
            KeyStatus {
                anthropic: true,
                openai: false
            }
        );
        let json = serde_json::to_string(&st).unwrap();
        assert!(!json.contains("SECRET123"));
        assert_eq!(json, r#"{"anthropic":true,"openai":false}"#);
    }
}
