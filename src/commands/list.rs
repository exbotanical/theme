use std::io::Write;

use super::Context;
use crate::engine::error::Error;
use crate::engine::palette::Palettes;

/// Prints the name of each palette, one per line, in name order.
pub fn run(context: &Context, out: &mut impl Write) -> Result<(), Error> {
    let palettes = Palettes::load(&context.config.palettes)?;
    for name in palettes.names() {
        writeln!(out, "{name}").map_err(Error::Stdout)?;
    }
    Ok(())
}
