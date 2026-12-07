//! Color parsing and conversion — the core of a color picker.
//!
//! Supported input formats:
//! - `#RGB`, `#RRGGBB`, `#RRGGBBAA`, `#AARRGGBB` (hyprland `0xAARRGGBB` too)
//! - `rgb(r, g, b)` / `rgba(r, g, b, a)` — 0-255 ints or 0-100% or 0.0-1.0 floats
//! - `hsl(h, s%, l%)` / `hsla(...)`
//! - `hsv(h, s%, v%)`
//! - `0xRRGGBB` / `0xAARRGGBB`
//!
//! Output formats: hex (#RRGGBB / #RRGGBBAA), rgb()/rgba(), hsl(), hsv().

/// Errors parsing or converting colors.
#[derive(Debug, Clone, PartialEq)]
pub enum ColorError {
    /// Unrecognized format
    BadFormat(String),
    /// Component out of range
    OutOfRange(String),
}

impl std::fmt::Display for ColorError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::BadFormat(s) => write!(f, "unrecognized color format: {s:?}"),
            Self::OutOfRange(s) => write!(f, "component out of range: {s}"),
        }
    }
}

impl std::error::Error for ColorError {}

/// An RGBA color, components 0-255, alpha 0-255.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    /// Opaque color.
    pub fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    /// Parse any supported format.
    pub fn parse(s: &str) -> Result<Self, ColorError> {
        let s = s.trim();
        if let Some(hex) = s.strip_prefix('#') {
            return parse_hex(hex);
        }
        if let Some(rest) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
            return parse_hex_prefixed(rest, true);
        }
        let lower = s.to_ascii_lowercase();
        if lower.starts_with("rgb(") || lower.starts_with("rgba(") {
            return parse_rgb(s);
        }
        if lower.starts_with("hsl(") || lower.starts_with("hsla(") {
            return parse_hsl(s);
        }
        if lower.starts_with("hsv(") || lower.starts_with("hsva(") {
            return parse_hsv(s);
        }
        Err(ColorError::BadFormat(s.to_string()))
    }

    /// Whether alpha < 255.
    pub fn is_transparent(&self) -> bool {
        self.a < 255
    }

    /// `#RRGGBB` or `#RRGGBBAA` when transparent.
    pub fn to_hex(&self) -> String {
        if self.a == 255 {
            format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
        } else {
            format!("#{:02x}{:02x}{:02x}{:02x}", self.r, self.g, self.b, self.a)
        }
    }

    /// `0xAARRGGBB` (hyprland widget color format).
    pub fn to_hypr_hex(&self) -> String {
        format!("0x{:02x}{:02x}{:02x}{:02x}", self.a, self.r, self.g, self.b)
    }

    /// `rgb(r, g, b)` or `rgba(r, g, b, a)` with 0-255 components.
    pub fn to_rgb_string(&self) -> String {
        if self.a == 255 {
            format!("rgb({}, {}, {})", self.r, self.g, self.b)
        } else {
            format!(
                "rgba({}, {}, {}, {:.2})",
                self.r,
                self.g,
                self.b,
                self.a as f64 / 255.0
            )
        }
    }

    /// `hsl(h, s%, l%)`.
    pub fn to_hsl_string(&self) -> String {
        let (h, s, l) = self.to_hsl();
        format!("hsl({:.0}, {:.1}%, {:.1}%)", h, s * 100.0, l * 100.0)
    }

    /// `hsv(h, s%, v%)`.
    pub fn to_hsv_string(&self) -> String {
        let (h, s, v) = self.to_hsv();
        format!("hsv({:.0}, {:.1}%, {:.1}%)", h, s * 100.0, v * 100.0)
    }

    /// RGB -> HSV (h in degrees 0-360, s/v in 0-1).
    pub fn to_hsv(&self) -> (f64, f64, f64) {
        let r = self.r as f64 / 255.0;
        let g = self.g as f64 / 255.0;
        let b = self.b as f64 / 255.0;
        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let d = max - min;
        let h = if d == 0.0 {
            0.0
        } else if max == r {
            60.0 * (((g - b) / d) % 6.0)
        } else if max == g {
            60.0 * ((b - r) / d + 2.0)
        } else {
            60.0 * ((r - g) / d + 4.0)
        };
        let h = if h < 0.0 { h + 360.0 } else { h };
        let s = if max == 0.0 { 0.0 } else { d / max };
        (h, s, max)
    }

    /// RGB -> HSL (h degrees, s/l 0-1).
    pub fn to_hsl(&self) -> (f64, f64, f64) {
        let (h, _, _) = self.to_hsv();
        let r = self.r as f64 / 255.0;
        let g = self.g as f64 / 255.0;
        let b = self.b as f64 / 255.0;
        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let l = (max + min) / 2.0;
        let d = max - min;
        let s = if d == 0.0 {
            0.0
        } else {
            d / (1.0 - (2.0 * l - 1.0).abs())
        };
        (h, s, l)
    }

    /// Relative luminance (WCAG), 0-1.
    pub fn luminance(&self) -> f64 {
        fn chan(c: u8) -> f64 {
            let v = c as f64 / 255.0;
            if v <= 0.03928 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        }
        0.2126 * chan(self.r) + 0.7152 * chan(self.g) + 0.0722 * chan(self.b)
    }

    /// WCAG contrast ratio vs another color, 1-21.
    pub fn contrast(&self, other: &Color) -> f64 {
        let (l1, l2) = (self.luminance(), other.luminance());
        let (hi, lo) = if l1 > l2 { (l1, l2) } else { (l2, l1) };
        (hi + 0.05) / (lo + 0.05)
    }
}

fn parse_hex(s: &str) -> Result<Color, ColorError> {
    parse_hex_prefixed(s, false)
}

/// `arrggbb` flag selects hyprland 0xAARRGGBB ordering when true.
fn parse_hex_prefixed(s: &str, aarrggbb: bool) -> Result<Color, ColorError> {
    let hex = s.strip_prefix("0x").unwrap_or(s);
    if !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(ColorError::BadFormat(format!("#{s}")));
    }
    let v = u32::from_str_radix(hex, 16).map_err(|_| ColorError::BadFormat(format!("#{s}")))?;
    let (r, g, b, a) = match hex.len() {
        3 => {
            // #RGB -> each nibble doubled
            let r = ((v >> 8) & 0xf) as u8;
            let g = ((v >> 4) & 0xf) as u8;
            let b = (v & 0xf) as u8;
            (r * 17, g * 17, b * 17, 255)
        }
        4 => {
            let r = ((v >> 12) & 0xf) as u8;
            let g = ((v >> 8) & 0xf) as u8;
            let b = ((v >> 4) & 0xf) as u8;
            let a = (v & 0xf) as u8;
            (r * 17, g * 17, b * 17, a * 17)
        }
        6 => (
            ((v >> 16) & 0xff) as u8,
            ((v >> 8) & 0xff) as u8,
            (v & 0xff) as u8,
            255,
        ),
        8 => {
            if aarrggbb {
                // 0xAARRGGBB
                (
                    ((v >> 16) & 0xff) as u8,
                    ((v >> 8) & 0xff) as u8,
                    (v & 0xff) as u8,
                    ((v >> 24) & 0xff) as u8,
                )
            } else {
                // #RRGGBBAA
                (
                    ((v >> 24) & 0xff) as u8,
                    ((v >> 16) & 0xff) as u8,
                    ((v >> 8) & 0xff) as u8,
                    (v & 0xff) as u8,
                )
            }
        }
        _ => return Err(ColorError::BadFormat(format!("#{s}"))),
    };
    Ok(Color { r, g, b, a })
}

/// Split `name(a, b, c[, d])` args handling % and floats.
fn fn_args(s: &str) -> Result<Vec<String>, ColorError> {
    let open = s
        .find('(')
        .ok_or_else(|| ColorError::BadFormat(s.to_string()))?;
    let close = s
        .rfind(')')
        .ok_or_else(|| ColorError::BadFormat(s.to_string()))?;
    if close <= open {
        return Err(ColorError::BadFormat(s.to_string()));
    }
    let inner = &s[open + 1..close];
    Ok(inner.split(',').map(|p| p.trim().to_string()).collect())
}

fn channel_u8(v: &str) -> Result<u8, ColorError> {
    if let Some(pct) = v.strip_suffix('%') {
        let f: f64 = pct
            .trim()
            .parse()
            .map_err(|_| ColorError::BadFormat(v.into()))?;
        if !(0.0..=100.0).contains(&f) {
            return Err(ColorError::OutOfRange(v.into()));
        }
        return Ok((f * 255.0 / 100.0).round() as u8);
    }
    if let Some(f) = v.strip_suffix('f').or_else(|| v.strip_suffix('F')) {
        // 0-1 float
        let f: f64 = f.parse().map_err(|_| ColorError::BadFormat(v.into()))?;
        if !(0.0..=1.0).contains(&f) {
            return Err(ColorError::OutOfRange(v.into()));
        }
        return Ok((f * 255.0).round() as u8);
    }
    if v.contains('.') {
        let f: f64 = v.parse().map_err(|_| ColorError::BadFormat(v.into()))?;
        if !(0.0..=1.0).contains(&f) {
            return Err(ColorError::OutOfRange(format!(
                "{v} (float channels must be 0-1)"
            )));
        }
        return Ok((f * 255.0).round() as u8);
    }
    let n: u32 = v.parse().map_err(|_| ColorError::BadFormat(v.into()))?;
    if n > 255 {
        return Err(ColorError::OutOfRange(v.into()));
    }
    Ok(n as u8)
}

fn alpha_u8(v: Option<&str>) -> Result<u8, ColorError> {
    match v {
        None => Ok(255),
        Some(s) => {
            if let Some(pct) = s.strip_suffix('%') {
                let f: f64 = pct
                    .trim()
                    .parse()
                    .map_err(|_| ColorError::BadFormat(s.into()))?;
                return Ok((f.clamp(0.0, 100.0) * 255.0 / 100.0).round() as u8);
            }
            let f: f64 = s.parse().map_err(|_| ColorError::BadFormat(s.into()))?;
            if f <= 1.0 {
                Ok((f * 255.0).round() as u8)
            } else if f <= 255.0 {
                Ok(f.round() as u8)
            } else {
                Err(ColorError::OutOfRange(s.into()))
            }
        }
    }
}

fn hue_deg(v: &str) -> Result<f64, ColorError> {
    let s = v.trim().trim_end_matches("deg").trim();
    let h: f64 = s.parse().map_err(|_| ColorError::BadFormat(v.into()))?;
    Ok(h.rem_euclid(360.0))
}

fn pct_or_frac(v: &str) -> Result<f64, ColorError> {
    if let Some(p) = v.strip_suffix('%') {
        let f: f64 = p
            .trim()
            .parse()
            .map_err(|_| ColorError::BadFormat(v.into()))?;
        return Ok(f / 100.0);
    }
    let f: f64 = v.parse().map_err(|_| ColorError::BadFormat(v.into()))?;
    Ok(if f > 1.0 { f / 100.0 } else { f })
}

fn parse_rgb(s: &str) -> Result<Color, ColorError> {
    let args = fn_args(s)?;
    if args.len() < 3 || args.len() > 4 {
        return Err(ColorError::BadFormat(s.to_string()));
    }
    Ok(Color {
        r: channel_u8(&args[0])?,
        g: channel_u8(&args[1])?,
        b: channel_u8(&args[2])?,
        a: alpha_u8(args.get(3).map(String::as_str))?,
    })
}

/// HSV -> RGB.
fn hsv_to_rgb(h: f64, s: f64, v: f64) -> (u8, u8, u8) {
    let c = v * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = v - c;
    let (r, g, b) = match (h / 60.0) as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    (
        ((r + m) * 255.0).round() as u8,
        ((g + m) * 255.0).round() as u8,
        ((b + m) * 255.0).round() as u8,
    )
}

/// HSL -> RGB.
fn hsl_to_rgb(h: f64, s: f64, l: f64) -> (u8, u8, u8) {
    let v = if l <= 0.5 {
        l * (1.0 + s)
    } else {
        l + s - l * s
    };
    let sv = if l == 0.0 { 0.0 } else { 2.0 * (1.0 - l / v) };
    hsv_to_rgb(h, sv.clamp(0.0, 1.0), v)
}

fn parse_hsl(s: &str) -> Result<Color, ColorError> {
    let args = fn_args(s)?;
    if args.len() < 3 || args.len() > 4 {
        return Err(ColorError::BadFormat(s.to_string()));
    }
    let h = hue_deg(&args[0])?;
    let s_ = pct_or_frac(&args[1])?.clamp(0.0, 1.0);
    let l = pct_or_frac(&args[2])?.clamp(0.0, 1.0);
    let (r, g, b) = hsl_to_rgb(h, s_, l);
    Ok(Color {
        r,
        g,
        b,
        a: alpha_u8(args.get(3).map(String::as_str))?,
    })
}

fn parse_hsv(s: &str) -> Result<Color, ColorError> {
    let args = fn_args(s)?;
    if args.len() < 3 || args.len() > 4 {
        return Err(ColorError::BadFormat(s.to_string()));
    }
    let h = hue_deg(&args[0])?;
    let s_ = pct_or_frac(&args[1])?.clamp(0.0, 1.0);
    let v = pct_or_frac(&args[2])?.clamp(0.0, 1.0);
    let (r, g, b) = hsv_to_rgb(h, s_, v);
    Ok(Color {
        r,
        g,
        b,
        a: alpha_u8(args.get(3).map(String::as_str))?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_hex() {
        assert_eq!(Color::parse("#ff0000").unwrap(), Color::rgb(255, 0, 0));
        assert_eq!(Color::parse("#f00").unwrap(), Color::rgb(255, 0, 0));
        assert_eq!(Color::parse("#ff000080").unwrap().a, 0x80);
        // 0xAARRGGBB hyprland format
        let c = Color::parse("0x80ff0000").unwrap();
        assert_eq!((c.r, c.g, c.b, c.a), (255, 0, 0, 0x80));
        assert_eq!(Color::parse("0xff0000").unwrap(), Color::rgb(255, 0, 0));
    }

    #[test]
    fn parses_rgb() {
        assert_eq!(
            Color::parse("rgb(255, 0, 0)").unwrap(),
            Color::rgb(255, 0, 0)
        );
        assert_eq!(
            Color::parse("rgb(100%, 0%, 0%)").unwrap(),
            Color::rgb(255, 0, 0)
        );
        let c = Color::parse("rgba(255, 0, 0, 0.5)").unwrap();
        assert_eq!(c.a, 128);
    }

    #[test]
    fn parses_hsl_hsv() {
        // pure red in both
        assert_eq!(
            Color::parse("hsl(0, 100%, 50%)").unwrap(),
            Color::rgb(255, 0, 0)
        );
        assert_eq!(
            Color::parse("hsv(0, 100%, 100%)").unwrap(),
            Color::rgb(255, 0, 0)
        );
        // blue-ish sanity
        let b = Color::parse("hsl(240, 100%, 50%)").unwrap();
        assert_eq!(b, Color::rgb(0, 0, 255));
    }

    #[test]
    fn conversions() {
        let c = Color::rgb(255, 0, 0);
        assert_eq!(c.to_hex(), "#ff0000");
        assert_eq!(c.to_hypr_hex(), "0xffff0000");
        let (h, _, _) = c.to_hsv();
        assert!((h - 0.0).abs() < 0.01);
        // roundtrip hsl
        let c2 = Color::parse("hsl(120, 100%, 25%)").unwrap();
        assert_eq!(c2, Color::rgb(0, 128, 0));
    }

    #[test]
    fn contrast_and_luminance() {
        let black = Color::rgb(0, 0, 0);
        let white = Color::rgb(255, 255, 255);
        assert!((black.contrast(&white) - 21.0).abs() < 0.01);
        assert!(white.luminance() > black.luminance());
    }

    #[test]
    fn rejects_bad() {
        assert!(Color::parse("notacolor").is_err());
        assert!(Color::parse("#12").is_err());
        assert!(Color::parse("rgb(999,0,0)").is_err());
        assert!(Color::parse("rgb(1.5,0,0)").is_err()); // float >1 out of range
    }
}
