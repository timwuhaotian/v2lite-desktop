use std::borrow::Cow;

use gpui::{AssetSource, SharedString};

pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> anyhow::Result<Option<Cow<'static, [u8]>>> {
        let bytes: &[u8] = match path {
            "brand.png" => include_bytes!("../../../resources/brand.png"),
            "tide.png" => include_bytes!("../../../resources/tide.png"),
            "track.png" => include_bytes!("../../../resources/track.png"),
            "lens.png" => include_bytes!("../../../resources/lens.png"),
            "power.svg" => include_bytes!("../../../resources/power.svg"),
            "clipboard.svg" => include_bytes!("../../../resources/clipboard.svg"),
            "check.svg" => include_bytes!("../../../resources/check.svg"),
            _ => return Ok(None),
        };
        Ok(Some(Cow::Borrowed(bytes)))
    }

    fn list(&self, _: &str) -> anyhow::Result<Vec<SharedString>> {
        Ok(Vec::new())
    }
}
