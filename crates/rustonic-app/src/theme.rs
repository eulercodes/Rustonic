//! Design tokens. Keep in sync with `assets/design-tokens.json` and `docs/design-system.md`.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgb(pub u8, pub u8, pub u8);

pub const BACKGROUND: Rgb = Rgb(0x17, 0x19, 0x1C);
pub const SURFACE: Rgb = Rgb(0x1F, 0x22, 0x26);
pub const SURFACE_RAISED: Rgb = Rgb(0x27, 0x2B, 0x30);
pub const BORDER: Rgb = Rgb(0x3A, 0x40, 0x46);
pub const TEXT: Rgb = Rgb(0xD9, 0xDE, 0xE2);
pub const TEXT_MUTED: Rgb = Rgb(0x9A, 0xA1, 0xA8);
pub const ACCENT: Rgb = Rgb(0xCE, 0x75, 0x46);
pub const SUCCESS: Rgb = Rgb(0x7B, 0xBF, 0x8E);
pub const WARNING: Rgb = Rgb(0xE0, 0xB0, 0x4F);
pub const DANGER: Rgb = Rgb(0xE2, 0x6D, 0x6D);

fn linear(channel: u8) -> f64 {
    let c = f64::from(channel) / 255.0;
    if c <= 0.03928 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn luminance(c: Rgb) -> f64 {
    0.2126 * linear(c.0) + 0.7152 * linear(c.1) + 0.0722 * linear(c.2)
}

/// WCAG contrast ratio between two colours.
pub fn contrast_ratio(a: Rgb, b: Rgb) -> f64 {
    let (la, lb) = (luminance(a), luminance(b));
    let (hi, lo) = if la > lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_meets_wcag_aa_on_every_surface() {
        for bg in [BACKGROUND, SURFACE, SURFACE_RAISED] {
            assert!(contrast_ratio(TEXT, bg) >= 7.0, "TEXT on {bg:?}");
            assert!(
                contrast_ratio(TEXT_MUTED, bg) >= 4.5,
                "TEXT_MUTED on {bg:?}"
            );
        }
    }

    #[test]
    fn accent_and_status_colours_are_legible_on_the_background() {
        for fg in [ACCENT, SUCCESS, WARNING, DANGER] {
            assert!(contrast_ratio(fg, BACKGROUND) >= 4.5, "{fg:?}");
        }
    }
}
