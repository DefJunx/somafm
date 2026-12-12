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
            "icons/heart.svg" => Some(Cow::Borrowed(include_bytes!("../assets/icons/heart.svg"))),
            "icons/heart-filled.svg" => Some(Cow::Borrowed(include_bytes!(
                "../assets/icons/heart-filled.svg"
            ))),
            "icons/copy.svg" => Some(Cow::Borrowed(include_bytes!("../assets/icons/copy.svg"))),
            "icons/check.svg" => Some(Cow::Borrowed(include_bytes!("../assets/icons/check.svg"))),
            "icons/close.svg" => Some(Cow::Borrowed(include_bytes!("../assets/icons/close.svg"))),
            "icons/settings.svg" => Some(Cow::Borrowed(include_bytes!(
                "../assets/icons/settings.svg"
            ))),
            _ => None,
        })
    }

    fn list(&self, _path: &str) -> Result<Vec<SharedString>> {
        Ok(Vec::new())
    }
}
