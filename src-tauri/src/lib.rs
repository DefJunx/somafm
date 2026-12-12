pub mod commands;
pub mod tray;

use std::sync::Arc;

use somafm_core::player::{
    SinkFactory,
    decode::{PcmSink, RodioSink},
};
use somafm_core::{Core, store::Dirs};
use tauri::{Manager, WindowEvent};

fn window_visible(w: &tauri::Window) -> bool {
    w.is_visible().unwrap_or(true) && !w.is_minimized().unwrap_or(false)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        // Must be registered first: a second launch (e.g. from the start menu while
        // the app sits in the tray) exits and brings back the existing window instead.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            tray::set_main_visible(app, true);
        }))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_window_state::Builder::default().build())
        .invoke_handler(tauri::generate_handler![
            commands::get_stations,
            commands::refresh_stations,
            commands::get_player_state,
            commands::play,
            commands::stop,
            commands::set_volume,
            commands::get_settings,
            commands::toggle_favourite,
            commands::set_favourites_only,
            commands::set_fade_audio,
            commands::set_show_visualizer,
            commands::set_visualizer_active,
            commands::apply_reduced_motion_default,
            commands::get_station_history,
            commands::list_liked,
            commands::toggle_like,
            commands::remove_liked,
            commands::restore_liked
        ])
        .setup(|app| {
            let dirs = Dirs::resolve(&app.config().identifier).ok_or("no OS config dirs")?;
            let sink: SinkFactory = Arc::new(|low_latency| {
                RodioSink::open(low_latency).map(|s| Box::new(s) as Box<dyn PcmSink>)
            });
            let initial_visible = app
                .get_webview_window("main")
                .is_none_or(|w| window_visible(&w.as_ref().window()));
            let emitter = app.handle().clone();
            let core = Core::new(
                &dirs,
                tauri::async_runtime::handle().inner().clone(),
                sink,
                initial_visible,
                move |ev| commands::emit(&emitter, ev),
            );
            app.manage(core.clone());

            if let Some(win) = app.get_webview_window("main") {
                // Focus/resize events fire on minimise/restore/show, so re-evaluate there.
                let w2 = win.as_ref().window();
                win.on_window_event(move |ev| {
                    // Close-to-tray: hide, never destroy; playback continues.
                    if let WindowEvent::CloseRequested { api, .. } = ev {
                        api.prevent_close();
                        let _ = w2.hide();
                        let core = w2.app_handle().state::<Arc<Core>>();
                        core.set_window_visible(false);
                        tray::refresh(w2.app_handle());
                    }
                    if matches!(ev, WindowEvent::Focused(_) | WindowEvent::Resized(_)) {
                        let core = w2.app_handle().state::<Arc<Core>>();
                        core.set_window_visible(window_visible(&w2));
                    }
                });
            }
            tray::init(app.handle())?;
            #[cfg(target_os = "windows")]
            #[allow(clippy::unnecessary_cast)]
            // the HWND pointer type differs between windows crate versions
            let hwnd = app
                .get_webview_window("main")
                .and_then(|w| w.hwnd().ok())
                .map(|h| h.0 as *mut std::ffi::c_void);
            #[cfg(not(target_os = "windows"))]
            let hwnd = None;
            core.start_media_controls(hwnd);
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app, event| {
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Reopen { .. } = event {
                tray::set_main_visible(app, true);
            }
            if let tauri::RunEvent::Exit = event {
                // Fade out and wait (capped) so quitting does not click.
                // Also writes a volume change still inside its debounce window.
                if let Some(core) = app.try_state::<Arc<Core>>() {
                    core.shutdown();
                }
            }
        });
}

#[cfg(test)]
mod tests {
    #[test]
    fn harness_works() {
        assert_eq!(1 + 1, 2);
    }
}
