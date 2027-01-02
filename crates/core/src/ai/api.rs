//! API keys, AI settings and generation. A key only goes in, never out.

use serde::Serialize;

use super::generate::{
    generate_cases, generate_exercise, CasesDraft, ExerciseDraft, GenerateRequest, GenerationEvent,
};
use super::provider::test_connection;
use super::secrets::{validate_key, SecretStore};
use super::settings::{validate_ai, AiConfig, Provider};
use crate::blocking::run_blocking;
use crate::config::Config;
use crate::error::AppResult;
use crate::execution::tools::ToolOverrides;
use crate::exercises::create::existing_reference;
use crate::exercises::detail::{exercise_dir, load};
use crate::Core;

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

impl Core {
    pub async fn set_ai_key(&self, provider: Provider, key: String) -> AppResult<()> {
        let key = validate_key(&key)?;
        let store = self.secrets.clone();
        run_blocking(move || store.set(provider.id(), &key)).await
    }

    pub async fn delete_ai_key(&self, provider: Provider) -> AppResult<()> {
        let store = self.secrets.clone();
        run_blocking(move || store.delete(provider.id())).await
    }

    pub async fn ai_key_status(&self) -> AppResult<KeyStatus> {
        let store = self.secrets.clone();
        run_blocking(move || key_status(store.as_ref())).await
    }

    pub async fn set_ai(&self, ai: AiConfig) -> AppResult<Config> {
        let ai = validate_ai(&ai)?;
        self.update(|c| c.ai = ai).await
    }

    /// Checks the saved settings and key against the provider (no tokens spent).
    pub async fn test_ai_connection(&self) -> AppResult<String> {
        let ai = self.config().ai;
        let key = self.saved_key(ai.provider).await?;
        test_connection(&ai, key).await
    }

    async fn saved_key(&self, provider: Provider) -> AppResult<Option<String>> {
        let store = self.secrets.clone();
        run_blocking(move || store.get(provider.id())).await
    }

    /// Generates a draft exercise for review; nothing is written to disk.
    /// `generation` numbers it for [`Core::cancel_generation`].
    pub async fn generate_exercise(
        &self,
        generation: u32,
        request: GenerateRequest,
        on_event: impl Fn(GenerationEvent),
    ) -> AppResult<ExerciseDraft> {
        let config = self.config();
        let token = self.generations.register(generation);
        let result = async {
            let key = self.saved_key(config.ai.provider).await?;
            let overrides = ToolOverrides::from(&config);
            generate_exercise(&config.ai, key, &request, overrides, &token, on_event).await
        }
        .await;
        self.generations.finish(generation);
        log_outcome("exercise", &result);
        result
    }

    /// Generates `count` (1–20) new cases for exercise `id` for review.
    pub async fn generate_cases(
        &self,
        generation: u32,
        id: String,
        count: u8,
        on_event: impl Fn(GenerationEvent),
    ) -> AppResult<CasesDraft> {
        let config = self.config();
        let token = self.generations.register(generation);
        let result = async {
            let folder = config.exercises_folder.clone();
            let (exercise, reference) = run_blocking(move || {
                let dir = exercise_dir(&folder, &id)?;
                Ok((load(&folder, &id)?, existing_reference(&dir)?))
            })
            .await?;
            let key = self.saved_key(config.ai.provider).await?;
            generate_cases(
                &config.ai,
                key,
                &exercise,
                reference,
                count,
                ToolOverrides::from(&config),
                &token,
                on_event,
            )
            .await
        }
        .await;
        self.generations.finish(generation);
        log_outcome("cases", &result);
        result
    }

    pub fn cancel_generation(&self, generation: u32) {
        self.generations.cancel(generation);
    }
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
