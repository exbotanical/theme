use std::io::Write;

use super::Context;
use crate::engine::error::Error;
use crate::engine::palette::Palettes;
use crate::engine::{hooks, render, selection, template};

/// Renders every target with the selected palette, then runs the `after_render` hooks. A stored
/// name that names no palette is reported on `warnings` and replaced by the default palette.
pub fn run(context: &Context, warnings: &mut impl Write) -> Result<(), Error> {
    let palettes = Palettes::load(&context.config.palettes)?;
    let selection = selection::choose(selection::read(&context.config.selection)?, &palettes)?;
    if let Some(replaced) = &selection.replaced {
        writeln!(
            warnings,
            "theme: no palette {replaced}; using {}",
            selection.name
        )
        .map_err(Error::Stdout)?;
    }
    write_outputs(context, &palettes, &selection.name)?;
    hooks::run(
        &context.config.hooks.after_render,
        &selection.name,
        palettes.get(&selection.name)?,
    )
}

/// Renders every target with the palette `name` and writes the outputs once all of them render.
pub fn write_outputs(context: &Context, palettes: &Palettes, name: &str) -> Result<(), Error> {
    let environment = template::environment(&context.config.syntax)?;
    let jobs = render::jobs(&context.config.targets)?;
    let rendered = render::render(&environment, &jobs, &render::context(name, palettes)?)?;
    render::write(
        &rendered,
        &context.dirs.home,
        context.config.follow_symlinks,
    )
}
