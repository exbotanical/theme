use std::fmt;

use num_traits::ToPrimitive;

use super::error::Error;

/// A color of the form `#rrggbb`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgb(pub [u8; 3]);

impl Rgb {
    /// Parses `#rrggbb` or `rrggbb`, in either case.
    pub fn parse(value: &str) -> Result<Self, Error> {
        let invalid = || Error::InvalidColor {
            value: value.to_owned(),
        };
        let hex = value.strip_prefix('#').unwrap_or(value);
        if hex.len() != 6 || !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err(invalid());
        }
        let channel =
            |index: usize| u8::from_str_radix(&hex[index..index + 2], 16).map_err(|_| invalid());
        Ok(Self([channel(0)?, channel(2)?, channel(4)?]))
    }

    /// Multiplies each channel by `factor` and rounds half away from zero, clamped to 0–255.
    #[must_use]
    pub fn scale(self, factor: f64) -> Self {
        Self(self.0.map(|channel| {
            (f64::from(channel) * factor)
                .round()
                .clamp(0.0, 255.0)
                .to_u8()
                .unwrap_or(u8::MAX)
        }))
    }

    /// Formats the channels as `r, g, b` in decimal.
    #[must_use]
    pub fn channels(self) -> String {
        let [r, g, b] = self.0;
        format!("{r}, {g}, {b}")
    }
}

impl fmt::Display for Rgb {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [r, g, b] = self.0;
        write!(formatter, "#{r:02x}{g:02x}{b:02x}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_accepts_six_hex_digits_with_or_without_a_hash() {
        let cases = [
            ("#282a36", [0x28, 0x2a, 0x36]),
            ("FF79C6", [0xff, 0x79, 0xc6]),
            ("#000000", [0, 0, 0]),
        ];
        for (value, expected) in cases {
            assert_eq!(Rgb::parse(value).unwrap(), Rgb(expected), "{value}");
        }
    }

    #[test]
    fn parse_rejects_anything_else() {
        for value in [
            "", "#", "#12345", "#1234567", "#12345g", "##12345", "#+12345", "red",
        ] {
            assert!(
                matches!(Rgb::parse(value), Err(Error::InvalidColor { .. })),
                "{value}"
            );
        }
    }

    #[test]
    fn scale_rounds_half_away_from_zero_and_clamps() {
        let cases = [
            ("#e6b2cf", 0.82, "#bd92aa"),
            ("#ff5555", 0.82, "#d14646"),
            ("#808080", 2.0, "#ffffff"),
            ("#808080", -1.0, "#000000"),
            ("#010101", 0.5, "#010101"),
        ];
        for (value, factor, expected) in cases {
            assert_eq!(
                Rgb::parse(value).unwrap().scale(factor).to_string(),
                expected,
                "{value} {factor}"
            );
        }
    }

    #[test]
    fn channels_and_display_format_the_color() {
        let color = Rgb([0x0a, 0xff, 0x00]);
        assert_eq!(
            (color.channels(), color.to_string()),
            ("10, 255, 0".to_owned(), "#0aff00".to_owned())
        );
    }
}
