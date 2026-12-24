//! The dock's drop shadow, drawn once into a bitmap.
//!
//! The shadow lives in its own click-through window (see `win::shadow`), so
//! the dock window can stay tight to the glass. It matches the CSS
//! `box-shadow` of the Clear glass: a Gaussian blur with sigma = blur / 2 of
//! the glass shape, moved down by the offset, and, as in CSS, not painted
//! under the glass itself.

use crate::appbar::to_px;
use crate::tokens::{DOCK_RADIUS, SHADOW_BLUR, SHADOW_DARK, SHADOW_LIGHT, SHADOW_OFFSET_Y};

/// What the shadow looks like. Equal specs draw the same bitmap, so the
/// dock redraws only when one of these changes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShadowSpec {
    /// Glass size in physical pixels.
    pub width: i32,
    pub height: i32,
    /// Corner radius, CSS blur radius and downward offset, in physical px.
    pub radius: f64,
    pub blur: f64,
    pub offset_y: i32,
    /// Straight (not premultiplied) RGBA.
    pub color: [u8; 4],
}

impl ShadowSpec {
    /// The Clear glass shadow for the dock's glass of `width` x `height` px.
    #[must_use]
    pub fn clear(width: i32, height: i32, scale: f64, dark: bool) -> Self {
        Self::glass(width, height, DOCK_RADIUS, scale, dark)
    }

    /// The shared glass shadow (Figma Glass recipe 389:20361: 0, 12, blur
    /// 32) for any glass surface of `width` x `height` px whose corners are
    /// `radius_dip` round.
    #[must_use]
    pub fn glass(width: i32, height: i32, radius_dip: f64, scale: f64, dark: bool) -> Self {
        Self {
            width,
            height,
            radius: radius_dip * scale,
            blur: SHADOW_BLUR * scale,
            offset_y: to_px(SHADOW_OFFSET_Y, scale),
            color: if dark { SHADOW_DARK } else { SHADOW_LIGHT },
        }
    }
}

/// A top-down, premultiplied BGRA bitmap, as `UpdateLayeredWindow` wants it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShadowBitmap {
    pub width: i32,
    pub height: i32,
    /// Where the glass's top-left corner falls inside the bitmap.
    pub glass_x: i32,
    pub glass_y: i32,
    pub pixels: Vec<u8>,
}

#[must_use]
pub fn render(spec: &ShadowSpec) -> ShadowBitmap {
    let margin = to_px(spec.blur, 1.0);
    let dy = spec.offset_y;
    let top = (margin - dy).max(0);
    let bottom = (margin + dy).max(0);
    let width = spec.width + 2 * margin;
    let height = spec.height + top + bottom;
    let (cols, rows) = (dim(width), dim(height));

    let glass = RoundRect {
        x: f64::from(margin),
        y: f64::from(top),
        w: f64::from(spec.width),
        h: f64::from(spec.height),
        r: spec
            .radius
            .min(f64::from(spec.width.min(spec.height)) / 2.0),
    };
    let caster = RoundRect {
        y: glass.y + f64::from(dy),
        ..glass
    };

    let mut mask = vec![0.0_f32; cols * rows];
    for row in 0..rows {
        for col in 0..cols {
            mask[row * cols + col] = caster.coverage(col, row);
        }
    }
    blur(&mut mask, cols, rows, spec.blur / 2.0);

    let [red, green, blue, opacity] = spec.color.map(f32::from);
    let mut pixels = vec![0_u8; cols * rows * 4];
    for row in 0..rows {
        for col in 0..cols {
            // CSS paints an outer shadow only outside the box.
            let alpha = mask[row * cols + col] * (1.0 - glass.coverage(col, row)) * opacity / 255.0;
            let at = (row * cols + col) * 4;
            pixels[at] = byte(blue * alpha);
            pixels[at + 1] = byte(green * alpha);
            pixels[at + 2] = byte(red * alpha);
            pixels[at + 3] = byte(255.0 * alpha);
        }
    }
    ShadowBitmap {
        width,
        height,
        glass_x: margin,
        glass_y: top,
        pixels,
    }
}

fn dim(px: i32) -> usize {
    usize::try_from(px.max(1)).unwrap_or(1)
}

fn byte(value: f32) -> u8 {
    // Clamped to 0..=255 first, so the cast can't truncate.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let byte = value.round().clamp(0.0, 255.0) as u8;
    byte
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct RoundRect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub r: f64,
}

impl RoundRect {
    /// How much of pixel (`px`, `py`) the shape covers, 0 to 1, from the
    /// signed distance at the pixel centre (one pixel of anti-aliasing).
    #[allow(clippy::cast_precision_loss)] // Pixel indices are far below 2^52.
    pub fn coverage(&self, px: usize, py: usize) -> f32 {
        let (cx, cy) = (px as f64 + 0.5, py as f64 + 0.5);
        let qx = (cx - (self.x + self.w / 2.0)).abs() - (self.w / 2.0 - self.r);
        let qy = (cy - (self.y + self.h / 2.0)).abs() - (self.h / 2.0 - self.r);
        let outside = qx.max(0.0).hypot(qy.max(0.0));
        let distance = outside + qx.max(qy).min(0.0) - self.r;
        // A 0..1 value; f32 is plenty.
        #[allow(clippy::cast_possible_truncation)]
        let cover = (0.5 - distance).clamp(0.0, 1.0) as f32;
        cover
    }
}

/// Gaussian blur, approximated by three box blurs each way (within a few
/// percent of a true Gaussian, and linear in the pixel count).
fn blur(data: &mut [f32], w: usize, h: usize, sigma: f64) {
    if sigma <= 0.0 {
        return;
    }
    let mut scratch = vec![0.0_f32; data.len()];
    for radius in box_radii(sigma) {
        box_pass(data, &mut scratch, w, h, radius, true);
        box_pass(data, &mut scratch, w, h, radius, false);
    }
}

/// Radii of three box blurs whose sum matches a Gaussian of `sigma`
/// (Kovesi, "Fast almost-Gaussian filtering").
fn box_radii(sigma: f64) -> [usize; 3] {
    let ideal = (12.0 * sigma * sigma / 3.0 + 1.0).sqrt();
    let mut lower = ideal.floor();
    if lower % 2.0 == 0.0 {
        lower -= 1.0;
    }
    let upper = lower + 2.0;
    let m = ((12.0 * sigma * sigma - 3.0 * lower * lower - 12.0 * lower - 9.0)
        / (-4.0 * lower - 4.0))
        .round();
    let radius = |width: f64| {
        // Small positive whole numbers.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let r = ((width - 1.0) / 2.0).max(0.0) as usize;
        r
    };
    [0.0, 1.0, 2.0].map(|i| radius(if i < m { lower } else { upper }))
}

/// One box blur along rows (`horizontal`) or columns, zero outside.
#[allow(clippy::cast_precision_loss)] // Window sizes are tiny.
fn box_pass(data: &mut [f32], scratch: &mut [f32], w: usize, h: usize, r: usize, horizontal: bool) {
    let (lines, len) = if horizontal { (h, w) } else { (w, h) };
    let at = |line: usize, i: usize| {
        if horizontal {
            line * w + i
        } else {
            i * w + line
        }
    };
    let scale = 1.0 / (2 * r + 1) as f32;
    for line in 0..lines {
        let mut sum: f32 = (0..=r.min(len - 1)).map(|i| data[at(line, i)]).sum();
        for i in 0..len {
            scratch[at(line, i)] = sum * scale;
            if i + r + 1 < len {
                sum += data[at(line, i + r + 1)];
            }
            if i >= r {
                sum -= data[at(line, i - r)];
            }
        }
    }
    data.copy_from_slice(scratch);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn alpha(bitmap: &ShadowBitmap, x: i32, y: i32) -> u8 {
        let i = usize::try_from((y * bitmap.width + x) * 4 + 3).unwrap_or(0);
        bitmap.pixels[i]
    }

    fn spec() -> ShadowSpec {
        ShadowSpec::clear(400, 62, 1.0, false)
    }

    #[test]
    fn bitmap_leaves_room_for_the_blur_and_offset() {
        let bitmap = render(&spec());
        // 32 px blur each side; the 12 px offset moves 12 px of it down.
        assert_eq!((bitmap.width, bitmap.height), (464, 62 + 20 + 44));
        assert_eq!((bitmap.glass_x, bitmap.glass_y), (32, 20));
        assert_eq!(bitmap.pixels.len(), 464 * 126 * 4);
    }

    #[test]
    fn every_glass_surface_shares_the_shadow_with_its_own_corners() {
        let tooltip = ShadowSpec::glass(62, 40, 10.0, 1.25, true);
        assert!((tooltip.radius - 12.5).abs() < f64::EPSILON);
        assert!((tooltip.blur - SHADOW_BLUR * 1.25).abs() < f64::EPSILON);
        assert_eq!(tooltip.offset_y, 15);
        assert_eq!(tooltip.color, SHADOW_DARK);
        let dock = ShadowSpec::clear(62, 40, 1.25, true);
        assert_eq!(
            (dock.blur, dock.offset_y, dock.color),
            (tooltip.blur, 15, SHADOW_DARK)
        );
        // Nothing under the label, its rounded corner included.
        let bitmap = render(&tooltip);
        let (x, y) = (bitmap.glass_x, bitmap.glass_y);
        for (dx, dy) in [(31, 20), (5, 5), (55, 33)] {
            assert_eq!(alpha(&bitmap, x + dx, y + dy), 0, "({dx}, {dy})");
        }
        // The corner outside the 12.5 px round is shadow.
        assert!(alpha(&bitmap, x, y + 39) > 0);
    }

    #[test]
    fn nothing_is_painted_under_the_glass() {
        let bitmap = render(&spec());
        for (x, y) in [(232, 51), (40, 60), (420, 30), (60, 81)] {
            assert_eq!(alpha(&bitmap, x, y), 0, "({x}, {y})");
        }
    }

    #[test]
    fn shadow_falls_below_more_than_above_and_is_symmetric() {
        let bitmap = render(&spec());
        let below = alpha(&bitmap, 232, 20 + 62 + 6);
        let above = alpha(&bitmap, 232, 20 - 6);
        assert!(below > above, "below {below}, above {above}");
        for y in 0..bitmap.height {
            assert_eq!(
                alpha(&bitmap, 10, y),
                alpha(&bitmap, 463 - 10, y),
                "row {y}"
            );
        }
    }

    #[test]
    fn never_darker_than_the_token_and_premultiplied() {
        let bitmap = render(&ShadowSpec::clear(300, 62, 1.0, true));
        let max = SHADOW_DARK[3];
        for px in bitmap.pixels.chunks_exact(4) {
            assert!(px[3] <= max);
            assert!(px[0] <= px[3] && px[1] <= px[3] && px[2] <= px[3]);
        }
        assert!(bitmap.pixels.chunks_exact(4).any(|px| px[3] > max / 2));
    }

    #[test]
    fn fades_to_nothing_at_the_bitmap_edge() {
        let bitmap = render(&spec());
        for x in 0..bitmap.width {
            assert!(alpha(&bitmap, x, 0) <= 1, "top edge at {x}");
            assert!(
                alpha(&bitmap, x, bitmap.height - 1) <= 2,
                "bottom edge at {x}"
            );
        }
    }

    #[test]
    fn box_radii_approximate_the_gaussian() {
        // Three boxes: variance sum of (w^2 - 1) / 12 ~ sigma^2.
        for sigma in [4.0, 16.0, 28.0] {
            let variance: f64 = box_radii(sigma)
                .iter()
                .map(|&r| {
                    let w = f64::from(u32::try_from(2 * r + 1).unwrap_or(1));
                    (w * w - 1.0) / 12.0
                })
                .sum();
            assert!(
                (variance.sqrt() - sigma).abs() < 1.0,
                "sigma {sigma}: {variance}"
            );
        }
    }

    #[test]
    fn scales_with_the_display() {
        let at_150 = ShadowSpec::clear(600, 93, 1.5, false);
        assert!((at_150.blur - 48.0).abs() < f64::EPSILON);
        assert_eq!(at_150.offset_y, 18);
        assert!((at_150.radius - 36.0).abs() < f64::EPSILON);
    }
}
