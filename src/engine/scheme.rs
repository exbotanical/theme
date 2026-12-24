use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use super::color::Rgb;
use super::error::Error;

const BASE16: [&str; 16] = [
    "base00", "base01", "base02", "base03", "base04", "base05", "base06", "base07", "base08",
    "base09", "base0a", "base0b", "base0c", "base0d", "base0e", "base0f",
];

/// The base16 color that stands in for each base24 color a scheme lacks, from the base24
/// styling guide.
const BASE24_FALLBACKS: [(&str, &str); 8] = [
    ("base10", "base00"),
    ("base11", "base00"),
    ("base12", "base08"),
    ("base13", "base0a"),
    ("base14", "base0b"),
    ("base15", "base0c"),
    ("base16", "base0d"),
    ("base17", "base0e"),
];

/// A base16 or base24 scheme with all 24 colors, each as lowercase `#rrggbb`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Scheme {
    pub system: String,
    pub name: Option<String>,
    pub author: Option<String>,
    pub variant: Option<String>,
    #[serde(flatten)]
    pub colors: BTreeMap<String, String>,
}

/// The current tinted-theming layout nests the colors under `palette`; the older one puts
/// `scheme`, `author`, and the colors at the top level.
#[derive(Deserialize)]
struct RawScheme {
    system: Option<String>,
    name: Option<String>,
    scheme: Option<String>,
    author: Option<String>,
    variant: Option<String>,
    palette: Option<BTreeMap<String, String>>,
    #[serde(flatten)]
    rest: BTreeMap<String, yaml_serde::Value>,
}

/// Parses the YAML `text` of the scheme file `path`.
pub fn parse(path: &Path, text: &str) -> Result<Scheme, Error> {
    let raw: RawScheme = yaml_serde::from_str(text).map_err(|source| Error::SchemeParse {
        path: path.to_path_buf(),
        source,
    })?;
    let top_level = raw
        .rest
        .into_iter()
        .filter_map(|(key, value)| value.as_str().map(|value| (key, value.to_owned())));
    let given = raw.palette.unwrap_or_else(|| top_level.collect());
    let given: BTreeMap<String, String> = given
        .into_iter()
        .map(|(key, value)| (key.to_ascii_lowercase(), value))
        .collect();
    let system = raw.system.unwrap_or_else(|| {
        if given.contains_key("base10") {
            "base24"
        } else {
            "base16"
        }
        .to_owned()
    });
    Ok(Scheme {
        system,
        name: raw.name.or(raw.scheme),
        author: raw.author,
        variant: raw.variant,
        colors: colors(&given)?,
    })
}

fn colors(given: &BTreeMap<String, String>) -> Result<BTreeMap<String, String>, Error> {
    let mut colors = BTreeMap::new();
    for key in BASE16 {
        let value = given.get(key).ok_or_else(|| Error::MissingSchemeColor {
            key: key.to_owned(),
        })?;
        colors.insert(key.to_owned(), Rgb::parse(value)?.to_string());
    }
    for (key, fallback) in BASE24_FALLBACKS {
        let value = match given.get(key) {
            Some(value) => Rgb::parse(value)?.to_string(),
            None => colors[fallback].clone(),
        };
        colors.insert(key.to_owned(), value);
    }
    Ok(colors)
}

#[cfg(test)]
mod tests {
    use std::fmt::Write as _;

    use super::*;

    fn base16_lines(indent: &str) -> String {
        let mut lines = String::new();
        for (index, key) in BASE16.iter().enumerate() {
            let key = key.to_ascii_uppercase().replace("BASE", "base");
            writeln!(lines, "{indent}{key}: \"#0000{index:02X}\"").unwrap();
        }
        lines
    }

    #[test]
    fn a_base16_scheme_fills_the_base24_colors_from_the_fallbacks() {
        let text = format!(
            "system: \"base16\"\nname: \"N\"\nauthor: \"A\"\nvariant: \"dark\"\npalette:\n{}",
            base16_lines("  ")
        );
        let scheme = parse(Path::new("s.yaml"), &text).unwrap();
        assert_eq!(
            (
                scheme.system.as_str(),
                scheme.name.as_deref(),
                scheme.author.as_deref(),
                scheme.variant.as_deref()
            ),
            ("base16", Some("N"), Some("A"), Some("dark"))
        );
        let expected = [
            ("base0a", "#00000a"),
            ("base10", "#000000"),
            ("base11", "#000000"),
            ("base12", "#000008"),
            ("base17", "#00000e"),
        ];
        for (key, value) in expected {
            assert_eq!(scheme.colors[key], value, "{key}");
        }
        assert_eq!(scheme.colors.len(), 24);
    }

    #[test]
    fn a_base24_scheme_keeps_its_own_colors_and_infers_its_system() {
        let text = format!(
            "palette:\n{}  base10: \"#ABCDEF\"\n  base17: \"123456\"\n",
            base16_lines("  ")
        );
        let scheme = parse(Path::new("s.yaml"), &text).unwrap();
        assert_eq!(
            (
                scheme.system.as_str(),
                scheme.colors["base10"].as_str(),
                scheme.colors["base17"].as_str()
            ),
            ("base24", "#abcdef", "#123456")
        );
        assert_eq!(scheme.colors["base12"], "#000008");
    }

    #[test]
    fn the_older_layout_reads_the_name_and_colors_from_the_top_level() {
        let text = format!("scheme: \"Old\"\n{}", base16_lines("").replace('#', ""));
        let scheme = parse(Path::new("s.yaml"), &text).unwrap();
        assert_eq!(
            (
                scheme.name.as_deref(),
                scheme.author.as_deref(),
                scheme.colors["base0f"].as_str()
            ),
            (Some("Old"), None, "#00000f")
        );
    }

    #[test]
    fn missing_or_invalid_colors_and_invalid_yaml_are_errors() {
        let lines = base16_lines("  ");
        let (_, missing) = lines.split_once('\n').unwrap();
        assert!(matches!(
            parse(Path::new("s"), &format!("palette:\n{missing}")),
            Err(Error::MissingSchemeColor { .. })
        ));
        let invalid = base16_lines("  ").replace("#000003", "nope");
        assert!(matches!(
            parse(Path::new("s"), &format!("palette:\n{invalid}")),
            Err(Error::InvalidColor { .. })
        ));
        assert!(matches!(
            parse(Path::new("s"), "palette: [1, 2"),
            Err(Error::SchemeParse { .. })
        ));
    }
}
