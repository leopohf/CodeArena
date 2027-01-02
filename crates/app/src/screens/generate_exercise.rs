//! Writes a new exercise with AI: the request, the answer as it arrives, and
//! the draft to review before it is saved.

#[cfg(test)]
mod tests;

use std::rc::Rc;

use codearena_core::ai::generate::{ExerciseDraft, GenerateRequest};
use codearena_core::ai::prompts::{MAX_DESCRIPTION_CHARS, MAX_TOPIC_CHARS};
use codearena_core::error::{AppError, AppResult};
use codearena_core::exercises::model::{Difficulty, TestCase};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::{
    IndentInline, Input, InputEvent, InputState, OutdentInline, Textarea, TextareaState,
};
use gpui_kit::component::label::Label;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::select::{Select, SelectState};
use gpui_kit::component::{ActiveTheme as _, IndexPath};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::backend::Backend;
use crate::components::announced::announced;
use crate::components::button::{action, button, primary_action};
use crate::components::case_table::{case_table, case_values};
use crate::components::choice::{difficulties, Choice};
use crate::components::difficulty_badge::difficulty_badge;
use crate::components::generation_stream::{actions, error_box, GenerationStream};
use crate::components::provider_notice::{discarded, OpenAiSettings, ProviderNotice};
use crate::components::statement_text::statement_text;
use crate::components::test_results::mono_block;
use crate::logic::generation::cannot_save;
use crate::theme::tokens;

const TITLE: &str = "Nuevo ejercicio con IA";

type Difficulties = Entity<SelectState<Vec<Choice<Difficulty>>>>;

/// Called with the exercise created, or `None` to go back to the list.
type OnLeave = Rc<dyn Fn(Option<String>, &mut Window, &mut App)>;

enum Phase {
    Form,
    Generating(Entity<GenerationStream>),
    Review(Box<Review>),
    Error(SharedString),
}

pub struct GenerateExercise {
    phase: Phase,
    topic: Entity<InputState>,
    difficulty: Difficulties,
    description: Entity<TextareaState>,
    last_request: Option<GenerateRequest>,
    provider: Entity<ProviderNotice>,
    focus: FocusHandle,
    on_leave: OnLeave,
    _changes: [Subscription; 4],
}

/// The draft received, and the parts that can be edited.
struct Review {
    draft: ExerciseDraft,
    title: Entity<InputState>,
    topic: Entity<InputState>,
    difficulty: Difficulties,
    statement: Entity<TextareaState>,
    cases: Vec<TestCase>,
    creating: bool,
    error: Option<SharedString>,
    confirm_discard: bool,
    _changes: [Subscription; 4],
}

fn difficulty_list(
    chosen: Difficulty,
    window: &mut Window,
    cx: &mut Context<GenerateExercise>,
) -> Difficulties {
    let row = match chosen {
        Difficulty::Easy => 0,
        Difficulty::Medium => 1,
        Difficulty::Hard => 2,
    };
    cx.new(|cx| SelectState::new(difficulties(), Some(IndexPath::new(row)), window, cx))
}

impl Review {
    fn new(draft: ExerciseDraft, window: &mut Window, cx: &mut Context<GenerateExercise>) -> Self {
        let exercise = &draft.exercise;
        let mut input = |value: &str| {
            let value = value.to_string();
            cx.new(|cx| InputState::new(window, cx).default_value(value))
        };
        let (title, topic) = (input(&exercise.title), input(&exercise.topic));
        let text = exercise.statement.clone();
        let statement = cx.new(|cx| TextareaState::new(window, cx).default_value(text));
        let difficulty = difficulty_list(exercise.difficulty, window, cx);
        // The preview, the badge and the reason below follow every change.
        let _changes = [
            cx.observe(&title, |_, _, cx| cx.notify()),
            cx.observe(&topic, |_, _, cx| cx.notify()),
            cx.observe(&statement, |_, _, cx| cx.notify()),
            cx.observe(&difficulty, |_, _, cx| cx.notify()),
        ];
        Self {
            title,
            topic,
            difficulty,
            statement,
            cases: exercise.cases.clone(),
            creating: false,
            error: None,
            confirm_discard: false,
            draft,
            _changes,
        }
    }

    fn difficulty(&self, cx: &App) -> Difficulty {
        let chosen = self.difficulty.read(cx).selected_value().copied();
        chosen.unwrap_or(self.draft.exercise.difficulty)
    }

    fn reason(&self, cx: &App) -> Option<&'static str> {
        cannot_save(
            &self.title.read(cx).value(),
            &self.topic.read(cx).value(),
            &self.statement.read(cx).value(),
            &self.cases,
        )
    }

    fn edited(&self, cx: &App) -> bool {
        let received = &self.draft.exercise;
        // Cases can only be removed, shown or hidden.
        let same_cases = self.cases.len() == received.cases.len()
            && self
                .cases
                .iter()
                .zip(&received.cases)
                .all(|(now, before)| now.visible == before.visible);
        !same_cases
            || *self.title.read(cx).value() != *received.title
            || *self.topic.read(cx).value() != *received.topic
            || *self.statement.read(cx).value() != *received.statement
            || self.difficulty(cx) != received.difficulty
    }

    /// The draft with the changes of the student.
    fn result(&self, cx: &App) -> ExerciseDraft {
        let mut draft = self.draft.clone();
        draft.exercise.title = self.title.read(cx).value().trim().to_string();
        draft.exercise.topic = self.topic.read(cx).value().trim().to_string();
        draft.exercise.difficulty = self.difficulty(cx);
        draft.exercise.statement = self.statement.read(cx).value().to_string();
        draft.exercise.cases = self.cases.clone();
        draft
    }
}

impl GenerateExercise {
    pub fn new(
        on_leave: impl Fn(Option<String>, &mut Window, &mut App) + 'static,
        open_settings: OpenAiSettings,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let topic = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Pilas, recursión, cadenas…")
                .validate(|text, _| text.chars().count() <= MAX_TOPIC_CHARS)
        });
        let description = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder("Qué debe pedir el ejercicio, ejemplos, restricciones…")
        });
        let notice = "Para generar ejercicios conecta tu propio proveedor de IA: añade tu API \
                      key (o un modelo local compatible con OpenAI) en Ajustes › IA.";
        let provider = cx.new(|cx| ProviderNotice::new(notice, open_settings, cx));
        let _changes = [
            cx.observe(&provider, |_, _, cx| cx.notify()),
            cx.subscribe_in(&topic, window, |this, _, event, window, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) {
                    this.submit(window, cx);
                }
            }),
            // Its text decides whether "Generar" is enabled.
            cx.observe(&topic, |_, _, cx| cx.notify()),
            cx.observe(&description, |_, _, cx| cx.notify()),
        ];
        Self {
            phase: Phase::Form,
            topic,
            difficulty: difficulty_list(Difficulty::Medium, window, cx),
            description,
            last_request: None,
            provider,
            focus: cx.focus_handle(),
            on_leave: Rc::new(on_leave),
            _changes,
        }
    }

    /// The focused control may be gone with its phase.
    fn show(&mut self, phase: Phase, window: &mut Window, cx: &mut Context<Self>) {
        self.phase = phase;
        self.focus.focus(window, cx);
        cx.notify();
    }

    fn leave(&self, created: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        let on_leave = self.on_leave.clone();
        window.defer(cx, move |window, cx| on_leave(created, window, cx));
    }

    fn can_submit(&self, cx: &App) -> bool {
        let description = self.description.read(cx).value();
        !self.topic.read(cx).value().trim().is_empty()
            && description.trim().chars().count() <= MAX_DESCRIPTION_CHARS
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.can_submit(cx) {
            return;
        }
        let difficulty = self.difficulty.read(cx).selected_value().copied();
        let request = GenerateRequest {
            topic: self.topic.read(cx).value().trim().to_string(),
            difficulty: difficulty.unwrap_or(Difficulty::Medium),
            description: self.description.read(cx).value().trim().to_string(),
        };
        self.generate(request, window, cx);
    }

    fn retry(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(request) = self.last_request.clone() {
            self.generate(request, window, cx);
        }
    }

    fn generate(&mut self, request: GenerateRequest, window: &mut Window, cx: &mut Context<Self>) {
        self.last_request = Some(request.clone());
        let (stream, result) = GenerationStream::start(
            |core, id, on_event| async move { core.generate_exercise(id, request, on_event).await },
            cx,
        );
        self.show(Phase::Generating(stream), window, cx);
        cx.spawn_in(window, async move |this, cx| {
            let result = result.await;
            this.update_in(cx, |this, window, cx| this.finished(result, window, cx))
        })
        .detach();
    }

    fn finished(
        &mut self,
        result: AppResult<ExerciseDraft>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let phase = match result {
            Ok(draft) => Phase::Review(Box::new(Review::new(draft, window, cx))),
            Err(AppError::Cancelled) => Phase::Form,
            Err(e) => Phase::Error(e.to_string().into()),
        };
        self.show(phase, window, cx);
    }

    /// Edits the draft in review, if there is one.
    fn edit(&mut self, change: impl FnOnce(&mut Review), cx: &mut Context<Self>) {
        if let Phase::Review(review) = &mut self.phase {
            change(review);
            cx.notify();
        }
    }

    fn create(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Phase::Review(review) = &mut self.phase else {
            return;
        };
        if review.creating || review.reason(cx).is_some() {
            return;
        }
        review.creating = true;
        review.error = None;
        let draft = review.result(cx);
        cx.notify();
        let creating = Backend::call(cx, |core| async move { core.create_exercise(draft).await });
        cx.spawn_in(window, async move |this, cx| {
            let created = creating.await;
            this.update_in(cx, |this, window, cx| match created {
                Ok(id) => this.leave(Some(id), window, cx),
                Err(e) => this.edit(
                    |review| {
                        review.creating = false;
                        review.error = Some(e.to_string().into());
                    },
                    cx,
                ),
            })
        })
        .detach();
    }

    /// Goes back to the list. A draft with changes asks first.
    fn discard(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Phase::Review(review) = &mut self.phase {
            if !review.confirm_discard && review.edited(cx) {
                review.confirm_discard = true;
                cx.notify();
                return;
            }
        }
        self.leave(None, window, cx);
    }

    fn form(&self, cx: &mut Context<Self>) -> Div {
        let t = tokens(cx);
        let length = self.description.read(cx).value().chars().count();
        let too_long = length > MAX_DESCRIPTION_CHARS;
        column()
            .child(labelled(
                "Tema",
                text_input("topic", "Tema", &self.topic, cx),
            ))
            .child(labelled(
                "Complejidad",
                difficulty_select(&self.difficulty, cx),
            ))
            .child(
                labelled(
                    "Descripción (opcional)",
                    textarea("Descripción (opcional)", &self.description, 120., cx),
                )
                .child(
                    Label::new(format!("{length} / {MAX_DESCRIPTION_CHARS}"))
                        .id("description-length")
                        .self_end()
                        .text_size(px(12.))
                        .text_color(if too_long { t.err_text } else { t.text_muted }),
                ),
            )
            .child(
                actions().child(
                    primary_action("exercise-generate", "Generar", cx)
                        .disabled(!self.can_submit(cx))
                        .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx))),
                ),
            )
    }

    fn failed(&self, error: SharedString, cx: &mut Context<Self>) -> Div {
        let missing = self.provider.read(cx).missing();
        error_box(error, cx)
            .px(px(20.))
            .py(px(16.))
            .rounded(px(12.))
            .child(
                actions()
                    .mt(px(12.))
                    .child(action("back-to-form", "Volver al formulario", cx).on_click(
                        cx.listener(|this, _, window, cx| this.show(Phase::Form, window, cx)),
                    ))
                    .child(
                        primary_action("retry", "Reintentar", cx)
                            .on_click(cx.listener(|this, _, window, cx| this.retry(window, cx))),
                    )
                    .when(missing, |actions| {
                        actions.child(action("error-settings", "Abrir Ajustes › IA", cx).on_click(
                            cx.listener(|this, _, window, cx| {
                                this.provider
                                    .update(cx, |notice, cx| notice.open_settings(window, cx));
                            }),
                        ))
                    }),
            )
    }

    fn review(&self, review: &Review, cx: &mut Context<Self>) -> Div {
        let t = tokens(cx);
        let statement = review.statement.read(cx).value();
        let exercise = &review.draft.exercise;
        let templates = exercise.templates.as_ref();
        let parameters = exercise.function.parameters.iter();
        let parameters: Vec<_> = parameters
            .map(|p| format!("{}: {}", p.name, p.type_name))
            .collect();
        let signature = format!(
            "{}({}): {}",
            exercise.function.name,
            parameters.join(", "),
            exercise.function.returns
        );
        let codes = [
            (
                "template-java",
                "PLANTILLA JAVA",
                templates.and_then(|t| t.java.clone()),
            ),
            (
                "template-typescript",
                "PLANTILLA TYPESCRIPT",
                templates.and_then(|t| t.typescript.clone()),
            ),
        ];
        column()
            .children(discarded(&review.draft.discarded, cx))
            .child(
                div()
                    .flex()
                    .gap(px(16.))
                    .child(
                        labelled(
                            "Título",
                            text_input("draft-title", "Título", &review.title, cx),
                        )
                        .flex_grow(2.)
                        .flex_basis(px(0.))
                        .min_w_0(),
                    )
                    .child(
                        labelled("Tema", text_input("draft-topic", "Tema", &review.topic, cx))
                            .flex_1()
                            .min_w_0(),
                    )
                    .child(
                        labelled(
                            "Complejidad",
                            div()
                                .flex()
                                .items_center()
                                .gap(px(10.))
                                .child(difficulty_select(&review.difficulty, cx))
                                .child(difficulty_badge(review.difficulty(cx), cx)),
                        )
                        .flex_1()
                        .min_w_0(),
                    ),
            )
            .child(
                div()
                    .flex()
                    .gap(px(16.))
                    .child(
                        labelled(
                            "Enunciado (Markdown)",
                            textarea("Enunciado (Markdown)", &review.statement, 330., cx),
                        )
                        .flex_1()
                        .min_w_0(),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .h(px(356.))
                            .border_1()
                            .border_color(t.border)
                            .rounded(px(8.))
                            .bg(t.surface)
                            .child(
                                div()
                                    .id("preview")
                                    .size_full()
                                    .overflow_y_scrollbar()
                                    .child(
                                        div()
                                            .px(px(16.))
                                            .py(px(12.))
                                            .line_height(relative(1.5))
                                            .child(caption("VISTA PREVIA", cx))
                                            .child(statement_text(statement, cx)),
                                    ),
                            ),
                    ),
            )
            .child(
                div()
                    .child(caption("FIRMA", cx))
                    .child(
                        Label::new(signature)
                            .id("signature")
                            .mb(px(12.))
                            .font_family(cx.theme().mono_font_family.clone())
                            .text_size(px(13.)),
                    )
                    .children(codes.into_iter().filter_map(|(id, name, code)| {
                        let block = mono_block(id, code?.trim_end().to_string(), cx);
                        Some(div().mb(px(12.)).child(caption(name, cx)).child(block))
                    })),
            )
            .child(
                div().child(caption("CASOS DE PRUEBA", cx)).child(
                    div()
                        .border_1()
                        .border_color(t.border)
                        .bg(t.surface)
                        .child(self.cases(review, cx)),
                ),
            )
            .child(self.footer(review, cx))
    }

    fn cases(&self, review: &Review, cx: &mut Context<Self>) -> impl IntoElement {
        let rows = review.cases.iter().enumerate().map(|(i, case)| {
            let [input, expected] = case_values(case, cx);
            let visible = Checkbox::new(("visible", i))
                .accessibility_label(format!("Caso {} visible", i + 1))
                .checked(case.visible)
                .on_change(cx.listener(move |this, on: &bool, _, cx| {
                    this.edit(|review| review.cases[i].visible = *on, cx);
                }));
            let remove = button(("remove", i), format!("Quitar caso {}", i + 1), cx)
                .min_h(px(32.))
                .px(px(10.))
                .border_1()
                .border_color(tokens(cx).border_strong)
                .text_size(px(13.))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.edit(|review| _ = review.cases.remove(i), cx);
                }))
                .child("Quitar");
            vec![
                input,
                expected,
                visible.into_any_element(),
                remove.into_any_element(),
            ]
        });
        let columns = [
            ("Entrada", None),
            ("Esperado", None),
            ("Visible", Some(100.)),
            ("Quitar", Some(100.)),
        ];
        case_table(&columns, rows.collect(), cx)
    }

    fn footer(&self, review: &Review, cx: &mut Context<Self>) -> Div {
        let t = tokens(cx);
        let reason = review.reason(cx);
        let confirm = review.confirm_discard;
        let hint = |id: &'static str, text: &'static str| {
            announced(id, text, |region| {
                region.text_size(px(14.)).text_color(t.text_muted)
            })
        };
        column()
            .children(review.error.clone().map(|error| error_box(error, cx)))
            .children(reason.map(|reason| hint("reason", reason)))
            .when(confirm, |footer| {
                footer.child(hint(
                    "discard-question",
                    "Has editado el borrador. ¿Descartarlo de todos modos?",
                ))
            })
            .child(
                actions()
                    .when(review.error.is_some(), |actions| {
                        actions.child(
                            action("create-retry", "Reintentar", cx)
                                .disabled(review.creating)
                                .on_click(
                                    cx.listener(|this, _, window, cx| this.create(window, cx)),
                                ),
                        )
                    })
                    .child(
                        action(
                            "discard",
                            if confirm {
                                "Sí, descartar"
                            } else {
                                "Descartar"
                            },
                            cx,
                        )
                        .on_click(cx.listener(|this, _, window, cx| this.discard(window, cx))),
                    )
                    .when(confirm, |actions| {
                        actions.child(action("keep-editing", "Seguir editando", cx).on_click(
                            cx.listener(|this, _, _, cx| {
                                this.edit(|review| review.confirm_discard = false, cx);
                            }),
                        ))
                    })
                    .child(
                        primary_action(
                            "create",
                            if review.creating {
                                "Creando…"
                            } else {
                                "Crear ejercicio"
                            },
                            cx,
                        )
                        .disabled(reason.is_some() || review.creating)
                        .on_click(cx.listener(|this, _, window, cx| this.create(window, cx))),
                    ),
            )
    }
}

impl Render for GenerateExercise {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        const BACK: &str = "← Volver a Ejercicios";
        let t = tokens(cx);
        let content = match &self.phase {
            Phase::Form => self.form(cx),
            Phase::Generating(stream) => div().child(stream.clone()),
            Phase::Error(error) => self.failed(error.clone(), cx),
            Phase::Review(review) => self.review(review, cx),
        };
        let notice = self.provider.read(cx).missing() && matches!(self.phase, Phase::Form);
        div()
            .id("generate-exercise")
            .track_focus(&self.focus)
            .size_full()
            .overflow_y_scrollbar()
            .child(
                div()
                    .px(px(48.))
                    .py(px(40.))
                    .flex()
                    .flex_col()
                    .gap(px(24.))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .items_start()
                            .gap(px(8.))
                            .child(
                                button("back", BACK, cx)
                                    .min_h(px(40.))
                                    .text_color(t.text_muted)
                                    .hover(|style| style.text_color(t.text))
                                    .on_click(
                                        cx.listener(|this, _, window, cx| this.discard(window, cx)),
                                    )
                                    .child(BACK),
                            )
                            .child(
                                div()
                                    .id("generate-title")
                                    .test_support()
                                    .role(Role::Heading)
                                    .aria_level(1)
                                    .aria_label(TITLE)
                                    .text_size(px(30.))
                                    .line_height(px(36.))
                                    .font_weight(FontWeight::BOLD)
                                    .child(TITLE),
                            ),
                    )
                    .children(notice.then(|| self.provider.clone()))
                    .child(content),
            )
    }
}

fn column() -> Div {
    div().flex().flex_col().gap(px(20.)).max_w(px(960.))
}

/// A control under its label, which is also the control's accessible name.
fn labelled(label: &'static str, control: impl IntoElement) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(6.))
        .child(
            div()
                .text_size(px(14.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(label),
        )
        .child(control)
}

fn text_input(
    id: &'static str,
    label: &'static str,
    state: &Entity<InputState>,
    cx: &App,
) -> impl IntoElement {
    Input::new(state)
        .id(id)
        .aria_label(label)
        .min_h(px(40.))
        .px(px(12.))
        .bg(tokens(cx).surface)
        .text_size(px(14.))
}

fn textarea(
    label: &'static str,
    state: &Entity<TextareaState>,
    height: f32,
    cx: &App,
) -> impl IntoElement {
    // Tab goes on to the next control instead of writing a tab.
    div()
        .capture_action(|_: &IndentInline, window, cx| {
            window.focus_next(cx);
            cx.stop_propagation();
        })
        .capture_action(|_: &OutdentInline, window, cx| {
            window.focus_prev(cx);
            cx.stop_propagation();
        })
        .child(
            Textarea::new(state)
                .aria_label(label)
                .h(px(height))
                .bg(tokens(cx).surface)
                .text_size(px(14.)),
        )
}

fn difficulty_select(state: &Difficulties, cx: &App) -> impl IntoElement {
    div().flex_1().min_w_0().child(
        Select::new(state)
            .id("difficulty")
            .accessibility_label("Complejidad")
            .h(px(40.))
            .px(px(12.))
            .bg(tokens(cx).surface)
            .text_size(px(14.)),
    )
}

fn caption(text: &'static str, cx: &App) -> Label {
    Label::new(text)
        .id(text)
        .mb(px(6.))
        .text_size(px(12.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(tokens(cx).text_muted)
}
