//! Asset source: kit defaults + a handful of extra Lucide icons RustyDocker needs.

use std::borrow::Cow;

use gpui::{AssetSource, Result, SharedString};

gpui_kit::assets::icon_assets!(
    pub ExtraIcons,
    [
        Container,
        Boxes,
        Layers,
        FolderTree,
        Terminal,
        ScrollText,
        ChartLine,
        CodeXml,
        Trash,
        RotateCcw,
        CircleQuestionMark
    ]
);

/// Application asset source: extra icons first, then the kit's default bundle.
pub struct AppAssets;

const APP_LOGO_SVG: &[u8] = include_bytes!("../../../assets/rustydocker-appicon.svg");
const APP_LOGO_PNG: &[u8] = include_bytes!("../../../assets/rustydocker.png");

impl AssetSource for AppAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if path == "app-logo.svg" {
            return Ok(Some(std::borrow::Cow::Borrowed(APP_LOGO_SVG)));
        }
        // Rendered as an image, not an SVG icon: `svg_icon` tints every shape
        // with one colour, which would erase the logo's rust cog.
        if path == "app-logo.png" {
            return Ok(Some(std::borrow::Cow::Borrowed(APP_LOGO_PNG)));
        }
        if let Some(bytes) = ExtraIcons.load(path)? {
            return Ok(Some(bytes));
        }
        gpui_kit::assets::Assets.load(path)
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut paths = gpui_kit::assets::Assets.list(path)?;
        paths.extend(ExtraIcons.list(path)?);
        paths.push("app-logo.svg".into());
        paths.push("app-logo.png".into());
        paths.sort();
        paths.dedup();
        Ok(paths)
    }
}
