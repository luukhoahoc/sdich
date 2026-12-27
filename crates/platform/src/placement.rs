//! Where the popup goes: next to the pointer and always whole on the screen.

use crate::{Monitor, Point};

/// Space between the pointer and the nearest corner of the popup.
const GAP_X: f32 = 8.0;
const GAP_Y: f32 = 12.0;
/// Space kept free at the edge of the screen.
const EDGE: f32 = 4.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Side {
    /// The popup hangs below the pointer and grows down.
    Below,
    /// The popup stands above the pointer and grows up.
    Above,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    /// Distance from the left edge of the monitor.
    pub left: f32,
    pub side: Side,
    /// Distance from the top edge for [`Side::Below`], from the bottom edge for [`Side::Above`].
    pub margin: f32,
    /// The popup may not grow past this.
    pub max_height: f32,
}

/// `wanted_height` is the height that should fit; the side with more room is used when neither
/// side has it.
pub fn place(pointer: Point, monitor: &Monitor, width: f32, wanted_height: f32) -> Placement {
    let x = pointer.x - monitor.x;
    let y = pointer.y - monitor.y;

    let right_of = x + GAP_X;
    let left = if right_of + width + EDGE <= monitor.width {
        right_of
    } else {
        x - GAP_X - width
    };
    let left = left.min(monitor.width - width - EDGE).max(EDGE);

    let below = monitor.height - (y + GAP_Y) - EDGE;
    let above = y - GAP_Y - EDGE;
    let (side, margin, room) = if below >= wanted_height || below >= above {
        (Side::Below, y + GAP_Y, below)
    } else {
        (Side::Above, monitor.height - (y - GAP_Y), above)
    };
    Placement {
        left: left.round(),
        side,
        margin: margin.round(),
        max_height: room.min(wanted_height).floor(),
    }
}

/// Where a label of `width` and `height` goes: past `icon`, or before it when the screen ends.
pub fn beside(
    icon: &Placement,
    icon_height: f32,
    monitor: &Monitor,
    width: f32,
    height: f32,
) -> Placement {
    let past = icon.margin + icon_height + EDGE;
    let margin = if past + height + EDGE <= monitor.height {
        past
    } else {
        icon.margin - EDGE - height
    };
    Placement {
        left: icon.left.min(monitor.width - width - EDGE).max(EDGE),
        side: icon.side,
        margin,
        max_height: height,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIDTH: f32 = 420.0;
    const HEIGHT: f32 = 360.0;

    fn monitor() -> Monitor {
        Monitor {
            name: "eDP-1".into(),
            x: 1920.0,
            y: 0.0,
            width: 1920.0,
            height: 1080.0,
        }
    }

    #[test]
    fn the_nearest_corner_stays_close_and_the_popup_stays_on_screen() {
        let monitor = monitor();
        for x in (0..1920).step_by(35).chain([10, 1910, 1919]) {
            for y in (0..1080).step_by(35).chain([10, 1070, 1079]) {
                let (x, y) = (x as f32, y as f32);
                let at = place(
                    Point {
                        x: monitor.x + x,
                        y,
                    },
                    &monitor,
                    WIDTH,
                    HEIGHT,
                );
                let height = at.max_height;
                let top = match at.side {
                    Side::Below => at.margin,
                    Side::Above => monitor.height - at.margin - height,
                };
                assert!(
                    at.left >= 0.0 && at.left + WIDTH <= monitor.width,
                    "{x} {y}"
                );
                assert!(
                    top >= 0.0 && top + height <= monitor.height,
                    "{x} {y} {at:?}"
                );
                let dx = (at.left - x).abs().min((at.left + WIDTH - x).abs());
                let dy = (top - y).abs().min((top + height - y).abs());
                assert!(dx.hypot(dy) <= 24.0, "{x} {y} {at:?}");
            }
        }
    }

    #[test]
    fn a_label_stays_on_screen_and_off_the_icon() {
        let monitor = monitor();
        for (x, y) in [
            (300.0, 300.0),
            (1900.0, 1040.0),
            (1900.0, 1079.0),
            (5.0, 5.0),
        ] {
            let pointer = Point {
                x: monitor.x + x,
                y,
            };
            let icon = place(pointer, &monitor, 60.0, 28.0);
            let label = beside(&icon, 28.0, &monitor, 200.0, 26.0);
            assert!(label.left >= 0.0 && label.left + 200.0 <= monitor.width);
            assert!(label.margin >= 0.0 && label.margin + 26.0 <= monitor.height);
            assert!(label.margin >= icon.margin + 28.0 || label.margin + 26.0 <= icon.margin);
        }
    }

    #[test]
    fn away_from_the_edges_the_top_left_corner_is_at_the_pointer() {
        let at = place(
            Point {
                x: 2400.0,
                y: 300.0,
            },
            &monitor(),
            WIDTH,
            HEIGHT,
        );
        assert_eq!((at.left, at.side, at.margin), (488.0, Side::Below, 312.0));
    }
}
