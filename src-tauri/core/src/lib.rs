//! UI-agnostic core: player, feed, settings, Liked tracks, Station history and media
//! controls. A UI (Tauri today) calls the `Core` methods and forwards `Event`s.

pub mod feed;
pub mod history;
pub mod liked;
pub mod media_controls;
pub mod player;
pub mod settings;
pub mod store;
#[cfg(any(test, feature = "test-support"))]
pub mod test_support;
pub mod window_state;

use std::sync::{Arc, Mutex};

use tokio::runtime::Handle;
use tokio::sync::watch;

use feed::{Feed, Schedule, StationsSnapshot};
use history::{HistoryClient, HistoryEntry};
use liked::{LikedService, LikedTrack};
use player::spectrum::BANDS;
use player::{Player, PlayerState, SinkFactory};
use settings::{SettingsService, SettingsView};
use store::{Dirs, JsonFile};

/// The pushed streams a UI subscribes to (one callback passed to `Core::new`).
#[derive(Clone, Debug)]
pub enum Event {
    PlayerState(PlayerState),
    /// Visualizer bands (0..1, lowest frequency first), about 30 per second while gated on.
    Spectrum([f32; BANDS]),
    SettingsChanged(SettingsView),
    LikedChanged(Vec<LikedTrack>),
    StationsUpdated(StationsSnapshot),
}

type Emit = Arc<dyn Fn(Event) + Send + Sync>;

/// Where the feed and history come from: SomaFM in production, a local stub in tests.
pub struct Endpoints {
    pub feed_url: String,
    /// `<songs_base>/<station id>.json`
    pub songs_base: String,
}

impl Default for Endpoints {
    fn default() -> Self {
        Self {
            feed_url: feed::FEED_URL.into(),
            songs_base: history::SONGS_BASE_URL.into(),
        }
    }
}

pub struct Core {
    feed: Arc<Feed>,
    player: Player,
    settings: SettingsService,
    history: HistoryClient,
    liked: LikedService,
    visible: watch::Sender<bool>,
    emit: Emit,
    rt: Handle,
    media: Mutex<Option<media_controls::Shell>>,
}

impl Core {
    /// Loads settings and Liked tracks from `dirs`, starts the feed refresh loop on `rt`.
    /// `on_event` may be called from any thread, sometimes while the player holds its
    /// lock: it must not call back into `Core` inline.
    pub fn new(
        dirs: &Dirs,
        rt: Handle,
        sink: SinkFactory,
        window_visible: bool,
        on_event: impl Fn(Event) + Send + Sync + 'static,
    ) -> Arc<Core> {
        Self::with_endpoints(
            dirs,
            rt,
            sink,
            window_visible,
            Endpoints::default(),
            on_event,
        )
    }

    /// `new` with the feed and history endpoints injected (tests point them at a local stub).
    pub fn with_endpoints(
        dirs: &Dirs,
        rt: Handle,
        sink: SinkFactory,
        window_visible: bool,
        endpoints: Endpoints,
        on_event: impl Fn(Event) + Send + Sync + 'static,
    ) -> Arc<Core> {
        let Endpoints {
            feed_url,
            songs_base,
        } = endpoints;
        Arc::new_cyclic(|weak: &std::sync::Weak<Core>| {
            let on_event = Arc::new(on_event);
            let w = weak.clone();
            let emit: Emit = Arc::new(move |ev| {
                let sync = matches!(ev, Event::PlayerState(_) | Event::StationsUpdated(_));
                on_event(ev);
                if sync && let Some(core) = w.upgrade() {
                    core.sync_media();
                }
            });

            let feed = Arc::new(Feed::new(feed_url, &dirs.cache));
            let e = emit.clone();
            let player = Player::new(feed.clone(), &dirs.cache, rt.clone(), sink, move |s| {
                e(Event::PlayerState(s))
            });
            let e = emit.clone();
            player.set_spectrum_emit(move |bands| e(Event::Spectrum(*bands)));

            let path = dirs.config.join(settings::FILE);
            let loaded = settings::load_file(&path, settings::MIGRATIONS);
            let persist = JsonFile::new(path);
            if loaded.needs_save {
                settings::Persist::save(&persist, &loaded.settings);
            }
            let s = loaded.settings;
            // A last Station that left the feed is treated as null (not rewritten).
            // Without a feed yet (fresh install) the id cannot be checked, so keep it.
            let last = s
                .last_station_id
                .clone()
                .filter(|id| !feed.snapshot().loaded || feed.station(id).is_some());
            player.restore(last, s.volume);
            player.set_fade_audio(s.fade_audio);
            player.set_show_visualizer(s.show_visualizer);
            let e = emit.clone();
            let settings = SettingsService::new(
                s,
                persist,
                rt.clone(),
                settings::VOLUME_DEBOUNCE,
                move |v| e(Event::SettingsChanged(v)),
            );
            if loaded.first_run {
                settings.arm_first_run();
            }

            // Liked tracks: their own file in the data dir, recovered independently of settings.json.
            let path = dirs.data.join(liked::FILE);
            let loaded = liked::load_file(&path, liked::MIGRATIONS);
            let persist = JsonFile::new(path);
            if loaded.needs_save {
                liked::Persist::save(&persist, &loaded.file);
            }
            let e = emit.clone();
            let liked = LikedService::new(loaded.file, persist, move |t| e(Event::LikedChanged(t)));

            // The refresh loop and the Visualizer run only while the window is visible.
            let (visible, visible_rx) = watch::channel(window_visible);
            player.set_window_visible(window_visible);
            let mut viz_rx = visible_rx.clone();
            let p = player.clone();
            rt.spawn(async move {
                while viz_rx.changed().await.is_ok() {
                    p.set_window_visible(*viz_rx.borrow_and_update());
                }
            });
            let e = emit.clone();
            rt.spawn(feed::run_refresh_loop(
                feed.clone(),
                visible_rx,
                Schedule::DEFAULT,
                move |snap| e(Event::StationsUpdated(snap)),
            ));

            Core {
                feed,
                player,
                settings,
                history: HistoryClient::new(songs_base),
                liked,
                visible,
                emit,
                rt,
                media: Mutex::new(None),
            }
        })
    }

    /// OS media keys and now-playing overlay. `hwnd` is the Windows window handle (None elsewhere).
    /// Calling it again replaces the previous controls (Windows needs the new window's handle).
    pub fn start_media_controls(self: &Arc<Self>, hwnd: Option<*mut std::ffi::c_void>) {
        media_controls::init(self, hwnd);
    }

    /// Pushes the current state to the OS controls, off the caller's thread.
    fn sync_media(self: &Arc<Self>) {
        if self.media.lock().is_ok_and(|m| m.is_some()) {
            let core = self.clone();
            self.rt.spawn_blocking(move || media_controls::sync(&core));
        }
    }

    pub fn stations(&self) -> StationsSnapshot {
        self.feed.snapshot()
    }

    /// Forces a fetch now. A failed fetch is not an error: the current snapshot
    /// (possibly `loaded: false`) is returned.
    pub async fn refresh_stations(&self) -> StationsSnapshot {
        if let Ok(true) = self.feed.refresh().await {
            (self.emit)(Event::StationsUpdated(self.feed.snapshot()));
        }
        self.feed.snapshot()
    }

    pub fn player_state(&self) -> PlayerState {
        self.player.state()
    }

    /// Loads the Station, then persists `lastStationId`. Err only for an unknown
    /// station id; playback failures surface as `Status::Error`.
    pub fn play(&self, station_id: &str) -> Result<(), String> {
        self.player.play(station_id)?;
        self.settings.set_last_station(station_id);
        Ok(())
    }

    pub fn stop(&self) {
        self.player.stop();
    }

    pub fn set_volume(&self, volume: f32) {
        self.player.set_volume(volume);
        self.settings.set_volume(volume); // debounced write
    }

    pub fn settings(&self) -> SettingsView {
        self.settings.view()
    }

    /// Err only for an unknown station id; a Favourite that left the feed can still be removed.
    pub fn toggle_favourite(&self, station_id: &str) -> Result<(), String> {
        let is_favourite = self
            .settings
            .view()
            .favourites
            .iter()
            .any(|f| f == station_id);
        if !is_favourite && self.feed.station(station_id).is_none() {
            return Err(format!("unknown station `{station_id}`"));
        }
        self.settings.toggle_favourite(station_id);
        Ok(())
    }

    pub fn set_favourites_only(&self, value: bool) {
        self.settings.set_favourites_only(value);
    }

    pub fn set_fade_audio(&self, value: bool) {
        self.player.set_fade_audio(value);
        self.settings.set_fade_audio(value);
    }

    pub fn set_show_visualizer(&self, value: bool) {
        self.player.set_show_visualizer(value);
        self.settings.set_show_visualizer(value);
    }

    /// The Player screen is (not) showing the Visualizer; `Spectrum` events flow only while it is.
    pub fn set_visualizer_active(&self, active: bool) {
        self.player.set_visualizer_active(active);
    }

    /// Whether the settings file is new, so the OS reduced-motion preference still matters:
    /// ask the OS only when this holds.
    pub fn first_run_armed(&self) -> bool {
        self.settings.first_run_armed()
    }

    /// Called once at startup with the OS reduced-motion preference; only a
    /// first-run settings file is affected.
    pub fn apply_reduced_motion_default(&self, reduced: bool) {
        self.settings.apply_reduced_motion_default(reduced);
    }

    /// The main window is shown (not hidden or minimised): gates the refresh loop and the Visualizer.
    pub fn set_window_visible(&self, visible: bool) {
        self.visible.send_replace(visible);
    }

    /// Fetches the Station's recent tracks once. Any failure is an `Err` string;
    /// nothing is retried or cached.
    pub async fn station_history(&self, station_id: &str) -> Result<Vec<HistoryEntry>, String> {
        self.history.fetch(station_id).await
    }

    pub fn list_liked(&self) -> Vec<LikedTrack> {
        self.liked.list()
    }

    /// Returns whether the track is liked afterwards; Err for an unknown station id
    /// (unliking is always allowed).
    pub fn toggle_like(&self, station_id: &str, raw: &str) -> Result<bool, String> {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_millis() as u64);
        self.liked
            .toggle(station_id, raw, now, |id| self.feed.station(id).is_some())
    }

    pub fn remove_liked(&self, station_id: &str, raw: &str) {
        self.liked.remove(station_id, raw);
    }

    /// Undo of `remove_liked`: puts the track back with its original `likedAt`.
    pub fn restore_liked(&self, track: LikedTrack) {
        self.liked.restore(track);
    }

    /// Quit path: fades out and waits (capped), then writes a pending volume change.
    pub fn shutdown(&self) {
        self.player.shutdown();
        self.settings.flush();
    }
}
