use gpui_kit::{AssetSource, SharedString};
use std::borrow::Cow;

gpui_kit::assets::icon_assets!(
    WorkbenchIcons,
    [
        Package,
        Wrench,
        FlaskConical,
        Plus,
        FileText,
        House,
        CircleCheck,
        CircleAlert,
        TriangleAlert,
        ListChecks,
        Radio,
        Server,
        Files,
        RefreshCw,
        Ellipsis,
        FolderPlus,
        ArrowUpRight,
        BookOpen,
        ChevronLeft,
        Layers,
        Search,
        Settings,
        X
    ]
);

pub(crate) struct Assets;
pub(crate) const LOGO: &str = "brand/rproj.png";

impl AssetSource for Assets {
    fn load(&self, path: &str) -> anyhow::Result<Option<Cow<'static, [u8]>>> {
        if path == LOGO {
            return Ok(Some(Cow::Borrowed(include_bytes!("../assets/rproj.png"))));
        }
        match WorkbenchIcons.load(path)? {
            Some(icon) => Ok(Some(icon)),
            None => gpui_kit::assets::Assets.load(path),
        }
    }

    fn list(&self, path: &str) -> anyhow::Result<Vec<SharedString>> {
        let mut paths = gpui_kit::assets::Assets.list(path)?;
        paths.extend(WorkbenchIcons.list(path)?);
        if LOGO.starts_with(path) {
            paths.push(LOGO.into());
        }
        paths.sort();
        paths.dedup();
        Ok(paths)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::assets::IconName;

    #[test]
    fn navigation_and_existing_control_icons_are_bundled() {
        for icon in [
            IconName::LayoutDashboard,
            IconName::Package,
            IconName::Wrench,
            IconName::FlaskConical,
            IconName::FolderOpen,
            IconName::ChevronDown,
            IconName::ChevronUp,
            IconName::FileText,
            IconName::House,
            IconName::CircleCheck,
            IconName::CircleAlert,
            IconName::TriangleAlert,
            IconName::ListChecks,
            IconName::Radio,
            IconName::Server,
            IconName::Files,
            IconName::RefreshCw,
            IconName::Ellipsis,
            IconName::FolderPlus,
            IconName::ArrowUpRight,
            IconName::BookOpen,
            IconName::ChevronLeft,
            IconName::Layers,
            IconName::Search,
            IconName::Settings,
            IconName::X,
            IconName::Copy,
            IconName::ChevronRight,
        ] {
            assert!(!Assets.load(&icon.path()).unwrap().unwrap().is_empty());
        }
    }
}
