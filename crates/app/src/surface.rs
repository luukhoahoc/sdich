//! Small windows above all others that never take the keyboard: the popup, the icons and their names.

use gpui_kit::*;
use sdich_platform::Monitor;
use sdich_platform::placement::{Placement, Side};

#[cfg(windows)]
use floating::{fit, kind, origin, settle};
#[cfg(target_os = "linux")]
use layer::{fit, kind, origin, settle};

/// What a surface is called, and where it goes.
#[derive(Clone)]
pub struct Surface {
    /// Its name in the compositor, or its title on Windows.
    pub name: &'static str,
    pub placement: Placement,
    pub monitor: Monitor,
}

impl Surface {
    pub fn open<V: Render>(
        &self,
        size: Size<Pixels>,
        cx: &mut App,
        build: impl FnOnce(&mut Window, &mut App) -> Entity<V> + 'static,
    ) -> Task<Result<WindowHandle<V>>> {
        let options = WindowOptions {
            titlebar: None,
            focus: false,
            display_id: self.display(cx),
            window_background: WindowBackgroundAppearance::Transparent,
            window_bounds: Some(WindowBounds::Windowed(Bounds {
                origin: origin(self, size),
                size,
            })),
            kind: kind(self),
            ..WindowOptions::default()
        };
        let surface = self.clone();
        cx.open_window(options, move |window, cx| {
            settle(&surface, size, window, cx);
            build(window, cx)
        })
    }

    /// Changes the size. The edge at the pointer stays where it is.
    pub fn resize(&self, size: Size<Pixels>, window: &mut Window, cx: &App) {
        fit(self, size, window, cx);
    }

    fn display(&self, cx: &App) -> Option<DisplayId> {
        let origin = point(px(self.monitor.x), px(self.monitor.y));
        cx.displays()
            .into_iter()
            // On Windows the monitor is only the part that the taskbar leaves free.
            .find(|display| {
                display.visible_bounds().origin == origin || display.bounds().origin == origin
            })
            .map(|display| display.id())
    }
}

#[cfg(target_os = "linux")]
mod layer {
    use gpui_kit::layer_shell::{Anchor, KeyboardInteractivity, Layer, LayerShellOptions};

    use super::*;

    pub fn kind(surface: &Surface) -> WindowKind {
        let placement = surface.placement;
        let (edge, top, bottom) = match placement.side {
            Side::Below => (Anchor::TOP, placement.margin, 0.0),
            Side::Above => (Anchor::BOTTOM, 0.0, placement.margin),
        };
        WindowKind::LayerShell(LayerShellOptions {
            namespace: surface.name.to_string(),
            layer: Layer::Overlay,
            anchor: edge | Anchor::LEFT,
            // Ignore the space the bar reserves, or every margin would be off by its height.
            exclusive_zone: Some(px(-1.0)),
            exclusive_edge: None,
            margin: Some((px(top), px(0.0), px(bottom), px(placement.left))),
            keyboard_interactivity: KeyboardInteractivity::None,
        })
    }

    /// The margins place a layer surface.
    pub fn origin(_: &Surface, _: Size<Pixels>) -> Point<Pixels> {
        Point::default()
    }

    pub fn settle(_: &Surface, _: Size<Pixels>, _: &mut Window, _: &App) {}

    pub fn fit(_: &Surface, size: Size<Pixels>, window: &mut Window, _: &App) {
        window.resize(size);
    }
}

/// Gives the frame around a normal window the colours of sdich.
#[cfg(windows)]
pub fn paint_frame(window: &Window, dark: bool) {
    if let Some(handle) = floating::handle(window) {
        let _ = sdich_platform::windows::paint_frame(handle, dark);
    }
}

#[cfg(windows)]
mod floating {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use sdich_platform::windows::{keep_inactive, move_window};

    use super::*;

    pub fn kind(_: &Surface) -> WindowKind {
        WindowKind::PopUp
    }

    pub fn origin(surface: &Surface, size: Size<Pixels>) -> Point<Pixels> {
        let Surface {
            placement, monitor, ..
        } = surface;
        let top = match placement.side {
            Side::Below => placement.margin,
            Side::Above => monitor.height - placement.margin - f32::from(size.height),
        };
        point(px(monitor.x + placement.left), px(monitor.y + top))
    }

    pub fn handle(window: &Window) -> Option<isize> {
        // `Window` has a method of the same name that returns another handle.
        match HasWindowHandle::window_handle(window).ok()?.as_raw() {
            RawWindowHandle::Win32(raw) => Some(raw.hwnd.get()),
            _ => None,
        }
    }

    pub fn settle(surface: &Surface, size: Size<Pixels>, window: &mut Window, cx: &App) {
        window.set_window_title(surface.name);
        if let Some(handle) = handle(window) {
            // Without it a click takes the focus from the app. Replacing then refuses to paste.
            let _ = keep_inactive(handle);
        }
        fit(surface, size, window, cx);
    }

    /// GPUI's own resize would activate the window.
    pub fn fit(surface: &Surface, size: Size<Pixels>, window: &mut Window, cx: &App) {
        let scale = window.scale_factor();
        let physical = |length: Pixels| (f32::from(length) * scale).round() as i32;
        let origin = origin(surface, size);
        let Some(handle) = handle(window) else {
            return;
        };
        let (x, y) = (physical(origin.x), physical(origin.y));
        let (width, height) = (physical(size.width), physical(size.height));
        // Windows reports the new size at once. GPUI misses that while it updates a window, and
        // would go on drawing in the old size.
        cx.spawn(async move |_| {
            let _ = move_window(handle, x, y, width, height);
        })
        .detach();
    }
}
