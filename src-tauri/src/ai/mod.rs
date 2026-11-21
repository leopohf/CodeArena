//! AI-assisted exercise generation. Each user connects their own provider.

pub mod anthropic;
pub mod cancel;
pub mod commands;
pub mod document;
pub mod generate;
pub mod openai;
pub mod prompts;
pub mod provider;
pub mod secrets;
pub mod settings;
pub mod sse;
pub mod stream;
