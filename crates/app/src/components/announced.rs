//! Text that screen readers announce when it changes.

use gpui_kit::component::live_region::LiveRegion;
use gpui_kit::*;

/// Shows `region`, which carries `text`. Tests do not see what a `LiveRegion`
/// says, so its box repeats it; without a role, screen readers skip the box.
pub fn announced(
    id: &'static str,
    text: impl Into<SharedString>,
    region: impl FnOnce(LiveRegion) -> LiveRegion,
) -> impl IntoElement {
    let text = text.into();
    div()
        .id(id)
        .test_support()
        .aria_label(text.clone())
        .child(region(LiveRegion::new("live", text)))
}
