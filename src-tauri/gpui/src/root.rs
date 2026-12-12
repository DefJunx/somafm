//! The window's content: the Grid or the Player screen above the NowPlayingBar. The shell
//! calls `refresh` on core events and `set_bands` on Visualizer frames; the Root forwards
//! them to the screen that is up.

use std::sync::Arc;

use gpui::{
    AppContext, ClickEvent, Context, Entity, FontWeight, InteractiveElement, IntoElement,
    ParentElement, Render, Role, StatefulInteractiveElement, Styled, Subscription, Window, div,
    prelude::*, px, rgb,
};
use somafm_core::Core;
use somafm_core::feed::Station;
use somafm_core::player::PlayerState;
use somafm_core::player::spectrum::BANDS;
use tokio::runtime::Handle;

use crate::grid::{GridEvent, GridScreen};
use crate::parts::{self, station_image, status_badge};
use crate::player::PlayerScreen;
use crate::theme;

const BAR_H: f32 = 56.0;

enum Screen {
    Grid,
    Player(Entity<PlayerScreen>),
}

pub struct Root {
    core: Arc<Core>,
    rt: Handle,
    state: PlayerState,
    station: Option<Station>,
    /// Stays alive under the Player screen, so its filters survive.
    grid: Entity<GridScreen>,
    screen: Screen,
    _open_player: Subscription,
}

impl Root {
    pub fn new(core: Arc<Core>, rt: Handle, cx: &mut Context<Self>) -> Self {
        let grid = cx.new(|cx| GridScreen::new(core.clone(), rt.clone(), cx));
        let open_player = cx.subscribe(&grid, |this, _, GridEvent::OpenPlayer, cx| {
            this.open_player(cx)
        });
        let mut root = Self {
            state: core.player_state(),
            station: None,
            core,
            rt,
            grid,
            screen: Screen::Grid,
            _open_player: open_player,
        };
        root.refresh(cx);
        root
    }

    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        self.state = self.core.player_state();
        self.station = self.state.station_id.as_ref().and_then(|id| {
            self.core
                .stations()
                .stations
                .into_iter()
                .find(|s| &s.id == id)
        });
        self.grid.update(cx, |grid, cx| grid.refresh(cx));
        if let Screen::Player(player) = &self.screen {
            player.update(cx, |player, cx| player.refresh(cx));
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
        self.screen = Screen::Player(player);
        // The click that got us here changed the playing Station: show it in the bar now.
        self.refresh(cx);
        cx.notify();
    }

    fn close_player(&mut self, cx: &mut Context<Self>) {
        // Dropping the screen turns the Visualizer off in the core.
        self.screen = Screen::Grid;
        cx.notify();
    }

    fn back_button(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("back")
            .debug_selector(|| "back".into())
            .role(Role::Button)
            .aria_label("Stations")
            .tab_index(0)
            .m(px(16.))
            .mb_0()
            .h(px(32.))
            .px(px(16.))
            .flex()
            .flex_none()
            .items_center()
            .self_start()
            .rounded(px(4.))
            .border_1()
            .border_color(rgb(theme::HAIRLINE))
            .cursor_pointer()
            .hover(|s| s.border_color(rgb(theme::INK_DIM)))
            .focus_visible(|s| s.border_2().border_color(rgb(theme::INK)))
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.close_player(cx)))
            .child("Stations")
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
            Screen::Player(player) => div()
                .size_full()
                .flex()
                .flex_col()
                .child(self.back_button(cx))
                .child(div().flex_1().min_h_0().child(player.clone()))
                .into_any_element(),
        };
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
    use somafm_core::player::Status;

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
}
