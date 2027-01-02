//! Generates more cases for an exercise and adds the ones chosen.

use std::rc::Rc;

use codearena_core::ai::generate::CasesDraft;
use codearena_core::error::{AppError, AppResult};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::dialog::DialogEntrance;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::label::Label;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::WindowExt as _;
use gpui_kit::*;

use crate::backend::Backend;
use crate::components::announced::announced;
use crate::components::button::{action, primary_action};
use crate::components::case_table::{case_table, case_values};
use crate::components::generation_stream::GenerationStream;
use crate::components::provider_notice::{discarded, OpenAiSettings, ProviderNotice};
use crate::theme::tokens;

const TITLE: &str = "Generar casos con IA";

enum Phase {
    Form,
    Generating(Entity<GenerationStream>),
    Review {
        draft: CasesDraft,
        picked: Vec<bool>,
        error: Option<SharedString>,
    },
    Error(SharedString),
}

pub struct CasesDialog {
    exercise: String,
    phase: Phase,
    count: Entity<InputState>,
    provider: Entity<ProviderNotice>,
    saving: bool,
    focus: FocusHandle,
    on_done: Rc<dyn Fn(&mut App)>,
    _changes: Subscription,
}

impl CasesDialog {
    /// `on_done` runs once the cases are in the exercise.
    pub fn open(
        exercise: String,
        open_settings: OpenAiSettings,
        on_done: impl Fn(&mut App) + 'static,
        window: &mut Window,
        cx: &mut App,
    ) {
        let content = cx.new(|cx| {
            let count = cx.new(|cx| InputState::new(window, cx).default_value("5"));
            let _changes = cx.subscribe_in(
                &count,
                window,
                |this: &mut Self, _, event, window, cx| match event {
                    InputEvent::PressEnter { .. } => this.generate(window, cx),
                    _ => cx.notify(),
                },
            );
            let text = "Conecta tu proveedor de IA (API key o modelo local compatible con OpenAI) \
                        en Ajustes › IA.";
            Self {
                exercise,
                phase: Phase::Form,
                count,
                provider: cx.new(|cx| ProviderNotice::new(text, open_settings, cx)),
                saving: false,
                focus: cx.focus_handle(),
                on_done: Rc::new(on_done),
                _changes,
            }
        });
        let focus = content.read(cx).focus.clone();
        window.open_dialog(cx, move |dialog, window, cx| {
            let t = tokens(cx);
            let (closable, closed) = (content.clone(), content.clone());
            dialog
                .entrance(DialogEntrance::None)
                .centered()
                .w((window.viewport_size().width - px(48.)).min(px(720.)))
                .px(px(24.))
                .py(px(20.))
                .rounded(px(12.))
                .border_color(t.border_strong)
                .bg(t.surface)
                .close_button(false)
                .on_ok(|_, _, _| false)
                // Escape, a click outside and the buttons ask here first.
                .on_cancel(move |_, _, cx| !closable.read(cx).saving)
                .on_close(move |_, _, cx| {
                    // Cancels a generation at once, not when the dialog is dropped.
                    closed.update(cx, |this, _| this.phase = Phase::Form);
                })
                .child(content.clone())
        });
        focus.focus(window, cx);
    }

    /// The focused button may be gone; Escape must keep working.
    fn show(&mut self, phase: Phase, window: &mut Window, cx: &mut Context<Self>) {
        self.phase = phase;
        self.focus.focus(window, cx);
        cx.notify();
    }

    fn count(&self, cx: &App) -> Option<u8> {
        let count = self.count.read(cx).value().trim().parse().ok()?;
        (1..=20).contains(&count).then_some(count)
    }

    fn generate(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(count) = self.count(cx) else { return };
        if matches!(self.phase, Phase::Generating(_)) {
            return;
        }
        let exercise = self.exercise.clone();
        let (stream, result) = GenerationStream::start(
            |core, id, on_event| async move { core.generate_cases(id, exercise, count, on_event).await },
            cx,
        );
        let started = stream.downgrade();
        self.show(Phase::Generating(stream), window, cx);
        cx.spawn_in(window, async move |this, cx| {
            let result = result.await;
            this.update_in(cx, |this, window, cx| {
                // Closed meanwhile, or another one has started.
                if started.upgrade().is_some() {
                    this.finished(result, window, cx);
                }
            })
        })
        .detach();
    }

    fn finished(
        &mut self,
        result: AppResult<CasesDraft>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let phase = match result {
            Ok(draft) => Phase::Review {
                picked: vec![true; draft.cases.len()],
                draft,
                error: None,
            },
            Err(AppError::Cancelled) => Phase::Form,
            Err(e) => Phase::Error(e.to_string().into()),
        };
        self.show(phase, window, cx);
    }

    fn add(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Phase::Review {
            draft,
            picked,
            error,
        } = &mut self.phase
        else {
            return;
        };
        if self.saving || !picked.contains(&true) {
            return;
        }
        *error = None;
        let mut chosen = draft.clone();
        let mut picked = picked.iter();
        chosen.cases.retain(|_| picked.next() == Some(&true));
        self.saving = true;
        cx.notify();
        let exercise = self.exercise.clone();
        let saving = Backend::call(
            cx,
            |core| async move { core.add_cases(exercise, chosen).await },
        );
        cx.spawn_in(window, async move |this, cx| {
            let result = saving.await;
            this.update_in(cx, |this, window, cx| {
                this.saving = false;
                match result {
                    Ok(()) => {
                        window.close_dialog(cx);
                        (this.on_done.clone())(cx);
                    }
                    Err(e) => {
                        if let Phase::Review { error, .. } = &mut this.phase {
                            *error = Some(e.to_string().into());
                        }
                    }
                }
                cx.notify();
            })
        })
        .detach();
    }

    fn close_button(
        &self,
        id: &'static str,
        label: &'static str,
        cx: &App,
    ) -> gpui_kit::base::Button {
        action(id, label, cx).on_click(|_, window, cx| window.close_dialog(cx))
    }

    fn form(&self, cx: &mut Context<Self>) -> Div {
        const COUNT: &str = "Número de casos (1–20)";
        let t = tokens(cx);
        column()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(
                        Label::new(COUNT)
                            .id("count-label")
                            .text_size(px(14.))
                            .font_weight(FontWeight::SEMIBOLD),
                    )
                    .child(
                        div().w(px(120.)).child(
                            Input::new(&self.count)
                                .id("cases-count")
                                .aria_label(COUNT)
                                .min_h(px(40.))
                                .px(px(12.))
                                .bg(t.surface)
                                .text_size(px(14.)),
                        ),
                    ),
            )
            .child(
                actions()
                    .child(self.close_button("cases-close", "Cerrar", cx))
                    .child(
                        primary_action("cases-generate", "Generar", cx)
                            .disabled(self.count(cx).is_none())
                            .on_click(cx.listener(|this, _, window, cx| this.generate(window, cx))),
                    ),
            )
    }

    fn review(
        &self,
        draft: &CasesDraft,
        picked: &[bool],
        error: Option<SharedString>,
        cx: &mut Context<Self>,
    ) -> Div {
        let t = tokens(cx);
        let rows = draft.cases.iter().zip(picked).enumerate();
        let rows = rows.map(|(i, (case, on))| {
            let pick = Checkbox::new(("pick", i))
                .accessibility_label(format!("Añadir caso {}", i + 1))
                .checked(*on)
                .on_change(cx.listener(move |this, on: &bool, _, cx| {
                    if let Phase::Review { picked, .. } = &mut this.phase {
                        picked[i] = *on;
                    }
                    cx.notify();
                }));
            let [input, expected] = case_values(case, cx);
            let visibility = if case.visible { "Visible" } else { "Oculto" };
            let visibility = Label::new(visibility).id("visibility");
            vec![
                pick.into_any_element(),
                input,
                expected,
                visibility.into_any_element(),
            ]
        });
        let columns = [
            ("Añadir", Some(44.)),
            ("Entrada", None),
            ("Esperado", None),
            ("Visibilidad", Some(110.)),
        ];
        let table = case_table(&columns, rows.collect(), cx);
        let chosen = picked.iter().filter(|on| **on).count();
        let add = match (self.saving, chosen) {
            (true, _) => "Añadiendo…".to_string(),
            (_, 1) => "Añadir 1 caso".to_string(),
            _ => format!("Añadir {chosen} casos"),
        };
        column()
            .children(discarded(&draft.discarded, cx))
            .child(
                div()
                    .border_1()
                    .border_color(t.border)
                    .rounded(px(8.))
                    .overflow_hidden()
                    .child(
                        div()
                            .id("cases-scroll")
                            .max_h(px(340.))
                            .overflow_y_scrollbar()
                            .child(table),
                    ),
            )
            .child(
                Label::new(
                    "Se reescribirá exercise.yaml (se guarda una copia en exercise.yaml.bak).",
                )
                .id("cases-hint")
                .text_size(px(14.))
                .text_color(t.text_muted),
            )
            .children(error.map(|error| error_box(error, cx)))
            .child(
                actions()
                    .child(
                        self.close_button("cases-cancel", "Cancelar", cx)
                            .disabled(self.saving),
                    )
                    .child(
                        primary_action("cases-add", add, cx)
                            .disabled(chosen == 0 || self.saving)
                            .on_click(cx.listener(|this, _, window, cx| this.add(window, cx))),
                    ),
            )
    }
}

impl Render for CasesDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content = match &self.phase {
            Phase::Form => self.form(cx),
            Phase::Generating(stream) => div().child(stream.clone()),
            Phase::Error(error) => column().child(error_box(error.clone(), cx)).child(
                actions()
                    .child(self.close_button("cases-close", "Cerrar", cx))
                    .child(
                        primary_action("cases-retry", "Reintentar", cx)
                            .on_click(cx.listener(|this, _, window, cx| this.generate(window, cx))),
                    ),
            ),
            Phase::Review {
                draft,
                picked,
                error,
            } => self.review(draft, picked, error.clone(), cx),
        };
        let generating = matches!(self.phase, Phase::Generating(_));
        // The kit can only name a dialog with its own title, in its own place.
        column()
            .id("cases-dialog")
            .test_support()
            .role(Role::Group)
            .aria_label(TITLE)
            .track_focus(&self.focus)
            .child(
                div()
                    .id("cases-title")
                    .role(Role::Heading)
                    .aria_level(2)
                    .aria_label(TITLE)
                    .text_size(px(18.))
                    .font_weight(FontWeight::BOLD)
                    .child(TITLE),
            )
            .children((!generating).then(|| self.provider.clone()))
            .child(content)
    }
}

fn column() -> Div {
    div().flex().flex_col().gap(px(16.))
}

pub fn actions() -> Div {
    div().flex().flex_wrap().justify_end().gap(px(12.))
}

/// What went wrong, announced at once.
pub fn error_box(text: SharedString, cx: &App) -> Div {
    let t = tokens(cx);
    div()
        .px(px(14.))
        .py(px(10.))
        .rounded(px(8.))
        .bg(t.err_bg)
        .text_color(t.err_text)
        .child(announced("generation-error", text, |region| {
            region.assertive()
        }))
}
