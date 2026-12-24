//! Renders templates with TOML color palettes and switches between palettes.

mod cli;
mod commands;
mod engine;
mod web;

use std::process::ExitCode;

fn main() -> ExitCode {
    cli::run()
}
