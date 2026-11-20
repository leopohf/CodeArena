//! Comparing returned values with expected ones, and scoring.

use serde_json::Value;

use crate::exercises::types::DataType;

/// Relative tolerance for `double` values.
const DOUBLE_TOLERANCE: f64 = 1e-6;

/// Deep equality following the declared type; doubles are compared with a
/// relative tolerance, also inside lists.
pub fn values_match(expected: &Value, actual: &Value, t: &DataType) -> bool {
    match t {
        DataType::Double => match (expected.as_f64(), actual.as_f64()) {
            (Some(e), Some(a)) => {
                (e - a).abs() <= DOUBLE_TOLERANCE * 1f64.max(e.abs()).max(a.abs())
            }
            _ => false,
        },
        DataType::List(inner) => match (expected.as_array(), actual.as_array()) {
            (Some(e), Some(a)) => {
                e.len() == a.len() && e.iter().zip(a).all(|(e, a)| values_match(e, a, inner))
            }
            _ => false,
        },
        _ => expected == actual,
    }
}

/// Rounded percentage of passed cases; 0 when there are none.
pub fn score(passed: usize, total: usize) -> u32 {
    if total == 0 {
        return 0;
    }
    ((passed as f64 / total as f64) * 100.0).round() as u32
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn t(s: &str) -> DataType {
        s.parse().unwrap()
    }

    #[test]
    fn exact_values_match() {
        assert!(values_match(&json!(3), &json!(3), &t("int")));
        assert!(values_match(&json!("ñ"), &json!("ñ"), &t("string")));
        assert!(values_match(&json!(true), &json!(true), &t("boolean")));
        assert!(!values_match(&json!(3), &json!(4), &t("int")));
    }

    #[test]
    fn int_lists_compare_deeply_and_in_order() {
        let tt = t("int[][]");
        assert!(values_match(
            &json!([[1, 2], []]),
            &json!([[1, 2], []]),
            &tt
        ));
        assert!(!values_match(&json!([[1, 2]]), &json!([[2, 1]]), &tt));
        assert!(!values_match(&json!([[1, 2]]), &json!([[1, 2], []]), &tt));
    }

    #[test]
    fn doubles_use_relative_tolerance() {
        let d = t("double");
        assert!(values_match(&json!(0.3), &json!(0.1 + 0.2), &d));
        assert!(values_match(&json!(1e9), &json!(1e9 + 1.0), &d));
        assert!(values_match(&json!(3), &json!(3.0), &d));
        assert!(!values_match(&json!(1.0), &json!(1.01), &d));
    }

    #[test]
    fn double_lists_use_tolerance() {
        assert!(values_match(
            &json!([0.3, 1]),
            &json!([0.1 + 0.2, 1.0]),
            &t("double[]")
        ));
    }

    #[test]
    fn type_mismatch_never_matches() {
        assert!(!values_match(&json!(1), &json!("1"), &t("int")));
        assert!(!values_match(&json!([]), &json!(null), &t("int[]")));
        assert!(!values_match(&json!(1.0), &json!(null), &t("double")));
    }

    #[test]
    fn score_rounds_to_nearest() {
        assert_eq!(score(7, 8), 88);
        assert_eq!(score(0, 0), 0);
        assert_eq!(score(1, 3), 33);
        assert_eq!(score(8, 8), 100);
    }
}
