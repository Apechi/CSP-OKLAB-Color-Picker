//! OKLab / OKLCH conversion helpers.
//!
//! OKLab is the working space; OKLCH is only the cylindrical presentation of it.
//! UI sliders keep requested OKLCH values. Values outside the sRGB gamut are
//! clipped per channel when converted to 8-bit sRGB, so the swatch and copied
//! hex are always real, displayable sRGB colors.

/// Upper bound for the chroma slider. The real sRGB gamut peaks around 0.321
/// (at L ≈ 0.70, H ≈ 328°), so 0.33 lets the slider reach every in-gamut color.
pub const C_MAX: f32 = 0.33;

pub fn normalize_hue(h: f32) -> f32 {
    let h = h % 360.0;
    if h < 0.0 {
        h + 360.0
    } else if h == 0.0 {
        0.0
    } else {
        h
    }
}

fn srgb_to_linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn linear_to_srgb(c: f32) -> f32 {
    if c <= 0.003_130_8 {
        12.92 * c
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

/// OKLab → linear sRGB (unclamped, so gamut checks are possible).
fn oklab_to_linear_rgb(l: f32, a: f32, b: f32) -> [f32; 3] {
    let l_ = l + 0.3963377774 * a + 0.2158037573 * b;
    let m_ = l - 0.1055613458 * a - 0.0638541728 * b;
    let s_ = l - 0.0894841775 * a - 1.2914855480 * b;

    let l = l_ * l_ * l_;
    let m = m_ * m_ * m_;
    let s = s_ * s_ * s_;

    [
        4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s,
        -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s,
        -0.0041960863 * l - 0.7034186147 * m + 1.7076147010 * s,
    ]
}

/// OKLCH → linear sRGB (unclamped).
fn oklch_to_linear_rgb(l: f32, c: f32, h_deg: f32) -> [f32; 3] {
    let h = h_deg.to_radians();
    oklab_to_linear_rgb(l, c * h.cos(), c * h.sin())
}

fn in_gamut(l: f32, c: f32, h_deg: f32) -> bool {
    const EPS: f32 = 1e-5;
    oklch_to_linear_rgb(l, c, h_deg)
        .iter()
        .all(|&channel| (-EPS..=1.0 + EPS).contains(&channel))
}

/// Chroma at which the sRGB gamut boundary is reached for this lightness/hue.
///
/// Used by the color wheel to make its square span from neutral to the most
/// saturated displayable color at each row. The sRGB gamut is not perfectly
/// star-shaped in OKLCH, so this finds the main outer boundary; clipped output
/// still keeps every displayed color valid.
pub fn max_chroma_srgb(l: f32, h_deg: f32) -> f32 {
    let l = l.clamp(0.0, 1.0);
    if l <= 1e-4 || l >= 1.0 - 1e-4 {
        return 0.0;
    }
    if in_gamut(l, C_MAX, h_deg) {
        return C_MAX;
    }

    let mut lo = 0.0_f32;
    let mut hi = C_MAX;
    for _ in 0..18 {
        let mid = (lo + hi) * 0.5;
        if in_gamut(l, mid, h_deg) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    lo
}

/// OKLCH → 8-bit sRGB. Out-of-gamut values are clipped to the sRGB cube.
pub fn oklch_to_rgb(l: f32, c: f32, h_deg: f32) -> [u8; 3] {
    let lin = oklch_to_linear_rgb(l, c, h_deg);
    let mut out = [0u8; 3];
    for (dst, v) in out.iter_mut().zip(lin) {
        let encoded = linear_to_srgb(v.clamp(0.0, 1.0));
        *dst = (encoded.clamp(0.0, 1.0) * 255.0).round() as u8;
    }
    out
}

/// 8-bit sRGB → OKLCH.
pub fn rgb_to_oklch(rgb: [u8; 3]) -> (f32, f32, f32) {
    let r = srgb_to_linear(rgb[0] as f32 / 255.0);
    let g = srgb_to_linear(rgb[1] as f32 / 255.0);
    let b = srgb_to_linear(rgb[2] as f32 / 255.0);

    let l = 0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b;
    let m = 0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b;
    let s = 0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b;

    let l_ = l.cbrt();
    let m_ = m.cbrt();
    let s_ = s.cbrt();

    let ok_l = 0.2104542553 * l_ + 0.7936177850 * m_ - 0.0040720468 * s_;
    let ok_a = 1.9779984951 * l_ - 2.4285922050 * m_ + 0.4505937099 * s_;
    let ok_b = 0.0259040371 * l_ + 0.7827717662 * m_ - 0.8086757660 * s_;

    let chroma = (ok_a * ok_a + ok_b * ok_b).sqrt();
    let hue = normalize_hue(ok_b.atan2(ok_a).to_degrees());
    (ok_l, chroma, hue)
}

pub fn rgb_to_hex(rgb: [u8; 3]) -> String {
    format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2])
}

/// Accepts `RRGGBB` or `#RRGGBB` (surrounding whitespace is ignored).
pub fn parse_hex(text: &str) -> Option<[u8; 3]> {
    let trimmed = text.trim();
    let digits = trimmed.strip_prefix('#').unwrap_or(trimmed);
    if digits.len() != 6 || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let parse = |range: std::ops::Range<usize>| u8::from_str_radix(&digits[range], 16).ok();
    Some([parse(0..2)?, parse(2..4)?, parse(4..6)?])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_srgb_anchors_stay_in_range() {
        let white = rgb_to_oklch([255, 255, 255]);
        assert!((white.0 - 1.0).abs() < 1e-4);
        assert!(white.1 < 1e-4);

        let black = rgb_to_oklch([0, 0, 0]);
        assert!(black.0 < 1e-6);
        assert!(black.1 < 1e-6);

        let red = rgb_to_oklch([255, 0, 0]);
        assert!((red.0 - 0.628).abs() < 5e-3);
        assert!((red.2 - 29.23).abs() < 0.1);
    }

    #[test]
    fn rgb_roundtrip_is_exact_for_8bit_colors() {
        for rgb in [
            [0, 0, 0],
            [255, 255, 255],
            [76, 141, 246],
            [255, 0, 0],
            [0, 255, 0],
            [0, 0, 255],
            [247, 180, 65],
            [18, 74, 61],
        ] {
            let (l, c, h) = rgb_to_oklch(rgb);
            assert_eq!(oklch_to_rgb(l, c, h), rgb, "roundtrip failed for {rgb:?}");
        }
    }

    #[test]
    fn out_of_gamut_requests_clip_to_real_srgb_colors() {
        for l in [0.0, 0.25, 0.5, 0.75, 1.0] {
            for hue in (0..360).step_by(30) {
                let rgb = oklch_to_rgb(l, C_MAX, hue as f32);
                // Must be a real, finite 8-bit color (the function returns u8,
                // so the meaningful check is that it does not panic and stays
                // stable when fed back through the round trip).
                let (l2, c2, h2) = rgb_to_oklch(rgb);
                assert!(l2.is_finite() && c2.is_finite() && h2.is_finite());
                assert_eq!(oklch_to_rgb(l2, c2, h2), rgb);
            }
        }
    }

    #[test]
    fn hex_parsing_is_forgiving_about_syntax_only() {
        assert_eq!(parse_hex("#4c8df6"), Some([0x4C, 0x8D, 0xF6]));
        assert_eq!(parse_hex("4C8DF6"), Some([0x4C, 0x8D, 0xF6]));
        assert_eq!(parse_hex("  #4c8df6 "), Some([0x4C, 0x8D, 0xF6]));
        assert_eq!(parse_hex("#4c8df"), None);
        assert_eq!(parse_hex("#4c8dzz"), None);
        assert_eq!(parse_hex("#4c8df6ff"), None);
    }
}
