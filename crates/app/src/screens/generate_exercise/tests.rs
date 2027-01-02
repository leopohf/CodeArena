//! The scenarios of the web interface (`e2e/ai.spec.ts`), on a real `Core`
//! with a local AI server and the Node of this machine.

use std::fs;

use codearena_core::ai::settings::Provider;
use codearena_core::config::{load_or_create, save};
use codearena_core::exercises::model::{parse, ExerciseFile};
use gpui_kit::test::{ElementSnapshot, TestWindowExt as _};
use gpui_kit::{TestAppContext, VisualTestContext, Window};

use crate::backend::Backend;
use crate::testing::{node, open_app_with, Answer, FakeAi, TestApp};

const SELECT_ALL: &str = if cfg!(target_os = "macos") {
    "cmd-a"
} else {
    "ctrl-a"
};

fn exercise_answer() -> Answer {
    let reference = "export function countVowels(s: string): number {\n  \
                     return (s.match(/[aeiou]/g) ?? []).length;\n}\n";
    Answer::Text(
        serde_json::json!({
            "title": "Contar vocales",
            "topic": "Cadenas",
            "difficulty": "easy",
            "statement": "Cuenta las **vocales**.",
            "function": {
                "name": "countVowels",
                "parameters": [{ "name": "s", "type": "string" }],
                "returns": "int"
            },
            "templates": {
                "java": "public class Solution {\n  public static int countVowels(String s) {\n    return 0;\n  }\n}\n",
                "typescript": "export function countVowels(s: string): number {\n  return 0;\n}\n"
            },
            "inputs": ["[\"hola\"]", "[\"sol\"]", "[\"a\"]", "[\"xyz\"]"],
            "reference": reference,
        })
        .to_string(),
    )
}

/// The screen with an AI that gives `answers`; `None` without Node.
fn open(cx: &mut TestAppContext, answers: Vec<Answer>) -> Option<(TestApp, FakeAi)> {
    let node = node()?;
    let ai = FakeAi::start(answers);
    let app = open_app_with(cx, |home| {
        ai.configure(home);
        let folder = home.join("config");
        let mut config = load_or_create(&folder, home.into()).unwrap();
        config.node_path = Some(node);
        save(&folder, &config).unwrap();
    });
    open_screen(&app, cx);
    Some((app, ai))
}

fn open_screen(app: &TestApp, cx: &mut TestAppContext) {
    // Repeated identities only panic with a screen reader on.
    let handle = app.update(cx, |window, _| window.window_handle());
    VisualTestContext::from_window(handle, cx).simulate_accessibility_activation();
    wait_for(app, cx, "generate");
    click(app, cx, "generate");
    app.update(cx, |window, _| {
        let title = window.find("generate-title");
        assert_eq!(title.label(), Some("Nuevo ejercicio con IA"));
    });
}

/// Asks for an exercise about `topic`.
fn ask(app: &TestApp, cx: &mut TestAppContext, topic: &str) {
    fill(app, cx, "topic", topic);
    click(app, cx, "exercise-generate");
}

fn open_draft(cx: &mut TestAppContext) -> Option<(TestApp, FakeAi)> {
    let (app, ai) = open(cx, vec![exercise_answer()])?;
    ask(&app, cx, "Cadenas");
    wait_for(&app, cx, "draft-title");
    assert_eq!(field(&app, cx, "draft-title"), "Contar vocales");
    Some((app, ai))
}

fn click(app: &TestApp, cx: &mut TestAppContext, id: &'static str) {
    app.update(cx, |window, cx| window.click(id, cx));
}

/// Clicks a control of the draft, which can be out of sight.
fn press_on(app: &TestApp, cx: &mut TestAppContext, id: &'static str) {
    app.update(cx, |window, cx| {
        for _ in 0..200 {
            if window.find(id).focused() == Some(true) {
                break;
            }
            window.press("tab", cx);
            window.render_frame(cx);
        }
        assert_eq!(window.find(id).focused(), Some(true), "{id}");
        window.press("space", cx);
    });
}

fn wait_for(app: &TestApp, cx: &mut TestAppContext, id: &'static str) {
    app.wait_for(cx, |window, _| window.try_find(id).is_some());
}

fn fill(app: &TestApp, cx: &mut TestAppContext, id: &'static str, text: &str) {
    app.update(cx, |window, cx| {
        window.click(id, cx);
        window.press(SELECT_ALL, cx);
        window.press("backspace", cx);
        if !text.is_empty() {
            window.input(text, cx);
        }
    });
}

fn field(app: &TestApp, cx: &mut TestAppContext, id: &'static str) -> String {
    app.update(cx, |window, _| {
        window.find(id).value().unwrap_or_default().to_string()
    })
}

fn label(app: &TestApp, cx: &mut TestAppContext, id: &'static str) -> Option<String> {
    app.update(cx, |window, _| {
        let element: Option<ElementSnapshot> = window.try_find(id);
        element.and_then(|e| e.label().or(e.value()).map(str::to_string))
    })
}

fn disabled(window: &Window, id: &'static str) -> bool {
    window.find(id).disabled() == Some(true)
}

fn saved(app: &TestApp, id: &str) -> Option<ExerciseFile> {
    let file = app.home().join("Documents/CodeArena").join(id);
    let text = fs::read_to_string(file.join("exercise.yaml")).ok()?;
    Some(parse(&text).unwrap())
}

fn in_the_list(window: &Window) -> bool {
    window.try_find("nav-list").is_some()
}

#[gpui_kit::test]
fn streams_the_answer_and_shows_the_stage(cx: &mut TestAppContext) {
    let Some((app, _ai)) = open(cx, vec![Answer::Hold("Hola mundo")]) else {
        return;
    };
    ask(&app, cx, "Cadenas");
    app.wait_for(cx, |window, _| {
        window
            .try_find("answer-text")
            .is_some_and(|text| text.value() == Some("Hola mundo"))
    });
    let stage = label(&app, cx, "stage");
    assert_eq!(stage.as_deref(), Some("Pidiendo el ejercicio a la IA…"));
}

#[gpui_kit::test]
fn cancelling_returns_to_the_form(cx: &mut TestAppContext) {
    let Some((app, ai)) = open(cx, vec![Answer::Hold("{")]) else {
        return;
    };
    ask(&app, cx, "Pilas");
    app.wait_for(cx, |_, _| ai.requests() == 1);
    click(&app, cx, "generation-cancel");
    wait_for(&app, cx, "topic");
    assert_eq!(field(&app, cx, "topic"), "Pilas");
    ai.wait_for_hang_up();
}

#[gpui_kit::test]
fn an_error_can_be_retried(cx: &mut TestAppContext) {
    let Some((app, ai)) = open(cx, vec![Answer::Fail, exercise_answer()]) else {
        return;
    };
    ask(&app, cx, "Pilas");
    wait_for(&app, cx, "generation-error");
    click(&app, cx, "retry");
    wait_for(&app, cx, "draft-title");
    assert_eq!(ai.requests(), 2);
}

#[gpui_kit::test]
fn an_untouched_draft_is_discarded_without_asking(cx: &mut TestAppContext) {
    let Some((app, _ai)) = open_draft(cx) else {
        return;
    };
    press_on(&app, cx, "discard");
    app.wait_for(cx, |window, _| in_the_list(window));
}

#[gpui_kit::test]
fn an_edited_draft_asks_first(cx: &mut TestAppContext) {
    let Some((app, _ai)) = open_draft(cx) else {
        return;
    };
    fill(&app, cx, "draft-title", "Otro título");
    press_on(&app, cx, "discard");
    assert_eq!(
        label(&app, cx, "discard-question").as_deref(),
        Some("Has editado el borrador. ¿Descartarlo de todos modos?")
    );
    press_on(&app, cx, "keep-editing");
    assert_eq!(label(&app, cx, "discard-question"), None);
    // The button at the top asks too.
    click(&app, cx, "back");
    assert_eq!(label(&app, cx, "discard").as_deref(), Some("Sí, descartar"));
    press_on(&app, cx, "discard");
    app.wait_for(cx, |window, _| in_the_list(window));
}

#[gpui_kit::test]
fn editing_changes_reason_and_cases(cx: &mut TestAppContext) {
    let Some((app, _ai)) = open_draft(cx) else {
        return;
    };
    fill(&app, cx, "draft-title", "");
    let reason = |app: &TestApp, cx: &mut TestAppContext| label(app, cx, "reason");
    assert_eq!(reason(&app, cx).as_deref(), Some("Escribe un título."));
    app.update(cx, |window, _| assert!(disabled(window, "create")));
    fill(&app, cx, "draft-title", "Vocales");
    assert_eq!(reason(&app, cx), None);

    // Three of the four cases are visible.
    let toggle = |app: &TestApp, cx: &mut TestAppContext, id: (&'static str, usize)| {
        app.update(cx, |window, cx| {
            for _ in 0..200 {
                if window.find(id).focused() == Some(true) {
                    break;
                }
                window.press("tab", cx);
                window.render_frame(cx);
            }
            window.press("space", cx);
        });
    };
    toggle(&app, cx, ("remove", 0));
    app.update(cx, |window, _| {
        assert!(window.try_find(("visible", 2usize)).is_some());
        assert!(window.try_find(("visible", 3usize)).is_none());
    });
    toggle(&app, cx, ("visible", 0));
    assert_eq!(reason(&app, cx), None);
    toggle(&app, cx, ("visible", 1));
    assert_eq!(
        reason(&app, cx).as_deref(),
        Some("Al menos un caso debe ser visible.")
    );
    app.update(cx, |window, _| assert!(disabled(window, "create")));
}

#[gpui_kit::test]
fn creates_the_exercise_and_opens_it(cx: &mut TestAppContext) {
    let Some((app, _ai)) = open_draft(cx) else {
        return;
    };
    fill(&app, cx, "draft-title", "  Vocales  ");
    press_on(&app, cx, "create");
    wait_for(&app, cx, "run");
    assert_eq!(label(&app, cx, "title").as_deref(), Some("Vocales"));
    let exercise = saved(&app, "vocales").unwrap();
    assert_eq!(exercise.title, "Vocales");
    assert_eq!(exercise.topic, "Cadenas");
    assert_eq!(exercise.statement.trim_end(), "Cuenta las **vocales**.");
    let cases: Vec<_> = exercise
        .cases
        .iter()
        .map(|case| (case.expected.as_i64().unwrap(), case.visible))
        .collect();
    assert_eq!(cases, [(2, true), (1, true), (1, true), (0, false)]);
}

#[gpui_kit::test]
fn a_failed_creation_keeps_the_draft(cx: &mut TestAppContext) {
    let Some((app, _ai)) = open_draft(cx) else {
        return;
    };
    let folder = app.home().join("Documents/CodeArena");
    fs::remove_dir_all(&folder).unwrap();
    fs::write(&folder, "not a folder").unwrap();
    press_on(&app, cx, "create");
    wait_for(&app, cx, "generation-error");
    assert_eq!(field(&app, cx, "draft-title"), "Contar vocales");
    fs::remove_file(&folder).unwrap();
    fs::create_dir(&folder).unwrap();
    press_on(&app, cx, "create-retry");
    wait_for(&app, cx, "run");
}

#[gpui_kit::test]
fn leaving_cancels_the_generation(cx: &mut TestAppContext) {
    let Some((app, ai)) = open(cx, vec![Answer::Hold("{")]) else {
        return;
    };
    ask(&app, cx, "Pilas");
    app.wait_for(cx, |_, _| ai.requests() == 1);
    click(&app, cx, "back");
    app.wait_for(cx, |window, _| in_the_list(window));
    ai.wait_for_hang_up();
}

#[gpui_kit::test]
fn the_missing_provider_warning_goes_away_once_configured(cx: &mut TestAppContext) {
    let app = open_app_with(cx, |_| {});
    open_screen(&app, cx);
    wait_for(&app, cx, "provider-settings");
    click(&app, cx, "provider-settings");
    wait_for(&app, cx, "ai-key");
    app.update(cx, |_, cx| {
        Backend::block(cx, |core| async move {
            let key = "sk-test".to_string();
            core.set_ai_key(Provider::Anthropic, key).await.unwrap();
        });
    });
    app.update(cx, |window, cx| window.press("escape", cx));
    app.wait_for(cx, |window, _| {
        window.try_find("ai-key").is_none() && window.try_find("provider-settings").is_none()
    });
}
