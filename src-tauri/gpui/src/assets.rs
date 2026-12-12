//! Icons embedded in the binary, served to `svg()` by path.

use std::borrow::Cow;

use gpui::{AssetSource, Result, SharedString};

pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        Ok(match path {
            "icons/volume.svg" => Some(Cow::Borrowed(include_bytes!("../assets/icons/volume.svg"))),
            "icons/mute.svg" => Some(Cow::Borrowed(include_bytes!("../assets/icons/mute.svg"))),
            "icons/play.svg" => Some(Cow::Borrowed(include_bytes!("../assets/icons/play.svg"))),
            "icons/star.svg" => Some(Cow::Borrowed(include_bytes!("../assets/icons/star.svg"))),
            "icons/star-filled.svg" => Some(Cow::Borrowed(include_bytes!(
                "../assets/icons/star-filled.svg"
            ))),
            "icons/warning.svg" => {
                Some(Cow::Borrowed(include_bytes!("../assets/icons/warning.svg")))
            }
            _ => None,
        })
    }

    fn list(&self, _path: &str) -> Result<Vec<SharedString>> {
        Ok(Vec::new())
    }
}
