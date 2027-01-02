//! "Apariencia": theme, code font and terminal shell.

use codearena_core::config::appearance::{
    Appearance, MonoFont, Theme, MAX_FONT_SIZE, MIN_FONT_SIZE,
};
use gpui_kit::base::{Radio, RadioGroup};
use gpui_kit::component::select::{SelectEvent, SelectState};
use gpui_kit::component::{ActiveTheme as _, IndexPath};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{button, code_box, error_box, field_label, heading, hint, list, outline, Saved};
use crate::backend::Backend;
use crate::components::choice::{choice, Choice};
use crate::theme::{self, tokens};

const THEMES: [(&str, Theme, &str); 3] = [
    ("theme-system", Theme::System, "Sistema"),
    ("theme-dark", Theme::Dark, "Oscuro"),
    ("theme-light", Theme::Light, "Claro"),
];

pub struct AppearanceSection {
    saved: Saved,
    font: Entity<SelectState<Vec<Choice<MonoFont>>>>,
    size: Entity<SelectState<Vec<Choice<u8>>>>,
    error: Option<SharedString>,
    _changes: [Subscription; 2],
}

impl AppearanceSection {
    pub fn new(saved: Saved, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let current = saved.config.read(cx).appearance.clone();
        let font = cx.new(|cx| {
            let fonts = vec![
                choice("JetBrains Mono", MonoFont::Jetbrains),
                choice("Fuente monoespaciada del sistema", MonoFont::System),
            ];
            let row = usize::from(current.mono_font == MonoFont::System);
            SelectState::new(fonts, Some(IndexPath::new(row)), window, cx)
        });
        let size = cx.new(|cx| {
            let sizes = (MIN_FONT_SIZE..=MAX_FONT_SIZE)
                .map(|size| choice(format!("{size} px"), size))
                .collect();
            let row = current.font_size.saturating_sub(MIN_FONT_SIZE);
            SelectState::new(sizes, Some(IndexPath::new(row.into())), window, cx)
        });
        let _changes = [
            cx.subscribe_in(&font, window, |this, _, event, window, cx| {
                let SelectEvent::Confirm(Some(font)) = event else {
                    return;
                };
                this.save(|a| a.mono_font = *font, window, cx);
            }),
            cx.subscribe_in(&size, window, |this, _, event, window, cx| {
                let SelectEvent::Confirm(Some(size)) = event else {
                    return;
                };
                this.save(|a| a.font_size = *size, window, cx);
            }),
        ];
        Self {
            saved,
            font,
            size,
            error: None,
            _changes,
        }
    }

    fn save(
        &mut self,
        change: impl FnOnce(&mut Appearance),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.error = None;
        cx.notify();
        let mut next = self.saved.config.read(cx).appearance.clone();
        change(&mut next);
        // Shown at once; saved in the background.
        theme::apply(&next, cx);
        let saving = Backend::call(cx, move |core| async move {
            core.set_appearance(next.theme, next.mono_font, next.font_size)
                .await
        });
        let storing = self.saved.store(saving, window, cx);
        let config = self.saved.config.clone();
        cx.spawn_in(window, async move |this, cx| {
            let result = storing.await;
            if result.is_err() {
                // Also when the dialog was closed meanwhile.
                cx.update(|_, cx| theme::apply(&config.read(cx).appearance.clone(), cx))?;
            }
            this.update_in(cx, |this, window, cx| {
                if result.is_err() {
                    let saved = config.read(cx).appearance.clone();
                    this.font.update(cx, |font, cx| {
                        font.set_selected_value(&saved.mono_font, window, cx)
                    });
                    this.size.update(cx, |size, cx| {
                        size.set_selected_value(&saved.font_size, window, cx)
                    });
                }
                this.error = result.err();
                cx.notify();
            })
        })
        .detach();
    }

    fn choose_shell(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let storing = self.saved.pick(
            false,
            |core, file| async move { core.set_shell(file).await },
            window,
            cx,
        );
        self.store_shell(storing, cx);
    }

    fn clear_shell(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let saving = Backend::call(cx, |core| async move { core.clear_shell().await });
        let storing = self.saved.store(saving, window, cx);
        self.store_shell(storing, cx);
    }

    fn store_shell(&mut self, storing: Task<Result<(), SharedString>>, cx: &mut Context<Self>) {
        self.error = None;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = storing.await;
            this.update(cx, |this, cx| {
                this.error = result.err();
                cx.notify();
            })
        })
        .detach();
    }

    fn themes(&self, current: Theme, cx: &mut Context<Self>) -> impl IntoElement {
        let t = tokens(cx);
        RadioGroup::new("settings-theme")
            .axis(Axis::Horizontal)
            .aria_label("Tema")
            .flex()
            .p(px(4.))
            .gap(px(4.))
            .border_1()
            .border_color(t.border)
            .rounded(px(8.))
            .bg(t.bg)
            .children(THEMES.iter().enumerate().map(|(ix, &(id, theme, label))| {
                let checked = current == theme;
                Radio::new(id)
                    .accessibility_label(label)
                    .checked(checked)
                    .set_position(ix + 1, THEMES.len())
                    .flex()
                    .items_center()
                    .min_h(px(34.))
                    .px(px(14.))
                    .rounded(px(6.))
                    .bg(if checked { t.selected } else { t.bg })
                    .text_color(if checked { t.text } else { t.text_muted })
                    .font_weight(FontWeight::MEDIUM)
                    .cursor_pointer()
                    .focus_visible(outline(t))
                    .on_change({
                        let section = cx.entity();
                        move |_, _, window, cx| {
                            section
                                .update(cx, |this, cx| this.save(|a| a.theme = theme, window, cx))
                        }
                    })
                    .child(label)
            }))
    }
}

impl Render for AppearanceSection {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = tokens(cx);
        let appearance = self.saved.config.read(cx).appearance.clone();
        let shell = match &appearance.shell {
            Some(shell) => shell.display().to_string(),
            None => "El predeterminado de tu sistema".to_string(),
        };
        div()
            .child(heading("Apariencia", 3))
            .child(div().h(px(16.)))
            .children(self.error.clone().map(|error| error_box(error, cx)))
            .child(field_label("Tema", cx))
            .child(
                div()
                    .flex()
                    .mb(px(24.))
                    .child(self.themes(appearance.theme, cx)),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(16.))
                    .mb(px(16.))
                    .child(
                        div()
                            .child(field_label("Fuente del código", cx))
                            .child(list(
                                "settings-font",
                                "Fuente del código",
                                &self.font,
                                292.,
                                cx,
                            )),
                    )
                    .child(div().child(field_label("Tamaño", cx)).child(list(
                        "settings-font-size",
                        "Tamaño",
                        &self.size,
                        96.,
                        cx,
                    ))),
            )
            // Only a sample of the font: nothing for a screen reader.
            .child(
                div()
                    .mb(px(24.))
                    .px(px(14.))
                    .py(px(12.))
                    .border_1()
                    .border_color(t.border)
                    .rounded(px(8.))
                    .bg(t.bg)
                    .font_family(cx.theme().mono_font_family.clone())
                    .text_size(cx.theme().mono_font_size)
                    .child("const suma = (a: number, b: number) => a + b"),
            )
            .child(
                div()
                    .mb(px(16.))
                    .child(field_label("Shell del terminal", cx))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap(px(10.))
                            .child(code_box(shell, cx).min_w(px(200.)))
                            .child(button("settings-shell", "Elegir…", cx).on_click(
                                cx.listener(|this, _, window, cx| this.choose_shell(window, cx)),
                            ))
                            .when(appearance.shell.is_some(), |row| {
                                row.child(
                                    button("settings-shell-clear", "Usar el predeterminado", cx)
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.clear_shell(window, cx)
                                        })),
                                )
                            }),
                    )
                    .child(hint("Se usa al abrir un terminal nuevo.", cx)),
            )
    }
}
