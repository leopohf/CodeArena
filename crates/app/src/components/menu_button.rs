//! A button that opens a small menu. The kit's own menu opens with nothing
//! highlighted and stays open when Tab leaves it.

use gpui_kit::base::ElementExt as _;
use gpui_kit::component::button::{Button, ButtonCustomVariant, ButtonVariants as _};
use gpui_kit::component::Disableable as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::theme::tokens;

/// The index of the chosen item.
pub struct Chosen(pub usize);

pub struct MenuButton {
    id: &'static str,
    icon: &'static str,
    label: &'static str,
    disabled: bool,
    menu_label: &'static str,
    items: &'static [&'static str],
    open: bool,
    button: FocusHandle,
    menu: FocusHandle,
    item_focus: Vec<FocusHandle>,
    button_bounds: Bounds<Pixels>,
    _focus_out: Subscription,
}

impl EventEmitter<Chosen> for MenuButton {}

/// A button with a border that does not change under the pointer.
pub fn plain_button(id: &'static str, fill: Hsla, cx: &App) -> Button {
    let border = tokens(cx).border_strong;
    Button::new(id)
        .custom(
            ButtonCustomVariant::new(cx)
                .color(border)
                .hover(fill)
                .active(fill),
        )
        .outline()
        .border_color(border)
        .bg(fill)
        .px_4()
}

impl MenuButton {
    pub fn new(
        id: &'static str,
        icon: &'static str,
        label: &'static str,
        menu_label: &'static str,
        items: &'static [&'static str],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let menu = cx.focus_handle();
        Self {
            id,
            icon,
            label,
            disabled: false,
            menu_label,
            items,
            open: false,
            button: cx.focus_handle(),
            item_focus: items
                .iter()
                .map(|_| cx.focus_handle().tab_stop(true))
                .collect(),
            button_bounds: Bounds::default(),
            _focus_out: cx.on_focus_out(&menu, window, |this, _, window, cx| {
                if !this.menu.contains_focused(window, cx) && !this.button.is_focused(window) {
                    this.close(cx);
                }
            }),
            menu,
        }
    }

    pub fn set_state(&mut self, label: &'static str, disabled: bool, cx: &mut Context<Self>) {
        self.label = label;
        self.disabled = disabled;
        cx.notify();
    }

    fn toggle(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open = !self.open;
        if self.open {
            self.item_focus[0].focus(window, cx);
        }
        cx.notify();
    }

    fn close(&mut self, cx: &mut Context<Self>) {
        self.open = false;
        cx.notify();
    }

    fn choose(&mut self, item: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.close(cx);
        self.button.focus(window, cx);
        cx.emit(Chosen(item));
    }

    fn on_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let count = self.items.len();
        let current = self.item_focus.iter().position(|f| f.is_focused(window));
        let next = match (event.keystroke.key.as_str(), current) {
            ("escape", _) => {
                self.close(cx);
                self.button.focus(window, cx);
                cx.stop_propagation();
                return;
            }
            ("down", Some(i)) => (i + 1) % count,
            ("up", Some(i)) => (i + count - 1) % count,
            _ => return,
        };
        self.item_focus[next].focus(window, cx);
        cx.stop_propagation();
    }

    fn render_menu(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = tokens(cx);
        div()
            .id("menu")
            .test_support()
            .role(Role::Menu)
            .aria_label(self.menu_label)
            .track_focus(&self.menu)
            .on_key_down(cx.listener(Self::on_key))
            .on_mouse_down_out(cx.listener(|this, event: &MouseDownEvent, _, cx| {
                // The button closes the menu itself.
                if !this.button_bounds.contains(&event.position) {
                    this.close(cx);
                }
            }))
            .occlude()
            .absolute()
            .top(self.button_bounds.size.height + px(6.))
            .right_0()
            .min_w(px(140.))
            .p(px(6.))
            .flex()
            .flex_col()
            .border_1()
            .border_color(t.border)
            .rounded(px(8.))
            .bg(t.surface_raised)
            .children(self.items.iter().enumerate().map(|(i, item)| {
                div()
                    .id(*item)
                    .test_support()
                    .role(Role::MenuItem)
                    .aria_label(*item)
                    .track_focus(&self.item_focus[i])
                    .flex()
                    .items_center()
                    .min_h(px(40.))
                    .px(px(12.))
                    .rounded(px(6.))
                    .cursor_pointer()
                    .hover(|style| style.bg(t.selected))
                    .focus(|style| style.bg(t.selected))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.choose(i, window, cx);
                    }))
                    .child(*item)
            }))
    }
}

impl Render for MenuButton {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = tokens(cx);
        let this = cx.entity().downgrade();
        let colour = if self.disabled { t.text_muted } else { t.text };
        div()
            .relative()
            .flex_none()
            .on_prepaint(move |bounds, _, cx| {
                this.update(cx, |this, _| this.button_bounds = bounds).ok();
            })
            .child(
                plain_button(self.id, t.surface, cx)
                    .accessibility_label(self.label)
                    .aria_expanded(self.open)
                    .track_focus(&self.button)
                    .disabled(self.disabled)
                    .on_click(cx.listener(|this, _, window, cx| this.toggle(window, cx)))
                    .h(px(44.))
                    .text_color(colour)
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(svg().path(self.icon).size(px(16.)).text_color(colour))
                    .child(div().text_size(px(14.)).child(self.label)),
            )
            .when(self.open, |this| this.child(deferred(self.render_menu(cx))))
    }
}
