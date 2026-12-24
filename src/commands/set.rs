use super::Context;
use super::render::write_outputs;
use crate::engine::error::Error;
use crate::engine::palette::Palettes;
use crate::engine::{hooks, selection};

/// Renders every target with the palette `name`, stores it as the selection, and runs the
/// `after_render` hooks and then the `after_set` hooks.
pub fn run(context: &Context, name: &str) -> Result<(), Error> {
    let palettes = Palettes::load(&context.config.palettes)?;
    let palette = palettes.get(name)?;
    write_outputs(context, &palettes, name)?;
    selection::write(&context.config.selection, name)?;
    hooks::run(&context.config.hooks.after_render, name, palette)?;
    hooks::run(&context.config.hooks.after_set, name, palette)
}
