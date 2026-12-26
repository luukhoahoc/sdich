//! The Omarchy palette as GPUI colours, and the mark of the app.

use std::sync::{Arc, LazyLock};

use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::{App, Hsla, Image, ImageFormat, Img, Rgba, Styled as _, img, px};
use sdich_core::theme::Palette;

static MARK: LazyLock<Arc<Image>> = LazyLock::new(|| {
    let svg = include_bytes!("../../../assets/sdich-small.svg").to_vec();
    Arc::new(Image::from_bytes(ImageFormat::Svg, svg))
});

/// The app mark, drawn for small sizes.
pub fn mark(size: f32) -> Img {
    img(MARK.clone()).size(px(size)).flex_none()
}

pub fn colour(hex: &str) -> Hsla {
    Rgba::try_from(hex).unwrap_or_default().into()
}

/// Black or white, whichever is easier to read on `background`.
fn readable_on(background: &str) -> Hsla {
    let Rgba { r, g, b, .. } = Rgba::try_from(background).unwrap_or_default();
    let is_light = 0.299 * r + 0.587 * g + 0.114 * b > 0.55;
    colour(if is_light { "#141418" } else { "#ffffff" })
}

/// Paints every component with the palette.
pub fn apply(palette: &Palette, cx: &mut App) {
    let mode = if palette.mode == "light" {
        ThemeMode::Light
    } else {
        ThemeMode::Dark
    };
    Theme::change(mode, None, cx);
    let background = colour(&palette.background);
    let raised = colour(&palette.lighter_background);
    let foreground = colour(&palette.foreground);
    // The theme's own dim colour is too faint for small text on some themes.
    let dim = foreground.opacity(0.72);
    let accent = colour(&palette.accent);
    let on_accent = readable_on(&palette.accent);
    let border = colour(&palette.muted).opacity(0.7);
    let hover = colour(&palette.selection);
    Theme::update(cx, |theme| {
        theme.background = background;
        theme.foreground = foreground;
        theme.popover = background;
        theme.popover_foreground = foreground;
        theme.muted = raised;
        theme.muted_foreground = dim;
        theme.border = border;
        theme.input = border;
        theme.primary = accent;
        theme.primary_hover = accent.opacity(0.88);
        theme.primary_active = accent.opacity(0.76);
        theme.primary_foreground = on_accent;
        theme.button_primary = accent;
        theme.button_primary_hover = accent.opacity(0.88);
        theme.button_primary_active = accent.opacity(0.76);
        theme.button_primary_foreground = on_accent;
        theme.secondary = raised;
        theme.secondary_hover = hover;
        theme.secondary_active = hover;
        theme.secondary_foreground = foreground;
        theme.button = raised;
        theme.button_hover = hover;
        theme.button_active = hover;
        theme.button_foreground = foreground;
        theme.accent = hover;
        theme.accent_foreground = foreground;
        theme.selection = accent.opacity(0.35);
        theme.caret = foreground;
        theme.ring = accent;
        theme.link = accent;
        theme.link_hover = accent;
        theme.link_active = accent;
        theme.danger = colour(&palette.red);
        theme.warning = colour(&palette.yellow);
        theme.success = colour(&palette.green);
        theme.skeleton = raised;
        theme.tab_bar = background;
        theme.tab_foreground = dim;
        theme.tab_active_foreground = foreground;
        theme.scrollbar_thumb = border;
    });
}
