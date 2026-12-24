use std::fs;

use toml_edit::DocumentMut;

use super::Context;
use crate::engine::error::Error;
use crate::engine::palette::Palettes;
use crate::engine::{edit, output};

/// Sets the string at each dotted key of `values` in the file of the palette `name`, keeping the
/// file's formatting and comments, and writes the file once. An edit that leaves a palette
/// unresolvable is not written.
pub fn run(context: &Context, name: &str, values: &[(&str, &str)]) -> Result<(), Error> {
    let palettes = Palettes::load(&context.config.palettes)?;
    let path = palettes.path(name)?;
    let text = fs::read_to_string(&path).map_err(|source| Error::Read {
        path: path.clone(),
        source,
    })?;
    let mut document = text
        .parse::<DocumentMut>()
        .map_err(|source| Error::EditParse {
            path: path.clone(),
            source,
        })?;
    for (key, value) in values {
        edit::put(&mut document, key, value)?;
    }
    let edited = document.to_string();
    let table = toml::from_str(&edited).map_err(|source| Error::PaletteParse {
        name: name.to_owned(),
        source,
    })?;
    palettes.with(name, table)?;
    output::write_atomic(&path, edited.as_bytes())
}
