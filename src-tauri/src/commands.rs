//! Tauri adapter over `somafm_core::Core`: commands (frontend -> Rust) are one-line
//! wrappers, `emit` forwards core events (Rust -> frontend).

use std::sync::Arc;

use somafm_core::feed::StationsSnapshot;
use somafm_core::history::HistoryEntry;
use somafm_core::liked::{LIKED_CHANGED, LikedTrack};
use somafm_core::player::PlayerState;
use somafm_core::player::visualizer::SPECTRUM_EVENT;
use somafm_core::settings::{SETTINGS_CHANGED, SettingsView};
use somafm_core::{Core, Event};
use tauri::{AppHandle, Emitter, State};

pub const STATIONS_UPDATED: &str = "stations-updated";
pub const PLAYER_STATE: &str = "player-state";

type Cx<'a> = State<'a, Arc<Core>>;

pub fn emit(app: &AppHandle, event: Event) {
    let _ = match event {
        Event::PlayerState(s) => app.emit(PLAYER_STATE, s),
        Event::Spectrum(b) => app.emit(SPECTRUM_EVENT, b),
        Event::SettingsChanged(v) => app.emit(SETTINGS_CHANGED, v),
        Event::LikedChanged(t) => app.emit(LIKED_CHANGED, t),
        Event::StationsUpdated(s) => app.emit(STATIONS_UPDATED, s),
    };
}

#[tauri::command]
pub fn get_stations(core: Cx) -> StationsSnapshot {
    core.stations()
}

#[tauri::command]
pub async fn refresh_stations(core: Cx<'_>) -> Result<StationsSnapshot, String> {
    Ok(core.refresh_stations().await)
}

#[tauri::command]
pub fn get_player_state(core: Cx) -> PlayerState {
    core.player_state()
}

#[tauri::command]
pub fn play(core: Cx, station_id: String) -> Result<(), String> {
    core.play(&station_id)
}

#[tauri::command]
pub fn stop(core: Cx) {
    core.stop();
}

#[tauri::command]
pub fn set_volume(core: Cx, volume: f32) {
    core.set_volume(volume);
}

#[tauri::command]
pub fn get_settings(core: Cx) -> SettingsView {
    core.settings()
}

#[tauri::command]
pub fn toggle_favourite(core: Cx, station_id: String) -> Result<(), String> {
    core.toggle_favourite(&station_id)
}

#[tauri::command]
pub fn set_favourites_only(core: Cx, value: bool) {
    core.set_favourites_only(value);
}

#[tauri::command]
pub fn set_fade_audio(core: Cx, value: bool) {
    core.set_fade_audio(value);
}

#[tauri::command]
pub fn set_show_visualizer(core: Cx, value: bool) {
    core.set_show_visualizer(value);
}

#[tauri::command]
pub fn set_visualizer_active(core: Cx, active: bool) {
    core.set_visualizer_active(active);
}

#[tauri::command]
pub fn apply_reduced_motion_default(core: Cx, reduced: bool) {
    core.apply_reduced_motion_default(reduced);
}

#[tauri::command]
pub async fn get_station_history(
    core: Cx<'_>,
    station_id: String,
) -> Result<Vec<HistoryEntry>, String> {
    core.station_history(&station_id).await
}

#[tauri::command]
pub fn list_liked(core: Cx) -> Vec<LikedTrack> {
    core.list_liked()
}

#[tauri::command]
pub fn toggle_like(core: Cx, station_id: String, raw: String) -> Result<bool, String> {
    core.toggle_like(&station_id, &raw)
}

#[tauri::command]
pub fn remove_liked(core: Cx, station_id: String, raw: String) {
    core.remove_liked(&station_id, &raw);
}

#[tauri::command]
pub fn restore_liked(core: Cx, track: LikedTrack) {
    core.restore_liked(track);
}
