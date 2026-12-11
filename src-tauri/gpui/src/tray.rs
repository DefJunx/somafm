//! Tray icon and menu. GTK is not thread-safe, so on Linux the tray lives on its own GTK
//! thread and label updates are posted there. Elsewhere it is built on the main thread.

use somafm_core::player::Status;
use tray_icon::{
    Icon, TrayIcon, TrayIconBuilder,
    menu::{Menu, MenuItem, PredefinedMenuItem},
};

pub const SHOW_HIDE: &str = "show-hide";
pub const PLAY_PAUSE: &str = "play-pause";
pub const QUIT: &str = "quit";

/// Text of the window entry: what clicking it does.
pub fn show_hide_label(window_open: bool) -> &'static str {
    if window_open { "Hide" } else { "Show" }
}

/// Text of the play entry: what clicking it does, so it follows the state both ways.
pub fn play_label(status: &Status) -> &'static str {
    match status {
        Status::Playing | Status::Connecting { .. } => "Pause",
        Status::Stopped | Status::Error { .. } => "Play",
    }
}

/// Builds the icon and menu; returns the two entries whose labels change.
fn build() -> (TrayIcon, MenuItem, MenuItem) {
    let show_hide = MenuItem::with_id(SHOW_HIDE, show_hide_label(true), true, None);
    let play = MenuItem::with_id(PLAY_PAUSE, play_label(&Status::Stopped), true, None);
    let menu = Menu::new();
    menu.append_items(&[
        &show_hide,
        &play,
        &PredefinedMenuItem::separator(),
        &MenuItem::with_id(QUIT, "Quit", true, None),
    ])
    .expect("tray menu");
    let rgba = image::load_from_memory(include_bytes!("../../icons/tray.png"))
        .expect("tray icon")
        .to_rgba8();
    let (w, h) = rgba.dimensions();
    let icon = Icon::from_rgba(rgba.into_raw(), w, h).expect("tray icon");
    let builder = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_tooltip("somafm");
    // The template flag only means something on macOS, where it recolours the icon for the bar.
    #[cfg(target_os = "macos")]
    let builder = builder.with_icon_templated(icon);
    #[cfg(not(target_os = "macos"))]
    let builder = builder.with_icon(icon);
    (builder.build().expect("tray icon"), show_hide, play)
}

#[cfg(target_os = "linux")]
thread_local! {
    /// The menu entries, owned by the GTK thread; `set_labels` reaches them through `invoke`.
    static ITEMS: std::cell::RefCell<Option<(MenuItem, MenuItem)>> = const { std::cell::RefCell::new(None) };
}

/// Handle to the tray. On Linux the menu lives on the GTK thread, so this is just a marker.
#[cfg(target_os = "linux")]
pub struct Tray;

#[cfg(not(target_os = "linux"))]
pub struct Tray {
    _icon: TrayIcon,
    show_hide: MenuItem,
    play: MenuItem,
}

#[cfg(target_os = "linux")]
impl Tray {
    /// Starts the GTK thread, which builds the tray and runs `gtk::main()`. Panics if the tray
    /// cannot be built: a window without a tray could not be reopened after closing.
    pub fn new() -> Tray {
        let (ready, started) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            gtk::init().expect("GTK");
            let (_icon, show_hide, play) = build();
            ITEMS.with_borrow_mut(|items| *items = Some((show_hide, play)));
            ready.send(()).expect("main thread");
            gtk::main();
        });
        started.recv().expect("tray thread failed to start");
        Tray
    }

    pub fn set_labels(&self, show_hide: &'static str, play: &'static str) {
        gtk::glib::MainContext::default().invoke(move || {
            ITEMS.with_borrow(|items| {
                if let Some((show_hide_item, play_item)) = items {
                    show_hide_item.set_text(show_hide);
                    play_item.set_text(play);
                }
            })
        });
    }
}

#[cfg(not(target_os = "linux"))]
impl Tray {
    /// Must run on the main thread, inside the GPUI run callback.
    pub fn new() -> Tray {
        let (_icon, show_hide, play) = build();
        Tray {
            _icon,
            show_hide,
            play,
        }
    }

    pub fn set_labels(&self, show_hide: &'static str, play: &'static str) {
        self.show_hide.set_text(show_hide);
        self.play.set_text(play);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use somafm_core::player::ErrorKind;

    #[test]
    fn window_entry_says_what_clicking_does() {
        assert_eq!(show_hide_label(true), "Hide");
        assert_eq!(show_hide_label(false), "Show");
    }

    #[test]
    fn play_entry_follows_the_player_both_ways() {
        let error = Status::Error {
            error_kind: ErrorKind::Offline,
            message: "You're offline".into(),
        };
        assert_eq!(play_label(&Status::Stopped), "Play");
        assert_eq!(play_label(&error), "Play");
        assert_eq!(play_label(&Status::Playing), "Pause");
        assert_eq!(
            play_label(&Status::Connecting {
                reconnecting: false
            }),
            "Pause"
        );
        assert_eq!(
            play_label(&Status::Connecting { reconnecting: true }),
            "Pause"
        );
    }
}
