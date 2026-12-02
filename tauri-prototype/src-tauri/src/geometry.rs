//! Pure rectangle maths for the overlay: presets, fractions, snapping, anchors.
//! Everything is in physical pixels; no Tauri types, so it is fully unit-tested.

use crate::settings::{Bounds, Position};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub fn right(&self) -> i32 {
        self.x + self.w
    }
    pub fn bottom(&self) -> i32 {
        self.y + self.h
    }
}

/// Default overlay card size and screen margin, in logical (DPI-independent) pixels.
/// The window hugs the card: its width is the zoom (width / BASE_W) and its height follows the
/// content, so BASE_H is only the guess used before the page has reported the real height.
pub const BASE_W: f64 = 300.0;
pub const BASE_H: f64 = 200.0;
pub const PAD: f64 = 16.0;
pub const MIN_W: f64 = 200.0;
pub const MIN_H: f64 = 40.0;
/// Extra room around the card while editing, for the handles, the hint and the buttons.
pub const MARGIN_X: f64 = 14.0;
pub const MARGIN_V: f64 = 48.0;
/// How close (logical px) to an edge a drag must end for it to snap.
pub const SNAP_DISTANCE: f64 = 18.0;

/// Keeps `r` inside `area`, enforcing a minimum size (never larger than the area itself).
pub fn clamp_into(r: Rect, area: Rect, min_w: i32, min_h: i32) -> Rect {
    let w = r.w.max(min_w).min(area.w);
    let h = r.h.max(min_h).min(area.h);
    Rect {
        x: r.x.clamp(area.x, area.right() - w),
        y: r.y.clamp(area.y, area.bottom() - h),
        w,
        h,
    }
}

/// Default rectangle: standard size, tucked into the chosen corner with a margin.
pub fn preset(pos: Position, area: Rect, scale: f64) -> Rect {
    let w = ((BASE_W * scale) as i32).min(area.w);
    let h = ((BASE_H * scale) as i32).min(area.h);
    let pad = (PAD * scale) as i32;
    let (x, y) = match pos {
        Position::TopLeft => (area.x + pad, area.y + pad),
        Position::TopRight => (area.right() - w - pad, area.y + pad),
        Position::BottomLeft => (area.x + pad, area.bottom() - h - pad),
        Position::BottomRight => (area.right() - w - pad, area.bottom() - h - pad),
    };
    clamp_into(Rect { x, y, w, h }, area, 1, 1)
}

pub fn to_bounds(r: Rect, area: Rect) -> Bounds {
    let (aw, ah) = (area.w.max(1) as f64, area.h.max(1) as f64);
    Bounds {
        x: (r.x - area.x) as f64 / aw,
        y: (r.y - area.y) as f64 / ah,
        w: r.w as f64 / aw,
        h: r.h as f64 / ah,
    }
}

pub fn from_bounds(b: Bounds, area: Rect, scale: f64) -> Rect {
    let r = Rect {
        x: area.x + (b.x * area.w as f64).round() as i32,
        y: area.y + (b.y * area.h as f64).round() as i32,
        w: (b.w * area.w as f64).round() as i32,
        h: (b.h * area.h as f64).round() as i32,
    };
    clamp_into(r, area, (MIN_W * scale) as i32, (MIN_H * scale) as i32)
}

/// Grows `r` by the editing margins on every side (and the inverse below).
pub fn inflate(r: Rect, mx: i32, mv: i32) -> Rect {
    Rect { x: r.x - mx, y: r.y - mv, w: r.w + 2 * mx, h: r.h + 2 * mv }
}

pub fn deflate(r: Rect, mx: i32, mv: i32) -> Rect {
    Rect { x: r.x + mx, y: r.y + mv, w: (r.w - 2 * mx).max(1), h: (r.h - 2 * mv).max(1) }
}

/// The window after the content height changed to `new_h`: the edge facing the screen edge stays
/// where it is (bottom for bottom anchors, so growth goes upwards), width is untouched.
pub fn refit_height(cur: Rect, new_h: i32, keep_bottom: bool) -> Rect {
    Rect { y: if keep_bottom { cur.bottom() - new_h } else { cur.y }, h: new_h, ..cur }
}

/// Window after a horizontal resize to `new_w`. Dragging the left edge keeps the right edge fixed
/// (`from_left`), dragging the right edge keeps the left one. Height is left to the content.
pub fn resize_width(cur: Rect, new_w: i32, from_left: bool, min_w: i32, max_w: i32) -> Rect {
    let w = new_w.clamp(min_w.min(max_w), max_w);
    Rect { x: if from_left { cur.right() - w } else { cur.x }, w, ..cur }
}

pub fn is_bottom(p: Position) -> bool {
    matches!(p, Position::BottomLeft | Position::BottomRight)
}

/// Which corner of the screen the rectangle is closest to; the content is anchored there so it
/// grows inwards (towards the screen) when more people join.
pub fn anchor(r: Rect, area: Rect) -> Position {
    let cx = r.x + r.w / 2;
    let cy = r.y + r.h / 2;
    let left = cx < area.x + area.w / 2;
    let top = cy < area.y + area.h / 2;
    match (top, left) {
        (true, true) => Position::TopLeft,
        (true, false) => Position::TopRight,
        (false, true) => Position::BottomLeft,
        (false, false) => Position::BottomRight,
    }
}

/// Pulls an edge onto the margin line of the work area when it is within `dist` of it.
pub fn snap(r: Rect, area: Rect, dist: i32, pad: i32) -> Rect {
    let mut out = r;
    let (left, right) = (area.x + pad, area.right() - pad);
    let (top, bottom) = (area.y + pad, area.bottom() - pad);

    if (r.x - left).abs() <= dist {
        out.x = left;
    } else if (r.right() - right).abs() <= dist {
        out.x = right - r.w;
    }
    if (r.y - top).abs() <= dist {
        out.y = top;
    } else if (r.bottom() - bottom).abs() <= dist {
        out.y = bottom - r.h;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: Rect = Rect { x: 0, y: 0, w: 1920, h: 1040 }; // 1080p minus taskbar
    const AREA_2: Rect = Rect { x: 1920, y: 0, w: 2560, h: 1400 }; // second monitor to the right

    #[test]
    fn presets_sit_in_their_corners_with_margin() {
        let br = preset(Position::BottomRight, AREA, 1.0);
        assert_eq!((br.right(), br.bottom()), (1920 - 16, 1040 - 16));
        let tl = preset(Position::TopLeft, AREA, 1.0);
        assert_eq!((tl.x, tl.y), (16, 16));
    }

    #[test]
    fn presets_scale_with_dpi() {
        let r = preset(Position::TopLeft, AREA, 1.5);
        assert_eq!((r.w, r.h, r.x), (450, 300, 24));
    }

    #[test]
    fn preset_never_exceeds_a_tiny_work_area() {
        let tiny = Rect { x: 0, y: 0, w: 200, h: 100 };
        let r = preset(Position::BottomRight, tiny, 1.0);
        assert!(r.w <= 200 && r.h <= 100 && r.x >= 0 && r.y >= 0);
    }

    #[test]
    fn bounds_roundtrip_on_a_secondary_monitor() {
        let r = Rect { x: 1920 + 400, y: 300, w: 450, h: 300 };
        let back = from_bounds(to_bounds(r, AREA_2), AREA_2, 1.0);
        assert_eq!(back, r);
    }

    #[test]
    fn same_bounds_adapt_to_a_different_resolution() {
        let b = to_bounds(preset(Position::BottomRight, AREA, 1.0), AREA);
        let on_4k = from_bounds(b, Rect { x: 0, y: 0, w: 3840, h: 2080 }, 1.0);
        assert_eq!(on_4k.right() > 3000 && on_4k.bottom() > 1600, true);
        assert!(on_4k.right() <= 3840 && on_4k.bottom() <= 2080);
    }

    #[test]
    fn restored_rect_is_pulled_back_onto_the_screen_and_kept_usable() {
        // Saved on a big monitor, restored where it would stick out and be tiny.
        let off = Bounds { x: 0.98, y: 0.99, w: 0.001, h: 0.001 };
        let r = from_bounds(off, AREA, 1.0);
        assert!(r.right() <= AREA.right() && r.bottom() <= AREA.bottom());
        assert!(r.w >= MIN_W as i32 && r.h >= MIN_H as i32);
    }

    #[test]
    fn anchor_is_the_nearest_corner() {
        assert_eq!(anchor(Rect { x: 10, y: 10, w: 300, h: 300 }, AREA), Position::TopLeft);
        assert_eq!(anchor(Rect { x: 1500, y: 10, w: 300, h: 300 }, AREA), Position::TopRight);
        assert_eq!(anchor(Rect { x: 10, y: 700, w: 300, h: 300 }, AREA), Position::BottomLeft);
        assert_eq!(anchor(Rect { x: 1500, y: 700, w: 300, h: 300 }, AREA), Position::BottomRight);
    }

    #[test]
    fn snap_pulls_near_edges_only() {
        let near = Rect { x: 25, y: 700, w: 300, h: 300 }; // 9px from left margin; bottom at 1000 vs 1024 → 24px away
        let s = snap(near, AREA, 18, 16);
        assert_eq!(s.x, 16, "left edge snaps");
        assert_eq!(s.y, 700, "bottom is too far (24px), stays");

        let right = Rect { x: 1920 - 300 - 10, y: 400, w: 300, h: 200 };
        assert_eq!(snap(right, AREA, 18, 16).right(), 1920 - 16);

        let far = Rect { x: 600, y: 300, w: 300, h: 300 };
        assert_eq!(snap(far, AREA, 18, 16), far);
    }

    #[test]
    fn snap_is_idempotent() {
        let r = Rect { x: 22, y: 1030 - 300, w: 300, h: 300 };
        let once = snap(r, AREA, 18, 16);
        assert_eq!(snap(once, AREA, 18, 16), once, "otherwise the debounced snap would loop");
    }

    #[test]
    fn inflate_and_deflate_are_inverses() {
        let r = Rect { x: 100, y: 200, w: 450, h: 300 };
        assert_eq!(deflate(inflate(r, 28, 96), 28, 96), r);
        assert_eq!(inflate(r, 28, 96), Rect { x: 72, y: 104, w: 506, h: 492 });
    }

    #[test]
    fn deflate_never_goes_to_zero() {
        let tiny = Rect { x: 0, y: 0, w: 10, h: 10 };
        let d = deflate(tiny, 28, 96);
        assert!(d.w >= 1 && d.h >= 1);
    }

    #[test]
    fn content_growth_keeps_the_anchored_edge() {
        let win = Rect { x: 50, y: 400, w: 300, h: 200 };
        let down = refit_height(win, 260, false);
        assert_eq!((down.y, down.bottom()), (400, 660), "top anchored: grows downwards");
        let up = refit_height(win, 260, true);
        assert_eq!((up.y, up.bottom()), (340, 600), "bottom anchored: grows upwards");
        assert_eq!((up.x, up.w), (50, 300), "width never changes");
    }

    #[test]
    fn growth_and_shrink_roundtrip_for_bottom_anchor() {
        let win = Rect { x: 0, y: 700, w: 300, h: 200 };
        let grown = refit_height(win, 320, true);
        assert_eq!(refit_height(grown, 200, true), win);
    }

    #[test]
    fn resizing_the_right_edge_keeps_the_left_fixed() {
        let cur = Rect { x: 100, y: 50, w: 300, h: 120 };
        let r = resize_width(cur, 360, false, 200, 1000);
        assert_eq!((r.x, r.w, r.y, r.h), (100, 360, 50, 120));
    }

    #[test]
    fn resizing_the_left_edge_keeps_the_right_fixed() {
        let cur = Rect { x: 100, y: 50, w: 300, h: 120 };
        let r = resize_width(cur, 360, true, 200, 1000);
        assert_eq!((r.x, r.right(), r.w), (40, 400, 360));
        let shrunk = resize_width(cur, 250, true, 200, 1000);
        assert_eq!((shrunk.x, shrunk.right()), (150, 400));
    }

    #[test]
    fn resize_respects_min_and_max_width() {
        let cur = Rect { x: 100, y: 50, w: 300, h: 120 };
        assert_eq!(resize_width(cur, 10, false, 200, 1000).w, 200);
        assert_eq!(resize_width(cur, 99999, false, 200, 1000).w, 1000);
        assert_eq!(resize_width(cur, 10, true, 200, 1000).right(), 400, "right edge stays when clamped");
        assert_eq!(resize_width(cur, 500, false, 2000, 1000).w, 1000, "min never exceeds max");
    }

    #[test]
    fn bottom_anchors() {
        assert!(is_bottom(Position::BottomLeft) && is_bottom(Position::BottomRight));
        assert!(!is_bottom(Position::TopLeft) && !is_bottom(Position::TopRight));
    }

    #[test]
    fn snap_respects_non_zero_area_origin() {
        let r = Rect { x: 1920 + 20, y: 12, w: 300, h: 300 };
        let s = snap(r, AREA_2, 18, 16);
        assert_eq!((s.x, s.y), (1920 + 16, 16));
    }
}
