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

/// Default overlay size and margin, in logical (DPI-independent) pixels.
pub const BASE_W: f64 = 340.0;
pub const BASE_H: f64 = 460.0;
pub const PAD: f64 = 16.0;
pub const MIN_W: f64 = 180.0;
pub const MIN_H: f64 = 90.0;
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
        assert_eq!((r.w, r.h, r.x), (510, 690, 24));
    }

    #[test]
    fn preset_never_exceeds_a_tiny_work_area() {
        let tiny = Rect { x: 0, y: 0, w: 200, h: 100 };
        let r = preset(Position::BottomRight, tiny, 1.0);
        assert!(r.w <= 200 && r.h <= 100 && r.x >= 0 && r.y >= 0);
    }

    #[test]
    fn bounds_roundtrip_on_a_secondary_monitor() {
        let r = Rect { x: 1920 + 400, y: 300, w: 510, h: 690 };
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
    fn snap_respects_non_zero_area_origin() {
        let r = Rect { x: 1920 + 20, y: 12, w: 300, h: 300 };
        let s = snap(r, AREA_2, 18, 16);
        assert_eq!((s.x, s.y), (1920 + 16, 16));
    }
}
