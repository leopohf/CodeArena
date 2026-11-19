//! Ejercicios: formato `ejercicio.yaml`, validación y carga desde disco.

pub mod carga;
pub mod comandos;
pub mod ejemplos;
pub mod modelo;
pub mod tipos;
pub mod validacion;

#[cfg(test)]
pub(crate) mod fixtures {
    /// `ejercicio.yaml` válido usado como base en los tests.
    pub fn base() -> String {
        r#"version: 1
titulo: Paréntesis balanceados
tema: Pilas
dificultad: media
enunciado: |
  Dada una cadena `s` con `( ) [ ] { }`, devuelve `true` si está balanceada.
funcion:
  nombre: esBalanceada
  parametros:
    - { nombre: s, tipo: string }
  retorno: boolean
casos:
  - entrada: ["()"]
    esperado: true
    visible: true
  - entrada: ["(("]
    esperado: false
"#
        .to_string()
    }
}
