//! The draggable edge between two panes.

use std::rc::Rc;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::theme::tokens;

/// Pixels an arrow key moves the line.
const STEP: f32 = 24.;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Edge {
    /// A vertical line: it resizes the pane on its left.
    Right,
    /// A horizontal line: it resizes the pane below.
    Top,
}

/// The new size, and whether the drag or key press is over: time to remember it.
type OnResize = Rc<dyn Fn(f32, bool, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct Splitter {
    id: &'static str,
    label: &'static str,
    edge: Edge,
    /// Current, smallest and largest size of the pane it resizes.
    size: f32,
    min: f32,
    max: f32,
    on_resize: OnResize,
}

/// Where the pointer and the size were when the drag started.
#[derive(Clone, Copy, Default)]
struct Drag(Option<(Pixels, f32)>);

impl Splitter {
    pub fn new(
        id: &'static str,
        label: &'static str,
        edge: Edge,
        (size, min, max): (f32, f32, f32),
        on_resize: impl Fn(f32, bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            id,
            label,
            edge,
            size,
            min,
            max,
            on_resize: Rc::new(on_resize),
        }
    }
}

impl RenderOnce for Splitter {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = tokens(cx);
        let Self {
            id,
            label,
            edge,
            size,
            min,
            max,
            on_resize,
        } = self;
        let vertical = edge == Edge::Right;
        let drag = window.use_keyed_state((id, 0usize), cx, |_, _| Drag::default());
        let focus =
            window.use_keyed_state((id, 1usize), cx, |_, cx| cx.focus_handle().tab_stop(true));
        let focus = focus.read(cx).clone();
        let active = drag.read(cx).0.is_some() || focus.is_focused(window);
        let along = move |position: Point<Pixels>| if vertical { position.x } else { position.y };

        let resize = on_resize.clone();
        let on_key = move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
            let (back, forth) = if vertical {
                ("left", "right")
            } else {
                ("up", "down")
            };
            // Arrows move the line, Home and End take it to either end.
            let delta = match event.keystroke.key.as_str() {
                key if key == back => -STEP,
                key if key == forth => STEP,
                "home" => min - max,
                "end" => max - min,
                _ => return,
            };
            cx.stop_propagation();
            let size = if vertical { size + delta } else { size - delta };
            resize(size, true, window, cx);
        };

        let started = drag.clone();
        let listening = drag.clone();
        // Listens to the whole window: the pointer leaves the line at once.
        let tracker = canvas(
            |_, _, _| (),
            move |_, (), window, _| {
                let (moving, ending) = (listening.clone(), listening);
                let (move_to, end_at) = (on_resize.clone(), on_resize);
                let at = move |position, (from, size): (Pixels, f32)| {
                    let moved = f32::from(along(position) - from);
                    if vertical {
                        size + moved
                    } else {
                        size - moved
                    }
                };
                window.on_mouse_event(move |event: &MouseMoveEvent, _, window, cx| {
                    if let Some(start) = moving.read(cx).0 {
                        move_to(at(event.position, start), false, window, cx);
                    }
                });
                window.on_mouse_event(move |event: &MouseUpEvent, _, window, cx| {
                    let start = ending.read(cx).0;
                    if let Some(start) = start {
                        ending.write(cx, Drag(None));
                        end_at(at(event.position, start), true, window, cx);
                    }
                });
            },
        );

        // A 1 px line whose hit area is wider than the line itself.
        div()
            .relative()
            .flex_none()
            .bg(if active { t.accent } else { t.border })
            .map(|line| {
                if vertical {
                    line.w(px(1.)).h_full()
                } else {
                    line.h(px(1.)).w_full()
                }
            })
            .child(deferred(
                div()
                    .id(id)
                    .test_support()
                    .track_focus(&focus)
                    .role(Role::Splitter)
                    .aria_label(label)
                    .aria_orientation(if vertical {
                        Orientation::Vertical
                    } else {
                        Orientation::Horizontal
                    })
                    .aria_numeric_value(size.into())
                    .aria_min_numeric_value(min.into())
                    .aria_max_numeric_value(max.into())
                    .absolute()
                    .map(|area| {
                        if vertical {
                            area.top_0().bottom_0().left(px(-4.)).w(px(9.))
                        } else {
                            area.left_0().right_0().top(px(-4.)).h(px(9.))
                        }
                    })
                    .cursor(if vertical {
                        CursorStyle::ResizeColumn
                    } else {
                        CursorStyle::ResizeRow
                    })
                    .occlude()
                    .on_key_down(on_key)
                    .on_mouse_down(MouseButton::Left, move |event, _, cx| {
                        started.write(cx, Drag(Some((along(event.position), size))));
                    })
                    .child(tracker.absolute().size_0()),
            ))
    }
}
