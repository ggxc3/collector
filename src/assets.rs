use gpui_kit::{AssetSource, Result, SharedString, assets::AllAssets};
use std::borrow::Cow;

pub struct Assets;
impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        let bytes: &'static [u8] = match path {
            "dusk.jpg" => include_bytes!("../assets/dusk.jpg"),
            "collector.svg" => include_bytes!("../assets/collector.svg"),
            "100mscript.png" => include_bytes!("../assets/100mscript.png"),
            "xmltocsv.svg" => include_bytes!("../assets/xmltocsv.svg"),
            _ => return AllAssets.load(path),
        };
        Ok(Some(Cow::Borrowed(bytes)))
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        AllAssets.list(path)
    }
}
