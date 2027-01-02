//! Main navigation.

use std::rc::Rc;

use gpui_kit::component::label::Label;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::shortcuts::SETTINGS_LABEL;
use crate::theme::tokens;

pub const WIDTH: Pixels = px(220.);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Section {
    List,
    Progress,
}

type Handler<T> = Rc<dyn Fn(T, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct Sidebar {
    current: Section,
    on_navigate: Handler<Section>,
    on_settings: Handler<()>,
}

impl Sidebar {
    pub fn new(
        current: Section,
        on_navigate: impl Fn(Section, &mut Window, &mut App) + 'static,
        on_settings: impl Fn((), &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            current,
            on_navigate: Rc::new(on_navigate),
            on_settings: Rc::new(on_settings),
        }
    }
}

/// An entry of the sidebar: icon, text and the keyboard focus outline.
fn entry(
    id: &'static str,
    icon: &'static str,
    label: &'static str,
    current: bool,
    window: &mut Window,
    cx: &mut App,
) -> impl StatefulInteractiveElement + Styled + IntoElement {
    let t = tokens(cx);
    let focus = window.use_keyed_state(id, cx, |_, cx| cx.focus_handle().tab_stop(true));
    let focus = focus.read(cx).clone();
    let colour = if current { t.on_brand } else { t.text_muted };
    div()
        .id(id)
        .test_support()
        .track_focus(&focus)
        .aria_label(label)
        .flex()
        .items_center()
        .gap(px(10.))
        .min_h(px(44.))
        .px(px(10.))
        .rounded(px(8.))
        .border_2()
        .border_color(transparent_black())
        .focus_visible(|style| style.border_color(t.accent))
        .cursor_pointer()
        .text_color(colour)
        .font_weight(if current {
            FontWeight::SEMIBOLD
        } else {
            FontWeight::MEDIUM
        })
        .map(|entry| {
            if current {
                entry.bg(t.brand)
            } else {
                entry.hover(|style| style.text_color(t.text))
            }
        })
        .child(svg().path(icon).size(px(18.)).text_color(colour))
        .child(label)
}

impl RenderOnce for Sidebar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = tokens(cx);
        let mut link = |id, icon, label, section, window: &mut Window| {
            let on_navigate = self.on_navigate.clone();
            let current = self.current == section;
            entry(id, icon, label, current, window, cx)
                .role(Role::Link)
                .aria_selected(current)
                .on_click(move |_, window, cx| on_navigate(section, window, cx))
        };
        let on_settings = self.on_settings.clone();
        div()
            .id("sidebar")
            .role(Role::Navigation)
            .aria_label("Navegación principal")
            .flex()
            .flex_col()
            .flex_none()
            .gap(px(8.))
            .w(WIDTH)
            .h_full()
            .px(px(16.))
            .py(px(24.))
            .bg(t.bg_sidebar)
            .border_r_1()
            .border_color(t.border)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .px(px(8.))
                    .pb(px(20.))
                    .text_size(px(18.))
                    .font_weight(FontWeight::BOLD)
                    .child(img("logo.svg").size(px(32.)))
                    .child(
                        div()
                            .flex()
                            .child(Label::new("Code"))
                            .child(Label::new("Arena").text_color(t.highlight)),
                    ),
            )
            .child(link(
                "nav-list",
                "icons/codearena/list.svg",
                "Ejercicios",
                Section::List,
                window,
            ))
            .child(link(
                "nav-progress",
                "icons/codearena/user.svg",
                "Mi progreso",
                Section::Progress,
                window,
            ))
            .child(
                entry(
                    "nav-settings",
                    "icons/codearena/settings.svg",
                    "Ajustes",
                    false,
                    window,
                    cx,
                )
                .role(Role::Button)
                .mt_auto()
                .tooltip(|window, cx| {
                    Tooltip::new(format!("Ajustes ({})", SETTINGS_LABEL)).build(window, cx)
                })
                .on_click(move |_, window, cx| on_settings((), window, cx)),
            )
    }
}
