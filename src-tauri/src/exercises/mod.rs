//! Exercises: `exercise.yaml` format, validation and loading from disk.

pub mod commands;
pub mod create;
pub mod detail;
pub mod loading;
pub mod model;
pub mod samples;
pub mod solutions;
pub mod templates;
pub mod types;
pub mod validation;

#[cfg(test)]
pub(crate) mod fixtures {
    /// Valid `exercise.yaml` used as a base in tests.
    pub fn base() -> String {
        r#"version: 1
title: Paréntesis balanceados
topic: Pilas
difficulty: medium
statement: |
  Dada una cadena `s` con `( ) [ ] { }`, devuelve `true` si está balanceada.
function:
  name: esBalanceada
  parameters:
    - { name: s, type: string }
  returns: boolean
cases:
  - input: ["()"]
    expected: true
    visible: true
  - input: ["(("]
    expected: false
"#
        .to_string()
    }
}
