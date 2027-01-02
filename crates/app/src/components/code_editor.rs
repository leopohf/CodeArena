//! The editor of the student's solution.

use std::rc::Rc;

use codearena_core::exercises::templates::Language;
use gpui_kit::component::input::{
    CompletionProvider, Editor, EditorState, GutterStyle, InputEvent, Rope, TabSize,
};
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::*;
use lsp_types::{CompletionContext, CompletionItem, CompletionResponse};

use crate::logic::completion::{is_word, suggestions};
use crate::theme::tokens;

/// The student changed the code. Loading a document is not an edit.
pub struct Edited(pub String);

pub struct CodeEditor {
    state: Entity<EditorState>,
    _edits: Subscription,
}

impl EventEmitter<Edited> for CodeEditor {}

impl CodeEditor {
    pub fn new(
        code: &str,
        language: Language,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let state = cx.new(|cx| {
            EditorState::new(window, cx)
                .language(name(language))
                .tab_size(tab_size(language))
                .line_number(true)
                .folding(false)
                .searchable(false)
                .soft_wrap(false)
        });
        let _edits = cx.subscribe(&state, |_, state, event, cx| {
            if matches!(event, InputEvent::Change) {
                let code = state.read(cx).value().to_string();
                cx.emit(Edited(code));
            }
        });
        let mut editor = Self { state, _edits };
        editor.load(code, language, window, cx);
        editor
    }

    /// Opens another document. It is not an edit, and undo cannot leave it.
    pub fn load(
        &mut self,
        code: &str,
        language: Language,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.state.update(cx, |state, cx| {
            state.set_highlighter(name(language), cx);
            state.set_tab_size(tab_size(language), cx);
            state.lsp_mut().completion_provider = Some(Rc::new(Words(language)));
            state.set_value(code.to_string(), window, cx);
        });
    }

    /// Replaces the whole document as one edit that undo takes back.
    pub fn replace(&mut self, code: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.state.update(cx, |state, cx| {
            state.replace_all(code.to_string(), window, cx);
        });
    }

    pub fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.state.update(cx, |state, cx| state.focus(window, cx));
    }
}

impl Render for CodeEditor {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = tokens(cx);
        let theme = cx.theme();
        let gutter = GutterStyle::default()
            .with_gap(px(16.))
            .with_line_number_color(t.text_faint)
            .with_active_line_number_color(t.text_muted);
        div().size_full().pt(px(8.)).pl(px(8.)).child(
            Editor::new(&self.state)
                .aria_label("Código de la solución")
                .bordered(false)
                .gutter_style(gutter)
                .h(relative(1.))
                .font_family(theme.mono_font_family.clone())
                .text_size(theme.mono_font_size)
                .line_height(px(24.)),
        )
    }
}

fn name(language: Language) -> &'static str {
    match language {
        Language::Java => "java",
        Language::Typescript => "typescript",
    }
}

fn tab_size(language: Language) -> TabSize {
    TabSize {
        tab_size: match language {
            Language::Java => 4,
            Language::Typescript => 2,
        },
        hard_tabs: false,
    }
}

struct Words(Language);

impl CompletionProvider for Words {
    fn completions(
        &self,
        text: &Rope,
        offset: usize,
        _: CompletionContext,
        _: &mut Window,
        _: &mut App,
    ) -> Task<Result<CompletionResponse>> {
        let words = suggestions(&text.to_string(), offset, self.0);
        let items = words
            .into_iter()
            .map(|label| CompletionItem::new_simple(label, String::new()));
        Task::ready(Ok(CompletionResponse::Array(items.collect())))
    }

    fn is_completion_trigger(&self, _: usize, text: &str, _: &mut App) -> bool {
        !text.is_empty() && text.chars().all(is_word)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use codearena_core::exercises::templates::Language;
    use gpui_kit::{AppContext as _, EntityInputHandler as _, TestAppContext};

    use super::{CodeEditor, Edited};
    use crate::testing::open_app;

    #[gpui_kit::test]
    fn composed_text_reaches_the_editor_once(cx: &mut TestAppContext) {
        let app = open_app(cx);
        let edits = Rc::new(RefCell::new(Vec::new()));
        let seen = edits.clone();
        let editor = app.update(cx, |window, cx| {
            let editor = cx.new(|cx| CodeEditor::new("", Language::Java, window, cx));
            cx.subscribe(&editor, move |_, Edited(code), _| {
                seen.borrow_mut().push(code.clone());
            })
            .detach();
            editor
        });
        app.update(cx, |window, cx| {
            let state = editor.read(cx).state.clone();
            state.update(cx, |state, cx| {
                state.replace_and_mark_text_in_range(None, "´", None, window, cx);
                state.replace_text_in_range(None, "á", window, cx);
            });
            assert_eq!(state.read(cx).value().to_string(), "á");
        });
        assert_eq!(edits.borrow().last().map(String::as_str), Some("á"));
    }

    #[gpui_kit::test]
    fn loading_a_solution_is_not_an_edit(cx: &mut TestAppContext) {
        let app = open_app(cx);
        let edits = Rc::new(RefCell::new(0));
        let seen = edits.clone();
        let editor = app.update(cx, |window, cx| {
            let editor = cx.new(|cx| CodeEditor::new("uno", Language::Java, window, cx));
            cx.subscribe(&editor, move |_, _: &Edited, _| *seen.borrow_mut() += 1)
                .detach();
            editor
        });
        app.update(cx, |window, cx| {
            editor.update(cx, |editor, cx| {
                editor.load("dos", Language::Typescript, window, cx);
            });
        });
        assert_eq!(*edits.borrow(), 0);
        app.update(cx, |window, cx| {
            editor.update(cx, |editor, cx| editor.replace("tres", window, cx));
        });
        assert_eq!(*edits.borrow(), 1);
    }
}
