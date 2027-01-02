//! Statistics for the list and "Mi progreso", computed from the submission log.

use std::cmp::Reverse;

use codearena_core::exercises::loading::ExerciseSummary;
use codearena_core::exercises::model::Difficulty;
use codearena_core::exercises::templates::Language;
use codearena_core::progress::store::Submission;
use jiff::civil::DateTime;
use jiff::tz::TimeZone;
use jiff::{Timestamp, ZonedDateTime};

use super::exercise_list::{best_scores, compare_es, solved_summary, status, Scores, Status};

#[derive(PartialEq, Debug)]
pub struct Overview {
    pub solved: usize,
    pub total: usize,
    pub average_score: u32,
    pub submissions: usize,
    pub cases_passed_percent: u32,
    pub main_language: Option<Language>,
    pub last_date: Option<String>,
}

#[derive(PartialEq, Debug)]
pub struct BarRow {
    pub label: String,
    pub solved: usize,
    pub total: usize,
}

const MONTHS: [&str; 12] = [
    "ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sep", "oct", "nov", "dic",
];

pub fn language_label(language: Language) -> &'static str {
    match language {
        Language::Java => "Java",
        Language::Typescript => "TypeScript",
    }
}

fn valid(exercises: &[ExerciseSummary]) -> Vec<&ExerciseSummary> {
    exercises.iter().filter(|e| e.errors.is_empty()).collect()
}

fn count_solved(list: &[&ExerciseSummary], best: &Scores) -> usize {
    list.iter()
        .filter(|e| status(best, &e.id) == Status::Solved)
        .count()
}

/// The most used language; the most recently used one wins a tie.
fn main_language(subs: &[Submission]) -> Option<Language> {
    let uses = |language| subs.iter().filter(|s| s.language == language).count();
    let (java, typescript) = (uses(Language::Java), uses(Language::Typescript));
    match java.cmp(&typescript) {
        std::cmp::Ordering::Greater => Some(Language::Java),
        std::cmp::Ordering::Less => Some(Language::Typescript),
        std::cmp::Ordering::Equal => subs.last().map(|s| s.language),
    }
}

pub fn overview(subs: &[Submission], exercises: &[ExerciseSummary]) -> Overview {
    let best = best_scores(subs);
    let (solved, total) = solved_summary(&best, exercises);
    let passed: usize = subs.iter().map(|s| s.passed).sum();
    let cases: usize = subs.iter().map(|s| s.total).sum();
    let sum: f64 = best.values().map(|score| f64::from(*score)).sum();
    Overview {
        solved,
        total,
        average_score: (sum / best.len().max(1) as f64).round() as u32,
        submissions: subs.len(),
        cases_passed_percent: (passed as f64 / cases.max(1) as f64 * 100.).round() as u32,
        main_language: main_language(subs),
        last_date: history(subs).first().map(|s| s.date.clone()),
    }
}

/// Always three rows: easy, medium and hard.
pub fn by_difficulty(subs: &[Submission], exercises: &[ExerciseSummary]) -> Vec<BarRow> {
    let best = best_scores(subs);
    let list = valid(exercises);
    [
        (Difficulty::Easy, "Fácil"),
        (Difficulty::Medium, "Media"),
        (Difficulty::Hard, "Difícil"),
    ]
    .map(|(difficulty, label)| {
        let mut group = list.clone();
        group.retain(|e| e.difficulty == Some(difficulty));
        BarRow {
            label: label.into(),
            solved: count_solved(&group, &best),
            total: group.len(),
        }
    })
    .into()
}

pub fn by_topic(subs: &[Submission], exercises: &[ExerciseSummary]) -> Vec<BarRow> {
    let best = best_scores(subs);
    let list = valid(exercises);
    let mut names: Vec<&str> = list.iter().map(|e| e.topic.as_str()).collect();
    names.retain(|name| !name.is_empty());
    names.sort_by(|a, b| compare_es(a, b));
    names.dedup();
    names
        .into_iter()
        .map(|label| {
            let mut group = list.clone();
            group.retain(|e| e.topic == label);
            BarRow {
                label: label.into(),
                solved: count_solved(&group, &best),
                total: group.len(),
            }
        })
        .collect()
}

/// Newest first; on equal dates the later record goes first.
pub fn history(subs: &[Submission]) -> Vec<Submission> {
    let mut rows: Vec<Submission> = subs.iter().rev().cloned().collect();
    rows.sort_by_cached_key(|s| Reverse(s.date.parse::<Timestamp>().ok()));
    rows
}

pub fn is_solved(submission: &Submission) -> bool {
    submission.score >= 100
}

/// Whole calendar days between `date` and `now`.
pub fn days_ago(date: DateTime, now: DateTime) -> i32 {
    (now.date() - date.date()).get_days()
}

/// "16 nov", with the year when it is not the current one: "16 dic 2025".
pub fn day_month(date: DateTime, now: DateTime) -> String {
    let text = format!("{} {}", date.day(), MONTHS[date.month() as usize - 1]);
    if date.year() == now.year() {
        text
    } else {
        format!("{text} {}", date.year())
    }
}

/// The time now, on this computer's clock.
pub fn now() -> DateTime {
    ZonedDateTime::now().datetime()
}

pub fn local(date: &str) -> Option<DateTime> {
    let date: Timestamp = date.parse().ok()?;
    Some(date.to_zoned_datetime(TimeZone::system()).datetime())
}

/// "Hoy, 10:42", "Ayer, 19:15" or "16 nov" (local time).
pub fn format_date(date: &str, now: DateTime) -> String {
    let Some(d) = local(date) else {
        return date.into();
    };
    match days_ago(d, now) {
        0 => format!("Hoy, {:02}:{:02}", d.hour(), d.minute()),
        1 => format!("Ayer, {:02}:{:02}", d.hour(), d.minute()),
        _ => day_month(d, now),
    }
}

/// "hoy", "ayer" or "16 nov" (local time), for "Último envío: …".
pub fn format_day(date: &str, now: DateTime) -> String {
    let Some(d) = local(date) else {
        return date.into();
    };
    match days_ago(d, now) {
        0 => "hoy".into(),
        1 => "ayer".into(),
        _ => day_month(d, now),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::datetime;
    use Language::{Java, Typescript};

    fn scored(exercise: &str, score: u32, date: &str, language: Language) -> Submission {
        Submission {
            exercise: exercise.into(),
            title: exercise.to_uppercase(),
            date: date.into(),
            language,
            passed: 0,
            total: 0,
            score,
            duration_ms: 10,
        }
    }

    fn sub(exercise: &str, score: u32, date: &str) -> Submission {
        scored(exercise, score, date, Java)
    }

    fn ex(id: &str, topic: &str, difficulty: Option<Difficulty>) -> ExerciseSummary {
        ExerciseSummary {
            id: id.into(),
            title: id.to_uppercase(),
            topic: topic.into(),
            difficulty,
            num_cases: 1,
            max_minutes: Some(30),
            errors: Vec::new(),
        }
    }

    fn broken(id: &str, topic: &str) -> ExerciseSummary {
        ExerciseSummary {
            errors: vec!["roto".into()],
            ..ex(id, topic, None)
        }
    }

    fn bar(label: &str, solved: usize, total: usize) -> BarRow {
        BarRow {
            label: label.into(),
            solved,
            total,
        }
    }

    const EASY: Option<Difficulty> = Some(Difficulty::Easy);
    const MEDIUM: Option<Difficulty> = Some(Difficulty::Medium);
    const HARD: Option<Difficulty> = Some(Difficulty::Hard);

    const D1: &str = "2026-11-17T10:00:00Z";
    const D2: &str = "2026-11-18T10:00:00Z";
    const D3: &str = "2026-11-19T10:00:00Z";

    fn at(year: i16, month: i8, day: i8, hour: i8, minute: i8) -> DateTime {
        datetime(year, month, day, hour, minute, 0, 0)
    }

    /// The stored date of a local time, in whatever zone the test runs.
    fn stored(t: DateTime) -> String {
        t.to_zoned_datetime(TimeZone::system())
            .unwrap()
            .timestamp()
            .to_string()
    }

    #[test]
    fn exercise_status_solved_attempted_or_new() {
        let subs = [
            sub("a", 40, D1),
            scored("a", 100, D2, Typescript),
            sub("b", 90, D3),
        ];
        let best = best_scores(&subs);
        assert_eq!(status(&best, "a"), Status::Solved);
        assert_eq!(status(&best, "b"), Status::Attempted);
        assert_eq!(status(&best, "c"), Status::New);
    }

    #[test]
    fn best_score_across_languages_or_none() {
        let subs = [
            sub("a", 40, D1),
            scored("a", 75, D2, Typescript),
            sub("a", 60, D3),
        ];
        let best = best_scores(&subs);
        assert_eq!(best.get("a"), Some(&75));
        assert_eq!(best.get("b"), None);
    }

    #[test]
    fn overview_counts_and_averages() {
        let exercises = [
            ex("a", "X", EASY),
            ex("b", "X", MEDIUM),
            ex("c", "Y", HARD),
            broken("r", ""),
        ];
        let cases = |submission, passed, total| Submission {
            passed,
            total,
            ..submission
        };
        let subs = [
            cases(sub("a", 50, D1), 1, 2),
            cases(scored("a", 100, D2, Typescript), 2, 2),
            cases(scored("b", 70, D2, Typescript), 7, 10),
            cases(sub("b", 60, D3), 6, 10),
        ];
        assert_eq!(
            overview(&subs, &exercises),
            Overview {
                solved: 1,
                total: 3,
                average_score: 85,
                submissions: 4,
                cases_passed_percent: 67,
                main_language: Some(Java),
                last_date: Some(D3.into()),
            }
        );
    }

    #[test]
    fn overview_with_no_submissions() {
        assert_eq!(
            overview(&[], &[ex("a", "X", EASY)]),
            Overview {
                solved: 0,
                total: 1,
                average_score: 0,
                submissions: 0,
                cases_passed_percent: 0,
                main_language: None,
                last_date: None,
            }
        );
    }

    #[test]
    fn main_language_is_the_most_used() {
        let subs = [
            scored("a", 10, D1, Typescript),
            scored("a", 10, D2, Typescript),
            sub("a", 10, D3),
        ];
        assert_eq!(overview(&subs, &[]).main_language, Some(Typescript));
    }

    #[test]
    fn by_difficulty_has_three_rows_in_spanish() {
        let exercises = [
            ex("a", "X", EASY),
            ex("b", "X", EASY),
            ex("c", "X", HARD),
            broken("r", ""),
        ];
        let subs = [sub("a", 100, D1), sub("c", 20, D2)];
        assert_eq!(
            by_difficulty(&subs, &exercises),
            [bar("Fácil", 1, 2), bar("Media", 0, 0), bar("Difícil", 0, 1)]
        );
    }

    #[test]
    fn by_topic_sorted_in_spanish() {
        let exercises = [
            ex("a", "Cadenas", EASY),
            ex("b", "Árboles", EASY),
            ex("c", "Cadenas", HARD),
        ];
        let subs = [sub("c", 100, D1)];
        assert_eq!(
            by_topic(&subs, &exercises),
            [bar("Árboles", 0, 1), bar("Cadenas", 1, 2)]
        );
    }

    #[test]
    fn stats_ignore_unknown_exercises_for_topic_bars() {
        let exercises = [ex("a", "Cadenas", EASY), broken("r", "Rotos")];
        let subs = [sub("gone", 100, D1), sub("r", 100, D2), sub("a", 100, D3)];
        assert_eq!(by_topic(&subs, &exercises), [bar("Cadenas", 1, 1)]);
        assert_eq!(by_difficulty(&subs, &exercises)[0], bar("Fácil", 1, 1));
        let o = overview(&subs, &exercises);
        assert_eq!((o.solved, o.total, o.submissions), (1, 1, 3));
    }

    #[test]
    fn history_newest_first_with_status() {
        let rows = history(&[sub("a", 40, D1), sub("b", 100, D3), sub("a", 100, D2)]);
        let rows: Vec<_> = rows
            .iter()
            .map(|r| (r.exercise.as_str(), r.date.as_str(), is_solved(r)))
            .collect();
        assert_eq!(rows, [("b", D3, true), ("a", D2, true), ("a", D1, false)]);
    }

    #[test]
    fn history_keeps_later_records_first_on_equal_dates() {
        let rows = history(&[sub("a", 10, D1), sub("b", 20, D1)]);
        assert_eq!(rows[0].exercise, "b");
        assert_eq!(rows[1].exercise, "a");
    }

    #[test]
    fn format_date_today_yesterday_and_older() {
        let now = at(2026, 11, 19, 18, 0);
        let shown = |t| format_date(&stored(t), now);
        assert_eq!(shown(at(2026, 11, 19, 10, 42)), "Hoy, 10:42");
        assert_eq!(shown(at(2026, 11, 19, 7, 3)), "Hoy, 07:03");
        assert_eq!(shown(at(2026, 11, 18, 19, 15)), "Ayer, 19:15");
        assert_eq!(shown(at(2026, 11, 16, 9, 5)), "16 nov");
        assert_eq!(shown(at(2026, 1, 3, 9, 5)), "3 ene");
    }

    #[test]
    fn older_years_show_the_year() {
        let now = at(2026, 1, 2, 8, 0);
        let december = stored(at(2025, 12, 16, 9, 5));
        assert_eq!(format_date(&december, now), "16 dic 2025");
        assert_eq!(format_day(&december, now), "16 dic 2025");
        let yesterday = stored(at(2026, 1, 1, 9, 5));
        assert_eq!(format_date(&yesterday, now), "Ayer, 09:05");
    }

    #[test]
    fn format_date_yesterday_across_a_month_boundary() {
        let date = stored(at(2026, 11, 30, 22, 0));
        assert_eq!(format_date(&date, at(2026, 12, 1, 8, 0)), "Ayer, 22:00");
    }

    #[test]
    fn format_day_for_the_last_submission_line() {
        let now = at(2026, 11, 19, 18, 0);
        let shown = |t| format_day(&stored(t), now);
        assert_eq!(shown(at(2026, 11, 19, 1, 0)), "hoy");
        assert_eq!(shown(at(2026, 11, 18, 23, 59)), "ayer");
        assert_eq!(shown(at(2026, 10, 31, 12, 0)), "31 oct");
    }

    #[test]
    fn a_date_that_cannot_be_read_is_shown_as_it_is() {
        assert_eq!(format_date("ayer", at(2026, 1, 2, 8, 0)), "ayer");
    }
}
