use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use minijinja::value::Serde;
use minijinja::{Value, context};

use super::Context;
use crate::engine::error::Error;
use crate::engine::{output, scheme, template};

/// Writes the palette `name` by rendering the import template with the scheme file at `path`.
/// The context is the palette's `name` and the `scheme`: its `system`, `name`, `author`,
/// `variant`, and colors `base00` to `base17`. An existing palette is never replaced.
pub fn run(context: &Context, path: &Path, name: &str, out: &mut impl Write) -> Result<(), Error> {
    let template_path = context
        .config
        .import_template
        .as_ref()
        .ok_or(Error::NoImportTemplate)?;
    let destination = destination(&context.config.palettes, name)?;
    let scheme_text = fs::read_to_string(path).map_err(|source| Error::Read {
        path: path.to_path_buf(),
        source,
    })?;
    let scheme = scheme::parse(path, &scheme_text)?;
    let source = fs::read_to_string(template_path).map_err(|source| Error::Read {
        path: template_path.clone(),
        source,
    })?;
    let environment = template::environment(&context.config.syntax)?;
    let text = environment
        .render_named_str(
            &template_path.to_string_lossy(),
            &source,
            context! { name => name, scheme => Value::from(Serde(&scheme)) },
        )
        .map_err(|source| Error::Render {
            path: template_path.clone(),
            source,
        })?;
    toml::from_str::<toml::Table>(&text).map_err(Error::ImportParse)?;
    output::write_atomic(&destination, text.as_bytes())?;
    writeln!(out, "wrote {}", destination.display()).map_err(Error::Stdout)
}

/// The file of a new palette: a name of letters, digits, `.`, `_`, and `-` that starts with a
/// letter or digit, and names no existing palette.
fn destination(dir: &Path, name: &str) -> Result<PathBuf, Error> {
    let valid = name.starts_with(|first: char| first.is_ascii_alphanumeric())
        && name.chars().all(|character| {
            character.is_ascii_alphanumeric() || matches!(character, '.' | '_' | '-')
        });
    if !valid {
        return Err(Error::InvalidName {
            name: name.to_owned(),
        });
    }
    let path = dir.join(format!("{name}.toml"));
    if path.exists() {
        return Err(Error::PaletteExists { path });
    }
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn destination_accepts_only_new_file_safe_names() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("taken.toml"), "").unwrap();
        assert_eq!(
            destination(dir.path(), "a1.b_c-d").unwrap(),
            dir.path().join("a1.b_c-d.toml")
        );
        for name in ["", ".hidden", "-x", "a/b", "../up", "sp ace"] {
            assert!(
                matches!(
                    destination(dir.path(), name),
                    Err(Error::InvalidName { .. })
                ),
                "{name:?}"
            );
        }
        assert!(matches!(
            destination(dir.path(), "taken"),
            Err(Error::PaletteExists { .. })
        ));
    }
}
