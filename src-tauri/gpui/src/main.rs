//! GPUI shell over `somafm_core`: window, tray, close-to-tray, single instance and media
//! controls. The window is a placeholder until the player screen lands.

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod single_instance;
mod tray;

use std::sync::{Arc, mpsc};
use std::time::Duration;

use gpui::{
    App, AsyncApp, Context, QuitMode, Render, TitlebarOptions, Window, WindowBounds,
    WindowHandle, WindowId, WindowOptions, div, prelude::*, px, rgb, size,
};
use gpui_platform::application;
use somafm_core::player::decode::{PcmSink, RodioSink};
use somafm_core::player::{SinkFactory, ToggleAction, toggle_action};
use somafm_core::store::Dirs;
use somafm_core::{Core, Event};
use tray::Tray;
use tray_icon::menu::MenuEvent;

/// Same identifier as tauri.conf.json: the settings and Liked files live under it.
const IDENTIFIER: &str = "dev.defjunx.somafm";

/// Work other threads hand to the foreground task.
enum Msg {
    /// The player state changed, so the play entry may need a new label.
    PlayerChanged,
    /// A window closed, by the user or by us. Only the shell's own window matters.
    WindowClosed(WindowId),
    /// A second launch asked for the window.
    ShowRequested,
}

struct Placeholder;

impl Render for Placeholder {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(rgb(0x1a1a1a))
            .text_color(rgb(0xffffff))
            .child("somafm")
    }
}

struct Shell {
    core: Arc<Core>,
    tray: Tray,
    window: Option<WindowHandle<Placeholder>>,
}

impl Shell {
    /// Keeps the core's window flag and the tray labels in step with the window and player.
    fn refresh(&self) {
        self.core.set_window_visible(self.window.is_some());
        let state = self.core.player_state();
        self.tray.set_labels(
            tray::show_hide_label(self.window.is_some()),
            tray::play_label(&state.status),
        );
    }
}

async fn open(cx: &mut AsyncApp) -> Option<WindowHandle<Placeholder>> {
    let options = cx.update(|cx| WindowOptions {
        window_bounds: Some(WindowBounds::centered(None, size(px(800.), px(600.)), cx)),
        window_min_size: Some(size(px(480.), px(520.))),
        titlebar: Some(TitlebarOptions {
            title: Some("somafm".into()),
            ..Default::default()
        }),
        ..Default::default()
    });
    match cx.open_window(options, |_, cx| cx.new(|_| Placeholder)).await {
        Ok(window) => Some(window),
        Err(e) => {
            eprintln!("could not open the window: {e}");
            None
        }
    }
}

/// Windows needs the HWND for the media controls (SMTC).
#[cfg(windows)]
fn hwnd(window: &WindowHandle<Placeholder>, cx: &mut AsyncApp) -> Option<*mut std::ffi::c_void> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    window
        .update(cx, |_, win, _| {
            match HasWindowHandle::window_handle(win).ok()?.as_raw() {
                RawWindowHandle::Win32(h) => Some(h.hwnd.get() as *mut std::ffi::c_void),
                _ => None,
            }
        })
        .ok()
        .flatten()
}

/// Opens the window. Closing destroys it (gpui 0.3 cannot hide), so on Windows the media
/// controls are re-registered with each new window's HWND.
async fn show(cx: &mut AsyncApp, shell: &mut Shell) {
    shell.window = open(cx).await;
    #[cfg(windows)]
    if let Some(window) = &shell.window {
        shell.core.start_media_controls(hwnd(window, cx));
    }
}

/// Foreground task: drains menu events and pushed messages every ~50 ms.
async fn run_shell(cx: &mut AsyncApp, mut shell: Shell, rx: mpsc::Receiver<Msg>) {
    show(cx, &mut shell).await;
    #[cfg(not(windows))]
    shell.core.start_media_controls(None);
    shell.refresh();

    loop {
        cx.background_executor()
            .timer(Duration::from_millis(50))
            .await;
        while let Ok(event) = MenuEvent::receiver().try_recv() {
            match event.id.0.as_str() {
                tray::SHOW_HIDE => match shell.window.take() {
                    Some(w) => {
                        let _ = w.update(cx, |_, win, _| win.remove_window());
                    }
                    None => show(cx, &mut shell).await,
                },
                tray::PLAY_PAUSE => match toggle_action(&shell.core.player_state()) {
                    ToggleAction::Stop => shell.core.stop(),
                    ToggleAction::Play(id) => {
                        let _ = shell.core.play(&id);
                    }
                    ToggleAction::Nothing => {}
                },
                tray::QUIT => {
                    shell.core.shutdown();
                    return cx.update(|cx| cx.quit());
                }
                _ => {}
            }
            shell.refresh();
        }
        while let Ok(msg) = rx.try_recv() {
            match msg {
                Msg::PlayerChanged => {}
                Msg::WindowClosed(id) => {
                    if shell.window.as_ref().is_some_and(|w| w.window_id() == id) {
                        shell.window = None;
                    }
                }
                Msg::ShowRequested => match &shell.window {
                    Some(w) => {
                        let _ = w.update(cx, |_, win, _| win.activate_window());
                    }
                    None => show(cx, &mut shell).await,
                },
            }
            shell.refresh();
        }
    }
}

fn main() {
    let (tx, rx) = mpsc::channel::<Msg>();
    let show_tx = tx.clone();
    // Must come before anything else touches the app data: a second launch exits here.
    let _claim = single_instance::claim(Box::new(move || {
        let _ = show_tx.send(Msg::ShowRequested);
    }));
    let runtime = tokio::runtime::Runtime::new().expect("tokio runtime");
    let dirs = Dirs::resolve(IDENTIFIER).expect("no OS config dirs");
    let rt = runtime.handle().clone();

    application().run(move |cx: &mut App| {
        // Closing the window only hides it: the process and the tray stay until Quit.
        cx.set_quit_mode(QuitMode::Explicit);
        let sink: SinkFactory = Arc::new(|low_latency| {
            RodioSink::open(low_latency).map(|s| Box::new(s) as Box<dyn PcmSink>)
        });
        let player_tx = tx.clone();
        let core = Core::new(&dirs, rt, sink, true, move |ev| {
            if let Event::PlayerState(_) = ev {
                let _ = player_tx.send(Msg::PlayerChanged);
            }
        });
        let closed_tx = tx.clone();
        cx.on_window_closed(move |_, id| {
            let _ = closed_tx.send(Msg::WindowClosed(id));
        })
        .detach();
        let shell = Shell {
            core,
            tray: Tray::new(),
            window: None,
        };
        cx.spawn(async move |cx| run_shell(cx, shell, rx).await).detach();
    });
}
