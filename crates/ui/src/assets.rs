use std::borrow::Cow;

use gpui::{AssetSource, SharedString};
use rust_embed::RustEmbed;

#[derive(RustEmbed)]
#[folder = "../../assets"]
#[include = "icons/**/*"]
struct CustomAssets;

/// Embedded asset source serving bundled application icons via `rust-embed`.
#[derive(Debug, Clone, Copy, Default)]
pub struct EmbeddedAssets;

impl AssetSource for EmbeddedAssets {
    fn load(&self, path: &str) -> gpui::Result<Option<Cow<'static, [u8]>>> {
        match CustomAssets::get(path) {
            Some(file) => Ok(Some(file.data)),
            // gpui-kit components draw their icons from its bundled set.
            None => gpui::assets::Assets.load(path),
        }
    }

    fn list(&self, path: &str) -> gpui::Result<Vec<SharedString>> {
        let items = CustomAssets::iter()
            .filter(|name| name.starts_with(path))
            .map(|name| SharedString::from(name.into_owned()))
            .collect::<Vec<_>>();
        let mut items = items;
        items.extend(gpui::assets::Assets.list(path)?);
        Ok(items)
    }
}
