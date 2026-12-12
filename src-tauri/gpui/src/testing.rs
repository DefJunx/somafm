//! A core over a local stub with a three-Station feed, for the Grid and Root tests.

use std::sync::Arc;
use std::thread::sleep;
use std::time::Duration;

use somafm_core::player::SinkFactory;
use somafm_core::player::decode::PcmSink;
use somafm_core::settings::FILE;
use somafm_core::store::Dirs;
use somafm_core::test_support::{Counts, NullSink, Stub, routes};
use somafm_core::{Core, Endpoints};
use tokio::runtime::Runtime;

pub struct Rig {
    pub core: Arc<Core>,
    pub rt: Runtime,
    _stub: Stub,
    _dir: tempfile::TempDir,
}

fn channel(id: &str, genre: &str) -> serde_json::Value {
    serde_json::json!({
        "id": id, "title": id.to_uppercase(), "genre": genre, "listeners": "3",
        "image": format!("http://127.0.0.1:9/{id}.png"),
        "largeimage": format!("http://127.0.0.1:9/{id}-l.png"),
        "xlimage": format!("http://127.0.0.1:9/{id}-xl.png"),
        "playlists": [],
    })
}

/// Stations s1 (ambient), s2 (jazz), s3 (ambient|jazz). With `feed_up` false the feed is a 404.
pub fn rig(settings: &str, feed_up: bool) -> Rig {
    let rt = Runtime::new().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let dirs = Dirs {
        config: dir.path().join("config"),
        data: dir.path().join("data"),
        cache: dir.path().join("cache"),
    };
    std::fs::create_dir_all(&dirs.config).unwrap();
    std::fs::write(dirs.config.join(FILE), settings).unwrap();
    let feed = serde_json::json!({"channels": [
        channel("s1", "ambient"), channel("s2", "jazz"), channel("s3", "ambient|jazz"),
    ]});
    let stub = rt.block_on(Stub::start(|_| {
        if feed_up {
            routes(&[("/channels.json", 200, feed.to_string().as_bytes())])
        } else {
            routes(&[])
        }
    }));
    let sink: SinkFactory =
        Arc::new(|_| Ok(Box::new(NullSink(Counts::default())) as Box<dyn PcmSink>));
    let endpoints = Endpoints {
        feed_url: stub.url("/channels.json"),
        songs_base: stub.url("/songs"),
    };
    let core = Core::with_endpoints(&dirs, rt.handle().clone(), sink, true, endpoints, |_| {});
    let rig = Rig {
        core,
        rt,
        _stub: stub,
        _dir: dir,
    };
    if feed_up {
        for _ in 0..500 {
            if rig.core.stations().loaded {
                return rig;
            }
            sleep(Duration::from_millis(10));
        }
        panic!("the feed never loaded");
    }
    rig
}

/// The aria properties of every node in the window's accessibility tree, redrawn first.
pub fn aria_nodes(vis: &mut gpui::VisualTestContext) -> Vec<serde_json::Value> {
    let tree = vis.update(|w, _| w.debug_a11y_tree_json()).unwrap();
    let tree: serde_json::Value = serde_json::from_str(&tree).unwrap();
    tree["nodes"]
        .as_object()
        .unwrap()
        .values()
        .map(|node| node["aria"].clone())
        .collect()
}

/// The node with this role and name, if any.
pub fn find<'a>(
    nodes: &'a [serde_json::Value],
    role: &str,
    label: &str,
) -> Option<&'a serde_json::Value> {
    nodes
        .iter()
        .find(|aria| aria["role"] == role && aria["label"] == label)
}
