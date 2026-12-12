//! Pieces the Grid, the NowPlayingBar and the Player screen share: the Status badge, the
//! transport wording and Station images.

use gpui::{
    AnyElement, FontWeight, InteractiveElement, IntoElement, ParentElement, Role,
    StatefulInteractiveElement, Styled, StyledImage, div, img, px, rgb, svg,
};
use somafm_core::player::Status;

use crate::theme;

/// The badge's name (for assistive tech) and its visible text.
pub fn status_text(status: &Status) -> (&'static str, String) {
    match status {
        Status::Playing => ("Playing", "Playing".into()),
        Status::Stopped => ("Paused", "Paused".into()),
        Status::Connecting { reconnecting: true } => ("Reconnecting", "Reconnecting...".into()),
        Status::Connecting {
            reconnecting: false,
        } => ("Connecting", "Connecting...".into()),
        Status::Error { message, .. } => ("Error", message.clone()),
    }
}

/// The transport button's text, and whether it is busy connecting.
pub fn primary_label(status: &Status) -> (&'static str, bool) {
    match status {
        Status::Playing => ("Stop", false),
        Status::Connecting { .. } => ("Connecting", true),
        Status::Error { .. } => ("Retry", false),
        Status::Stopped => ("Play", false),
    }
}

/// The Status badge: a 16px hue line (dim when paused, dashed when reconnecting) or a
/// warning icon on error, then the state word.
pub fn status_badge(id: &'static str, status: &Status, hue: u32) -> impl IntoElement {
    let (label, text) = status_text(status);
    let still = matches!(status, Status::Stopped);
    let mark: AnyElement = match status {
        Status::Error { .. } => svg()
            .path("icons/warning.svg")
            .size(px(16.))
            .flex_none()
            .text_color(rgb(theme::INK))
            .into_any_element(),
        Status::Connecting { reconnecting: true } => div()
            .flex()
            .flex_none()
            .gap(px(3.))
            .children((0..2).map(|_| div().w(px(4.)).h(px(2.)).bg(rgb(hue))))
            .into_any_element(),
        _ => div()
            .w(px(16.))
            .h(px(2.))
            .flex_none()
            .bg(rgb(if still { theme::INK_DIM } else { hue }))
            .into_any_element(),
    };
    div()
        .id(id)
        .role(Role::Status)
        .aria_label(label)
        .flex()
        .items_center()
        .gap(px(8.))
        .flex_none()
        .max_w_full()
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(if still { theme::INK_DIM } else { theme::INK }))
        .child(mark)
        .child(
            div()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .child(text.to_uppercase()),
        )
}

/// A Station image that falls back to the Station's name when it cannot load.
pub fn station_image(url: String, title: String) -> impl IntoElement {
    let fallback = title.clone();
    img(url)
        .size_full()
        .object_fit(gpui::ObjectFit::Cover)
        .with_fallback(move || name_tile(&fallback))
        .with_loading(|| div().size_full().into_any_element())
}

/// The Svelte `.fallback`: the Station's name centred on the well.
fn name_tile(title: &str) -> AnyElement {
    div()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .p(px(8.))
        .text_center()
        .font_weight(FontWeight::BOLD)
        .child(title.to_string())
        .into_any_element()
}

/// The transport button's action: Stop while playing, Play or Retry otherwise. Inert while
/// connecting.
pub fn toggle_playback(core: &somafm_core::Core, state: &somafm_core::player::PlayerState) {
    use somafm_core::player::{ToggleAction, toggle_action};
    if matches!(state.status, Status::Connecting { .. }) {
        return;
    }
    match toggle_action(state) {
        ToggleAction::Stop => core.stop(),
        ToggleAction::Play(id) => {
            let _ = core.play(&id);
        }
        ToggleAction::Nothing => {}
    }
}
