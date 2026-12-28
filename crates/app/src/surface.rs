//! Small windows above all others that never take the keyboard: the popup, the icons and their names.

use gpui_kit::*;
use sdich_platform::Monitor;
use sdich_platform::placement::{Placement, Side};

#[cfg(any(windows, target_os = "macos"))]
use floating::{fit, kind, origin, settle};
#[cfg(target_os = "linux")]
use layer::{fit, kind, origin, settle};

/// What a surface is called, and where it goes.
#[derive(Clone)]
pub struct Surface {
    /// Its name in the compositor, or its title on Windows and macOS.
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
                origin: origin(self, size, cx),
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

    #[cfg(not(target_os = "macos"))]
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

    /// GPUI starts every display of macOS at zero, so the number of the display is compared.
    #[cfg(target_os = "macos")]
    fn display(&self, cx: &App) -> Option<DisplayId> {
        cx.displays()
            .into_iter()
            .map(|display| display.id())
            .find(|id| u64::from(*id).to_string() == self.monitor.name)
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
    pub fn origin(_: &Surface, _: Size<Pixels>, _: &App) -> Point<Pixels> {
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

/// Gives the title bar of a normal window the colours of sdich.
#[cfg(target_os = "macos")]
pub fn paint_frame(window: &Window, dark: bool) {
    if let Some(frame) = floating::handle(window) {
        frame.paint(dark);
    }
}

#[cfg(any(windows, target_os = "macos"))]
mod floating {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    #[cfg(target_os = "macos")]
    use sdich_platform::macos::{Frame, frame_of, keep_inactive};
    #[cfg(windows)]
    use sdich_platform::windows::{keep_inactive, move_window};

    use super::*;

    pub fn kind(_: &Surface) -> WindowKind {
        WindowKind::PopUp
    }

    /// The top left corner in the monitor, from the top left corner of the monitor.
    fn inside(surface: &Surface, size: Size<Pixels>) -> (f32, f32) {
        let Surface {
            placement, monitor, ..
        } = surface;
        let top = match placement.side {
            Side::Below => placement.margin,
            Side::Above => monitor.height - placement.margin - f32::from(size.height),
        };
        (placement.left, top)
    }

    /// The top left corner in the space that all monitors share.
    fn global(surface: &Surface, size: Size<Pixels>) -> (f32, f32) {
        let (left, top) = inside(surface, size);
        (surface.monitor.x + left, surface.monitor.y + top)
    }

    #[cfg(windows)]
    pub fn origin(surface: &Surface, size: Size<Pixels>, _: &App) -> Point<Pixels> {
        let (x, y) = global(surface, size);
        point(px(x), px(y))
    }

    /// GPUI counts from the corner of the display, and the monitor starts under the menu bar.
    #[cfg(target_os = "macos")]
    pub fn origin(surface: &Surface, size: Size<Pixels>, cx: &App) -> Point<Pixels> {
        let start = surface
            .display(cx)
            .and_then(|id| cx.displays().into_iter().find(|display| display.id() == id))
            .map(|display| display.visible_bounds().origin)
            .unwrap_or_default();
        let (left, top) = inside(surface, size);
        start + point(px(left), px(top))
    }

    #[cfg(target_os = "macos")]
    pub fn handle(window: &Window) -> Option<Frame> {
        match HasWindowHandle::window_handle(window).ok()?.as_raw() {
            RawWindowHandle::AppKit(raw) => frame_of(raw.ns_view.as_ptr()).ok(),
            _ => None,
        }
    }

    #[cfg(windows)]
    pub fn handle(window: &Window) -> Option<isize> {
        // `Window` has a method of the same name that returns another handle.
        match HasWindowHandle::window_handle(window).ok()?.as_raw() {
            RawWindowHandle::Win32(raw) => Some(raw.hwnd.get()),
            _ => None,
        }
    }

    pub fn settle(surface: &Surface, size: Size<Pixels>, window: &mut Window, cx: &App) {
        window.set_window_title(surface.name);
        // Without it a click takes the focus from the app. Replacing then refuses to paste.
        #[cfg(windows)]
        if let Some(handle) = handle(window) {
            let _ = keep_inactive(handle);
        }
        #[cfg(target_os = "macos")]
        if let Ok(RawWindowHandle::AppKit(raw)) =
            HasWindowHandle::window_handle(window).map(|handle| handle.as_raw())
        {
            let _ = keep_inactive(raw.ns_view.as_ptr());
        }
        fit(surface, size, window, cx);
    }

    /// GPUI's own resize keeps the bottom left corner, so the popup would grow upwards.
    #[cfg(target_os = "macos")]
    pub fn fit(surface: &Surface, size: Size<Pixels>, window: &mut Window, cx: &App) {
        let (x, y) = global(surface, size);
        let (width, height) = (f32::from(size.width), f32::from(size.height));
        let Some(frame) = handle(window) else {
            return;
        };
        // Later, because GPUI misses a new size that comes while it updates the window.
        cx.spawn(async move |_| frame.move_to(x, y, width, height))
            .detach();
    }

    /// GPUI's own resize would activate the window.
    #[cfg(windows)]
    pub fn fit(surface: &Surface, size: Size<Pixels>, window: &mut Window, cx: &App) {
        let scale = window.scale_factor();
        let physical = |length: Pixels| (f32::from(length) * scale).round() as i32;
        let (x, y) = global(surface, size);
        let Some(handle) = handle(window) else {
            return;
        };
        let (x, y) = (physical(px(x)), physical(px(y)));
        let (width, height) = (physical(size.width), physical(size.height));
        // Windows reports the new size at once. GPUI misses that while it updates a window, and
        // would go on drawing in the old size.
        cx.spawn(async move |_| {
            let _ = move_window(handle, x, y, width, height);
        })
        .detach();
    }
}
