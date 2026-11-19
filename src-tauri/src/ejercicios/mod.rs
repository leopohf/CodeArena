//! Ejercicios: formato `exercise.yaml`, validación y carga desde disco.

pub mod carga;
pub mod comandos;
pub mod ejemplos;
pub mod modelo;
pub mod tipos;
pub mod validacion;

#[cfg(test)]
pub(crate) mod fixtures {
    /// `exercise.yaml` válido usado como base en los tests.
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
