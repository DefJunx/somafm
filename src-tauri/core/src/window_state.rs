//! Window size and position: its own file next to `settings.json`, outside the settings
//! schema. Pure logic only (load, save, and fitting a saved rectangle to the displays);
//! the shell observes the window and applies the result. Values are logical pixels.
//! Tauri's `.window-state.json` is a different file and is never read.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

use crate::store::write_atomic;

pub const FILE: &str = "window-state.json";
pub const DEFAULT_SIZE: Size = Size {
    width: 800.0,
    height: 600.0,
};
pub const MIN_SIZE: Size = Size {
    width: 480.0,
    height: 520.0,
};
/// A saved window must keep at least this much of itself on a display to count as reachable.
const MIN_VISIBLE: Size = Size {
    width: 120.0,
    height: 48.0,
};
/// Platforms park minimised windows far off-screen (Windows: -32000). Coordinates beyond
/// this are never real positions, so they are neither saved nor loaded.
const MAX_PLAUSIBLE_COORD: f32 = 10_000.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Size {
    pub width: f32,
    pub height: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Rect {
    pub fn origin(&self) -> Point {
        Point {
            x: self.x,
            y: self.y,
        }
    }

    pub fn size(&self) -> Size {
        Size {
            width: self.width,
            height: self.height,
        }
    }

    fn is_sane(&self) -> bool {
        [self.x, self.y, self.width, self.height]
            .iter()
            .all(|v| v.is_finite())
            && self.width > 0.0
            && self.height > 0.0
            && self.x.abs() < MAX_PLAUSIBLE_COORD
            && self.y.abs() < MAX_PLAUSIBLE_COORD
    }

    /// How much of `self` lies inside `other`.
    fn overlap(&self, other: &Rect) -> Size {
        let width = (self.x + self.width).min(other.x + other.width) - self.x.max(other.x);
        let height = (self.y + self.height).min(other.y + other.height) - self.y.max(other.y);
        Size {
            width: width.max(0.0),
            height: height.max(0.0),
        }
    }
}

/// Where and how big to open the window. No `origin` means centred.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    pub size: Size,
    pub origin: Option<Point>,
}

pub fn path(config_dir: &Path) -> PathBuf {
    config_dir.join(FILE)
}

/// The saved rectangle. A missing, unreadable or invalid file is `None` (the default
/// placement); it is left in place and overwritten by the next save.
pub fn load(path: &Path) -> Option<Rect> {
    let rect: Rect = serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()?;
    rect.is_sane().then_some(rect)
}

/// Writes atomically. An insane rectangle (e.g. a minimised window's parking spot) is not
/// saved. Failure is logged, never fatal.
pub fn save(path: &Path, rect: &Rect) {
    if !rect.is_sane() {
        return;
    }
    let bytes = serde_json::to_vec_pretty(rect).expect("a Rect serialises");
    if let Err(e) = write_atomic(path, &bytes) {
        eprintln!("store: saving {} failed: {e}", path.display());
    }
}

/// The latest rectangle not yet on disk. The shell sets it on every move or resize, a
/// debounce timer flushes it, and the close, hide and quit paths flush it synchronously,
/// so a quick quit never loses the last move.
#[derive(Default)]
pub struct Pending(Mutex<Option<Rect>>);

impl Pending {
    pub fn set(&self, rect: Rect) {
        *self.0.lock().unwrap() = Some(rect);
    }

    /// Saves what is pending, if anything. Returns whether it saved.
    pub fn flush(&self, path: &Path) -> bool {
        let Some(rect) = self.0.lock().unwrap().take() else {
            return false;
        };
        save(path, &rect);
        true
    }
}

/// Fits a saved rectangle to the displays. No saved rectangle: the default size, centred.
/// Too small: raised to the minimum. Bigger than every display: shrunk to the biggest.
/// Not reachable on any display (a monitor was unplugged): same size, centred.
pub fn place(saved: Option<Rect>, displays: &[Rect]) -> Placement {
    let Some(r) = saved.filter(Rect::is_sane) else {
        return Placement {
            size: DEFAULT_SIZE,
            origin: None,
        };
    };
    let mut size = r.size();
    if let Some(max) = displays.iter().map(|d| d.width).reduce(f32::max) {
        size.width = size.width.min(max);
    }
    if let Some(max) = displays.iter().map(|d| d.height).reduce(f32::max) {
        size.height = size.height.min(max);
    }
    let size = Size {
        width: size.width.max(MIN_SIZE.width),
        height: size.height.max(MIN_SIZE.height),
    };
    let fitted = Rect {
        width: size.width,
        height: size.height,
        ..r
    };
    let reachable = displays.iter().any(|d| {
        let visible = fitted.overlap(d);
        visible.width >= MIN_VISIBLE.width && visible.height >= MIN_VISIBLE.height
    });
    Placement {
        size,
        origin: reachable.then(|| r.origin()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DISPLAY: Rect = Rect {
        x: 0.0,
        y: 0.0,
        width: 1920.0,
        height: 1080.0,
    };

    fn size(width: f32, height: f32) -> Size {
        Size { width, height }
    }

    fn rect(x: f32, y: f32, width: f32, height: f32) -> Rect {
        Rect {
            x,
            y,
            width,
            height,
        }
    }

    #[test]
    fn no_saved_state_opens_the_default_size_centred() {
        let p = place(None, &[DISPLAY]);
        assert_eq!(p.size, size(800.0, 600.0));
        assert_eq!(p.origin, None);
    }

    #[test]
    fn a_missing_or_broken_file_is_no_saved_state() {
        let dir = tempfile::tempdir().unwrap();
        let file = path(dir.path());
        assert_eq!(load(&file), None);
        for junk in [
            "",
            "nope",
            "[]",
            r#"{"x":1}"#,
            r#"{"x":"a","y":0,"width":9,"height":9}"#,
        ] {
            std::fs::write(&file, junk).unwrap();
            assert_eq!(load(&file), None, "{junk}");
        }
    }

    #[test]
    fn a_saved_rectangle_round_trips() {
        let dir = tempfile::tempdir().unwrap();
        let file = path(&dir.path().join("config"));
        let r = rect(100.0, 50.5, 900.0, 700.0);
        save(&file, &r);
        assert_eq!(load(&file), Some(r));
        let r2 = rect(-20.0, 10.0, 640.0, 600.0);
        save(&file, &r2);
        assert_eq!(load(&file), Some(r2));
    }

    #[test]
    fn a_parked_or_degenerate_rectangle_is_not_saved_or_loaded() {
        let dir = tempfile::tempdir().unwrap();
        let file = path(dir.path());
        save(&file, &rect(-32000.0, -32000.0, 800.0, 600.0));
        save(&file, &rect(0.0, 0.0, 0.0, 600.0));
        save(&file, &rect(f32::NAN, 0.0, 800.0, 600.0));
        assert!(!file.exists());
        std::fs::write(&file, r#"{"x":-32000,"y":-32000,"width":800,"height":600}"#).unwrap();
        assert_eq!(load(&file), None);
    }

    #[test]
    fn pending_flushes_the_latest_rectangle_once() {
        let dir = tempfile::tempdir().unwrap();
        let file = path(dir.path());
        let pending = Pending::default();
        assert!(!pending.flush(&file), "nothing pending");
        pending.set(rect(1.0, 2.0, 900.0, 700.0));
        pending.set(rect(5.0, 6.0, 910.0, 710.0));
        assert!(pending.flush(&file));
        assert_eq!(load(&file), Some(rect(5.0, 6.0, 910.0, 710.0)));
        assert!(!pending.flush(&file), "already flushed");
    }

    #[test]
    fn a_reachable_rectangle_is_kept() {
        let p = place(Some(rect(100.0, 80.0, 900.0, 700.0)), &[DISPLAY]);
        assert_eq!(p.size, size(900.0, 700.0));
        assert_eq!(p.origin, Some(Point { x: 100.0, y: 80.0 }));
    }

    #[test]
    fn a_rectangle_on_a_second_display_is_kept() {
        let second = rect(1920.0, 0.0, 1280.0, 1024.0);
        let p = place(Some(rect(2000.0, 100.0, 800.0, 600.0)), &[DISPLAY, second]);
        assert_eq!(
            p.origin,
            Some(Point {
                x: 2000.0,
                y: 100.0
            })
        );
    }

    #[test]
    fn an_off_screen_rectangle_keeps_its_size_and_is_centred() {
        // The second display was unplugged.
        let p = place(Some(rect(2000.0, 100.0, 900.0, 700.0)), &[DISPLAY]);
        assert_eq!(p.size, size(900.0, 700.0));
        assert_eq!(p.origin, None);
        // Only a sliver is visible.
        let p = place(Some(rect(-850.0, 100.0, 900.0, 700.0)), &[DISPLAY]);
        assert_eq!(p.origin, None);
    }

    #[test]
    fn a_partly_off_screen_rectangle_is_kept_while_enough_shows() {
        let p = place(Some(rect(-300.0, -10.0, 900.0, 700.0)), &[DISPLAY]);
        assert_eq!(
            p.origin,
            Some(Point {
                x: -300.0,
                y: -10.0
            })
        );
    }

    #[test]
    fn too_small_is_raised_to_the_minimum() {
        let p = place(Some(rect(10.0, 10.0, 100.0, 100.0)), &[DISPLAY]);
        assert_eq!(p.size, size(480.0, 520.0));
        assert_eq!(p.origin, Some(Point { x: 10.0, y: 10.0 }));
    }

    #[test]
    fn bigger_than_every_display_is_shrunk() {
        let p = place(Some(rect(0.0, 0.0, 5000.0, 4000.0)), &[DISPLAY]);
        assert_eq!(p.size, size(1920.0, 1080.0));
    }

    #[test]
    fn without_displays_the_size_is_kept_and_the_window_is_centred() {
        let p = place(Some(rect(10.0, 10.0, 900.0, 700.0)), &[]);
        assert_eq!(p.size, size(900.0, 700.0));
        assert_eq!(p.origin, None);
    }
}
