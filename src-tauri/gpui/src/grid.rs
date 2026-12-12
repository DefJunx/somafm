//! The Grid: every Station as an image Tile, filtered by genre or Favourites, with Skeleton
//! tiles while the feed loads. Picking a Tile plays its Station and asks the shell to open
//! the Player screen.

use std::sync::Arc;
use std::time::Duration;

use gpui::{
    ClickEvent, Context, EventEmitter, FontWeight, InteractiveElement, IntoElement, ParentElement,
    Render, Role, StatefulInteractiveElement, Styled, Toggled, Window, div, prelude::*, px, rgb,
    svg,
};
use somafm_core::Core;
use somafm_core::feed::{Station, StationsSnapshot};
use somafm_core::player::PlayerState;
use somafm_core::settings::SettingsView;
use tokio::runtime::Handle;

use crate::parts::{station_image, status_badge};
use crate::theme;

const SKELETON_COUNT: usize = 12;
const MIN_TILE: f32 = 160.0;
const GAP_X: f32 = 16.0;
const GAP_Y: f32 = 24.0;
const PAD: f32 = 24.0;
/// How long the Grid waits for a first feed before it says SomaFM cannot be reached.
const GIVE_UP: Duration = Duration::from_secs(10);

/// What the Grid asks of the shell.
pub enum GridEvent {
    OpenPlayer,
}

pub struct GridScreen {
    core: Arc<Core>,
    rt: Handle,
    state: PlayerState,
    snapshot: StationsSnapshot,
    settings: SettingsView,
    /// The genre chip picked, `None` for All.
    genre: Option<String>,
    /// The first fetch has had its chance: an empty feed is now an error, not a wait.
    gave_up: bool,
    retrying: bool,
}

impl EventEmitter<GridEvent> for GridScreen {}

impl GridScreen {
    pub fn new(core: Arc<Core>, rt: Handle, cx: &mut Context<Self>) -> Self {
        let mut grid = Self {
            state: core.player_state(),
            snapshot: core.stations(),
            settings: core.settings(),
            core,
            rt,
            genre: None,
            gave_up: false,
            retrying: false,
        };
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(GIVE_UP).await;
            this.update(cx, |grid, cx| {
                grid.gave_up = true;
                cx.notify();
            })
            .ok();
        })
        .detach();
        grid.refresh(cx);
        grid
    }

    /// Re-reads the core. Called on every core event.
    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        self.state = self.core.player_state();
        self.snapshot = self.core.stations();
        self.settings = self.core.settings();
        cx.notify();
    }

    /// Genres in feed order, each once.
    fn genres(&self) -> Vec<&str> {
        let mut seen: Vec<&str> = Vec::new();
        for g in self.snapshot.stations.iter().flat_map(|s| &s.genres) {
            if !seen.contains(&g.as_str()) {
                seen.push(g);
            }
        }
        seen
    }

    /// A genre that left the feed falls back to All.
    fn selected_genre(&self) -> Option<&str> {
        self.genre.as_deref().filter(|g| self.genres().contains(g))
    }

    /// The Stations the Grid shows, in feed order. A Favourite that left the feed stays hidden.
    fn visible(&self) -> Vec<&Station> {
        let genre = self.selected_genre();
        self.snapshot
            .stations
            .iter()
            .filter(|s| genre.is_none_or(|g| s.genres.iter().any(|x| x == g)))
            .filter(|s| !self.settings.favourites_only || self.settings.favourites.contains(&s.id))
            .collect()
    }

    fn pick_all(&mut self, cx: &mut Context<Self>) {
        self.genre = None;
        self.set_favourites_only(false, cx);
    }

    fn set_favourites_only(&mut self, on: bool, cx: &mut Context<Self>) {
        self.core.set_favourites_only(on);
        self.settings = self.core.settings();
        cx.notify();
    }

    fn play(&mut self, id: &str, cx: &mut Context<Self>) {
        let _ = self.core.play(id);
        cx.emit(GridEvent::OpenPlayer);
    }

    fn retry(&mut self, cx: &mut Context<Self>) {
        if self.retrying {
            return;
        }
        self.retrying = true;
        cx.notify();
        // The core's HTTP client needs its tokio runtime; see PlayerScreen::load_history.
        let (core, rt) = (self.core.clone(), self.rt.clone());
        let fetch = cx.background_spawn(async move { rt.block_on(core.refresh_stations()) });
        cx.spawn(async move |this, cx| {
            fetch.await;
            this.update(cx, |grid, cx| {
                grid.refresh(cx);
                grid.retrying = false;
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn chip(
        &self,
        id: impl Into<gpui::ElementId>,
        label: String,
        pressed: bool,
        hue: u32,
        on_click: impl Fn(&mut Self, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .id(id)
            .role(Role::Button)
            .aria_label(label.clone())
            .debug_selector({
                let label = label.clone();
                move || format!("chip-{label}")
            })
            .aria_toggled(if pressed {
                Toggled::True
            } else {
                Toggled::False
            })
            .tab_index(0)
            .relative()
            .h(px(32.))
            .px(px(16.))
            .flex()
            .items_center()
            .rounded(px(4.))
            .border_1()
            .border_color(rgb(theme::HAIRLINE))
            .font_weight(if pressed {
                FontWeight::BOLD
            } else {
                FontWeight::NORMAL
            })
            .cursor_pointer()
            .hover(|s| s.border_color(rgb(theme::INK_DIM)))
            .focus_visible(|s| s.border_2().border_color(rgb(hue)))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| on_click(this, cx)))
            .child(label)
            .when(pressed, |chip| {
                chip.child(
                    div()
                        .absolute()
                        .left(px(8.))
                        .right(px(8.))
                        .bottom(px(3.))
                        .h(px(2.))
                        .bg(rgb(hue)),
                )
            })
    }

    fn chips(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let selected = self.selected_genre().map(str::to_owned);
        let favs = self.settings.favourites_only;
        let mut row = div()
            .id("chips")
            .role(Role::Group)
            .aria_label("Filter stations")
            .flex()
            .flex_wrap()
            .gap(px(8.))
            .mb(px(24.))
            .child(self.chip(
                "chip-all",
                "All".into(),
                selected.is_none() && !favs,
                theme::INK,
                |this, cx| this.pick_all(cx),
                cx,
            ))
            .child(self.chip(
                "chip-favourites",
                "Favourites".into(),
                favs,
                theme::INK,
                |this, cx| {
                    let on = !this.settings.favourites_only;
                    this.set_favourites_only(on, cx)
                },
                cx,
            ));
        for (i, genre) in self.genres().into_iter().enumerate() {
            let pressed = selected.as_deref() == Some(genre);
            let hue = theme::station_hue(&[genre.to_string()]);
            let name = genre.to_string();
            row = row.child(self.chip(
                ("chip-genre", i),
                genre.to_string(),
                pressed,
                hue,
                move |this, cx| {
                    this.genre = Some(name.clone());
                    cx.notify();
                },
                cx,
            ));
        }
        row
    }

    fn tile(
        &self,
        i: usize,
        s: &Station,
        width: f32,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let hue = theme::station_hue(&s.genres);
        let active = self.state.station_id.as_deref() == Some(s.id.as_str());
        let id = s.id.clone();
        let group = format!("tile-{i}");
        let art = div()
            .id(("tile", i))
            .group(group.clone())
            .debug_selector({
                let id = s.id.clone();
                move || format!("tile-{id}")
            })
            .role(Role::Button)
            .aria_label(format!("Play {}", s.title))
            .aria_selected(active)
            .tab_index(0)
            .relative()
            .size(px(width))
            .overflow_hidden()
            .bg(rgb(theme::WELL))
            .border_1()
            .border_color(rgb(if active { theme::INK } else { theme::HAIRLINE }))
            .rounded(px(4.))
            .cursor_pointer()
            .hover(move |s| s.border_color(rgb(hue)))
            .focus_visible(move |s| s.border_2().border_color(rgb(hue)))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.play(&id, cx)))
            .child(station_image(s.large_image.clone(), s.title.clone()))
            .child(
                // The hover play control: decorative, the Tile itself is the button.
                div()
                    .absolute()
                    .right(px(8.))
                    .bottom(px(8.))
                    .size(px(32.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(16.))
                    .bg(rgb(theme::GROUND))
                    .border_1()
                    .border_color(rgb(hue))
                    .invisible()
                    .group_hover(group, |s| s.visible())
                    .child(
                        svg()
                            .path("icons/play.svg")
                            .size(px(16.))
                            .text_color(rgb(theme::INK)),
                    ),
            );
        let mut meta = div()
            .flex()
            .flex_col()
            .items_start()
            .gap(px(4.))
            .mt(px(8.))
            .child(
                div()
                    .max_w_full()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .max_w_full()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_size(px(16.))
                            .line_height(px(24.))
                            .font_weight(FontWeight::BOLD)
                            .child(s.title.clone()),
                    )
                    .child(
                        div()
                            .max_w_full()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_color(rgb(theme::INK_DIM))
                            .child(s.genres.join(", ")),
                    ),
            );
        if active {
            meta = meta.child(status_badge("tile-badge", &self.state.status, hue));
        }
        div()
            .w(px(width))
            .flex_none()
            .child(
                // The 2px hue rule: 24px wide, the full Tile when active.
                div()
                    .mb(px(8.))
                    .h(px(2.))
                    .w(px(if active { width } else { 24. }))
                    .bg(rgb(hue)),
            )
            .child(art)
            .child(meta)
    }

    fn skeleton(width: f32) -> impl IntoElement {
        let block = |h: f32, w: f32| {
            div()
                .h(px(h))
                .w(px(w))
                .rounded(px(4.))
                .bg(rgb(theme::PLATE))
        };
        div()
            .debug_selector(|| "skeleton".into())
            .w(px(width))
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(8.))
            .opacity(0.75)
            .child(
                block(width, width)
                    .border_1()
                    .border_color(rgb(theme::HAIRLINE)),
            )
            .child(block(16., width))
            .child(block(16., width * 0.6))
    }

    fn empty(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        div()
            .mt(px(80.))
            .flex()
            .flex_col()
            .items_center()
            .gap(px(16.))
            .child(
                div()
                    .id("empty")
                    .role(Role::Heading)
                    .aria_level(1)
                    .aria_label("Can't reach SomaFM")
                    .text_size(px(24.))
                    .font_weight(FontWeight::BOLD)
                    .child("Can't reach SomaFM"),
            )
            .child(
                div()
                    .id("retry")
                    .role(Role::Button)
                    .aria_label("Retry")
                    .tab_index(0)
                    .h(px(32.))
                    .px(px(16.))
                    .flex()
                    .items_center()
                    .rounded(px(4.))
                    .border_1()
                    .border_color(rgb(theme::HAIRLINE))
                    .opacity(if self.retrying { 0.5 } else { 1.0 })
                    .cursor_pointer()
                    .focus_visible(|s| s.border_2().border_color(rgb(theme::INK)))
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.retry(cx)))
                    .child("Retry"),
            )
    }
}

impl Render for GridScreen {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Auto-fill columns of at least MIN_TILE: gpui has no auto-fill, so size the Tiles here.
        let avail = (f32::from(window.viewport_size().width) - 2.0 * PAD).max(MIN_TILE);
        let cols = ((avail + GAP_X) / (MIN_TILE + GAP_X)).floor().max(1.0);
        let width = ((avail - GAP_X * (cols - 1.0)) / cols).floor();

        let loading = !self.snapshot.loaded && !self.gave_up;
        let failed = !self.snapshot.loaded || self.snapshot.stations.is_empty();
        let mut page = div().id("grid").p(px(PAD));
        if loading {
            page = page.child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_x(px(GAP_X))
                    .gap_y(px(GAP_Y))
                    .children((0..SKELETON_COUNT).map(|_| Self::skeleton(width))),
            );
        } else if failed {
            page = page.child(self.empty(cx));
        } else {
            let mut tiles = Vec::new();
            for (i, s) in self.visible().into_iter().enumerate() {
                tiles.push(self.tile(i, s, width, cx));
            }
            page = page.child(self.chips(cx)).child(
                div()
                    .id("tiles")
                    .role(Role::List)
                    .aria_label("Stations")
                    .flex()
                    .flex_wrap()
                    .gap_x(px(GAP_X))
                    .gap_y(px(GAP_Y))
                    .children(tiles),
            );
        }
        page
    }
}

#[cfg(test)]
mod tests {
    use gpui::{Modifiers, TestAppContext, VisualTestContext, WindowHandle};

    use super::GridScreen;
    use crate::testing::{Rig, aria_nodes, find, rig};

    fn open(cx: &mut TestAppContext, rig: &Rig) -> (VisualTestContext, WindowHandle<GridScreen>) {
        let (core, rt) = (rig.core.clone(), rig.rt.handle().clone());
        let window = cx.add_window(|_, cx| GridScreen::new(core, rt, cx));
        let mut vis = VisualTestContext::from_window(window.into(), cx);
        vis.simulate_accessibility_activation();
        vis.run_until_parked();
        (vis, window)
    }

    fn refresh(vis: &mut VisualTestContext, window: WindowHandle<GridScreen>) {
        window.update(vis, |grid, _, cx| grid.refresh(cx)).unwrap();
        vis.run_until_parked();
    }

    fn click(vis: &mut VisualTestContext, selector: &'static str) {
        let at = vis.debug_bounds(selector).unwrap().center();
        vis.simulate_click(at, Modifiers::default());
    }

    fn shown(vis: &mut VisualTestContext) -> Vec<&'static str> {
        [("s1", "tile-s1"), ("s2", "tile-s2"), ("s3", "tile-s3")]
            .into_iter()
            .filter(|(_, selector)| vis.debug_bounds(selector).is_some())
            .map(|(id, _)| id)
            .collect()
    }

    #[gpui::test]
    fn every_station_is_a_tile_until_a_filter_is_picked(cx: &mut TestAppContext) {
        let rig = rig("{}", true);
        let (mut vis, _) = open(cx, &rig);
        assert_eq!(shown(&mut vis), ["s1", "s2", "s3"]);

        click(&mut vis, "chip-jazz");
        assert_eq!(shown(&mut vis), ["s2", "s3"]);
        click(&mut vis, "chip-All");
        assert_eq!(shown(&mut vis), ["s1", "s2", "s3"]);
    }

    #[gpui::test]
    fn favourites_only_shows_just_the_favourites(cx: &mut TestAppContext) {
        let rig = rig(r#"{"favourites":["s2","gone"]}"#, true);
        let (mut vis, window) = open(cx, &rig);
        assert_eq!(shown(&mut vis).len(), 3);

        click(&mut vis, "chip-Favourites");
        assert_eq!(
            shown(&mut vis),
            ["s2"],
            "a Favourite that left the feed stays hidden"
        );
        let nodes = aria_nodes(&mut vis);
        assert_eq!(
            find(&nodes, "Button", "Favourites").unwrap()["toggled"],
            "True"
        );
        assert_eq!(find(&nodes, "Button", "All").unwrap()["toggled"], "False");

        // The choice is the core's, so it survives a new Grid.
        assert!(rig.core.settings().favourites_only);
        refresh(&mut vis, window);
        click(&mut vis, "chip-All");
        assert_eq!(shown(&mut vis).len(), 3);
        assert!(!rig.core.settings().favourites_only);
    }

    #[gpui::test]
    fn the_active_station_is_marked_and_shows_its_status(cx: &mut TestAppContext) {
        let rig = rig(r#"{"lastStationId":"s2"}"#, true);
        let (mut vis, window) = open(cx, &rig);
        refresh(&mut vis, window);

        let nodes = aria_nodes(&mut vis);
        assert_eq!(find(&nodes, "Button", "Play S2").unwrap()["selected"], true);
        assert_ne!(find(&nodes, "Button", "Play S1").unwrap()["selected"], true);
        let badges = nodes.iter().filter(|n| n["role"] == "Status").count();
        assert_eq!(badges, 1, "only the Active station carries a Status badge");
        assert!(find(&nodes, "Status", "Paused").is_some());

        rig.core.play("s1").unwrap();
        refresh(&mut vis, window);
        let nodes = aria_nodes(&mut vis);
        assert_eq!(find(&nodes, "Button", "Play S1").unwrap()["selected"], true);
        assert_ne!(find(&nodes, "Button", "Play S2").unwrap()["selected"], true);
    }

    #[gpui::test]
    fn skeleton_tiles_wait_for_the_feed_then_the_empty_state_offers_retry(cx: &mut TestAppContext) {
        let rig = rig("{}", false);
        let (mut vis, window) = open(cx, &rig);
        let nodes = aria_nodes(&mut vis);
        assert!(shown(&mut vis).is_empty());
        assert!(
            vis.debug_bounds("skeleton").is_some(),
            "Skeleton tiles fill the Grid"
        );
        assert!(
            find(&nodes, "Heading", "Can't reach SomaFM").is_none(),
            "still waiting"
        );
        assert!(find(&nodes, "List", "Stations").is_none());

        window
            .update(&mut vis, |grid, _, cx| {
                grid.gave_up = true;
                cx.notify();
            })
            .unwrap();
        vis.run_until_parked();
        let nodes = aria_nodes(&mut vis);
        assert!(find(&nodes, "Heading", "Can't reach SomaFM").is_some());
        assert!(find(&nodes, "Button", "Retry").is_some());
    }
}
