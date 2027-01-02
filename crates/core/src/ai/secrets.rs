//! API keys live in the system keychain; they never reach the interface,
//! `config.json`, the logs or an error message.

#[cfg(any(test, feature = "test-support"))]
use std::collections::HashMap;
#[cfg(any(test, feature = "test-support"))]
use std::sync::Mutex;

use crate::error::{AppError, AppResult};

pub const SERVICE: &str = "app.codearena.desktop";

pub trait SecretStore: Send + Sync {
    fn get(&self, account: &str) -> AppResult<Option<String>>;
    fn set(&self, account: &str, secret: &str) -> AppResult<()>;
    fn delete(&self, account: &str) -> AppResult<()>;
}

/// Never put the secret in the message: keyring errors do not contain it.
fn keychain_error(e: keyring::Error) -> AppError {
    AppError::Config(format!("No se pudo acceder al llavero del sistema: {e}"))
}

pub struct KeyringStore;

impl KeyringStore {
    fn entry(account: &str) -> AppResult<keyring::Entry> {
        keyring::Entry::new(SERVICE, account).map_err(keychain_error)
    }
}

impl SecretStore for KeyringStore {
    fn get(&self, account: &str) -> AppResult<Option<String>> {
        match Self::entry(account)?.get_password() {
            Ok(secret) => Ok(Some(secret)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(keychain_error(e)),
        }
    }

    fn set(&self, account: &str, secret: &str) -> AppResult<()> {
        Self::entry(account)?
            .set_password(secret)
            .map_err(keychain_error)
    }

    fn delete(&self, account: &str) -> AppResult<()> {
        match Self::entry(account)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(keychain_error(e)),
        }
    }
}

/// In-memory store for tests.
#[cfg(any(test, feature = "test-support"))]
#[derive(Default)]
pub struct MemoryStore(Mutex<HashMap<String, String>>);

#[cfg(any(test, feature = "test-support"))]
impl MemoryStore {
    fn map(&self) -> std::sync::MutexGuard<'_, HashMap<String, String>> {
        self.0.lock().unwrap_or_else(|p| p.into_inner())
    }
}

#[cfg(any(test, feature = "test-support"))]
impl SecretStore for MemoryStore {
    fn get(&self, account: &str) -> AppResult<Option<String>> {
        Ok(self.map().get(account).cloned())
    }
    fn set(&self, account: &str, secret: &str) -> AppResult<()> {
        self.map().insert(account.to_string(), secret.to_string());
        Ok(())
    }
    fn delete(&self, account: &str) -> AppResult<()> {
        self.map().remove(account);
        Ok(())
    }
}

pub const MAX_KEY_CHARS: usize = 512;

/// Trimmed key: 1–512 characters, no whitespace or control characters inside.
pub fn validate_key(key: &str) -> AppResult<String> {
    let key = key.trim();
    let n = key.chars().count();
    if n == 0 || n > MAX_KEY_CHARS || key.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(AppError::Validation(
            "La API key no tiene un formato válido.".into(),
        ));
    }
    Ok(key.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_is_trimmed_and_checked() {
        assert_eq!(validate_key("  sk-abc123\n").unwrap(), "sk-abc123");
        assert!(validate_key("   ").is_err());
        assert!(validate_key("sk abc").is_err());
        assert!(validate_key("sk\u{7}abc").is_err());
        assert!(validate_key(&"a".repeat(512)).is_ok());
        let err = validate_key(&"a".repeat(513)).unwrap_err();
        assert_eq!(err.to_string(), "La API key no tiene un formato válido.");
    }

    #[test]
    fn memory_store_round_trip() {
        let s = MemoryStore::default();
        assert_eq!(s.get("anthropic").unwrap(), None);
        s.set("anthropic", "k1").unwrap();
        assert_eq!(s.get("anthropic").unwrap().as_deref(), Some("k1"));
        assert_eq!(s.get("openai").unwrap(), None);
        s.delete("anthropic").unwrap();
        assert_eq!(s.get("anthropic").unwrap(), None);
        s.delete("anthropic").unwrap();
    }
}
