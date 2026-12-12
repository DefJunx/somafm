//! Plain-JSON `Persist` backend plus app directory resolution.
//! Writes the same flat JSON object `tauri-plugin-store` wrote, so existing files load unchanged.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde_json::{Map, Value};

use crate::liked::{LikedFile, Persist as LikedPersist};
use crate::settings::{Persist as SettingsPersist, Settings};

/// Where each file lives: the OS dir joined with the app identifier, as Tauri resolves
/// `app_config_dir`, `app_data_dir` and `app_cache_dir` (same `dirs` functions).
pub struct Dirs {
    pub config: PathBuf,
    pub data: PathBuf,
    pub cache: PathBuf,
}

impl Dirs {
    pub fn resolve(identifier: &str) -> Option<Dirs> {
        Some(Dirs {
            config: dirs::config_dir()?.join(identifier),
            data: dirs::data_dir()?.join(identifier),
            cache: dirs::cache_dir()?.join(identifier),
        })
    }
}

/// One flat JSON object on disk. Only the keys being saved are replaced, so unknown
/// keys (e.g. from a newer version) stay in the file.
pub struct JsonFile {
    path: PathBuf,
    /// Serialises read-modify-write cycles (volume debounce runs on another thread).
    lock: Mutex<()>,
}

impl JsonFile {
    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            lock: Mutex::new(()),
        }
    }

    fn update(&self, entries: impl IntoIterator<Item = (&'static str, Value)>) {
        let _guard = self.lock.lock().unwrap();
        // An unreadable or unparsable file starts empty: loading already moved it to `.bak`.
        let mut map = match std::fs::read_to_string(&self.path)
            .ok()
            .and_then(|c| serde_json::from_str(&c).ok())
        {
            Some(Value::Object(m)) => m,
            _ => Map::new(),
        };
        map.extend(entries.into_iter().map(|(k, v)| (k.to_string(), v)));
        if let Err(e) = self.write(&Value::Object(map)) {
            eprintln!("store: saving {} failed: {e}", self.path.display());
        }
    }

    fn write(&self, value: &Value) -> std::io::Result<()> {
        write_atomic(&self.path, &serde_json::to_vec_pretty(value)?)
    }
}

/// Atomic write: temp file in the same dir, then rename over the file. Shared by every
/// file the core writes.
pub(crate) fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, path)
}

impl SettingsPersist for JsonFile {
    fn save(&self, s: &Settings) {
        self.update([
            ("schemaVersion", s.schema_version.into()),
            ("favourites", s.favourites.clone().into()),
            ("volume", (s.volume as f64).into()),
            (
                "lastStationId",
                s.last_station_id.clone().map_or(Value::Null, Value::String),
            ),
            ("favouritesOnly", s.favourites_only.into()),
            ("fadeAudio", s.fade_audio.into()),
            ("showVisualizer", s.show_visualizer.into()),
        ]);
    }
}

impl LikedPersist for JsonFile {
    fn save(&self, f: &LikedFile) {
        self.update([
            ("schemaVersion", f.schema_version.into()),
            (
                "tracks",
                serde_json::to_value(&f.tracks).unwrap_or(Value::Array(Vec::new())),
            ),
        ]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{liked, settings};
    use serde_json::Value;
    use std::path::Path;

    const STORE_SETTINGS: &str = include_str!("../tests/fixtures/store-settings.json");
    const STORE_LIKED: &str = include_str!("../tests/fixtures/store-liked-tracks.json");

    fn read(path: &Path) -> Value {
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
    }

    #[test]
    fn reads_a_file_written_by_the_store_plugin() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(settings::FILE);
        std::fs::write(&path, STORE_SETTINGS).unwrap();
        let l = settings::load_file(&path, settings::MIGRATIONS);
        assert!(!l.needs_save);
        assert_eq!(l.settings.favourites, ["groovesalad", "dronezone"]);
        assert_eq!(l.settings.volume, 0.35);
        assert_eq!(l.settings.last_station_id.as_deref(), Some("dronezone"));
        assert!(l.settings.favourites_only);
        assert!(!l.settings.fade_audio);

        let path = dir.path().join(liked::FILE);
        std::fs::write(&path, STORE_LIKED).unwrap();
        let l = liked::load_file(&path, liked::MIGRATIONS);
        assert_eq!(l.file.tracks.len(), 1);
        assert_eq!(l.file.tracks[0].station_id, "groovesalad");
        assert_eq!(l.file.tracks[0].liked_at, 1_700_000_000_000);
    }

    #[test]
    fn save_updates_known_keys_and_keeps_unknown_ones() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(settings::FILE);
        std::fs::write(&path, STORE_SETTINGS).unwrap();
        let mut s = settings::load_file(&path, settings::MIGRATIONS).settings;
        s.favourites.push("lush".into());
        s.last_station_id = None;
        SettingsPersist::save(&JsonFile::new(path.clone()), &s);
        let v = read(&path);
        assert_eq!(
            v["favourites"],
            serde_json::json!(["groovesalad", "dronezone", "lush"])
        );
        assert_eq!(v["lastStationId"], Value::Null);
        assert_eq!(v["schemaVersion"], 2);
        assert_eq!(v["futureKey"]["nested"], serde_json::json!([1, 2]));
        assert!(!dir.path().join("settings.json.tmp").exists());

        let path = dir.path().join(liked::FILE);
        std::fs::write(&path, STORE_LIKED).unwrap();
        let mut f = liked::load_file(&path, liked::MIGRATIONS).file;
        f.tracks.clear();
        LikedPersist::save(&JsonFile::new(path.clone()), &f);
        let v = read(&path);
        assert_eq!(v["tracks"], serde_json::json!([]));
        assert_eq!(v["futureKey"], "kept");
    }

    #[test]
    fn corrupt_file_is_moved_to_bak_then_replaced_by_a_valid_one() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sub").join(settings::FILE);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "{not json").unwrap();
        let l = settings::load_file(&path, settings::MIGRATIONS);
        assert!(l.needs_save);
        SettingsPersist::save(&JsonFile::new(path.clone()), &l.settings);
        assert_eq!(read(&path)["schemaVersion"], 2);
        let bak = path.with_file_name("settings.json.bak");
        assert_eq!(std::fs::read_to_string(bak).unwrap(), "{not json");
    }

    #[test]
    fn save_creates_missing_parent_dirs() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a").join("b").join(liked::FILE);
        LikedPersist::save(&JsonFile::new(path.clone()), &LikedFile::default());
        assert_eq!(read(&path)["tracks"], serde_json::json!([]));
    }

    #[test]
    fn dirs_are_the_os_dirs_joined_with_the_identifier() {
        let d = Dirs::resolve("dev.defjunx.somafm").unwrap();
        assert_eq!(
            d.config,
            dirs::config_dir().unwrap().join("dev.defjunx.somafm")
        );
        assert_eq!(d.data, dirs::data_dir().unwrap().join("dev.defjunx.somafm"));
        assert_eq!(
            d.cache,
            dirs::cache_dir().unwrap().join("dev.defjunx.somafm")
        );
    }
}
