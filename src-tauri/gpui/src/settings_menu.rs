//! The settings gear in the nav row and its popover: the same two options as the Svelte
//! `SettingsPopover` (Fade audio, Show visualizer), backed by the core's settings.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use gpui::{
    Bounds, ClickEvent, Context, EventEmitter, FocusHandle, InteractiveElement, IntoElement,
    KeyDownEvent, MouseDownEvent, ParentElement, Pixels, Render, Role, StatefulInteractiveElement,
    Styled, Toggled, Window, canvas, deferred, div, prelude::*, px, rgb, svg,
};
use somafm_core::Core;

use crate::{parts, theme};

/// A setting changed in the core: the screens re-read it (the Visualizer follows at once).
pub struct SettingsChanged;

pub struct SettingsMenu {
    core: Arc<Core>,
    open: bool,
    fade_audio: bool,
    show_visualizer: bool,
    gear_focus: FocusHandle,
    first_focus: FocusHandle,
    /// Where the gear was last painted: a press on it is the gear's own toggle, not "outside".
    gear_bounds: Rc<Cell<Bounds<Pixels>>>,
}

impl EventEmitter<SettingsChanged> for SettingsMenu {}

impl SettingsMenu {
    pub fn new(core: Arc<Core>, cx: &mut Context<Self>) -> Self {
        let mut menu = Self {
            core,
            open: false,
            fade_audio: true,
            show_visualizer: true,
            gear_focus: cx.focus_handle(),
            first_focus: cx.focus_handle(),
            gear_bounds: Rc::new(Cell::new(Bounds::default())),
        };
        menu.refresh(cx);
        menu
    }

    /// Re-reads the core (the settings may have changed behind the menu's back).
    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        let settings = self.core.settings();
        self.fade_audio = settings.fade_audio;
        self.show_visualizer = settings.show_visualizer;
        cx.notify();
    }

    fn toggle(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open = !self.open;
        if self.open {
            self.first_focus.focus(window, cx);
        }
        cx.notify();
    }

    fn close(&mut self, return_focus: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.open = false;
        if return_focus {
            self.gear_focus.focus(window, cx);
        }
        cx.notify();
    }

    fn set_fade_audio(&mut self, value: bool, cx: &mut Context<Self>) {
        self.core.set_fade_audio(value);
        self.fade_audio = value;
        cx.emit(SettingsChanged);
        cx.notify();
    }

    fn set_show_visualizer(&mut self, value: bool, cx: &mut Context<Self>) {
        self.core.set_show_visualizer(value);
        self.show_visualizer = value;
        cx.emit(SettingsChanged);
        cx.notify();
    }

    /// A labelled checkbox row: a Checkbox role with a name and a checked state.
    fn option(
        id: &'static str,
        label: &'static str,
        checked: bool,
        focus: Option<&FocusHandle>,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
    ) -> impl IntoElement {
        let row = parts::control(id, label)
            .role(Role::CheckBox)
            .aria_toggled(if checked {
                Toggled::True
            } else {
                Toggled::False
            })
            .flex()
            .items_center()
            .gap(px(16.))
            // The shared control chrome gives the focus ring; hover matches the other controls.
            .hover(|s| s.border_color(rgb(theme::INK_DIM)))
            .on_click(on_click);
        let row = match focus {
            Some(handle) => row.track_focus(handle),
            None => row,
        };
        row.child(
            div()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(px(16.))
                .border_1()
                .border_color(rgb(if checked { theme::INK } else { theme::INK_DIM }))
                .when(checked, |s| s.bg(rgb(theme::INK)))
                .when(checked, |s| {
                    s.child(
                        svg()
                            .path("icons/check.svg")
                            .size(px(12.))
                            .text_color(rgb(theme::GROUND)),
                    )
                }),
        )
        .child(
            div()
                .text_size(px(16.))
                .line_height(px(24.))
                .text_color(rgb(theme::INK))
                .child(label),
        )
    }
}

impl Render for SettingsMenu {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let bounds = self.gear_bounds.clone();
        let gear = parts::control("settings", "Settings")
            .track_focus(&self.gear_focus)
            .aria_expanded(self.open)
            .relative()
            .w(px(32.))
            .h(px(32.))
            .flex()
            .items_center()
            .justify_center()
            .border_color(rgb(theme::HAIRLINE))
            .hover(|s| s.border_color(rgb(theme::INK_DIM)))
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.toggle(window, cx)))
            .child(
                canvas(move |b, _, _| bounds.set(b), |_, _, _, _| {})
                    .absolute()
                    .size_full(),
            )
            .child(
                svg()
                    .path("icons/settings.svg")
                    .size(px(16.))
                    .text_color(rgb(theme::INK_DIM)),
            );

        let popover = self.open.then(|| {
            let gear_bounds = self.gear_bounds.clone();
            deferred(
                div()
                    .id("settings-popover")
                    .role(Role::Dialog)
                    .aria_label("Settings")
                    .absolute()
                    .top(px(40.))
                    .right_0()
                    .flex()
                    .flex_col()
                    .gap(px(16.))
                    .py(px(16.))
                    .px(px(24.))
                    .whitespace_nowrap()
                    .bg(rgb(theme::PLATE))
                    .border_1()
                    .border_color(rgb(theme::HAIRLINE))
                    .rounded(px(4.))
                    .occlude()
                    .on_mouse_down_out(cx.listener(move |this, ev: &MouseDownEvent, window, cx| {
                        if !gear_bounds.get().contains(&ev.position) {
                            this.close(false, window, cx);
                        }
                    }))
                    .child(Self::option(
                        "fade-audio",
                        "Fade audio",
                        self.fade_audio,
                        Some(&self.first_focus),
                        cx.listener(|this, _: &ClickEvent, _, cx| {
                            this.set_fade_audio(!this.fade_audio, cx)
                        }),
                    ))
                    .child(Self::option(
                        "show-visualizer",
                        "Show visualizer",
                        self.show_visualizer,
                        None,
                        cx.listener(|this, _: &ClickEvent, _, cx| {
                            this.set_show_visualizer(!this.show_visualizer, cx)
                        }),
                    )),
            )
            .with_priority(1)
        });

        div()
            .relative()
            .flex_none()
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                if this.open && ev.keystroke.key == "escape" {
                    cx.stop_propagation();
                    this.close(true, window, cx);
                }
            }))
            .child(gear)
            .children(popover)
    }
}

#[cfg(test)]
mod tests {
    use gpui::{Modifiers, TestAppContext, VisualTestContext};

    use super::SettingsMenu;
    use crate::testing::{Rig, aria_nodes, find, rig};

    fn open(
        cx: &mut TestAppContext,
        rig: &Rig,
    ) -> (VisualTestContext, gpui::WindowHandle<SettingsMenu>) {
        let core = rig.core.clone();
        let window = cx.add_window(|_, cx| SettingsMenu::new(core, cx));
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
    fn the_gear_opens_and_closes_the_popover(cx: &mut TestAppContext) {
        let rig = rig("{}", true);
        let (mut vis, _) = open(cx, &rig);
        let nodes = aria_nodes(&mut vis);
        assert_eq!(
            find(&nodes, "Button", "Settings").unwrap()["expanded"],
            false
        );
        assert!(find(&nodes, "Dialog", "Settings").is_none());

        click(&mut vis, "settings");
        let nodes = aria_nodes(&mut vis);
        assert!(find(&nodes, "Dialog", "Settings").is_some());
        assert_eq!(
            find(&nodes, "Button", "Settings").unwrap()["expanded"],
            true
        );

        click(&mut vis, "settings");
        assert!(find(&aria_nodes(&mut vis), "Dialog", "Settings").is_none());
    }

    #[gpui::test]
    fn escape_closes_it_and_returns_focus_to_the_gear(cx: &mut TestAppContext) {
        let rig = rig("{}", true);
        let (mut vis, window) = open(cx, &rig);
        click(&mut vis, "settings");
        // Opening puts focus on the first option.
        let focused = |vis: &mut VisualTestContext, which: bool| {
            window
                .update(vis, |m, w, _| {
                    if which {
                        m.first_focus.is_focused(w)
                    } else {
                        m.gear_focus.is_focused(w)
                    }
                })
                .unwrap()
        };
        assert!(focused(&mut vis, true));
        vis.simulate_keystrokes("escape");
        assert!(find(&aria_nodes(&mut vis), "Dialog", "Settings").is_none());
        assert!(focused(&mut vis, false));
    }

    #[gpui::test]
    fn a_press_outside_closes_it(cx: &mut TestAppContext) {
        let rig = rig("{}", true);
        let (mut vis, _) = open(cx, &rig);
        click(&mut vis, "settings");
        assert!(vis.debug_bounds("fade-audio").is_some());
        vis.simulate_click(
            gpui::point(gpui::px(2.), gpui::px(300.)),
            Modifiers::default(),
        );
        vis.run_until_parked();
        assert!(vis.debug_bounds("fade-audio").is_none());
    }

    #[gpui::test]
    fn the_toggles_show_the_core_settings_and_write_them_back(cx: &mut TestAppContext) {
        let rig = rig(r#"{"fadeAudio":false,"showVisualizer":true}"#, true);
        let (mut vis, _) = open(cx, &rig);
        click(&mut vis, "settings");
        let nodes = aria_nodes(&mut vis);
        assert_eq!(
            find(&nodes, "CheckBox", "Fade audio").unwrap()["toggled"],
            "False"
        );
        assert_eq!(
            find(&nodes, "CheckBox", "Show visualizer").unwrap()["toggled"],
            "True"
        );

        click(&mut vis, "fade-audio");
        assert!(rig.core.settings().fade_audio);
        click(&mut vis, "show-visualizer");
        assert!(!rig.core.settings().show_visualizer);
        let nodes = aria_nodes(&mut vis);
        assert_eq!(
            find(&nodes, "CheckBox", "Fade audio").unwrap()["toggled"],
            "True"
        );
        assert_eq!(
            find(&nodes, "CheckBox", "Show visualizer").unwrap()["toggled"],
            "False"
        );
        // The popover stays open while toggling.
        assert!(vis.debug_bounds("fade-audio").is_some());

        click(&mut vis, "show-visualizer");
        assert!(rig.core.settings().show_visualizer);
    }
}
