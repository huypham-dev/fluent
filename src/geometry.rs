//! Placement of the icon bar and the popup on screen, in logical units.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Size {
    pub width: f64,
    pub height: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Rect {
    pub fn contains(&self, point: Point) -> bool {
        point.x >= self.x && point.x < self.x + self.width && point.y >= self.y && point.y < self.y + self.height
    }
}

/// The visible bar strip.
pub const BAR_SIZE: Size = Size { width: 132.0, height: 40.0 };
/// The strip's width for a number of icons; the first three give `BAR_SIZE` and each extra
/// icon adds its own 40, as in the Bar window in app.slint.
pub fn bar_width(icons: usize) -> f64 {
    12.0 + 40.0 * icons as f64
}
/// Transparent room in the bar window where an action's tooltip shows.
pub const BAR_TOOLTIP_ROOM: f64 = 28.0;
/// Wider than the strip, so a tooltip sentence fits.
pub const BAR_WINDOW: Size = Size { width: 220.0, height: BAR_SIZE.height + BAR_TOOLTIP_ROOM };
const POINTER_GAP: f64 = 12.0;

/// The visible card, and the transparent room around it for the arrow and the shadow.
pub const POPUP_CARD: Size = Size { width: 500.0, height: 400.0 };
pub const POPUP_MARGIN: f64 = 18.0;
pub const POPUP_ARROW: f64 = 10.0;
pub const POPUP_WINDOW: Size =
    Size { width: POPUP_CARD.width + POPUP_MARGIN * 2.0, height: POPUP_CARD.height + POPUP_MARGIN * 2.0 + POPUP_ARROW };

/// The pointer sits mid-line, so the arrow tip moves this far to clear the selected line.
const LINE_GAP: f64 = 12.0;
const SAME_LINE: f64 = 10.0;
/// Keeps the arrow off the card's rounded corners.
const ARROW_INSET: f64 = POPUP_MARGIN + 24.0;

fn clamp(value: f64, min: f64, max: f64) -> f64 {
    value.max(min).min(max)
}

/// Places the bar above the pointer, or below it near the top, inside the work area.
pub fn bar_position(pointer: Point, bar: Size, work_area: Rect) -> Point {
    let above = pointer.y - POINTER_GAP - bar.height;
    let y = if above >= work_area.y { above } else { pointer.y + POINTER_GAP };
    Point {
        x: clamp(pointer.x - bar.width / 2.0, work_area.x, work_area.x + work_area.width - bar.width),
        y: clamp(y, work_area.y, work_area.y + work_area.height - bar.height),
    }
}

pub struct BarPlacement {
    /// Top-left of the whole bar window.
    pub window: Point,
    /// The tooltip room is above the strip, away from a selection below it.
    pub tooltip_above: bool,
}

/// Places the bar window so its strip keeps the pointer gap and the tooltip room faces away
/// from the selection.
pub fn bar_placement(pointer: Point, work_area: Rect) -> BarPlacement {
    BarPlacement {
        window: bar_position(pointer, BAR_WINDOW, work_area),
        tooltip_above: pointer.y - POINTER_GAP - BAR_WINDOW.height >= work_area.y,
    }
}

/// The visible strip inside the bar window's frame, in the frame's own units (points on macOS,
/// pixels on Windows). Only the strip counts as the bar for clicks.
pub fn bar_strip(frame: Rect, tooltip_above: bool, icons: usize) -> Rect {
    let height = frame.height * BAR_SIZE.height / BAR_WINDOW.height;
    let y = if tooltip_above { frame.y + frame.height - height } else { frame.y };
    let width = frame.width * bar_width(icons) / BAR_WINDOW.width;
    let x = frame.x + (frame.width - width) / 2.0;
    Rect { x, y, width, height }
}

/// Where the selection probably is, from the drag that made it.
pub fn selection_anchor(press: Option<Point>, release: Point) -> Point {
    match press {
        Some(press) if (release.y - press.y).abs() <= SAME_LINE => {
            Point { x: ((press.x + release.x) / 2.0).round(), y: release.y }
        }
        _ => release,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PopupSide {
    Below,
    Above,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PopupPlacement {
    pub x: f64,
    pub y: f64,
    pub side: PopupSide,
    pub arrow_x: f64,
}

/// Places the popup window under the selection, or above it near the bottom of the work area.
pub fn popup_placement(anchor: Point, work_area: Rect) -> PopupPlacement {
    let bottom = work_area.y + work_area.height;
    let below_y = anchor.y + LINE_GAP - POPUP_MARGIN;
    let above_y = anchor.y - LINE_GAP + POPUP_MARGIN - POPUP_WINDOW.height;
    let fits_below = below_y + POPUP_WINDOW.height <= bottom;
    let more_room_above = anchor.y - work_area.y > bottom - anchor.y;
    let side = if !fits_below && more_room_above { PopupSide::Above } else { PopupSide::Below };
    let y = clamp(if side == PopupSide::Below { below_y } else { above_y }, work_area.y, bottom - POPUP_WINDOW.height);
    let x = clamp(anchor.x - POPUP_WINDOW.width / 2.0, work_area.x, work_area.x + work_area.width - POPUP_WINDOW.width);
    let arrow_x = clamp(anchor.x - x, ARROW_INSET, POPUP_WINDOW.width - ARROW_INSET);
    PopupPlacement { x: x.round(), y: y.round(), side, arrow_x: arrow_x.round() }
}

/// Centers the popup in the work area, for messages with no selection to point at.
pub fn popup_centered(work_area: Rect) -> Point {
    Point {
        x: (work_area.x + (work_area.width - POPUP_WINDOW.width) / 2.0).round(),
        y: (work_area.y + (work_area.height - POPUP_WINDOW.height) / 2.0).round(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(x: f64, y: f64) -> Point {
        Point { x, y }
    }

    const BAR: Size = Size { width: 120.0, height: 40.0 };
    const AREA: Rect = Rect { x: 0.0, y: 0.0, width: 1000.0, height: 800.0 };

    #[test]
    fn centers_the_bar_12px_above_the_pointer() {
        assert_eq!(bar_position(p(500.0, 400.0), BAR, AREA), p(440.0, 348.0));
    }

    #[test]
    fn flips_the_bar_below_when_no_room_above() {
        assert_eq!(bar_position(p(500.0, 20.0), BAR, AREA), p(440.0, 32.0));
    }

    #[test]
    fn places_the_tooltip_room_above_the_bar_strip() {
        let placed = bar_placement(p(500.0, 400.0), AREA);
        assert!(placed.tooltip_above);
        // The visible strip keeps the 12px gap to the pointer; the room sits above it.
        assert_eq!(placed.window, p(390.0, 320.0));
        assert_eq!(strip_of(&placed), Rect { x: 434.0, y: 348.0, width: 132.0, height: 40.0 });
    }

    #[test]
    fn flips_the_bar_and_its_tooltip_room_below_when_no_room_above() {
        // 70px leaves room for the strip but not for the tooltip above it.
        let placed = bar_placement(p(500.0, 70.0), AREA);
        assert!(!placed.tooltip_above);
        assert_eq!(placed.window, p(390.0, 82.0));
        assert_eq!(strip_of(&placed), Rect { x: 434.0, y: 82.0, width: 132.0, height: 40.0 });
    }

    #[test]
    fn keeps_the_whole_bar_window_inside_the_work_area() {
        for pointer in [p(0.0, 0.0), p(1000.0, 0.0), p(0.0, 800.0), p(1000.0, 800.0)] {
            let placed = bar_placement(pointer, AREA);
            assert!(placed.window.x >= 0.0 && placed.window.y >= 0.0);
            assert!(placed.window.x + BAR_WINDOW.width <= 1000.0);
            assert!(placed.window.y + BAR_WINDOW.height <= 800.0);
        }
    }

    fn strip_of(placed: &BarPlacement) -> Rect {
        let frame = Rect { x: placed.window.x, y: placed.window.y, width: BAR_WINDOW.width, height: BAR_WINDOW.height };
        bar_strip(frame, placed.tooltip_above, 3)
    }

    #[test]
    fn the_strip_excludes_the_tooltip_room() {
        let frame = Rect { x: 100.0, y: 200.0, width: 220.0, height: 68.0 };
        let above = bar_strip(frame, true, 3);
        assert_eq!(above, Rect { x: 144.0, y: 228.0, width: 132.0, height: 40.0 });
        assert!(!above.contains(p(150.0, 210.0)));
        // The room beside the strip is not the bar either.
        assert!(!above.contains(p(110.0, 240.0)));
        let below = bar_strip(frame, false, 3);
        assert_eq!(below, Rect { x: 144.0, y: 200.0, width: 132.0, height: 40.0 });
        assert!(!below.contains(p(150.0, 255.0)));
    }

    #[test]
    fn the_strip_scales_with_a_frame_in_pixels() {
        // Windows reports the frame in physical pixels; at 150% the room is 42px.
        let frame = Rect { x: 0.0, y: 0.0, width: 330.0, height: 102.0 };
        assert_eq!(bar_strip(frame, true, 3), Rect { x: 66.0, y: 42.0, width: 198.0, height: 60.0 });
    }

    #[test]
    fn keeps_the_bar_inside_the_work_area_at_every_corner() {
        for pointer in [p(0.0, 0.0), p(1000.0, 0.0), p(0.0, 800.0), p(1000.0, 800.0)] {
            let at = bar_position(pointer, BAR, AREA);
            assert!(at.x >= 0.0 && at.y >= 0.0);
            assert!(at.x + BAR.width <= 1000.0 && at.y + BAR.height <= 800.0);
        }
    }

    #[test]
    fn bar_respects_a_display_with_a_non_zero_origin() {
        let second = Rect { x: -1200.0, y: 100.0, width: 1200.0, height: 700.0 };
        assert_eq!(bar_position(p(-1200.0, 100.0), BAR, second), p(-1200.0, 112.0));
    }

    #[test]
    fn anchor_centers_under_a_one_line_drag() {
        assert_eq!(selection_anchor(Some(p(200.0, 300.0)), p(600.0, 304.0)), p(400.0, 304.0));
    }

    #[test]
    fn anchor_uses_release_for_a_multi_line_drag() {
        assert_eq!(selection_anchor(Some(p(200.0, 300.0)), p(600.0, 380.0)), p(600.0, 380.0));
    }

    #[test]
    fn anchor_uses_release_when_press_is_unknown() {
        assert_eq!(selection_anchor(None, p(600.0, 380.0)), p(600.0, 380.0));
    }

    const WIDE: Rect = Rect { x: 0.0, y: 0.0, width: 1600.0, height: 1000.0 };

    #[test]
    fn popup_opens_below_with_the_arrow_under_the_anchor() {
        let placement = popup_placement(p(800.0, 300.0), WIDE);
        assert_eq!(placement.side, PopupSide::Below);
        assert_eq!(placement.y + POPUP_MARGIN, 312.0);
        assert_eq!(placement.x + placement.arrow_x, 800.0);
    }

    #[test]
    fn popup_opens_above_when_no_room_below() {
        let placement = popup_placement(p(800.0, 900.0), WIDE);
        assert_eq!(placement.side, PopupSide::Above);
        assert_eq!(placement.y + POPUP_WINDOW.height - POPUP_MARGIN, 888.0);
    }

    #[test]
    fn popup_stays_inside_near_an_edge_and_keeps_the_arrow_on_the_card() {
        let placement = popup_placement(p(1590.0, 300.0), WIDE);
        assert!(placement.x + POPUP_WINDOW.width <= 1600.0);
        assert!(placement.arrow_x < POPUP_WINDOW.width - 30.0);
    }

    #[test]
    fn popup_respects_a_display_with_a_non_zero_origin() {
        let second = Rect { x: -1200.0, y: 100.0, width: 1200.0, height: 900.0 };
        let placement = popup_placement(p(-1190.0, 120.0), second);
        assert!(placement.x >= -1200.0);
        assert_eq!(placement.side, PopupSide::Below);
    }
}
