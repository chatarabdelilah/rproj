use gpui_kit::component::{Theme, ThemeConfig};
use gpui_kit::{App, Pixels, SharedString, Window, px};
use std::rc::Rc;

pub(super) const PANEL_PADDING: Pixels = px(20.);

pub(super) fn stacked(window: &Window) -> bool {
    window.viewport_size().width - sidebar_width(window) < px(640.)
}

pub(super) fn compact(window: &Window) -> bool {
    window.viewport_size().width < px(960.)
}

pub(super) fn sidebar_width(window: &Window) -> Pixels {
    px(if compact(window) { 188. } else { 212. })
}

// Register both palettes so System follows appearance changes with the same roles.
pub(super) fn install(cx: &mut App) {
    Theme::update(cx, |theme| {
        theme.light_theme = Rc::new(palette((*theme.light_theme).clone(), false));
        theme.dark_theme = Rc::new(palette((*theme.dark_theme).clone(), true));
    });
}

fn palette(mut config: ThemeConfig, dark: bool) -> ThemeConfig {
    config.name = if dark { "rproj Dark" } else { "rproj Light" }.into();
    config.font_family = Some("Segoe UI".into());
    config.radius = Some(6);
    config.radius_lg = Some(8);
    config.shadow = Some(false);
    let color = |light: &'static str, dark_value: &'static str| -> Option<SharedString> {
        Some(if dark { dark_value } else { light }.into())
    };
    let c = &mut config.colors;
    c.background = color("#ffffff", "#000000");
    c.foreground = color("#111114", "#fafafa");
    c.muted = color("#f4f4f5", "#151518");
    c.muted_foreground = color("#52525b", "#b5b5bf");
    c.border = color("#d4d4d8", "#38383e");
    c.input = color("#71717a", "#81818c");
    c.primary = c.foreground.clone();
    c.primary_foreground = color("#ffffff", "#050507");
    c.primary_hover = color("#27272a", "#e4e4e7");
    c.primary_active = color("#3f3f46", "#d4d4d8");
    c.ring = color("#1d4ed8", "#9ac5ff");
    c.accent = color("#e4e4e7", "#202025");
    c.accent_foreground = c.foreground.clone();
    c.secondary = c.muted.clone();
    c.secondary_foreground = c.foreground.clone();
    c.secondary_hover = c.accent.clone();
    c.secondary_active = color("#d4d4d8", "#303036");
    c.selection = color("#bfdbfe", "#254367");
    c.sidebar = color("#fafafa", "#09090b");
    c.sidebar_foreground = c.foreground.clone();
    c.sidebar_border = color("#e4e4e7", "#232328");
    c.sidebar_accent = c.accent.clone();
    c.sidebar_accent_foreground = c.foreground.clone();
    c.sidebar_primary = c.primary.clone();
    c.sidebar_primary_foreground = c.primary_foreground.clone();
    c.popover = color("#ffffff", "#151518");
    c.popover_foreground = c.foreground.clone();
    c.button = c.muted.clone();
    c.button_foreground = c.foreground.clone();
    c.button_hover = c.secondary_hover.clone();
    c.button_active = c.accent.clone();
    c.button_primary = c.primary.clone();
    c.button_primary_foreground = c.primary_foreground.clone();
    c.button_primary_hover = c.primary_hover.clone();
    c.button_primary_active = c.primary_active.clone();
    c.button_secondary = c.secondary.clone();
    c.button_secondary_foreground = c.secondary_foreground.clone();
    c.button_secondary_hover = c.secondary_hover.clone();
    c.button_secondary_active = c.secondary_active.clone();
    c.list = c.background.clone();
    c.list_hover = c.secondary_hover.clone();
    c.list_active = c.accent.clone();
    c.list_active_border = c.accent.clone();
    c.danger = color("#af1731", "#ff818c");
    c.success = color("#11643e", "#7ce7af");
    c.warning = color("#844500", "#f7bf68");
    config
}

#[cfg(test)]
mod tests {
    use super::*;

    fn luminance(value: &Option<SharedString>) -> f64 {
        let rgb = u32::from_str_radix(value.as_ref().unwrap().trim_start_matches('#'), 16).unwrap();
        [16, 8, 0]
            .into_iter()
            .zip([0.2126, 0.7152, 0.0722])
            .map(|(shift, weight)| {
                let channel = ((rgb >> shift) & 255) as f64 / 255.;
                weight
                    * if channel <= 0.04045 {
                        channel / 12.92
                    } else {
                        ((channel + 0.055) / 1.055).powf(2.4)
                    }
            })
            .sum()
    }

    #[test]
    fn text_and_focus_contrast_meet_accessibility_thresholds() {
        for dark in [false, true] {
            let theme = palette(ThemeConfig::default(), dark);
            let c = theme.colors;
            for surface in [&c.background, &c.sidebar, &c.accent, &c.button_hover] {
                for text in [&c.foreground, &c.muted_foreground] {
                    let a = luminance(surface);
                    let b = luminance(text);
                    assert!((a.max(b) + 0.05) / (a.min(b) + 0.05) >= 4.5);
                }
                let a = luminance(surface);
                let b = luminance(&c.ring);
                assert!((a.max(b) + 0.05) / (a.min(b) + 0.05) >= 3.);
            }
            let a = luminance(&c.primary);
            let b = luminance(&c.primary_foreground);
            assert!((a.max(b) + 0.05) / (a.min(b) + 0.05) >= 4.5);
            for text in [&c.primary, &c.danger, &c.warning, &c.success] {
                let a = luminance(&c.background);
                let b = luminance(text);
                assert!(
                    (a.max(b) + 0.05) / (a.min(b) + 0.05) >= 4.5,
                    "Diff text must remain readable"
                );
            }
        }
    }
}
