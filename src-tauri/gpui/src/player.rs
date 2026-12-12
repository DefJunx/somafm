//! The Player screen: the selected Station's head, Now playing, transport, volume, the
//! Visualizer and Station history, on the Theme. It reads `somafm_core` and draws; playback
//! stays in the core. The foreground task calls `refresh` on core events and `set_bands`
//! on Visualizer frames.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use chrono::{DateTime, Local};
use gpui::{
    AccessibleAction, Bounds, BoxShadow, ClickEvent, Context, FocusHandle, FontFeatures,
    FontWeight, InteractiveElement, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent,
    MouseMoveEvent, ParentElement, Pixels, Render, Role, StatefulInteractiveElement, Styled,
    Toggled, Window, canvas, div, fill, point, prelude::*, px, relative, rgb, rgba, size, svg,
};
use somafm_core::Core;
use somafm_core::feed::Station;
use somafm_core::history::HistoryEntry;
use somafm_core::liked::LikedTrack;
use somafm_core::player::spectrum::BANDS;
use somafm_core::player::{DEFAULT_VOLUME, PlayerState, Status};
use tokio::runtime::Handle;

use crate::tracks::track_text;
use crate::{parts, theme};

/// Visualizer height in px; a silent band still draws a line this tall.
const VIZ_H: f32 = 56.0;
const MIN_LINE: f32 = 2.0;
/// Keyboard and screen-reader volume step.
const VOLUME_STEP: f32 = 0.05;

#[derive(Default)]
enum History {
    #[default]
    Empty,
    Loaded(Vec<HistoryEntry>),
    Unavailable,
}

/// The screen changed something other views show.
pub enum PlayerEvent {
    LikedChanged,
}

impl gpui::EventEmitter<PlayerEvent> for PlayerScreen {}

pub struct PlayerScreen {
    core: Arc<Core>,
    rt: Handle,
    state: PlayerState,
    station: Option<Station>,
    show_visualizer: bool,
    /// The selected Station is one of the Favourites.
    favourite: bool,
    /// Liked tracks, newest first, as the core held them at the last refresh.
    liked: Vec<LikedTrack>,
    bands: [f32; BANDS],
    history: History,
    /// The (Station, now-playing raw) the history was last requested for.
    requested: Option<(String, Option<String>)>,
    /// Volume before a mute, restored by unmuting.
    last_volume: f32,
    /// Where the volume track was last painted, for pointer-to-volume.
    volume_track: Rc<Cell<Bounds<Pixels>>>,
    primary_focus: FocusHandle,
    mute_focus: FocusHandle,
    volume_focus: FocusHandle,
    favourite_focus: FocusHandle,
}

impl PlayerScreen {
    /// Opens the screen: the Visualizer runs in the core only while this exists.
    pub fn new(core: Arc<Core>, rt: Handle, cx: &mut Context<Self>) -> Self {
        core.set_visualizer_active(true);
        let mut screen = Self {
            state: core.player_state(),
            core,
            rt,
            station: None,
            show_visualizer: false,
            favourite: false,
            liked: Vec::new(),
            bands: [0.0; BANDS],
            history: History::Empty,
            requested: None,
            last_volume: DEFAULT_VOLUME,
            volume_track: Rc::new(Cell::new(Bounds::default())),
            primary_focus: cx.focus_handle(),
            mute_focus: cx.focus_handle(),
            volume_focus: cx.focus_handle(),
            favourite_focus: cx.focus_handle(),
        };
        screen.refresh(cx);
        screen
    }

    /// Re-reads the core. Called on every core event that can change what the screen shows.
    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        self.state = self.core.player_state();
        let settings = self.core.settings();
        self.show_visualizer = settings.show_visualizer;
        self.liked = self.core.list_liked();
        self.favourite = self
            .state
            .station_id
            .as_ref()
            .is_some_and(|id| settings.favourites.contains(id));
        self.station = self.state.station_id.as_ref().and_then(|id| {
            self.core
                .stations()
                .stations
                .into_iter()
                .find(|s| &s.id == id)
        });
        self.load_history(cx);
        cx.notify();
    }

    /// One Visualizer frame from the core's band subscription.
    pub fn set_bands(&mut self, bands: [f32; BANDS], cx: &mut Context<Self>) {
        self.bands = bands;
        cx.notify();
    }

    /// Fetches the history when the Station or its track changes; a reply for an older
    /// request is dropped.
    fn load_history(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.state.station_id.clone() else {
            self.requested = None;
            self.history = History::Empty;
            return;
        };
        let key = (
            id.clone(),
            self.state.now_playing.as_ref().map(|n| n.raw.clone()),
        );
        if self.requested.as_ref() == Some(&key) {
            return;
        }
        if self
            .requested
            .as_ref()
            .is_none_or(|(station, _)| *station != id)
        {
            self.history = History::Empty;
        }
        self.requested = Some(key.clone());
        // The core's HTTP client needs its tokio runtime: a background thread blocks on it, so
        // the reply wakes this task through GPUI's executor, not a tokio waker.
        let (core, rt) = (self.core.clone(), self.rt.clone());
        let fetch = cx.background_spawn(async move { rt.block_on(core.station_history(&id)) });
        cx.spawn(async move |this, cx| {
            let result = fetch.await;
            this.update(cx, |screen, cx| {
                if screen.requested.as_ref() == Some(&key) {
                    screen.history = match result {
                        Ok(entries) => History::Loaded(entries),
                        Err(_) => History::Unavailable,
                    };
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    fn is_liked(&self, raw: &str) -> bool {
        self.state.station_id.as_ref().is_some_and(|id| {
            self.liked
                .iter()
                .any(|t| &t.station_id == id && t.raw == raw)
        })
    }

    /// Likes or unlikes the (selected Station, raw) pair through the core. Only the Now
    /// playing track and the Station's history rows offer it, so no other track can be liked.
    fn toggle_like(&mut self, raw: &str, cx: &mut Context<Self>) {
        if let Some(id) = &self.state.station_id {
            let _ = self.core.toggle_like(id, raw);
            self.liked = self.core.list_liked();
            cx.emit(PlayerEvent::LikedChanged);
            cx.notify();
        }
    }

    fn toggle_playback(&mut self) {
        parts::toggle_playback(&self.core, &self.state);
    }

    fn toggle_favourite(&mut self, cx: &mut Context<Self>) {
        if let Some(id) = self.state.station_id.clone() {
            let _ = self.core.toggle_favourite(&id);
            self.favourite = self.core.settings().favourites.contains(&id);
            cx.notify();
        }
    }

    fn set_volume(&mut self, volume: f32, cx: &mut Context<Self>) {
        // Whole percent, as the range input steps.
        let volume = (volume.clamp(0.0, 1.0) * 100.0).round() / 100.0;
        self.core.set_volume(volume);
        self.state.volume = volume;
        cx.notify();
    }

    fn nudge_volume(&mut self, by: f32, cx: &mut Context<Self>) {
        self.set_volume(self.state.volume + by, cx);
    }

    fn toggle_mute(&mut self, cx: &mut Context<Self>) {
        if self.state.volume > 0.0 {
            self.last_volume = self.state.volume;
            self.set_volume(0.0, cx);
        } else {
            let back = if self.last_volume > 0.0 {
                self.last_volume
            } else {
                DEFAULT_VOLUME
            };
            self.set_volume(back, cx);
        }
    }

    /// Sets the volume from a pointer position on the track.
    // shortcut: a drag stops when the pointer leaves the track, since mouse moves only reach the track itself; use on_drag_move to follow it past the edges.
    fn volume_at(&mut self, x: Pixels, cx: &mut Context<Self>) {
        let track = self.volume_track.get();
        if f32::from(track.size.width) <= 0.0 {
            return;
        }
        let volume = f32::from(x - track.origin.x) / f32::from(track.size.width);
        self.set_volume(volume, cx);
    }

    fn title(&self) -> String {
        match &self.station {
            Some(station) => station.title.clone(),
            None => self.state.station_id.clone().unwrap_or_default(),
        }
    }

    fn hue(&self) -> u32 {
        self.station
            .as_ref()
            .map_or(theme::INK_DIM, |s| theme::station_hue(&s.genres))
    }

    /// Playing or connecting: the accent line runs down the plate.
    fn live(&self) -> bool {
        matches!(
            self.state.status,
            Status::Playing | Status::Connecting { .. }
        )
    }

    fn shows_visualizer(&self) -> bool {
        self.show_visualizer && matches!(self.state.status, Status::Playing)
    }

    fn status_badge(&self) -> (&'static str, String) {
        parts::status_text(&self.state.status)
    }

    fn primary_label(&self) -> (&'static str, bool) {
        parts::primary_label(&self.state.status)
    }

    fn head(&self, title: &str, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_wrap()
            .gap(px(24.))
            .child(
                div()
                    .flex_none()
                    .size(px(216.))
                    .overflow_hidden()
                    .bg(rgb(theme::WELL))
                    .border_1()
                    .border_color(rgb(theme::HAIRLINE))
                    .child(match &self.station {
                        Some(s) => parts::station_image(s.xl_image.clone(), s.title.clone())
                            .into_any_element(),
                        None => div()
                            .size_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .p(px(16.))
                            .font_weight(FontWeight::BOLD)
                            .text_center()
                            .child(title.to_string())
                            .into_any_element(),
                    }),
            )
            .child(self.info(title, cx))
    }

    fn info(&self, title: &str, cx: &mut Context<Self>) -> impl IntoElement {
        let hue = self.hue();
        let live = self.live();
        let (label, text) = self.status_badge();
        let stopped = matches!(self.state.status, Status::Stopped);

        let mut line = div().flex().flex_wrap().items_center().gap(px(8.)).child(
            div()
                .id("status")
                .role(Role::Status)
                .aria_label(label)
                .flex()
                .items_center()
                .gap(px(8.))
                .flex_none()
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(if stopped { theme::INK_DIM } else { theme::INK }))
                .child(
                    div()
                        .w(px(16.))
                        .h(px(2.))
                        .bg(rgb(if live { hue } else { theme::INK_DIM })),
                )
                .child(text.to_uppercase()),
        );
        if let Some(station) = &self.station {
            line = line.child(
                div()
                    .id("meta")
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(8.))
                    .text_color(rgb(theme::INK_DIM))
                    .child(station.genres.join(" / "))
                    .child(div().w(px(4.)).h(px(4.)).bg(rgb(theme::HAIRLINE)))
                    .child(format!("{} listeners", station.listeners)),
            );
        }

        let now = match &self.state.now_playing {
            Some(np) => format!("{} - {}", np.artist.as_deref().unwrap_or(title), np.title),
            None => String::new(),
        };
        let mut info = div()
            .flex_1()
            .min_w(px(260.))
            .flex()
            .flex_col()
            .items_start()
            .child(
                div()
                    .id("title")
                    .role(Role::Heading)
                    .aria_level(1)
                    .aria_label(title.to_string())
                    .mb(px(8.))
                    .text_size(px(40.))
                    .line_height(px(48.))
                    .font_weight(FontWeight::BOLD)
                    .child(title.to_string()),
            )
            .child(line);
        if let Some(station) = &self.station {
            info = info.child(
                div()
                    .id("desc")
                    .max_w(px(352.))
                    .mt(px(16.))
                    .mb(px(8.))
                    .child(station.description.clone()),
            );
        }
        let heart = self.state.now_playing.as_ref().map(|np| {
            let raw = np.raw.clone();
            parts::heart_button(
                "heart-now",
                &np.raw,
                self.is_liked(&np.raw),
                cx.listener(move |this, _: &ClickEvent, _, cx| this.toggle_like(&raw, cx)),
            )
        });
        info = info.child(
            div()
                .w_full()
                .min_h(px(32.))
                .flex()
                .items_center()
                .gap(px(8.))
                .child(
                    div()
                        .id("now")
                        .role(Role::Label)
                        .aria_label(now.clone())
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .font_weight(FontWeight::MEDIUM)
                        .child(now),
                )
                .children(heart),
        );
        info.child(self.transport(hue, cx))
    }

    fn transport(&self, hue: u32, cx: &mut Context<Self>) -> impl IntoElement {
        let (label, busy) = self.primary_label();
        // Only the Play (and Retry) action is filled; Stop and Connecting stay outlined.
        let filled = matches!(self.state.status, Status::Stopped | Status::Error { .. });
        let mut primary = div()
            .id("primary")
            .role(Role::Button)
            .aria_label(label)
            .debug_selector(|| "primary".into())
            .track_focus(&self.primary_focus)
            .tab_index(0)
            .flex_none()
            .min_w(px(96.))
            .h(px(32.))
            .px(px(16.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(4.))
            .border_1()
            .border_color(rgb(if filled { theme::INK } else { theme::HAIRLINE }))
            .text_color(rgb(if filled { theme::GROUND } else { theme::INK }))
            .font_weight(if filled {
                FontWeight::BOLD
            } else {
                FontWeight::NORMAL
            })
            .focus_visible(|s| s.border_2().border_color(rgb(hue)))
            .child(label);
        // Busy is the Svelte `disabled`: no Click action is advertised, and the button dims.
        primary = if busy {
            primary.opacity(0.5)
        } else {
            let primary = primary
                .cursor_pointer()
                .on_click(cx.listener(|this, _: &ClickEvent, _, _| this.toggle_playback()));
            if filled {
                primary
                    .bg(rgb(theme::INK))
                    .hover(|s| s.bg(rgb(theme::INK_HOVER)))
            } else {
                primary.hover(|s| s.border_color(rgb(theme::INK_DIM)))
            }
        };

        let volume = self.state.volume;
        let muted = volume <= 0.0;
        let mute = div()
            .id("mute")
            .role(Role::Button)
            .aria_label(if muted { "Unmute" } else { "Mute" })
            .aria_toggled(if muted { Toggled::True } else { Toggled::False })
            .track_focus(&self.mute_focus)
            .tab_index(0)
            .flex_none()
            .size(px(32.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(4.))
            .border_1()
            .border_color(rgb(theme::HAIRLINE))
            .cursor_pointer()
            .focus_visible(|s| s.border_2().border_color(rgb(hue)))
            .hover(|s| s.border_color(rgb(theme::INK_DIM)))
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.toggle_mute(cx)))
            .child(
                svg()
                    .path(if muted {
                        "icons/mute.svg"
                    } else {
                        "icons/volume.svg"
                    })
                    .size(px(16.))
                    .text_color(rgb(theme::INK_DIM)),
            );

        let track = self.volume_track.clone();
        let view = cx.entity();
        let (up, down) = (view.clone(), view);
        let slider = div()
            .id("volume")
            .role(Role::Slider)
            .aria_label("Volume")
            .aria_numeric_value(f64::from(volume))
            .aria_min_numeric_value(0.0)
            .aria_max_numeric_value(1.0)
            .aria_numeric_value_step(0.01)
            .track_focus(&self.volume_focus)
            .tab_index(0)
            .relative()
            .flex_1()
            .h(px(16.))
            .cursor_pointer()
            .focus_visible(|s| s.border_2().border_color(rgb(hue)))
            .on_a11y_action(AccessibleAction::Increment, move |_, _, cx| {
                up.update(cx, |s, cx| s.nudge_volume(VOLUME_STEP, cx));
            })
            .on_a11y_action(AccessibleAction::Decrement, move |_, _, cx| {
                down.update(cx, |s, cx| s.nudge_volume(-VOLUME_STEP, cx));
            })
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, _, cx| {
                match ev.keystroke.key.as_str() {
                    "left" | "down" => this.nudge_volume(-VOLUME_STEP, cx),
                    "right" | "up" => this.nudge_volume(VOLUME_STEP, cx),
                    _ => {}
                }
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, ev: &MouseDownEvent, _, cx| this.volume_at(ev.position.x, cx)),
            )
            .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, _, cx| {
                if ev.pressed_button == Some(MouseButton::Left) {
                    this.volume_at(ev.position.x, cx);
                }
            }))
            // The track's own bounds, for pointer positions.
            .child(
                canvas(move |bounds, _, _| track.set(bounds), |_, _, _, _| {})
                    .absolute()
                    .size_full(),
            )
            .child(
                div()
                    .absolute()
                    .top(px(7.))
                    .left_0()
                    .right_0()
                    .h(px(2.))
                    .bg(rgb(theme::HAIRLINE)),
            )
            .child(
                div()
                    .absolute()
                    .top(px(7.))
                    .left_0()
                    .w(relative(volume))
                    .h(px(2.))
                    .bg(rgb(hue)),
            )
            .child(
                div()
                    .absolute()
                    .top(px(2.))
                    .left(relative(volume))
                    .w(px(2.))
                    .h(px(12.))
                    .bg(rgb(theme::INK)),
            );

        div()
            .id("transport")
            .w_full()
            .mt(px(8.))
            .flex()
            .flex_nowrap()
            .items_center()
            .gap(px(16.))
            .child(primary)
            .child(
                div()
                    .flex_1()
                    .min_w(px(96.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .text_color(rgb(theme::INK_DIM))
                    .child(mute)
                    .child(slider)
                    .child(
                        div()
                            .flex_none()
                            .w(px(24.))
                            .text_right()
                            .font_features(tabular())
                            .child(format!("{}", (volume * 100.0).round() as u32)),
                    ),
            )
            .when(self.state.station_id.is_some(), |row| {
                let label = if self.favourite {
                    "Remove from Favourites"
                } else {
                    "Add to Favourites"
                };
                row.child(
                    div()
                        .id("favourite")
                        .debug_selector(|| "favourite".into())
                        .role(Role::Button)
                        .aria_label(label)
                        .aria_toggled(if self.favourite {
                            Toggled::True
                        } else {
                            Toggled::False
                        })
                        .track_focus(&self.favourite_focus)
                        .tab_index(0)
                        .flex_none()
                        .size(px(32.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(4.))
                        .border_1()
                        .border_color(rgb(theme::HAIRLINE))
                        .cursor_pointer()
                        .focus_visible(|s| s.border_2().border_color(rgb(hue)))
                        .hover(|s| s.border_color(rgb(theme::INK_DIM)))
                        .on_click(
                            cx.listener(|this, _: &ClickEvent, _, cx| this.toggle_favourite(cx)),
                        )
                        .child(
                            svg()
                                .path(if self.favourite {
                                    "icons/star-filled.svg"
                                } else {
                                    "icons/star.svg"
                                })
                                .size(px(16.))
                                .text_color(rgb(if self.favourite {
                                    theme::INK
                                } else {
                                    theme::INK_DIM
                                })),
                        ),
                )
            })
    }

    fn visualizer(&self, hue: u32) -> impl IntoElement {
        let bands = self.bands;
        div()
            .id("visualizer")
            .mt(px(24.))
            .mb(px(16.))
            .h(px(VIZ_H))
            .w_full()
            .shadow(bloom(hue))
            .debug_selector(|| "visualizer".into())
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, _, window, _| paint_bands(bounds, &bands, hue, window),
                )
                .size_full(),
            )
    }

    fn history(&self, hue: u32, cx: &mut Context<Self>) -> impl IntoElement {
        let live_raw = match (&self.state.status, &self.state.now_playing) {
            (Status::Playing, Some(np)) => Some(np.raw.as_str()),
            _ => None,
        };
        let mut section = div()
            .id("history")
            .role(Role::Group)
            .aria_label("Station history")
            .pb(px(16.));
        match &self.history {
            History::Unavailable => {
                section = section.child(
                    div()
                        .id("history-unavailable")
                        .role(Role::Label)
                        .aria_label("History unavailable")
                        .debug_selector(|| "history-unavailable".into())
                        .text_color(rgb(theme::INK_DIM))
                        .child("History unavailable"),
                );
            }
            History::Loaded(entries) if !entries.is_empty() => {
                section = section.child(
                    div()
                        .flex()
                        .justify_between()
                        .items_center()
                        .h(px(24.))
                        .border_b_1()
                        .border_color(rgb(theme::HAIRLINE))
                        .text_color(rgb(theme::INK_DIM))
                        .font_weight(FontWeight::MEDIUM)
                        .child("STATION HISTORY")
                        .child("TIME"),
                );
                let mut list = div()
                    .id("history-list")
                    .role(Role::List)
                    .aria_label("Station history");
                for (i, entry) in entries.iter().enumerate() {
                    let live = i == 0 && live_raw == Some(entry.raw.as_str());
                    let raw = entry.raw.clone();
                    let heart = parts::heart_button(
                        format!("heart-history-{i}"),
                        &entry.raw,
                        self.is_liked(&entry.raw),
                        cx.listener(move |this, _: &ClickEvent, _, cx| this.toggle_like(&raw, cx)),
                    );
                    list = list.child(history_row(
                        i,
                        entry,
                        live,
                        hue,
                        self.is_liked(&entry.raw),
                        heart,
                    ));
                }
                section = section.child(list);
            }
            _ => {}
        }
        section
    }
}

fn history_row(
    i: usize,
    entry: &HistoryEntry,
    live: bool,
    hue: u32,
    liked: bool,
    heart: impl IntoElement,
) -> impl IntoElement {
    let text = track_text(Some(&entry.artist), &entry.title);
    let when = DateTime::from_timestamp(entry.time as i64, 0)
        // shortcut: fixed 24-hour HH:MM instead of the locale's time format; switch to the locale once a formatter is in place.
        .map(|t| t.with_timezone(&Local).format("%H:%M").to_string())
        .unwrap_or_default();
    div()
        .id(format!("history-row-{i}"))
        .role(Role::ListItem)
        .aria_label(text.clone())
        .debug_selector(move || format!("history-row-{i}"))
        .relative()
        .flex()
        .items_center()
        .gap(px(8.))
        .h(px(32.))
        .pl(px(16.))
        .border_b_1()
        .border_color(rgba(0xffff_ff0d))
        .text_color(rgb(if live || liked {
            theme::INK
        } else {
            theme::INK_DIM
        }))
        .when(live, |row| {
            row.font_weight(FontWeight::MEDIUM)
                .child(hue_line(2.0, hue))
        })
        .when(!live && !liked, |row| row.child(hue_line(1.0, hue)))
        .when(liked, |row| {
            row.child(sodium_lines(i, if live { 5.0 } else { 0.0 }))
        })
        .child(
            div()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .child(text),
        )
        .child(heart)
        .child(
            div()
                .flex_none()
                .w(px(48.))
                .text_right()
                .font_features(tabular())
                .child(when),
        )
}

/// The doubled 1px sodium line of a liked history row (two lines with a 1px gap), `left` px
/// from the edge: 5 inside the live marker.
fn sodium_lines(i: usize, left: f32) -> impl IntoElement {
    div()
        .absolute()
        .left(px(left))
        .top(px(4.))
        .bottom(px(4.))
        .w(px(3.))
        .debug_selector(move || format!("history-liked-{i}"))
        .child(
            div()
                .absolute()
                .left_0()
                .top_0()
                .bottom_0()
                .w(px(1.))
                .bg(rgb(theme::SODIUM)),
        )
        .child(
            div()
                .absolute()
                .left(px(2.))
                .top_0()
                .bottom_0()
                .w(px(1.))
                .bg(rgb(theme::SODIUM)),
        )
}

/// The row's hue mark on the left edge: 2px when live, 1px otherwise.
fn hue_line(width: f32, hue: u32) -> impl IntoElement {
    div()
        .absolute()
        .left_0()
        .top(px(4.))
        .bottom(px(4.))
        .w(px(width))
        .bg(rgb(hue))
}

/// Tabular numerals, for the columns that stack: times and the volume figure.
fn tabular() -> FontFeatures {
    FontFeatures(Arc::new(vec![("tnum".into(), 1)]))
}

/// The live bloom: a static 35% hue glow, 4px, on live elements only.
fn bloom(hue: u32) -> Vec<BoxShadow> {
    vec![BoxShadow {
        color: rgba((hue << 8) | 0x59).into(),
        offset: point(px(0.), px(0.)),
        blur_radius: px(4.),
        spread_radius: px(0.),
        inset: false,
    }]
}

/// One 1px line per band, spread edge to edge, as the Svelte `Visualizer` draws them.
fn paint_bands(bounds: Bounds<Pixels>, bands: &[f32; BANDS], hue: u32, window: &mut Window) {
    let step = (f32::from(bounds.size.width) - 1.0) / (BANDS - 1) as f32;
    for (i, band) in bands.iter().enumerate() {
        let h = (band.clamp(0.0, 1.0) * VIZ_H).max(MIN_LINE);
        let x = bounds.origin.x + px((i as f32 * step).round());
        let y = bounds.origin.y + px(VIZ_H - h);
        window.paint_quad(fill(
            Bounds::new(point(x, y), size(px(1.0), px(h))),
            rgb(hue),
        ));
    }
}

impl Drop for PlayerScreen {
    fn drop(&mut self) {
        self.core.set_visualizer_active(false);
    }
}

impl Render for PlayerScreen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let title = self.title();
        let mut plate = div()
            .relative()
            .m(px(16.))
            .pt(px(24.))
            .pl(px(32.))
            .pr(px(24.))
            .pb(px(16.))
            .rounded(px(4.))
            .bg(rgb(theme::PLATE))
            .child(self.head(&title, cx));
        if self.live() {
            plate = plate.child(
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .left_0()
                    .w(px(2.))
                    .bg(rgb(self.hue()))
                    .shadow(bloom(self.hue())),
            );
        }
        if self.shows_visualizer() {
            plate = plate.child(self.visualizer(self.hue()));
        }
        if self.state.station_id.is_some() {
            plate = plate.child(self.history(self.hue(), cx));
        }
        div()
            .id("player")
            .size_full()
            .overflow_y_scroll()
            .bg(rgb(theme::GROUND))
            .text_color(rgb(theme::INK))
            .font_family(theme::FONT_FAMILY)
            .text_size(px(13.))
            .child(plate)
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::Arc;
    use std::thread::sleep;
    use std::time::Duration;

    use gpui::{Modifiers, TestAppContext, VisualTestContext, WindowHandle};
    use somafm_core::player::decode::PcmSink;
    use somafm_core::player::{SinkFactory, Status};
    use somafm_core::settings::FILE;
    use somafm_core::store::Dirs;
    use somafm_core::test_support::{
        Counts, MP3, NullSink, Stub, station_routes, station_routes_abs,
    };
    use somafm_core::{Core, Endpoints};
    use tokio::runtime::Runtime;

    use super::PlayerScreen;
    use crate::testing::aria_nodes;

    /// What station `s1`'s stream is: a real MP3, or a server that accepts and never answers
    /// (so playback stays Connecting).
    enum Stream {
        Playable,
        Silent,
    }

    /// Core over a local stub: station `s1` with its stream, and its history at `/songs`
    /// (a 404 unless `songs` is given). Settings come from `settings`.
    struct Rig {
        core: Arc<Core>,
        rt: Runtime,
        config: PathBuf,
        _stub: Stub,
        _dir: tempfile::TempDir,
    }

    fn rig(settings: &str, songs: Option<&str>) -> Rig {
        rig_with(settings, songs, Stream::Playable)
    }

    fn rig_with(settings: &str, songs: Option<&str>, stream: Stream) -> Rig {
        let rt = Runtime::new().unwrap();
        let dir = tempfile::tempdir().unwrap();
        let dirs = Dirs {
            config: dir.path().join("config"),
            data: dir.path().join("data"),
            cache: dir.path().join("cache"),
        };
        std::fs::create_dir_all(&dirs.config).unwrap();
        std::fs::write(dirs.config.join(FILE), settings).unwrap();
        // Accepts connections and holds them open without ever writing back.
        let silent = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let silent_url = format!("http://{}/s1.mp3", silent.local_addr().unwrap());
        std::thread::spawn(move || {
            let mut held = Vec::new();
            for conn in silent.incoming().flatten() {
                held.push(conn);
            }
        });
        let stub = rt.block_on(Stub::start(|base| {
            let mut routes = match stream {
                Stream::Playable => station_routes(base, &["/s1.mp3"], &[("/s1.mp3", 200, MP3)]),
                Stream::Silent => station_routes_abs(base, &[silent_url], &[]),
            };
            if let Some(body) = songs {
                routes.insert("/songs/s1.json".into(), (200, body.as_bytes().to_vec()));
            }
            routes
        }));
        let sink: SinkFactory =
            Arc::new(|_| Ok(Box::new(NullSink(Counts::default())) as Box<dyn PcmSink>));
        let endpoints = Endpoints {
            feed_url: stub.url("/channels.json"),
            songs_base: stub.url("/songs"),
        };
        let core = Core::with_endpoints(&dirs, rt.handle().clone(), sink, true, endpoints, |_| {});
        let rig = Rig {
            core,
            rt,
            config: dirs.config,
            _stub: stub,
            _dir: dir,
        };
        for _ in 0..500 {
            if rig.core.stations().loaded {
                return rig;
            }
            sleep(Duration::from_millis(10));
        }
        panic!("the feed never loaded");
    }

    /// Opens the Player screen for the rig's core and returns its window.
    fn open(cx: &mut TestAppContext, rig: &Rig) -> (VisualTestContext, WindowHandle<PlayerScreen>) {
        let core = rig.core.clone();
        let rt = rig.rt.handle().clone();
        let window = cx.add_window(|_, cx| PlayerScreen::new(core, rt, cx));
        (VisualTestContext::from_window(window.into(), cx), window)
    }

    /// Re-reads the core into the screen and draws it.
    fn refresh(vis: &mut VisualTestContext, window: WindowHandle<PlayerScreen>) {
        window
            .update(vis, |screen, _, cx| screen.refresh(cx))
            .unwrap();
        vis.run_until_parked();
    }

    /// Polls until `done` holds, then refreshes once more so the screen shows what `done`
    /// saw: the core works on other threads, so the state can move between the two.
    fn settle(
        vis: &mut VisualTestContext,
        window: WindowHandle<PlayerScreen>,
        what: &str,
        done: impl Fn(&mut VisualTestContext) -> bool,
    ) {
        for _ in 0..500 {
            refresh(vis, window);
            if done(vis) {
                refresh(vis, window);
                return;
            }
            sleep(Duration::from_millis(10));
        }
        panic!("timed out waiting for {what}");
    }

    #[gpui::test]
    fn visualizer_is_drawn_only_while_playing(cx: &mut TestAppContext) {
        let rig = rig(r#"{"lastStationId":"s1","showVisualizer":true}"#, None);
        let (mut vis, window) = open(cx, &rig);
        let core = rig.core.clone();

        settle(&mut vis, window, "the restored Station", |_| true);
        assert!(
            vis.debug_bounds("visualizer").is_none(),
            "a stopped Station shows no Visualizer"
        );

        core.play("s1").unwrap();
        settle(&mut vis, window, "playback to start", |_| {
            core.player_state().status == Status::Playing
        });
        assert!(
            vis.debug_bounds("visualizer").is_some(),
            "a playing Station shows the Visualizer"
        );

        core.stop();
        settle(&mut vis, window, "playback to stop", |_| {
            core.player_state().status == Status::Stopped
        });
        assert!(
            vis.debug_bounds("visualizer").is_none(),
            "a stopped Station hides the Visualizer"
        );
    }

    #[gpui::test]
    fn the_visualizer_setting_decides_whether_a_playing_station_shows_it(cx: &mut TestAppContext) {
        let rig = rig(r#"{"lastStationId":"s1","showVisualizer":false}"#, None);
        let (mut vis, window) = open(cx, &rig);
        let core = rig.core.clone();
        core.play("s1").unwrap();
        settle(&mut vis, window, "playback to start", |_| {
            core.player_state().status == Status::Playing
        });
        assert!(
            vis.debug_bounds("visualizer").is_none(),
            "off in settings: not drawn while playing"
        );

        core.set_show_visualizer(true);
        refresh(&mut vis, window);
        assert!(vis.debug_bounds("visualizer").is_some());

        core.set_show_visualizer(false);
        refresh(&mut vis, window);
        assert!(vis.debug_bounds("visualizer").is_none());
    }

    #[gpui::test]
    fn history_says_unavailable_when_its_fetch_fails(cx: &mut TestAppContext) {
        let rig = rig(r#"{"lastStationId":"s1"}"#, None);
        let (mut vis, window) = open(cx, &rig);
        settle(&mut vis, window, "History unavailable", |vis| {
            vis.debug_bounds("history-unavailable").is_some()
        });
        assert!(vis.debug_bounds("history-row-0").is_none());
    }

    #[gpui::test]
    fn history_lists_the_recent_tracks_when_its_fetch_works(cx: &mut TestAppContext) {
        let songs = r#"{"songs":[{"title":"Song","artist":"Band","date":"1700000000"}]}"#;
        let rig = rig(r#"{"lastStationId":"s1"}"#, Some(songs));
        let (mut vis, window) = open(cx, &rig);
        settle(&mut vis, window, "the first history row", |vis| {
            vis.debug_bounds("history-row-0").is_some()
        });
        assert!(vis.debug_bounds("history-unavailable").is_none());
    }

    #[gpui::test]
    fn last_station_is_selected_on_launch_but_not_played(cx: &mut TestAppContext) {
        let rig = rig(r#"{"lastStationId":"s1","volume":0.35}"#, None);
        let (mut vis, window) = open(cx, &rig);
        settle(&mut vis, window, "the restored Station", |_| true);

        let state = rig.core.player_state();
        assert_eq!(state.station_id.as_deref(), Some("s1"));
        assert_eq!(state.status, Status::Stopped);
        assert!(
            (state.volume - 0.35).abs() < 1e-6,
            "volume restored from settings"
        );
        assert!(vis.debug_bounds("primary").is_some());
    }

    #[gpui::test]
    fn transport_button_plays_and_stops_through_the_core(cx: &mut TestAppContext) {
        let rig = rig(r#"{"lastStationId":"s1"}"#, None);
        let (mut vis, window) = open(cx, &rig);
        settle(&mut vis, window, "the restored Station", |_| true);

        let click = |vis: &mut VisualTestContext| {
            let at = vis.debug_bounds("primary").unwrap().center();
            vis.simulate_click(at, Modifiers::default());
        };
        click(&mut vis);
        settle(&mut vis, window, "playback to start", |_| {
            rig.core.player_state().status == Status::Playing
        });
        click(&mut vis);
        settle(&mut vis, window, "playback to stop", |_| {
            rig.core.player_state().status == Status::Stopped
        });
    }

    #[gpui::test]
    fn volume_change_is_saved_for_the_next_launch(cx: &mut TestAppContext) {
        let rig = rig(r#"{"lastStationId":"s1"}"#, None);
        let (mut vis, window) = open(cx, &rig);
        settle(&mut vis, window, "the restored Station", |_| true);

        window
            .update(&mut vis, |screen, _, cx| screen.set_volume(0.6, cx))
            .unwrap();
        rig.core.shutdown(); // writes the debounced volume now
        let saved = std::fs::read_to_string(rig.config.join(FILE)).unwrap();
        let saved: serde_json::Value = serde_json::from_str(&saved).unwrap();
        assert!((saved["volume"].as_f64().unwrap() - 0.6).abs() < 1e-6);
    }

    /// The node with this role and name.
    fn node<'a>(nodes: &'a [serde_json::Value], role: &str, label: &str) -> &'a serde_json::Value {
        nodes
            .iter()
            .find(|aria| aria["role"] == role && aria["label"] == label)
            .unwrap_or_else(|| panic!("no {role} named {label:?}"))
    }

    fn can_click(aria: &serde_json::Value) -> bool {
        aria["on_action"]
            .as_array()
            .unwrap()
            .iter()
            .any(|a| a == "Click")
    }

    #[gpui::test]
    fn controls_expose_a_role_name_and_state(cx: &mut TestAppContext) {
        let rig = rig_with(
            r#"{"lastStationId":"s1","volume":0.35}"#,
            None,
            Stream::Silent,
        );
        let (mut vis, window) = open(cx, &rig);
        vis.simulate_accessibility_activation();
        settle(&mut vis, window, "the restored Station", |_| true);

        let nodes = aria_nodes(&mut vis);
        assert!(can_click(node(&nodes, "Button", "Play")));
        assert_eq!(node(&nodes, "Button", "Mute")["toggled"], "False");
        let volume = node(&nodes, "Slider", "Volume");
        assert!((volume["numeric_value"].as_f64().unwrap() - 0.35).abs() < 1e-6);
        assert_eq!(volume["max_numeric_value"], 1.0);
        assert_eq!(node(&nodes, "Status", "Paused")["role"], "Status");
        assert_eq!(node(&nodes, "Heading", "S1")["role"], "Heading");

        // Connecting is busy (the Svelte `disabled`): the button advertises no Click.
        rig.core.play("s1").unwrap();
        settle(&mut vis, window, "the connection attempt", |_| {
            matches!(rig.core.player_state().status, Status::Connecting { .. })
        });
        let nodes = aria_nodes(&mut vis);
        assert!(
            !can_click(node(&nodes, "Button", "Connecting")),
            "a busy button is not actionable"
        );
        assert_eq!(node(&nodes, "Status", "Connecting")["role"], "Status");
        rig.core.stop();
    }

    /// Makes `raw` the Now playing track: the fixtures have no ICY stream to supply one.
    fn set_now_playing(
        vis: &mut VisualTestContext,
        window: WindowHandle<PlayerScreen>,
        raw: Option<&str>,
    ) {
        window
            .update(vis, |screen, _, cx| {
                screen.state.now_playing = raw.map(|raw| {
                    let (artist, title) = crate::tracks::split_raw(raw);
                    somafm_core::player::NowPlaying {
                        raw: raw.into(),
                        artist,
                        title,
                    }
                });
                cx.notify();
            })
            .unwrap();
        vis.run_until_parked();
    }

    fn click(vis: &mut VisualTestContext, selector: &'static str) {
        let at = vis.debug_bounds(selector).unwrap().center();
        vis.simulate_click(at, Modifiers::default());
        vis.run_until_parked();
    }

    const SONGS: &str = r#"{"songs":[{"title":"Song","artist":"Band","date":"1700000000"}]}"#;

    #[gpui::test]
    fn hearts_toggle_the_liked_track_and_dedupe_between_now_playing_and_history(
        cx: &mut TestAppContext,
    ) {
        let rig = rig(r#"{"lastStationId":"s1"}"#, Some(SONGS));
        let (mut vis, window) = open(cx, &rig);
        vis.simulate_accessibility_activation();
        settle(&mut vis, window, "the first history row", |vis| {
            vis.debug_bounds("history-row-0").is_some()
        });
        set_now_playing(&mut vis, window, Some("Band - Song"));

        // Both hearts are unfilled and named for the track.
        let nodes = aria_nodes(&mut vis);
        let hearts: Vec<_> = nodes
            .iter()
            .filter(|a| a["role"] == "Button" && a["label"] == "Like Band \u{2013} Song")
            .collect();
        assert_eq!(
            hearts.len(),
            2,
            "one on Now playing, one on the history row"
        );
        assert!(hearts.iter().all(|h| h["toggled"] == "False"));

        // Liking from the history row fills the Now playing heart too: one Liked track.
        assert!(vis.debug_bounds("history-liked-0").is_none());
        click(&mut vis, "heart-history-0");
        assert!(
            vis.debug_bounds("history-liked-0").is_some(),
            "a liked history row carries the doubled sodium line"
        );
        let liked = rig.core.list_liked();
        assert_eq!(liked.len(), 1);
        assert_eq!(
            (liked[0].station_id.as_str(), liked[0].raw.as_str()),
            ("s1", "Band - Song")
        );
        let nodes = aria_nodes(&mut vis);
        let hearts: Vec<_> = nodes
            .iter()
            .filter(|a| a["role"] == "Button" && a["label"] == "Unlike Band \u{2013} Song")
            .collect();
        assert_eq!(hearts.len(), 2);
        assert!(hearts.iter().all(|h| h["toggled"] == "True"));

        // Liking the same raw from Now playing does not add a second Liked track; it unlikes.
        click(&mut vis, "heart-now");
        assert!(rig.core.list_liked().is_empty());
        click(&mut vis, "heart-now");
        assert_eq!(rig.core.list_liked().len(), 1);
    }

    #[gpui::test]
    fn there_is_no_heart_without_a_current_track(cx: &mut TestAppContext) {
        let rig = rig(r#"{"lastStationId":"s1"}"#, None);
        let (mut vis, window) = open(cx, &rig);
        settle(&mut vis, window, "the restored Station", |_| true);
        assert!(vis.debug_bounds("heart-now").is_none());
        set_now_playing(&mut vis, window, Some("Band - Song"));
        assert!(vis.debug_bounds("heart-now").is_some());
        set_now_playing(&mut vis, window, None);
        assert!(vis.debug_bounds("heart-now").is_none());
    }
}
