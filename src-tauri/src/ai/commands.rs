//! Commands for the API keys and AI settings. The key only goes in.

use std::sync::Arc;

use serde::Serialize;
use tauri::ipc::Channel;
use tauri::State;

use super::cancel::Generations;
use super::generate::{
    generate_cases, generate_exercise, CasesDraft, ExerciseDraft, GenerateRequest, GenerationEvent,
};
use super::provider::test_connection;
use super::secrets::{validate_key, SecretStore};
use super::settings::{validate_ai, AiConfig, Provider};
use crate::blocking::run_blocking;
use crate::config::{save, Config};
use crate::error::AppResult;
use crate::execution::tools::ToolOverrides;
use crate::exercises::create::existing_reference;
use crate::exercises::detail::{exercise_dir, load};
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
    let key = saved_key(&store, ai.provider).await?;
    test_connection(&ai, key).await
}

async fn saved_key(
    store: &State<'_, Arc<dyn SecretStore>>,
    provider: Provider,
) -> AppResult<Option<String>> {
    let store = store.inner().clone();
    run_blocking(move || store.get(provider.id())).await
}

/// Generates a draft exercise for review; nothing is written to disk.
/// `generation` numbers it for `ai_cancel`.
#[tauri::command]
pub async fn ai_generate_exercise(
    state: State<'_, AppState>,
    store: State<'_, Arc<dyn SecretStore>>,
    generations: State<'_, Generations>,
    generation: u32,
    request: GenerateRequest,
    on_event: Channel<GenerationEvent>,
) -> AppResult<ExerciseDraft> {
    let config = state.config();
    let token = generations.register(generation);
    let result = async {
        let key = saved_key(&store, config.ai.provider).await?;
        generate_exercise(
            &config.ai,
            key,
            &request,
            ToolOverrides::from(&config),
            &token,
            |e| {
                let _ = on_event.send(e);
            },
        )
        .await
    }
    .await;
    generations.finish(generation);
    log_outcome("exercise", &result);
    result
}

/// Generates `count` (1–20) new cases for exercise `id` for review.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn ai_generate_cases(
    state: State<'_, AppState>,
    store: State<'_, Arc<dyn SecretStore>>,
    generations: State<'_, Generations>,
    generation: u32,
    id: String,
    count: u8,
    on_event: Channel<GenerationEvent>,
) -> AppResult<CasesDraft> {
    let config = state.config();
    let token = generations.register(generation);
    let result = async {
        let folder = config.exercises_folder.clone();
        let (exercise, reference) = run_blocking(move || {
            let dir = exercise_dir(&folder, &id)?;
            Ok((load(&folder, &id)?, existing_reference(&dir)?))
        })
        .await?;
        let key = saved_key(&store, config.ai.provider).await?;
        generate_cases(
            &config.ai,
            key,
            &exercise,
            reference,
            count,
            ToolOverrides::from(&config),
            &token,
            |e| {
                let _ = on_event.send(e);
            },
        )
        .await
    }
    .await;
    generations.finish(generation);
    log_outcome("cases", &result);
    result
}

/// Only whether it worked: never the prompt, the answer or the key.
fn log_outcome<T>(what: &str, result: &AppResult<T>) {
    match result {
        Ok(_) => eprintln!("ai: {what} draft ready"),
        Err(e) => eprintln!("ai: {what} generation failed ({})", error_kind(e)),
    }
}

fn error_kind(e: &crate::error::AppError) -> &'static str {
    use crate::error::AppError;
    match e {
        AppError::Cancelled => "cancelled",
        AppError::Validation(_) => "validation",
        AppError::Config(_) => "config",
        AppError::Io(_) | AppError::IoContext { .. } => "io",
    }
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
