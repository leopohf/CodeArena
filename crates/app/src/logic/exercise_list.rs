//! Filtering, sorting and scores of the exercise list.

use std::cmp::Ordering;
use std::collections::{BTreeSet, HashMap};

use codearena_core::exercises::loading::ExerciseSummary;
use codearena_core::exercises::model::Difficulty;
use codearena_core::progress::store::Submission;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Column {
    Title,
    Topic,
    Difficulty,
    Time,
    Score,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Direction {
    Asc,
    Desc,
}

#[derive(Default)]
pub struct Filters {
    pub text: String,
    pub topic: Option<String>,
    pub difficulty: Option<Difficulty>,
}

/// Best score by exercise id.
pub type Scores = HashMap<String, u32>;

/// The letter without its accent, and nothing for a loose accent (`e` + `´`).
// shortcut: only the accents of western European languages, use
// unicode-normalization if exercises in other languages need more.
fn without_accent(c: char) -> Option<char> {
    Some(match c {
        '\u{300}'..='\u{36f}' => return None,
        'á' | 'à' | 'â' | 'ä' | 'ã' | 'å' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ó' | 'ò' | 'ô' | 'ö' | 'õ' => 'o',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        'ý' | 'ÿ' => 'y',
        'ñ' => 'n',
        'ç' => 'c',
        other => other,
    })
}

pub fn normalize(s: &str) -> String {
    let plain: String = s
        .to_lowercase()
        .chars()
        .filter_map(without_accent)
        .collect();
    plain.trim().to_string()
}

/// Spanish alphabetical order: accents and case only break ties, ñ goes after
/// n, and signs (¿, ¡, spaces) before letters.
pub fn compare_es(a: &str, b: &str) -> Ordering {
    let key = |s: &str| {
        let lower = s.to_lowercase();
        let letters: Vec<(bool, char, bool)> = lower
            .chars()
            .filter_map(|c| Some((c.is_alphanumeric(), without_accent(c)?, c == 'ñ')))
            .collect();
        (letters, lower)
    };
    key(a).cmp(&key(b))
}

pub fn filter_exercises<'a>(
    list: &'a [ExerciseSummary],
    filters: &Filters,
) -> Vec<&'a ExerciseSummary> {
    let text = normalize(&filters.text);
    list.iter()
        .filter(|e| {
            normalize(&e.title).contains(&text)
                && filters.topic.as_ref().is_none_or(|t| e.topic == *t)
                && (filters.difficulty.is_none() || e.difficulty == filters.difficulty)
        })
        .collect()
}

fn by_title(a: &ExerciseSummary, b: &ExerciseSummary) -> Ordering {
    compare_es(&a.title, &b.title)
}

fn rank(difficulty: Option<Difficulty>) -> u8 {
    match difficulty {
        Some(Difficulty::Easy) => 0,
        Some(Difficulty::Medium) => 1,
        Some(Difficulty::Hard) => 2,
        None => 3,
    }
}

fn compare(a: &ExerciseSummary, b: &ExerciseSummary, column: Column, scores: &Scores) -> Ordering {
    match column {
        Column::Title => Ordering::Equal,
        Column::Topic => compare_es(&a.topic, &b.topic),
        Column::Difficulty => rank(a.difficulty).cmp(&rank(b.difficulty)),
        Column::Time => a.max_minutes.cmp(&b.max_minutes),
        Column::Score => scores.get(&a.id).cmp(&scores.get(&b.id)),
    }
    .then_with(|| by_title(a, b))
}

/// Exercises with errors always go last and, sorting by score, so do the ones
/// without a score.
pub fn sort_exercises<'a>(
    mut list: Vec<&'a ExerciseSummary>,
    column: Column,
    direction: Direction,
    scores: &Scores,
) -> Vec<&'a ExerciseSummary> {
    let unscored = |e: &ExerciseSummary| column == Column::Score && !scores.contains_key(&e.id);
    list.sort_by(|a, b| {
        let last = |e: &ExerciseSummary| (!e.errors.is_empty(), unscored(e));
        last(a).cmp(&last(b)).then_with(|| {
            if unscored(a) {
                return by_title(a, b);
            }
            let order = compare(a, b, column, scores);
            match direction {
                Direction::Asc => order,
                Direction::Desc => order.reverse(),
            }
        })
    });
    list
}

pub fn topics(list: &[ExerciseSummary]) -> Vec<String> {
    let unique: BTreeSet<&str> = list.iter().map(|e| e.topic.as_str()).collect();
    let mut topics: Vec<String> = unique
        .into_iter()
        .filter(|t| !t.is_empty())
        .map(str::to_string)
        .collect();
    topics.sort_by(|a, b| compare_es(a, b));
    topics
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Status {
    Solved,
    Attempted,
    New,
}

pub fn status(scores: &Scores, id: &str) -> Status {
    match scores.get(id) {
        None => Status::New,
        Some(score) if *score >= 100 => Status::Solved,
        Some(_) => Status::Attempted,
    }
}

pub fn best_scores(submissions: &[Submission]) -> Scores {
    let mut best = Scores::new();
    for s in submissions {
        let score = best.entry(s.exercise.clone()).or_default();
        *score = s.score.max(*score);
    }
    best
}

/// "N de M resueltos": solved and total, of the exercises without errors.
pub fn solved_summary(scores: &Scores, list: &[ExerciseSummary]) -> (usize, usize) {
    let valid = || list.iter().filter(|e| e.errors.is_empty());
    let solved = valid().filter(|e| status(scores, &e.id) == Status::Solved);
    (solved.count(), valid().count())
}

#[cfg(test)]
mod tests {
    use super::*;
    use codearena_core::exercises::templates::Language;
    use Difficulty::{Easy, Hard, Medium};
    use Direction::{Asc, Desc};

    fn ex(
        id: &str,
        title: &str,
        topic: &str,
        difficulty: impl Into<Option<Difficulty>>,
    ) -> ExerciseSummary {
        ExerciseSummary {
            id: id.into(),
            title: title.into(),
            topic: topic.into(),
            difficulty: difficulty.into(),
            num_cases: 1,
            max_minutes: Some(30),
            errors: vec![],
        }
    }

    fn broken(e: ExerciseSummary) -> ExerciseSummary {
        ExerciseSummary {
            errors: vec!["roto".into()],
            ..e
        }
    }

    fn ids(list: &[&ExerciseSummary]) -> Vec<String> {
        list.iter().map(|e| e.id.clone()).collect()
    }

    fn sorted(list: &[ExerciseSummary], column: Column, direction: Direction) -> Vec<String> {
        sorted_with(list, column, direction, &Scores::new())
    }

    fn sorted_with(
        list: &[ExerciseSummary],
        column: Column,
        direction: Direction,
        scores: &Scores,
    ) -> Vec<String> {
        ids(&sort_exercises(
            list.iter().collect(),
            column,
            direction,
            scores,
        ))
    }

    #[test]
    fn filters_ignoring_accents_and_case() {
        let list = [
            ex("a", "Búsqueda binaria", "Arreglos", Medium),
            ex("b", "Suma", "Matemática", Easy),
        ];
        for text in ["BUSQUEDA", " bu\u{301}squeda "] {
            let filters = Filters {
                text: text.into(),
                ..Filters::default()
            };
            assert_eq!(ids(&filter_exercises(&list, &filters)), ["a"]);
        }
    }

    #[test]
    fn filters_by_topic_and_difficulty_combined() {
        let list = [
            ex("a", "A", "Arreglos", Easy),
            ex("b", "B", "Arreglos", Medium),
            ex("c", "C", "Cadenas", Medium),
        ];
        let filters = Filters {
            text: String::new(),
            topic: Some("Arreglos".into()),
            difficulty: Some(Medium),
        };
        assert_eq!(ids(&filter_exercises(&list, &filters)), ["b"]);
    }

    #[test]
    fn empty_filter_returns_everything() {
        let list = [ex("a", "A", "X", Easy), ex("b", "B", "Y", None)];
        assert_eq!(
            filter_exercises(&list, &Filters::default()),
            [&list[0], &list[1]]
        );
    }

    #[test]
    fn sorts_by_difficulty_asc_and_desc() {
        let list = [
            ex("d", "D", "X", Hard),
            ex("f", "F", "X", Easy),
            ex("m", "M", "X", Medium),
        ];
        assert_eq!(sorted(&list, Column::Difficulty, Asc), ["f", "m", "d"]);
        assert_eq!(sorted(&list, Column::Difficulty, Desc), ["d", "m", "f"]);
    }

    #[test]
    fn sorts_accented_titles_in_spanish() {
        let list = [
            ex("b", "Búsqueda", "X", Easy),
            ex("a", "Árboles", "X", Easy),
        ];
        assert_eq!(sorted(&list, Column::Title, Asc), ["a", "b"]);
    }

    #[test]
    fn spanish_order_of_signs_and_enye() {
        let mut words = [
            "Ñandú",
            "Nube",
            "Ópalo",
            "¿Es primo?",
            "Árbol",
            "Arbol",
            "Año",
            "Anzuelo",
        ];
        words.sort_by(|a, b| compare_es(a, b));
        assert_eq!(
            words,
            [
                "¿Es primo?",
                "Anzuelo",
                "Año",
                "Arbol",
                "Árbol",
                "Nube",
                "Ñandú",
                "Ópalo"
            ]
        );
    }

    #[test]
    fn exercises_with_errors_go_last_in_both_directions() {
        let list = [
            broken(ex("r", "Aaa", "", None)),
            ex("b", "Bbb", "X", Easy),
            ex("c", "Ccc", "X", Medium),
        ];
        assert_eq!(sorted(&list, Column::Title, Asc), ["b", "c", "r"]);
        assert_eq!(sorted(&list, Column::Title, Desc), ["c", "b", "r"]);
    }

    #[test]
    fn sorts_by_best_score_with_unattempted_last() {
        let list = ["n", "b", "a", "c"].map(|id| ex(id, &id.to_uppercase(), "X", Easy));
        let scores = Scores::from([("a".into(), 40), ("b".into(), 100), ("c".into(), 40)]);
        assert_eq!(
            sorted_with(&list, Column::Score, Asc, &scores),
            ["a", "c", "b", "n"]
        );
        assert_eq!(
            sorted_with(&list, Column::Score, Desc, &scores),
            ["b", "c", "a", "n"]
        );
    }

    #[test]
    fn sorts_by_max_time_asc_and_desc() {
        let with_time = |e, minutes| ExerciseSummary {
            max_minutes: Some(minutes),
            ..e
        };
        let list = [
            with_time(ex("a", "A", "T", Medium), 30),
            with_time(ex("b", "B", "T", Easy), 10),
            with_time(ex("c", "C", "T", Hard), 45),
        ];
        assert_eq!(sorted(&list, Column::Time, Asc), ["b", "a", "c"]);
        assert_eq!(sorted(&list, Column::Time, Desc), ["c", "a", "b"]);
    }

    #[test]
    fn sort_does_not_mutate_the_input() {
        let list = [ex("b", "B", "X", Easy), ex("a", "A", "X", Easy)];
        let copy = list.clone();
        sorted(&list, Column::Title, Asc);
        assert_eq!(list, copy);
    }

    #[test]
    fn unique_topics_sorted_without_empty() {
        let list = [
            ex("a", "A", "Cadenas", Easy),
            ex("b", "B", "", None),
            ex("c", "C", "Arreglos", Easy),
            ex("d", "D", "Cadenas", Medium),
        ];
        assert_eq!(topics(&list), ["Arreglos", "Cadenas"]);
    }

    fn submission(exercise: &str, score: u32) -> Submission {
        Submission {
            exercise: exercise.into(),
            title: exercise.into(),
            date: "2026-11-19T10:00:00Z".into(),
            language: Language::Java,
            passed: 1,
            total: 1,
            score,
            duration_ms: 1,
        }
    }

    #[test]
    fn status_from_best_scores() {
        let best = best_scores(&[
            submission("a", 40),
            submission("a", 100),
            submission("a", 60),
            submission("b", 0),
        ]);
        assert_eq!(status(&best, "a"), Status::Solved);
        assert_eq!(status(&best, "b"), Status::Attempted);
        assert_eq!(status(&best, "c"), Status::New);
    }

    #[test]
    fn solved_summary_ignores_invalid_exercises_like_mi_progreso() {
        let best = best_scores(&[submission("a", 100), submission("broken", 100)]);
        let list = [
            ex("a", "A", "T", Easy),
            ex("b", "B", "T", Easy),
            broken(ex("broken", "Broken", "T", None)),
        ];
        assert_eq!(solved_summary(&best, &list), (1, 2));
    }
}
