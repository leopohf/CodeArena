//! "General": the exercises folder and the student's name.

use codearena_core::config::MAX_NAME_CHARS;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{button, code_box, error_box, field, field_label, heading, status, Saved};
use crate::backend::Backend;
use crate::theme::tokens;

pub struct GeneralSection {
    saved: Saved,
    name: Entity<InputState>,
    /// The last name sent to be saved: leaving the field and closing the
    /// dialog can both ask for it.
    sent_name: String,
    name_status: Option<Result<SharedString, SharedString>>,
    error: Option<SharedString>,
    _name_events: Subscription,
}

impl GeneralSection {
    pub fn new(saved: Saved, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let sent_name = saved.config.read(cx).name.clone().unwrap_or_default();
        let name = cx.new(|cx| {
            InputState::new(window, cx)
                .default_value(&sent_name)
                .placeholder("Aparece en Mi progreso")
                .validate(|name, _| name.chars().count() <= MAX_NAME_CHARS)
        });
        let _name_events = cx.subscribe_in(&name, window, |this, _, event, window, cx| {
            if matches!(event, InputEvent::Blur | InputEvent::PressEnter { .. }) {
                this.save_name(window, cx);
            }
        });
        Self {
            saved,
            name,
            sent_name,
            name_status: None,
            error: None,
            _name_events,
        }
    }

    pub fn save_name(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let typed = self.name.read(cx).value();
        let name = typed.trim().to_string();
        if name == self.sent_name {
            return;
        }
        self.sent_name = name.clone();
        self.name_status = None;
        cx.notify();
        let sent = name.clone();
        let saving = Backend::call(cx, |core| async move { core.set_name(name).await });
        let storing = self.saved.store(saving, window, cx);
        cx.spawn_in(window, async move |this, cx| {
            let result = storing.await;
            this.update_in(cx, |this, window, cx| {
                match &result {
                    // Shown as it was saved, unless the student went on typing.
                    Ok(()) if this.name.read(cx).value() == typed && typed != sent => {
                        this.name
                            .update(cx, |input, cx| input.set_value(sent, window, cx));
                    }
                    Ok(()) => {}
                    Err(_) => {
                        let saved = this.saved.config.read(cx).name.clone();
                        this.sent_name = saved.unwrap_or_default();
                    }
                }
                this.name_status = Some(result.map(|()| "Guardado".into()));
                cx.notify();
            })
        })
        .detach();
    }

    fn change_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.error = None;
        cx.notify();
        let storing = self.saved.pick(
            true,
            |core, folder| async move { core.set_exercises_folder(folder).await },
            window,
            cx,
        );
        cx.spawn(async move |this, cx| {
            let result = storing.await;
            this.update(cx, |this, cx| {
                this.error = result.err();
                cx.notify();
            })
        })
        .detach();
    }
}

impl Render for GeneralSection {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = tokens(cx);
        let folder = self.saved.config.read(cx).exercises_folder.display();
        let folder = folder.to_string();
        let mono = cx.theme().mono_font_family.clone();
        div()
            .child(heading("General", 3))
            .child(div().h(px(16.)))
            .children(self.error.clone().map(|error| error_box(error, cx)))
            .child(
                div()
                    .mb(px(24.))
                    .child(field_label("Carpeta de ejercicios", cx))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(12.))
                            .child(code_box(folder, cx))
                            .child(
                                button("settings-folder", "Cambiar…", cx).on_click(
                                    cx.listener(|this, _, window, cx| {
                                        this.change_folder(window, cx)
                                    }),
                                ),
                            ),
                    )
                    .child(
                        div()
                            .id("settings-folder-hint")
                            .role(Role::Label)
                            .aria_label(
                                "Cada ejercicio es una subcarpeta con su exercise.yaml y tus soluciones.",
                            )
                            .flex()
                            .items_baseline()
                            .mt(px(8.))
                            .text_size(px(13.))
                            .text_color(t.text_muted)
                            .child("Cada ejercicio es una subcarpeta con su ")
                            .child(
                                div()
                                    .font_family(mono)
                                    .text_size(px(12.))
                                    .child("exercise.yaml"),
                            )
                            .child(" y tus soluciones."),
                    ),
            )
            .child(
                div()
                    .mb(px(24.))
                    .child(field_label("Tu nombre", cx))
                    .child(field(
                        Input::new(&self.name)
                            .id("settings-name")
                            .aria_label("Tu nombre"),
                        cx,
                    ))
                    .when_some(self.name_status.as_ref(), |field, result| {
                        field.child(status("settings-name-status", result, t.text_muted, cx))
                    }),
            )
    }
}
