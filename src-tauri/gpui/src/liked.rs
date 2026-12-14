//! The Liked view: Liked tracks grouped by day, with remove and undo, copy, and search links
//! that open through the OS opener. It reads `somafm_core` and draws.

use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use chrono::{Local, TimeZone};
use gpui::{
    ClickEvent, ClipboardItem, Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    Render, Role, SharedString, StatefulInteractiveElement, Styled, Window, div, px, rgb, rgba,
    svg,
};
use somafm_core::Core;
use somafm_core::feed::Station;
use somafm_core::liked::LikedTrack;

use crate::liked_groups::{LikedGroup, group_liked};
use crate::parts::{control, station_image};
use crate::theme;
use crate::tracks::{raw_text, search_links, split_raw};

/// How long the "Removed" toast waits for an Undo.
const TOAST: Duration = Duration::from_secs(5);
/// How long a row says "Copied".
const COPIED: Duration = Duration::from_millis(1500);

/// What the Root needs to hear about.
pub enum LikedEvent {
    /// A Liked track was removed or restored: other views' hearts are out of date.
    Changed,
    /// A Station was played from a row.
    Played,
    /// "Browse stations" from the empty state.
    Browse,
}

impl gpui::EventEmitter<LikedEvent> for LikedScreen {}

/// Opens a URL; the OS opener in the app, a recorder in tests.
pub type Opener = Rc<dyn Fn(&str)>;

/// Hands the URL to the OS (the default browser).
pub fn os_opener() -> Opener {
    Rc::new(|url| {
        if let Err(e) = open::that_detached(url) {
            eprintln!("could not open {url}: {e}");
        }
    })
}

pub struct LikedScreen {
    core: Arc<Core>,
    opener: Opener,
    /// Newest first, as the core held them at the last refresh.
    tracks: Vec<LikedTrack>,
    stations: Vec<Station>,
    /// The last removal, until its Undo times out or is used.
    toast: Option<LikedTrack>,
    toast_seq: u64,
    /// The row whose raw string was just copied.
    copied: Option<(String, String)>,
    copied_seq: u64,
}

impl LikedScreen {
    pub fn new(core: Arc<Core>, opener: Opener, cx: &mut Context<Self>) -> Self {
        let mut screen = Self {
            core,
            opener,
            tracks: Vec::new(),
            stations: Vec::new(),
            toast: None,
            toast_seq: 0,
            copied: None,
            copied_seq: 0,
        };
        screen.refresh(cx);
        screen
    }

    /// Re-reads the core. Called on every core event.
    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        self.tracks = self.core.list_liked();
        self.stations = self.core.stations().stations;
        cx.notify();
    }

    fn station(&self, id: &str) -> Option<&Station> {
        self.stations.iter().find(|s| s.id == id)
    }

    fn play(&mut self, id: &str, cx: &mut Context<Self>) {
        let _ = self.core.play(id);
        cx.emit(LikedEvent::Played);
    }

    /// After `after`, runs `clear` unless `seq` moved on (a newer toast or copy took over).
    fn expire(
        cx: &mut Context<Self>,
        seq: u64,
        after: Duration,
        current: fn(&Self) -> u64,
        clear: fn(&mut Self),
    ) {
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(after).await;
            this.update(cx, |screen, cx| {
                if current(screen) == seq {
                    clear(screen);
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    fn remove(&mut self, track: LikedTrack, cx: &mut Context<Self>) {
        self.core.remove_liked(&track.station_id, &track.raw);
        self.toast = Some(track);
        self.toast_seq += 1;
        Self::expire(
            cx,
            self.toast_seq,
            TOAST,
            |s| s.toast_seq,
            |s| s.toast = None,
        );
        self.refresh(cx);
        cx.emit(LikedEvent::Changed);
    }

    fn undo(&mut self, cx: &mut Context<Self>) {
        if let Some(track) = self.toast.take() {
            self.toast_seq += 1;
            self.core.restore_liked(track);
            self.refresh(cx);
            cx.emit(LikedEvent::Changed);
        }
    }

    fn copy(&mut self, track: &LikedTrack, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(track.raw.clone()));
        self.copied = Some((track.station_id.clone(), track.raw.clone()));
        self.copied_seq += 1;
        Self::expire(
            cx,
            self.copied_seq,
            COPIED,
            |s| s.copied_seq,
            |s| s.copied = None,
        );
        cx.notify();
    }

    fn row(
        &self,
        i: usize,
        track: &LikedTrack,
        group: &LikedGroup,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let station = self.station(&track.station_id);
        let hue = station.map_or(theme::INK_DIM, |s| theme::station_hue(&s.genres));
        let (artist, title) = split_raw(&track.raw);
        let text = raw_text(&track.raw);
        let when = Local
            .timestamp_millis_opt(track.liked_at as i64)
            .single()
            .map(|t| {
                // shortcut: fixed 24-hour HH:MM instead of the locale's time format; switch to the locale once a formatter is in place.
                t.format(if group.time_only { "%H:%M" } else { "%-d %b" })
                    .to_string()
            })
            .unwrap_or_default();
        let initials = |name: &str| {
            name.split_whitespace()
                .filter_map(|w| w.chars().next())
                .take(2)
                .collect::<String>()
                .to_uppercase()
        };

        let art = div()
            .relative()
            .flex_none()
            .size(px(32.))
            .overflow_hidden()
            .bg(rgb(theme::WELL))
            .border_1()
            .border_color(rgb(theme::HAIRLINE))
            .child(match station {
                Some(s) => {
                    station_image(s.large_image.clone(), initials(&s.title)).into_any_element()
                }
                None => div()
                    .size_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_color(rgb(theme::INK_DIM))
                    .child(initials(&track.station_id))
                    .into_any_element(),
            })
            .child(
                div()
                    .absolute()
                    .left_0()
                    .right_0()
                    .bottom_0()
                    .h(px(2.))
                    .bg(rgb(hue)),
            );
        let art = match station {
            Some(s) => {
                let id = s.id.clone();
                control(format!("liked-art-{i}"), format!("Play {}", s.title))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.play(&id, cx)))
                    .child(art)
                    .into_any_element()
            }
            None => art.into_any_element(),
        };
        let station_name = match station {
            Some(s) => {
                let id = s.id.clone();
                control(format!("liked-station-{i}"), format!("Play {}", s.title))
                    .max_w(px(192.))
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_color(rgb(theme::INK_DIM))
                    .hover(|s| s.text_color(rgb(theme::INK)))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.play(&id, cx)))
                    .child(s.title.clone())
                    .into_any_element()
            }
            None => div()
                .max_w(px(192.))
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .child(track.station_id.clone())
                .into_any_element(),
        };

        let copied = self.copied.as_ref() == Some(&(track.station_id.clone(), track.raw.clone()));
        let copy = {
            let t = track.clone();
            icon_button(
                format!("liked-copy-{i}"),
                format!("{} {text}", if copied { "Copied" } else { "Copy" }),
                if copied {
                    "icons/check.svg"
                } else {
                    "icons/copy.svg"
                },
            )
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.copy(&t, cx)))
        };
        let remove = {
            let t = track.clone();
            icon_button(
                format!("liked-remove-{i}"),
                format!("Remove {text}"),
                "icons/close.svg",
            )
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.remove(t.clone(), cx)))
        };
        let links = search_links(&track.raw).into_iter().map(|(name, url)| {
            control(format!("liked-search-{i}-{name}"), name.to_string())
                .h(px(32.))
                .px(px(8.))
                .flex()
                .items_center()
                .text_color(rgb(theme::INK_DIM))
                .hover(|s| {
                    s.text_color(rgb(theme::INK))
                        .border_color(rgb(theme::HAIRLINE))
                })
                .on_click(cx.listener(move |this, _: &ClickEvent, _, _| (this.opener)(&url)))
                .child(name)
        });

        div()
            .id(format!("liked-row-{i}"))
            .debug_selector(move || format!("liked-row-{i}"))
            .role(Role::ListItem)
            .aria_label(text.clone())
            .relative()
            .flex()
            .flex_col()
            .gap(px(4.))
            .min_h(px(48.))
            .py(px(8.))
            .pl(px(16.))
            .pr(px(8.))
            .border_b_1()
            .border_color(rgba(0xffff_ff0d))
            .child(
                div()
                    .absolute()
                    .left_0()
                    .top(px(8.))
                    .bottom(px(8.))
                    .w(px(1.))
                    .bg(rgb(hue)),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(16.))
                    .child(art)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .text_size(px(16.))
                                    .line_height(px(24.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(title),
                            )
                            .children(artist.map(|a| {
                                div()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .text_color(rgb(theme::INK_DIM))
                                    .child(a)
                            })),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .items_center()
                            .gap(px(16.))
                            .text_color(rgb(theme::INK_DIM))
                            .child(station_name)
                            .child(
                                svg()
                                    .path("icons/heart-filled.svg")
                                    .size(px(16.))
                                    .text_color(rgb(theme::SODIUM)),
                            )
                            .child(div().min_w(px(48.)).text_right().child(when)),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(8.))
                    .pl(px(32.))
                    .child(copy)
                    .child(
                        div()
                            .id(format!("liked-search-{i}"))
                            .role(Role::Group)
                            .aria_label("Search on")
                            .flex()
                            .items_center()
                            .gap(px(4.))
                            .children(links),
                    )
                    .child(remove),
            )
    }

    fn empty(&self, title: &'static str, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(16.))
            .my(px(80.))
            .text_center()
            .child(
                div()
                    .text_size(px(16.))
                    .font_weight(FontWeight::BOLD)
                    .child(title),
            )
            .child(
                div()
                    .text_color(rgb(theme::INK_DIM))
                    .child("Tap the heart next to a playing track to save it here."),
            )
            .child(
                control("liked-browse".to_string(), "Browse stations".to_string())
                    .h(px(32.))
                    .px(px(16.))
                    .flex()
                    .items_center()
                    .bg(rgb(theme::INK))
                    .text_color(rgb(theme::GROUND))
                    .hover(|s| s.bg(rgb(theme::INK_HOVER)))
                    .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(LikedEvent::Browse)))
                    .child("Browse stations"),
            )
    }

    fn toast(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let track = self.toast.as_ref()?;
        Some(
            div()
                .id("liked-toast")
                .role(Role::Status)
                .aria_label(format!("Removed {}", split_raw(&track.raw).1))
                .absolute()
                .left_0()
                .right_0()
                .bottom(px(16.))
                .flex()
                .justify_center()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(16.))
                        .py(px(8.))
                        .pl(px(16.))
                        .pr(px(8.))
                        .rounded(px(4.))
                        .bg(rgb(theme::PLATE))
                        .border_1()
                        .border_color(rgb(theme::HAIRLINE))
                        .child(format!("Removed {}", split_raw(&track.raw).1))
                        .child(
                            control("liked-undo".to_string(), "Undo".to_string())
                                .h(px(32.))
                                .px(px(16.))
                                .flex()
                                .items_center()
                                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.undo(cx)))
                                .child("Undo"),
                        ),
                ),
        )
    }
}

fn icon_button(id: String, label: String, icon: &'static str) -> gpui::Stateful<gpui::Div> {
    // svg() paints only with its own text colour, so the hover colour reaches it by group.
    let group = gpui::SharedString::from(id.clone());
    control(id, label)
        .group(group.clone())
        .size(px(32.))
        .flex()
        .items_center()
        .justify_center()
        .hover(|s| s.border_color(rgb(theme::HAIRLINE)))
        .child(
            svg()
                .path(icon)
                .size(px(16.))
                .text_color(rgb(theme::INK_DIM))
                .group_hover(group, |s| s.text_color(rgb(theme::INK))),
        )
}

impl Render for LikedScreen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut page = div().id("liked-page").px(px(24.)).pb(px(24.)).child(
            div()
                .id("liked-title")
                .role(Role::Heading)
                .aria_level(1)
                .aria_label("Liked")
                .py(px(16.))
                .border_b_1()
                .border_color(rgb(theme::HAIRLINE))
                .text_size(px(40.))
                .line_height(px(48.))
                .font_weight(FontWeight::BOLD)
                .child("Liked"),
        );
        if self.tracks.is_empty() {
            page = page.child(self.empty("No liked tracks yet", cx));
        } else {
            let now = Local::now().timestamp_millis();
            let mut i = 0;
            for group in group_liked(&self.tracks, now, &Local) {
                let mut list = div()
                    .id(SharedString::from(format!("liked-group-{}", group.key)))
                    .role(Role::List)
                    .aria_label(group.label.clone());
                for track in &group.items {
                    list = list.child(self.row(i, track, &group, cx));
                    i += 1;
                }
                page = page
                    .child(
                        div()
                            .id(SharedString::from(format!("liked-heading-{}", group.key)))
                            .role(Role::Heading)
                            .aria_level(2)
                            .aria_label(group.label.clone())
                            .pt(px(16.))
                            .pb(px(8.))
                            .border_b_1()
                            .border_color(rgba(0xffff_ff0d))
                            .text_color(rgb(theme::INK_DIM))
                            .font_weight(FontWeight::MEDIUM)
                            .child(group.label.to_uppercase()),
                    )
                    .child(list);
            }
        }
        div()
            .relative()
            .size_full()
            .bg(rgb(theme::GROUND))
            .text_color(rgb(theme::INK))
            .font_family(theme::FONT_FAMILY)
            .text_size(px(13.))
            .child(
                div()
                    .id("liked")
                    .size_full()
                    .overflow_y_scroll()
                    .child(div().max_w(px(880.)).child(page)),
            )
            .children(self.toast(cx))
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use gpui::{Modifiers, TestAppContext, VisualTestContext, WindowHandle};

    use super::{LikedScreen, Opener};
    use crate::testing::{Rig, aria_nodes, find, rig};

    type Opened = Rc<RefCell<Vec<String>>>;

    fn open(
        cx: &mut TestAppContext,
        rig: &Rig,
    ) -> (VisualTestContext, WindowHandle<LikedScreen>, Opened) {
        let opened: Opened = Rc::default();
        let recorder = opened.clone();
        let opener: Opener = Rc::new(move |url| recorder.borrow_mut().push(url.to_string()));
        let core = rig.core.clone();
        let window = cx.add_window(|_, cx| LikedScreen::new(core, opener, cx));
        let mut vis = VisualTestContext::from_window(window.into(), cx);
        vis.simulate_accessibility_activation();
        vis.run_until_parked();
        (vis, window, opened)
    }

    fn click(vis: &mut VisualTestContext, selector: &'static str) {
        let at = vis.debug_bounds(selector).unwrap().center();
        vis.simulate_click(at, Modifiers::default());
        vis.run_until_parked();
    }

    #[gpui::test]
    fn an_empty_list_says_so_and_offers_the_stations(cx: &mut TestAppContext) {
        let rig = rig("{}", true);
        let (mut vis, _, _) = open(cx, &rig);
        assert!(vis.debug_bounds("liked-row-0").is_none());
        assert!(vis.debug_bounds("liked-browse").is_some());
        assert!(find(&aria_nodes(&mut vis), "Heading", "Liked").is_some());
    }

    #[gpui::test]
    fn liked_tracks_are_listed_newest_first_under_a_day_heading(cx: &mut TestAppContext) {
        let rig = rig("{}", true);
        rig.core.toggle_like("s1", "Old - Song").unwrap();
        std::thread::sleep(std::time::Duration::from_millis(5));
        rig.core.toggle_like("s2", "New - Song").unwrap();
        let (mut vis, _, _) = open(cx, &rig);

        let nodes = aria_nodes(&mut vis);
        assert!(
            find(&nodes, "Heading", "Today").is_some(),
            "both were liked just now"
        );
        let rows: Vec<_> = nodes
            .iter()
            .filter(|a| a["role"] == "ListItem")
            .map(|a| a["label"].as_str().unwrap().to_string())
            .collect();
        assert_eq!(rows, ["New \u{2013} Song", "Old \u{2013} Song"]);
        assert!(find(&nodes, "Button", "Play S2").is_some());
        assert!(find(&nodes, "Group", "Search on").is_some());
    }

    #[gpui::test]
    fn a_removed_track_can_be_undone_and_keeps_its_place(cx: &mut TestAppContext) {
        let rig = rig("{}", true);
        rig.core.toggle_like("s1", "Old - Song").unwrap();
        std::thread::sleep(std::time::Duration::from_millis(5));
        rig.core.toggle_like("s2", "New - Song").unwrap();
        let before = rig.core.list_liked();
        let (mut vis, _, _) = open(cx, &rig);
        assert!(vis.debug_bounds("liked-undo").is_none());

        click(&mut vis, "liked-remove-0");
        assert_eq!(rig.core.list_liked().len(), 1, "removed through the core");
        assert!(vis.debug_bounds("liked-row-1").is_none());
        let nodes = aria_nodes(&mut vis);
        assert!(find(&nodes, "Status", "Removed Song").is_some());
        assert!(find(&nodes, "Button", "Undo").is_some());

        click(&mut vis, "liked-undo");
        assert_eq!(
            rig.core.list_liked(),
            before,
            "restored with its original time"
        );
        assert!(vis.debug_bounds("liked-row-1").is_some());
        assert!(vis.debug_bounds("liked-undo").is_none());
    }

    #[gpui::test]
    fn the_undo_offer_runs_out(cx: &mut TestAppContext) {
        let rig = rig("{}", true);
        rig.core.toggle_like("s1", "Band - Song").unwrap();
        let (mut vis, _, _) = open(cx, &rig);
        click(&mut vis, "liked-remove-0");
        assert!(vis.debug_bounds("liked-undo").is_some());
        vis.executor()
            .advance_clock(super::TOAST + std::time::Duration::from_secs(1));
        vis.run_until_parked();
        assert!(vis.debug_bounds("liked-undo").is_none());
        assert!(rig.core.list_liked().is_empty(), "the removal stands");
    }

    #[gpui::test]
    fn search_links_open_through_the_opener(cx: &mut TestAppContext) {
        let rig = rig("{}", true);
        rig.core.toggle_like("s1", "AC/DC - Back & Black").unwrap();
        let (mut vis, _, opened) = open(cx, &rig);
        let nodes = aria_nodes(&mut vis);
        for name in ["Bandcamp", "Discogs", "MusicBrainz"] {
            assert!(find(&nodes, "Button", name).is_some(), "{name}");
        }
        click(&mut vis, "liked-search-0-Discogs");
        assert_eq!(
            *opened.borrow(),
            ["https://www.discogs.com/search/?q=AC%2FDC%20Back%20%26%20Black&type=all"]
        );
    }

    #[gpui::test]
    fn a_rows_station_plays_through_the_core(cx: &mut TestAppContext) {
        let rig = rig("{}", true);
        rig.core.toggle_like("s2", "Band - Song").unwrap();
        let (mut vis, _, _) = open(cx, &rig);
        click(&mut vis, "liked-station-0");
        assert_eq!(rig.core.player_state().station_id.as_deref(), Some("s2"));
    }
}
