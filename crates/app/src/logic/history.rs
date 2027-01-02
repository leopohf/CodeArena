//! Texts about past runs.

use codearena_core::execution::report::{Outcome, RunMode};
use codearena_core::progress::attempts::Attempt;
use jiff::civil::DateTime;

use super::progress_stats::{day_month, days_ago, local};

/// "Hoy 10:42", "Ayer 19:02" or "16 nov", in local time.
pub fn format_attempt_date(date: &str, now: DateTime) -> String {
    let Some(d) = local(date) else {
        return date.into();
    };
    match days_ago(d, now) {
        0 => format!("Hoy {:02}:{:02}", d.hour(), d.minute()),
        1 => format!("Ayer {:02}:{:02}", d.hour(), d.minute()),
        _ => day_month(d, d),
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AttemptState {
    Error,
    Passed,
    Partial,
    Failed,
}

impl AttemptState {
    pub fn label(self) -> &'static str {
        match self {
            AttemptState::Error => "Error",
            AttemptState::Passed => "Superado",
            AttemptState::Partial => "Parcial",
            AttemptState::Failed => "Fallido",
        }
    }
}

pub fn attempt_state(a: &Attempt) -> AttemptState {
    if a.outcome == Outcome::CompileError {
        AttemptState::Error
    } else if a.total > 0 && a.passed == a.total {
        AttemptState::Passed
    } else if a.passed > 0 {
        AttemptState::Partial
    } else {
        AttemptState::Failed
    }
}

pub fn attempt_action(a: &Attempt) -> &'static str {
    match a.mode {
        RunMode::Submit => "Enviar",
        RunMode::Run => "Ejecutar",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use codearena_core::exercises::templates::Language;
    use jiff::civil::datetime;
    use jiff::tz::TimeZone;

    fn shown(month: i8, day: i8, hour: i8, minute: i8) -> String {
        let date = datetime(2026, month, day, hour, minute, 0, 0);
        let date = date.to_zoned_datetime(TimeZone::system()).unwrap();
        let now = datetime(2026, 12, 17, 12, 0, 0, 0);
        format_attempt_date(&date.timestamp().to_string(), now)
    }

    #[test]
    fn says_today_and_yesterday_with_the_time() {
        assert_eq!(shown(12, 17, 10, 42), "Hoy 10:42");
        assert_eq!(shown(12, 16, 19, 2), "Ayer 19:02");
    }

    #[test]
    fn uses_day_and_month_for_older_dates() {
        assert_eq!(shown(11, 16, 9, 0), "16 nov");
        assert_eq!(shown(12, 15, 23, 59), "15 dic");
    }

    #[test]
    fn classifies_results() {
        let attempt = |outcome, passed, total| Attempt {
            number: 1,
            date: String::new(),
            mode: RunMode::Run,
            language: Language::Java,
            outcome,
            cases: Vec::new(),
            passed,
            total,
            score: 0,
            duration_ms: 0,
            note: None,
            code: String::new(),
            time_used_sec: None,
            time_limit_sec: None,
        };
        let state = |outcome, passed, total| attempt_state(&attempt(outcome, passed, total));
        assert_eq!(state(Outcome::CompileError, 0, 4), AttemptState::Error);
        assert_eq!(state(Outcome::Completed, 4, 4), AttemptState::Passed);
        assert_eq!(state(Outcome::Completed, 2, 4), AttemptState::Partial);
        assert_eq!(state(Outcome::Completed, 0, 4), AttemptState::Failed);
        assert_eq!(state(Outcome::Completed, 0, 0), AttemptState::Failed);
    }
}
