//! The window's content: the Grid or the Player screen above the NowPlayingBar. The shell
//! calls `refresh` on core events and `set_bands` on Visualizer frames; the Root forwards
//! them to the screen that is up.

use std::sync::Arc;

use gpui::{
    AppContext, ClickEvent, Context, Entity, FontWeight, InteractiveElement, IntoElement,
    ParentElement, Render, Role, StatefulInteractiveElement, Styled, Subscription, Window, div,
    prelude::*, px, rgb, svg,
};
use somafm_core::Core;
use somafm_core::feed::Station;
use somafm_core::liked::LikedTrack;
use somafm_core::player::PlayerState;
use somafm_core::player::spectrum::BANDS;
use tokio::runtime::Handle;

use crate::grid::{GridEvent, GridScreen};
use crate::liked::{self, LikedEvent, LikedScreen};
use crate::parts::{self, station_image, status_badge};
use crate::player::{PlayerEvent, PlayerScreen};
use crate::settings_menu::{SettingsChanged, SettingsMenu};
use crate::theme;

const BAR_H: f32 = 56.0;

enum Screen {
    Grid,
    Player(Entity<PlayerScreen>),
    Liked(Entity<LikedScreen>),
}

pub struct Root {
    core: Arc<Core>,
    rt: Handle,
    state: PlayerState,
    station: Option<Station>,
    /// Liked tracks, newest first, for the bar's heart.
    liked: Vec<LikedTrack>,
    /// Stays alive under the Player screen, so its filters survive.
    grid: Entity<GridScreen>,
    /// The gear and its popover, at the right of the nav row.
    settings: Entity<SettingsMenu>,
    screen: Screen,
    _open_player: Subscription,
    _settings: Subscription,
    /// Listens to the screen that is up (Player or Liked).
    _screen: Option<Subscription>,
}

impl Root {
    pub fn new(core: Arc<Core>, rt: Handle, cx: &mut Context<Self>) -> Self {
        let grid = cx.new(|cx| GridScreen::new(core.clone(), rt.clone(), cx));
        let open_player = cx.subscribe(&grid, |this, _, GridEvent::OpenPlayer, cx| {
            this.open_player(cx)
        });
        let settings = cx.new(|cx| SettingsMenu::new(core.clone(), cx));
        // A toggle in the popover changes what the Player screen shows (the Visualizer).
        let settings_changed = cx.subscribe(&settings, |this, _, _: &SettingsChanged, cx| {
            this.refresh(cx)
        });
        let mut root = Self {
            state: core.player_state(),
            station: None,
            liked: Vec::new(),
            core,
            rt,
            grid,
            settings,
            screen: Screen::Grid,
            _open_player: open_player,
            _settings: settings_changed,
            _screen: None,
        };
        root.refresh(cx);
        root
    }

    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        self.state = self.core.player_state();
        self.liked = self.core.list_liked();
        self.station = self.state.station_id.as_ref().and_then(|id| {
            self.core
                .stations()
                .stations
                .into_iter()
                .find(|s| &s.id == id)
        });
        self.grid.update(cx, |grid, cx| grid.refresh(cx));
        self.settings.update(cx, |menu, cx| menu.refresh(cx));
        if let Screen::Player(player) = &self.screen {
            player.update(cx, |player, cx| player.refresh(cx));
        }
        if let Screen::Liked(liked) = &self.screen {
            liked.update(cx, |liked, cx| liked.refresh(cx));
        }
        cx.notify();
    }

    pub fn set_bands(&mut self, bands: [f32; BANDS], cx: &mut Context<Self>) {
        if let Screen::Player(player) = &self.screen {
            player.update(cx, |player, cx| player.set_bands(bands, cx));
        }
    }

    fn open_player(&mut self, cx: &mut Context<Self>) {
        if matches!(self.screen, Screen::Player(_)) {
            return;
        }
        let (core, rt) = (self.core.clone(), self.rt.clone());
        let player = cx.new(|cx| PlayerScreen::new(core, rt, cx));
        // A heart on the Player screen changes what the bar's heart shows.
        self._screen = Some(
            cx.subscribe(&player, |this, _, PlayerEvent::LikedChanged, cx| {
                this.refresh(cx)
            }),
        );
        self.screen = Screen::Player(player);
        // The click that got us here changed the playing Station: show it in the bar now.
        self.refresh(cx);
        cx.notify();
    }

    fn open_liked(&mut self, cx: &mut Context<Self>) {
        if matches!(self.screen, Screen::Liked(_)) {
            return;
        }
        let core = self.core.clone();
        let liked = cx.new(|cx| LikedScreen::new(core, liked::os_opener(), cx));
        self._screen = Some(
            cx.subscribe(&liked, |this, _, event: &LikedEvent, cx| match event {
                LikedEvent::Changed | LikedEvent::Played => this.refresh(cx),
                LikedEvent::Browse => this.close_screen(cx),
            }),
        );
        // Replacing the screen drops a Player screen, which turns the Visualizer off in the core.
        self.screen = Screen::Liked(liked);
        self.refresh(cx);
        cx.notify();
    }

    /// Likes or unlikes the playing track through the core; the bar and the Player screen
    /// share the one list, so their hearts agree.
    fn toggle_like(&mut self, station_id: &str, raw: &str, cx: &mut Context<Self>) {
        let _ = self.core.toggle_like(station_id, raw);
        self.refresh(cx);
    }

    fn close_screen(&mut self, cx: &mut Context<Self>) {
        // Dropping the screen turns the Visualizer off in the core.
        self.screen = Screen::Grid;
        self._screen = None;
        cx.notify();
    }

    /// The row above every screen: Stations (the way back to the Grid) and Liked. Where the
    /// listener is, the entry is a plain outlined label.
    fn nav(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let entry = |id: &'static str| {
            div()
                .id(id)
                .h(px(32.))
                .px(px(16.))
                .flex()
                .flex_none()
                .items_center()
                .rounded(px(4.))
                .border_1()
        };
        // A nav entry that goes somewhere: the shared button chrome at the nav's size.
        let nav_button = |id: &'static str, label: &'static str| {
            parts::control(id, label)
                .h(px(32.))
                .px(px(16.))
                .flex()
                .items_center()
        };
        let stations = match self.screen {
            Screen::Grid => entry("here-stations")
                .border_color(rgb(theme::INK))
                .child("Stations")
                .into_any_element(),
            _ => nav_button("back", "Stations")
                .border_color(rgb(theme::HAIRLINE))
                .hover(|s| s.border_color(rgb(theme::INK_DIM)))
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.close_screen(cx)))
                .child("Stations")
                .into_any_element(),
        };
        let liked = match self.screen {
            Screen::Liked(_) => entry("here-liked")
                .border_color(rgb(theme::INK))
                .child("Liked")
                .into_any_element(),
            _ => nav_button("open-liked", "Liked")
                .gap(px(8.))
                .border_color(rgb(theme::HAIRLINE))
                .hover(|s| s.border_color(rgb(theme::INK_DIM)))
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.open_liked(cx)))
                .child(
                    svg()
                        .path("icons/heart.svg")
                        .size(px(16.))
                        .text_color(rgb(theme::INK)),
                )
                .child("Liked")
                .into_any_element(),
        };
        div()
            .id("nav")
            .role(Role::Navigation)
            .aria_label("Screens")
            .flex()
            .flex_none()
            .gap(px(8.))
            .child(stations)
            .child(liked)
    }

    /// The 56px bar under every screen while a Station is selected.
    fn now_playing_bar(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let id = self.state.station_id.as_ref()?;
        let title = self
            .station
            .as_ref()
            .map_or_else(|| id.clone(), |s| s.title.clone());
        let hue = self
            .station
            .as_ref()
            .map_or(theme::INK_DIM, |s| theme::station_hue(&s.genres));
        // The badge carries connecting and error text, so the track line shows once playing or paused.
        let line = match (&self.state.status, &self.state.now_playing) {
            (
                somafm_core::player::Status::Playing | somafm_core::player::Status::Stopped,
                Some(np),
            ) => format!("{} - {}", np.artist.as_deref().unwrap_or(&title), np.title),
            _ => String::new(),
        };
        let (action, busy) = parts::primary_label(&self.state.status);
        let thumb = div()
            .relative()
            .flex_none()
            .size(px(32.))
            .overflow_hidden()
            .bg(rgb(theme::WELL))
            .border_1()
            .border_color(rgb(theme::HAIRLINE))
            .when_some(self.station.as_ref(), |thumb, s| {
                thumb.child(station_image(s.image.clone(), String::new()))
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
        let info = div()
            .id("bar-info")
            .role(Role::Button)
            .aria_label(format!("Open player for {title}"))
            .tab_index(0)
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .items_center()
            .gap(px(16.))
            .cursor_pointer()
            .focus_visible(|s| s.border_b_2().border_color(rgb(hue)))
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.open_player(cx)))
            .child(thumb)
            .child(
                div()
                    .flex_none()
                    .max_w(gpui::relative(0.4))
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_size(px(16.))
                    .font_weight(FontWeight::BOLD)
                    .child(title),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_size(px(16.))
                    .text_color(rgb(theme::INK_DIM))
                    .child(line),
            );
        let primary = div()
            .id("bar-primary")
            .debug_selector(|| "bar-primary".into())
            .role(Role::Button)
            .aria_label(action)
            .tab_index(0)
            .flex_none()
            .min_w(px(80.))
            .h(px(32.))
            .px(px(16.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(4.))
            .border_1()
            .border_color(rgb(theme::HAIRLINE))
            .focus_visible(|s| s.border_2().border_color(rgb(hue)))
            .child(action);
        let primary = if busy {
            primary.opacity(0.5)
        } else {
            primary
                .cursor_pointer()
                .hover(|s| s.border_color(rgb(theme::INK_DIM)))
                .on_click(cx.listener(|this, _: &ClickEvent, _, _| {
                    parts::toggle_playback(&this.core, &this.state)
                }))
        };
        let heart = self.state.now_playing.as_ref().map(|np| {
            let (id, raw) = (id.clone(), np.raw.clone());
            let liked = self
                .liked
                .iter()
                .any(|t| t.station_id == id && t.raw == raw);
            let label = raw.clone();
            parts::heart_button(
                "heart-bar",
                &label,
                liked,
                cx.listener(move |this, _: &ClickEvent, _, cx| this.toggle_like(&id, &raw, cx)),
            )
        });
        Some(
            div()
                .id("now-playing")
                .role(Role::Complementary)
                .aria_label("Now playing")
                .flex_none()
                .h(px(BAR_H))
                .px(px(24.))
                .flex()
                .items_center()
                .gap(px(16.))
                .bg(rgb(theme::GROUND))
                .border_t_1()
                .border_color(rgb(theme::HAIRLINE))
                .child(info)
                .children(heart)
                .child(status_badge("bar-badge", &self.state.status, hue))
                .child(primary),
        )
    }
}

impl Render for Root {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = match &self.screen {
            Screen::Grid => div()
                .id("grid-scroll")
                .size_full()
                .overflow_y_scroll()
                .child(self.grid.clone())
                .into_any_element(),
            Screen::Player(player) => player.clone().into_any_element(),
            Screen::Liked(liked) => liked.clone().into_any_element(),
        };
        let body = div()
            .size_full()
            .flex()
            .flex_col()
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_between()
                    .m(px(16.))
                    .mb_0()
                    .child(self.nav(cx))
                    .child(self.settings.clone()),
            )
            .child(div().flex_1().min_h_0().child(body));
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(theme::GROUND))
            .text_color(rgb(theme::INK))
            .font_family(theme::FONT_FAMILY)
            .text_size(px(13.))
            .child(div().flex_1().min_h_0().child(body))
            .children(self.now_playing_bar(cx))
    }
}

#[cfg(test)]
mod tests {
    use gpui::{Modifiers, TestAppContext, VisualTestContext, WindowHandle};
    use somafm_core::player::{NowPlaying, Status};

    use super::Root;
    use crate::testing::{Rig, aria_nodes, find, rig};

    fn open(cx: &mut TestAppContext, rig: &Rig) -> (VisualTestContext, WindowHandle<Root>) {
        let (core, rt) = (rig.core.clone(), rig.rt.handle().clone());
        let window = cx.add_window(|_, cx| Root::new(core, rt, cx));
        let mut vis = VisualTestContext::from_window(window.into(), cx);
        vis.simulate_accessibility_activation();
        vis.run_until_parked();
        (vis, window)
    }

    fn click(vis: &mut VisualTestContext, selector: &'static str) {
        let at = vis.debug_bounds(selector).unwrap().center();
        vis.simulate_click(at, Modifiers::default());
        vis.run_until_parked();
    }

    #[gpui::test]
    fn picking_a_tile_plays_it_and_opens_the_player_screen(cx: &mut TestAppContext) {
        let rig = rig("{}", true);
        let (mut vis, _) = open(cx, &rig);
        assert!(
            vis.debug_bounds("primary").is_none(),
            "the Grid is up first"
        );
        assert!(find(&aria_nodes(&mut vis), "Complementary", "Now playing").is_none());

        click(&mut vis, "tile-s2");
        assert_eq!(rig.core.player_state().station_id.as_deref(), Some("s2"));
        assert!(
            vis.debug_bounds("primary").is_some(),
            "the Player screen is up"
        );
        let nodes = aria_nodes(&mut vis);
        assert!(find(&nodes, "Heading", "S2").is_some());
        assert!(find(&nodes, "Complementary", "Now playing").is_some());
        assert!(find(&nodes, "Button", "Open player for S2").is_some());
    }

    #[gpui::test]
    fn the_bar_controls_playback_on_the_grid_and_the_player(cx: &mut TestAppContext) {
        let rig = rig(r#"{"lastStationId":"s1"}"#, true);
        let (mut vis, window) = open(cx, &rig);
        window.update(&mut vis, |r, _, cx| r.refresh(cx)).unwrap();
        vis.run_until_parked();
        let nodes = aria_nodes(&mut vis);
        assert!(
            find(&nodes, "Button", "Play").is_some(),
            "the bar offers Play"
        );
        assert!(find(&nodes, "Status", "Paused").is_some());

        click(&mut vis, "bar-primary");
        assert!(!matches!(rig.core.player_state().status, Status::Stopped));
        assert!(vis.debug_bounds("primary").is_none(), "still on the Grid");
    }

    #[gpui::test]
    fn back_returns_to_the_grid_with_its_filters(cx: &mut TestAppContext) {
        let rig = rig("{}", true);
        let (mut vis, _) = open(cx, &rig);
        click(&mut vis, "chip-jazz");
        click(&mut vis, "tile-s2");
        assert!(vis.debug_bounds("primary").is_some());

        click(&mut vis, "back");
        assert!(vis.debug_bounds("primary").is_none());
        assert!(vis.debug_bounds("tile-s2").is_some());
        assert!(
            vis.debug_bounds("tile-s1").is_none(),
            "the jazz filter survived"
        );
        assert!(find(&aria_nodes(&mut vis), "Complementary", "Now playing").is_some());
    }

    #[gpui::test]
    fn the_player_screen_stars_and_unstars_a_favourite(cx: &mut TestAppContext) {
        let rig = rig("{}", true);
        let (mut vis, _) = open(cx, &rig);
        click(&mut vis, "tile-s1");
        let nodes = aria_nodes(&mut vis);
        assert_eq!(
            find(&nodes, "Button", "Add to Favourites").unwrap()["toggled"],
            "False"
        );

        click(&mut vis, "favourite");
        assert_eq!(rig.core.settings().favourites, ["s1"]);
        let nodes = aria_nodes(&mut vis);
        assert_eq!(
            find(&nodes, "Button", "Remove from Favourites").unwrap()["toggled"],
            "True"
        );

        click(&mut vis, "favourite");
        assert!(rig.core.settings().favourites.is_empty());
    }

    #[gpui::test]
    fn the_bar_heart_likes_the_playing_track_and_the_player_heart_agrees(cx: &mut TestAppContext) {
        let rig = rig(r#"{"lastStationId":"s1"}"#, true);
        let (mut vis, window) = open(cx, &rig);
        window.update(&mut vis, |r, _, cx| r.refresh(cx)).unwrap();
        // The fixtures have no ICY stream: make the track by hand.
        let set_track = |vis: &mut VisualTestContext| {
            window
                .update(vis, |r, _, cx| {
                    r.state.now_playing = Some(NowPlaying {
                        raw: "Band - Song".into(),
                        artist: Some("Band".into()),
                        title: "Song".into(),
                    });
                    cx.notify();
                })
                .unwrap();
            vis.run_until_parked();
        };
        assert!(
            vis.debug_bounds("heart-bar").is_none(),
            "no track, no heart"
        );
        set_track(&mut vis);
        let nodes = aria_nodes(&mut vis);
        assert_eq!(
            find(&nodes, "Button", "Like Band \u{2013} Song").unwrap()["toggled"],
            "False"
        );

        click(&mut vis, "heart-bar");
        let liked = rig.core.list_liked();
        assert_eq!(liked.len(), 1);
        assert_eq!(
            (liked[0].station_id.as_str(), liked[0].raw.as_str()),
            ("s1", "Band - Song")
        );

        // The Liked view lists it, and its row is the one heart of the track.
        click(&mut vis, "open-liked");
        assert!(vis.debug_bounds("liked-row-0").is_some());
        assert!(
            vis.debug_bounds("open-liked").is_none(),
            "Liked is where we are"
        );
        click(&mut vis, "liked-remove-0");
        assert!(rig.core.list_liked().is_empty());
        click(&mut vis, "liked-undo");
        assert_eq!(rig.core.list_liked().len(), 1);

        click(&mut vis, "back");
        assert!(vis.debug_bounds("liked-row-0").is_none());
        assert!(vis.debug_bounds("open-liked").is_some());
        set_track(&mut vis);
        let nodes = aria_nodes(&mut vis);
        assert_eq!(
            find(&nodes, "Button", "Unlike Band \u{2013} Song").unwrap()["toggled"],
            "True",
            "the bar shows what the Liked view restored"
        );
    }

    #[gpui::test]
    fn the_gear_sits_in_the_nav_row_on_every_screen(cx: &mut TestAppContext) {
        let rig = rig(r#"{"showVisualizer":true}"#, true);
        let (mut vis, _) = open(cx, &rig);
        for screen in ["tile-s1", "open-liked", "back"] {
            click(&mut vis, screen);
            assert!(vis.debug_bounds("settings").is_some(), "gear on {screen}");
        }
        click(&mut vis, "tile-s1");
        click(&mut vis, "settings");
        click(&mut vis, "show-visualizer");
        assert!(!rig.core.settings().show_visualizer);
        click(&mut vis, "fade-audio");
        assert!(!rig.core.settings().fade_audio);
    }

    #[gpui::test]
    fn browse_stations_leaves_the_empty_liked_view(cx: &mut TestAppContext) {
        let rig = rig("{}", true);
        let (mut vis, _) = open(cx, &rig);
        click(&mut vis, "open-liked");
        assert!(vis.debug_bounds("liked-browse").is_some());
        click(&mut vis, "liked-browse");
        assert!(vis.debug_bounds("tile-s1").is_some(), "back on the Grid");
    }
}
