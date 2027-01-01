//! CodeArena's backend, shared by every interface. Start at [`Core`].

pub mod ai;
mod blocking;
pub mod config;
mod core;
pub mod environment;
pub mod error;
pub mod execution;
pub mod exercises;
mod files;
pub mod progress;
pub mod pty;
mod state;

pub use crate::core::{Core, Paths};
