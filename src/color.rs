//! Straight-alpha sRGB colour type and WCAG 2.x colour maths.

use crate::error::ColorError;
use ouro_runtime::error::Trace;

/// Straight-alpha sRGB colour, 4 bytes.
///
/// Derives `Clone, Copy` (4-byte value type), `Debug` (errors, log fields) and
/// `PartialEq, Eq` (tests, override diffing). Nothing else (CORE-004 S4).
///
/// ```
/// use ouro_theme::Rgba;
///
/// let ink = Rgba::parse("#171918").expect("valid hex");
/// assert_eq!(ink, Rgba::hex(0x171918));
/// assert_eq!(ink.with_alpha(0.90), Rgba::new(23, 25, 24, 230));
/// ```
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Rgba {
    /// Red channel (`0..=255`).
    pub r: u8,
    /// Green channel (`0..=255`).
    pub g: u8,
    /// Blue channel (`0..=255`).
    pub b: u8,
    /// Straight alpha channel (`0..=255`).
    pub a: u8,
}

impl Rgba {
    /// Fully transparent black (`#00000000`).
    pub const TRANSPARENT: Self = Self::new(0, 0, 0, 0);

    /// Constructs a colour from raw `u8` channels.
    ///
    /// ```
    /// use ouro_theme::Rgba;
    ///
    /// let c = Rgba::new(255, 221, 0, 255);
    /// assert_eq!(c, Rgba::hex(0xFFDD00));
    /// ```
    #[must_use]
    pub const fn new(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    /// Constructs an opaque colour from `0xRRGGBB`.
    ///
    /// ```
    /// use ouro_theme::Rgba;
    ///
    /// let accent = Rgba::hex(0xFFDD00);
    /// assert_eq!((accent.r, accent.g, accent.b, accent.a), (0xFF, 0xDD, 0x00, 0xFF));
    /// ```
    #[must_use]
    pub const fn hex(rgb: u32) -> Self {
        Self {
            r: ((rgb >> 16) & 0xFF) as u8,
            g: ((rgb >> 8) & 0xFF) as u8,
            b: (rgb & 0xFF) as u8,
            a: 255,
        }
    }

    /// Parses `#rgb`, `#rgba`, `#rrggbb` or `#rrggbbaa`.
    ///
    /// ```
    /// use ouro_theme::Rgba;
    ///
    /// assert_eq!(Rgba::parse("#f0a").ok(), Some(Rgba::new(0xFF, 0x00, 0xAA, 0xFF)));
    /// assert_eq!(Rgba::parse("#171918E6").ok(), Some(Rgba::new(23, 25, 24, 230)));
    /// assert!(Rgba::parse("171918").is_err());
    /// ```
    pub fn parse(s: &str) -> Result<Self, ColorError> {
        let bytes = s.as_bytes();
        if bytes.first() != Some(&b'#') {
            return Err(ColorError::MissingHash {
                input: s.to_owned(),
                trace: Trace::capture(),
            });
        }
        let hex = bytes.get(1..).unwrap_or(&[]);
        match hex.len() {
            3 => {
                let r = parse_hex_nibble(s, hex, 0)? * 17;
                let g = parse_hex_nibble(s, hex, 1)? * 17;
                let b = parse_hex_nibble(s, hex, 2)? * 17;
                Ok(Self::new(r, g, b, 255))
            }
            4 => {
                let r = parse_hex_nibble(s, hex, 0)? * 17;
                let g = parse_hex_nibble(s, hex, 1)? * 17;
                let b = parse_hex_nibble(s, hex, 2)? * 17;
                let a = parse_hex_nibble(s, hex, 3)? * 17;
                Ok(Self::new(r, g, b, a))
            }
            6 => {
                let r = parse_hex_byte(s, hex, 0)?;
                let g = parse_hex_byte(s, hex, 2)?;
                let b = parse_hex_byte(s, hex, 4)?;
                Ok(Self::new(r, g, b, 255))
            }
            8 => {
                let r = parse_hex_byte(s, hex, 0)?;
                let g = parse_hex_byte(s, hex, 2)?;
                let b = parse_hex_byte(s, hex, 4)?;
                let a = parse_hex_byte(s, hex, 6)?;
                Ok(Self::new(r, g, b, a))
            }
            len => Err(ColorError::InvalidLength {
                input: s.to_owned(),
                len,
                trace: Trace::capture(),
            }),
        }
    }

    /// Returns a copy of `self` with alpha set to `round(a.clamp(0.0, 1.0) * 255.0)`.
    ///
    /// Non-finite values clamp to `0`.
    ///
    /// ```
    /// use ouro_theme::Rgba;
    ///
    /// let half = Rgba::hex(0xFAF9F6).with_alpha(0.5);
    /// assert_eq!(half.a, 128);
    /// ```
    #[must_use]
    pub fn with_alpha(self, a: f32) -> Self {
        let clamped = if a.is_finite() {
            a.clamp(0.0, 1.0)
        } else {
            0.0
        };
        Self {
            a: (clamped * 255.0).round() as u8,
            ..self
        }
    }

    /// Converts to straight-alpha sRGB floats in `0.0..=1.0` (`liquid_rust::Color`, `iced::Color`).
    ///
    /// ```
    /// use ouro_theme::Rgba;
    ///
    /// let [r, g, b, a] = Rgba::new(255, 0, 0, 255).to_srgb_f32();
    /// assert_eq!((r, g, b, a), (1.0, 0.0, 0.0, 1.0));
    /// ```
    #[must_use]
    pub fn to_srgb_f32(self) -> [f32; 4] {
        [
            f32::from(self.r) / 255.0,
            f32::from(self.g) / 255.0,
            f32::from(self.b) / 255.0,
            f32::from(self.a) / 255.0,
        ]
    }

    /// Converts to linear premultiplied-alpha floats for wgpu uniforms.
    ///
    /// ```
    /// use ouro_theme::Rgba;
    ///
    /// let premul = Rgba::new(255, 255, 255, 0).to_linear_premul();
    /// assert_eq!(premul, [0.0, 0.0, 0.0, 0.0]);
    /// ```
    #[must_use]
    pub fn to_linear_premul(self) -> [f32; 4] {
        let [r, g, b, a] = self.to_srgb_f32();
        [
            srgb_to_linear(r) * a,
            srgb_to_linear(g) * a,
            srgb_to_linear(b) * a,
            a,
        ]
    }

    /// Porter-Duff source-over compositing of `self` over `below` in straight-alpha sRGB.
    ///
    /// ```
    /// use ouro_theme::Rgba;
    ///
    /// let white = Rgba::hex(0xFFFFFF);
    /// let ink = Rgba::hex(0x171918);
    /// assert_eq!(ink.over(white), ink);
    /// assert_eq!(Rgba::TRANSPARENT.over(white), white);
    /// ```
    #[must_use]
    pub fn over(self, below: Self) -> Self {
        let [sr, sg, sb, sa] = self.to_srgb_f32();
        let [dr, dg, db, da] = below.to_srgb_f32();
        let out_a = sa + da * (1.0 - sa);
        if out_a <= 0.0 {
            return Self::TRANSPARENT;
        }
        let inv = 1.0 - sa;
        let blend = |s: f32, d: f32| (((s * sa + d * da * inv) / out_a) * 255.0).round() as u8;
        Self::new(
            blend(sr, dr),
            blend(sg, dg),
            blend(sb, db),
            (out_a * 255.0).round() as u8,
        )
    }

    /// WCAG 2.x relative luminance of the RGB channels in `0.0..=1.0`.
    ///
    /// ```
    /// use ouro_theme::Rgba;
    ///
    /// assert_eq!(Rgba::hex(0x000000).relative_luminance(), 0.0);
    /// assert!((Rgba::hex(0xFFFFFF).relative_luminance() - 1.0).abs() < 1e-6);
    /// ```
    #[must_use]
    pub fn relative_luminance(self) -> f32 {
        let [r, g, b, _] = self.to_srgb_f32();
        0.2126 * srgb_to_linear(r) + 0.7152 * srgb_to_linear(g) + 0.0722 * srgb_to_linear(b)
    }

    /// WCAG 2.x contrast ratio between `self` and `other` in `1.0..=21.0`.
    ///
    /// ```
    /// use ouro_theme::Rgba;
    ///
    /// let ratio = Rgba::hex(0x000000).contrast(Rgba::hex(0xFFFFFF));
    /// assert!((ratio - 21.0).abs() < 0.01);
    /// ```
    #[must_use]
    pub fn contrast(self, other: Self) -> f32 {
        let l1 = self.relative_luminance();
        let l2 = other.relative_luminance();
        let (hi, lo) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
        (hi + 0.05) / (lo + 0.05)
    }

    /// Formats as `#RRGGBB` when opaque, or `#RRGGBBAA` otherwise.
    ///
    /// ```
    /// use ouro_theme::Rgba;
    ///
    /// assert_eq!(Rgba::hex(0x171918).format_hex(), "#171918");
    /// assert_eq!(Rgba::hex(0x171918).with_alpha(0.90).format_hex(), "#171918E6");
    /// ```
    #[must_use]
    pub fn format_hex(self) -> String {
        if self.a == 255 {
            format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
        } else {
            format!("#{:02X}{:02X}{:02X}{:02X}", self.r, self.g, self.b, self.a)
        }
    }
}

fn srgb_to_linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn parse_hex_nibble(full: &str, hex: &[u8], idx: usize) -> Result<u8, ColorError> {
    let Some(&b) = hex.get(idx) else {
        return Err(ColorError::InvalidLength {
            input: full.to_owned(),
            len: hex.len(),
            trace: Trace::capture(),
        });
    };
    match b {
        b'0'..=b'9' => Ok(b - b'0'),
        b'a'..=b'f' => Ok(b - b'a' + 10),
        b'A'..=b'F' => Ok(b - b'A' + 10),
        byte => Err(ColorError::InvalidHexDigit {
            input: full.to_owned(),
            offset: idx + 1,
            byte,
            trace: Trace::capture(),
        }),
    }
}

fn parse_hex_byte(full: &str, hex: &[u8], idx: usize) -> Result<u8, ColorError> {
    let hi = parse_hex_nibble(full, hex, idx)?;
    let lo = parse_hex_nibble(full, hex, idx + 1)?;
    Ok((hi << 4) | lo)
}
