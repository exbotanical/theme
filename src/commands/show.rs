use std::io::Write;

use super::Context;
use crate::engine::error::Error;
use crate::engine::palette::Palettes;

/// Prints the resolved palette `name`, or every resolved palette by name, as JSON.
pub fn run(context: &Context, name: Option<&str>, out: &mut impl Write) -> Result<(), Error> {
    let palettes = Palettes::load(&context.config.palettes)?;
    let json = match name {
        Some(name) => serde_json::to_string_pretty(palettes.get(name)?),
        None => serde_json::to_string_pretty(palettes.resolved()),
    }
    .map_err(Error::Json)?;
    writeln!(out, "{json}").map_err(Error::Stdout)
}
