//! The settings dialog.

mod ai;
mod appearance;
mod environment;
mod general;
#[cfg(test)]
mod tests;

use std::future::Future;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use codearena_core::config::Config;
use codearena_core::error::AppResult;
use codearena_core::Core;
use gpui_kit::base::{Button, DialogClose, ScrollBounce, TestSupportExt as _, TestTextExt as _};
use gpui_kit::component::dialog::DialogEntrance;
use gpui_kit::component::input::Input;
use gpui_kit::component::label::Label;
use gpui_kit::component::live_region::LiveRegion;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::searchable_list::SearchableListItem;
use gpui_kit::component::select::{Select, SelectState};
use gpui_kit::component::{
    ActiveTheme as _, Icon, IconName, InteractiveElementExt as _, WindowExt as _,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::backend::Backend;
use crate::theme::{tokens, Tokens};
use ai::AiSection;
use appearance::AppearanceSection;
use environment::EnvironmentSection;
use general::GeneralSection;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Section {
    General,
    Appearance,
    Environment,
    Ai,
}

/// Opens the settings. `on_config_change` gets each configuration once it is
/// saved, which can be just after `on_close`.
pub fn open(
    section: Section,
    on_config_change: impl Fn(Config, &mut Window, &mut App) + 'static,
    on_close: impl Fn(&mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) {
    let saved = Saved {
        config: cx.new(|cx| Backend::core(cx).config()),
        on_change: Rc::new(on_config_change),
    };
    let view = cx.new(|cx| Settings::new(section, saved, window, cx));
    let on_close = Rc::new(on_close);
    window.open_dialog(cx, move |dialog, window, cx| {
        let t = tokens(cx);
        let space = window.viewport_size() - size(px(48.), px(48.));
        let content = view.clone();
        let closing = view.clone();
        let closable = view.clone();
        let on_close = on_close.clone();
        dialog
            .title("Ajustes")
            .entrance(DialogEntrance::None)
            .centered()
            .w(space.width.min(px(860.)))
            .h(space.height.min(px(620.)))
            .p_0()
            .border_color(t.border_strong)
            .close_button(false)
            .content(move |body, _, _| {
                // The kit's title names the dialog but cannot be styled: the
                // header of this view covers it, one line and a gap higher.
                body.p_0()
                    .mt(rems(-1.75))
                    .min_h_0()
                    .bg(t.surface)
                    .child(content.clone())
            })
            // Enter in a field must not close the dialog.
            .on_ok(|_, _, _| false)
            // The button, Escape and a click outside all ask here first.
            .on_cancel(move |_, _, cx| !closable.read(cx).busy(cx))
            .on_close(move |_, window, cx| {
                closing.update(cx, |view, cx| {
                    view.general
                        .update(cx, |general, cx| general.save_name(window, cx));
                });
                on_close(window, cx);
            })
    });
}

type OnChange = Rc<dyn Fn(Config, &mut Window, &mut App)>;

/// The saved configuration, shared by the sections.
#[derive(Clone)]
struct Saved {
    config: Entity<Config>,
    on_change: OnChange,
}

impl Saved {
    /// Waits for `saving` and hands its result over. The error is for the user.
    fn store(
        &self,
        saving: Task<AppResult<Config>>,
        window: &mut Window,
        cx: &mut App,
    ) -> Task<Result<(), SharedString>> {
        let saved = self.clone();
        window.spawn(cx, async move |cx| {
            let config = saving.await.map_err(|e| e.to_string())?;
            cx.update(|window, cx| {
                saved.config.write(cx, config.clone());
                (saved.on_change)(config, window, cx);
            })
            .map_err(|e| e.to_string().into())
        })
    }

    /// Asks for a file or a folder and saves it, unless the user cancels.
    fn pick<F>(
        &self,
        folder: bool,
        save: impl FnOnce(Arc<Core>, PathBuf) -> F + 'static,
        window: &mut Window,
        cx: &mut App,
    ) -> Task<Result<(), SharedString>>
    where
        F: Future<Output = AppResult<Config>> + Send + 'static,
    {
        let chosen = cx.prompt_for_paths(PathPromptOptions {
            files: !folder,
            directories: folder,
            multiple: false,
            prompt: Some("Elegir".into()),
        });
        let saved = self.clone();
        window.spawn(cx, async move |cx| {
            let paths = match chosen.await {
                Ok(answer) => answer.map_err(|e| e.to_string())?,
                Err(_) => None,
            };
            let Some(path) = paths.and_then(|paths| paths.into_iter().next()) else {
                return Ok(());
            };
            let storing = cx
                .update(|window, cx| {
                    let core = Backend::core(cx).clone();
                    let saving = Backend::call(cx, |_| save(core, path));
                    saved.store(saving, window, cx)
                })
                .map_err(|e| e.to_string())?;
            storing.await
        })
    }
}

enum Content {
    General,
    Appearance(Entity<AppearanceSection>),
    Environment(Entity<EnvironmentSection>),
    Ai(Entity<AiSection>),
}

struct Settings {
    section: Section,
    content: Content,
    scroll: ScrollHandle,
    general: Entity<GeneralSection>,
    saved: Saved,
}

impl Settings {
    fn new(section: Section, saved: Saved, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut settings = Self {
            section,
            content: Content::General,
            scroll: ScrollHandle::new(),
            general: cx.new(|cx| GeneralSection::new(saved.clone(), window, cx)),
            saved,
        };
        settings.show(section, window, cx);
        settings
    }

    fn show(&mut self, section: Section, window: &mut Window, cx: &mut Context<Self>) {
        let saved = self.saved.clone();
        self.section = section;
        // Each section starts at its top.
        self.scroll = ScrollHandle::new();
        self.content = match section {
            Section::General => Content::General,
            Section::Appearance => {
                Content::Appearance(cx.new(|cx| AppearanceSection::new(saved, window, cx)))
            }
            Section::Environment => {
                let scroll = self.scroll.clone();
                Content::Environment(cx.new(|cx| EnvironmentSection::new(saved, scroll, cx)))
            }
            Section::Ai => Content::Ai(cx.new(|cx| AiSection::new(saved, window, cx))),
        };
        cx.notify();
    }

    /// A running script must not lose its terminal.
    fn busy(&self, cx: &App) -> bool {
        matches!(&self.content, Content::Environment(view) if view.read(cx).running())
    }

    fn nav_button(
        &self,
        id: &'static str,
        label: &'static str,
        section: Section,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let t = tokens(cx);
        let current = self.section == section;
        Button::new(id)
            .accessibility_label(label)
            .aria_selected(current)
            .disabled(!current && self.busy(cx))
            .styles(|styles| styles.disabled(|style| style.opacity(0.5).cursor_default()))
            .justify_start()
            .min_h(px(40.))
            .px(px(12.))
            .rounded(px(8.))
            .cursor_pointer()
            .focus_visible(outline(t))
            // Also on the current one: without a hover style GPUI would keep
            // the hovered look after the pointer leaves.
            .hover(|style| style.text_color(t.text))
            .map(|button| {
                if current {
                    button
                        .bg(t.selected)
                        .text_color(t.text)
                        .font_weight(FontWeight::SEMIBOLD)
                } else {
                    button
                        .bg(t.bg_sidebar)
                        .text_color(t.text_muted)
                        .font_weight(FontWeight::MEDIUM)
                }
            })
            .on_click(cx.listener(move |settings, _, window, cx| {
                if settings.section != section {
                    settings.show(section, window, cx);
                }
            }))
            .child(label)
    }
}

impl Render for Settings {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = tokens(cx);
        let busy = self.busy(cx);
        div()
            .size_full()
            .flex()
            .flex_col()
            .text_size(px(14.))
            .text_color(t.text)
            .line_height(relative(1.21))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_between()
                    .px(px(20.))
                    .py(px(16.))
                    .border_b_1()
                    .border_color(t.border)
                    .child(heading("Ajustes", 2))
                    .child(DialogClose::new().trigger(|button| {
                        button
                            .accessibility_label("Cerrar ajustes")
                            .disabled(busy)
                            .styles(|styles| styles.disabled(|style| style.cursor_default()))
                            .size(px(36.))
                            .rounded(px(8.))
                            .bg(t.surface)
                            .text_color(t.text_muted)
                            .cursor_pointer()
                            .hover(|style| style.text_color(t.text).bg(t.surface_raised))
                            .focus_visible(outline(t))
                            .child(Icon::new(IconName::Close).size(px(18.)))
                    })),
            )
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .child(
                        div()
                            .id("settings-sections")
                            .role(Role::Navigation)
                            .aria_label("Secciones de ajustes")
                            .flex()
                            .flex_col()
                            .flex_none()
                            .gap(px(4.))
                            .w(px(180.))
                            .p(px(12.))
                            .border_r_1()
                            .border_color(t.border)
                            .bg(t.bg_sidebar)
                            .rounded_bl(px(12.))
                            .child(self.nav_button(
                                "settings-general",
                                "General",
                                Section::General,
                                cx,
                            ))
                            .child(self.nav_button(
                                "settings-appearance",
                                "Apariencia",
                                Section::Appearance,
                                cx,
                            ))
                            .child(self.nav_button(
                                "settings-environment",
                                "Entorno",
                                Section::Environment,
                                cx,
                            ))
                            .child(self.nav_button("settings-ai", "IA", Section::Ai, cx)),
                    )
                    .child(
                        div()
                            .relative()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .child(ScrollBounce::new(
                                "settings-bounce",
                                &self.scroll,
                                div()
                                    .id(("settings-content", self.section as usize))
                                    .size_full()
                                    .track_scroll(&self.scroll)
                                    .overflow_y_scroll()
                                    .lock_scroll_axis()
                                    .child(div().w_full().px(px(24.)).py(px(20.)).map(|body| {
                                        match &self.content {
                                            Content::General => body.child(self.general.clone()),
                                            Content::Appearance(view) => body.child(view.clone()),
                                            Content::Environment(view) => body.child(view.clone()),
                                            Content::Ai(view) => body.child(view.clone()),
                                        }
                                    })),
                            ))
                            .vertical_scrollbar(&self.scroll),
                    ),
            )
    }
}

/// An option of a list.
#[derive(Clone)]
struct Choice<T> {
    label: SharedString,
    value: T,
}

impl<T: Clone + PartialEq> SearchableListItem for Choice<T> {
    type Value = T;

    fn title(&self) -> SharedString {
        self.label.clone()
    }

    fn value(&self) -> &T {
        &self.value
    }
}

fn choice<T>(label: impl Into<SharedString>, value: T) -> Choice<T> {
    Choice {
        label: label.into(),
        value,
    }
}

/// The outline of the control that the keyboard is on. It is painted under
/// the control, which needs a background.
fn outline(t: Tokens) -> impl FnOnce(StyleRefinement) -> StyleRefinement {
    move |style| {
        style.shadow(vec![BoxShadow {
            color: t.accent,
            offset: point(px(0.), px(0.)),
            blur_radius: px(0.),
            spread_radius: px(2.),
            inset: false,
        }])
    }
}

fn heading(text: &'static str, level: usize) -> impl IntoElement {
    div()
        .id(text)
        .role(Role::Heading)
        .aria_level(level)
        .aria_label(text)
        .text_size(px(match level {
            2 => 18.,
            3 => 16.,
            _ => 15.,
        }))
        .font_weight(FontWeight::BOLD)
        .child(text)
        .test_text(text)
}

fn field_label(text: &'static str, cx: &App) -> Label {
    Label::new(text)
        .id(text)
        .mb(px(8.))
        .text_size(px(13.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(tokens(cx).text_soft)
}

fn hint(text: &'static str, cx: &App) -> Label {
    Label::new(text)
        .id(text)
        .mt(px(8.))
        .text_size(px(13.))
        .text_color(tokens(cx).text_muted)
}

/// A path or another value shown as code.
fn code_box(text: impl Into<SharedString>, cx: &App) -> Div {
    let t = tokens(cx);
    div()
        .flex_1()
        .min_w_0()
        .px(px(12.))
        .py(px(9.))
        .border_1()
        .border_color(t.border)
        .rounded(px(8.))
        .bg(t.bg)
        .font_family(cx.theme().mono_font_family.clone())
        .text_size(px(13.))
        .child(Label::new(text))
}

fn button(id: &'static str, label: &'static str, cx: &App) -> Button {
    let t = tokens(cx);
    Button::new(id)
        .accessibility_label(label)
        .flex_none()
        .min_h(px(40.))
        .px(px(14.))
        .border_1()
        .border_color(t.border_strong)
        .rounded(px(8.))
        .bg(t.surface_raised)
        .text_color(t.text)
        .font_weight(FontWeight::MEDIUM)
        .whitespace_nowrap()
        .cursor_pointer()
        .focus_visible(outline(t))
        .styles(|styles| styles.disabled(|style| style.opacity(0.55).cursor_default()))
        .child(label)
}

/// A text input at the width and height of the web version.
fn field(input: Input, cx: &App) -> impl IntoElement {
    div().w_full().max_w(px(360.)).child(
        input
            .min_h(px(40.))
            .px(px(12.))
            .bg(tokens(cx).bg)
            .text_size(px(14.)),
    )
}

/// A list with one option chosen.
fn list<T>(
    id: &'static str,
    label: &'static str,
    state: &Entity<SelectState<Vec<Choice<T>>>>,
    width: f32,
    cx: &App,
) -> impl IntoElement
where
    T: Clone + PartialEq + 'static,
{
    div().w(px(width)).h(px(40.)).child(
        Select::new(state)
            .id(id)
            .accessibility_label(label)
            .h(px(40.))
            .px(px(12.))
            .bg(tokens(cx).bg)
            .text_size(px(14.)),
    )
}

/// What went wrong in a section, announced at once.
fn error_box(text: SharedString, cx: &App) -> impl IntoElement {
    let t = tokens(cx);
    div()
        .id("settings-error")
        .test_support()
        .mb(px(16.))
        .px(px(14.))
        .py(px(10.))
        .rounded(px(8.))
        .bg(t.err_bg)
        .text_color(t.err_text)
        .child(LiveRegion::new("settings-error-text", text.clone()).assertive())
        .test_text(text)
}

/// The result of an action, announced when it appears.
fn status(
    id: &'static str,
    result: &Result<SharedString, SharedString>,
    color: Hsla,
    cx: &App,
) -> impl IntoElement {
    let t = tokens(cx);
    let (text, color) = match result {
        Ok(text) => (text, color),
        Err(text) => (text, t.err_text),
    };
    let region = LiveRegion::new(id, text.clone())
        .mt(px(8.))
        .text_size(px(13.))
        .text_color(color);
    if result.is_err() {
        region.assertive()
    } else {
        region
    }
    .test_text(text)
}
