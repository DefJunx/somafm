//! Fakes and fixtures shared by core's tests and the GPUI crate's headless tests
//! (feature `test-support`): a `PcmSink` that counts, a local HTTP stub and the MP3 tone.

use std::collections::HashMap;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

use crate::player::decode::PcmSink;

pub const MP3: &[u8] = include_bytes!("../tests/fixtures/tone.mp3");

#[derive(Default, Clone)]
pub struct Counts {
    pub samples: Arc<Mutex<usize>>,
    pub channels: Arc<Mutex<u16>>,
    pub rate: Arc<Mutex<u32>>,
    pub volume: Arc<Mutex<Option<f32>>>,
    pub peak: Arc<Mutex<f32>>,
}

pub struct NullSink(pub Counts);

impl PcmSink for NullSink {
    fn push(&mut self, s: &[f32], channels: u16, rate: u32, _c: &AtomicBool) {
        *self.0.samples.lock().unwrap() += s.len();
        *self.0.channels.lock().unwrap() = channels;
        *self.0.rate.lock().unwrap() = rate;
        let p = s.iter().fold(0f32, |a, b| a.max(b.abs()));
        let mut peak = self.0.peak.lock().unwrap();
        *peak = peak.max(p);
    }
    fn set_volume(&mut self, v: f32) {
        *self.0.volume.lock().unwrap() = Some(v);
    }
}

pub type Routes = HashMap<String, (u16, Vec<u8>)>;

/// In-process HTTP server: path -> (status, body). Closes after each response.
pub struct Stub {
    base: String,
}

impl Stub {
    /// `build` receives the server's base URL so routes can point back at it.
    pub async fn start(build: impl FnOnce(&str) -> Routes) -> Stub {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let routes = build(&base);
        tokio::spawn(async move {
            loop {
                let Ok((mut sock, _)) = listener.accept().await else {
                    return;
                };
                let routes = routes.clone();
                tokio::spawn(async move {
                    let mut req = Vec::new();
                    let mut b = [0u8; 1024];
                    while !req.windows(4).any(|w| w == b"\r\n\r\n") {
                        match sock.read(&mut b).await {
                            Ok(0) | Err(_) => return,
                            Ok(n) => req.extend_from_slice(&b[..n]),
                        }
                    }
                    let line = String::from_utf8_lossy(&req);
                    let path = line.split_whitespace().nth(1).unwrap_or("/").to_string();
                    let (status, body) = routes.get(&path).cloned().unwrap_or((404, vec![]));
                    let head = format!(
                        "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        body.len()
                    );
                    let _ = sock.write_all(head.as_bytes()).await;
                    let _ = sock.write_all(&body).await;
                    let _ = sock.shutdown().await;
                });
            }
        });
        Stub { base }
    }

    pub fn url(&self, path: &str) -> String {
        format!("{}{path}", self.base)
    }
}

pub fn routes(items: &[(&str, u16, &[u8])]) -> Routes {
    items
        .iter()
        .map(|(p, s, b)| (p.to_string(), (*s, b.to_vec())))
        .collect()
}

pub fn pls(urls: &[String]) -> Vec<u8> {
    urls.iter()
        .enumerate()
        .map(|(i, u)| format!("File{}={u}\n", i + 1))
        .collect::<String>()
        .into_bytes()
}

/// Routes for a feed with one station "s1" whose `.pls` files list the given
/// stream paths, plus the stream bodies themselves.
pub fn station_routes(base: &str, mp3_mirrors: &[&str], streams: &[(&str, u16, &[u8])]) -> Routes {
    let urls: Vec<String> = mp3_mirrors.iter().map(|p| format!("{base}{p}")).collect();
    station_routes_abs(base, &urls, streams)
}

/// Like `station_routes`, with Mirrors given as full URLs (e.g. other servers).
pub fn station_routes_abs(
    base: &str,
    mirror_urls: &[String],
    streams: &[(&str, u16, &[u8])],
) -> Routes {
    let channels = serde_json::json!({"channels": [{
    "id": "s1", "title": "S1", "genre": "ambient", "listeners": "3",
    "playlists": [
        {"url": format!("{base}/mp3.pls"), "format": "mp3", "quality": "highest"},
    ]}]});
    let mut r = routes(streams);
    r.insert(
        "/channels.json".into(),
        (200, channels.to_string().into_bytes()),
    );
    r.insert("/mp3.pls".into(), (200, pls(mirror_urls)));
    r
}
