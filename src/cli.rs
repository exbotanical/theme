use std::error::Error as _;
use std::io;
use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};

use crate::commands::{self, Context};
use crate::engine::error::Error;

#[derive(Debug, Parser)]
#[command(version, about)]
struct Cli {
    /// The configuration file, in place of theme/config.toml in the configuration directory
    #[arg(long, global = true, value_name = "PATH")]
    config: Option<PathBuf>,

    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Prints the name of each palette
    List,
    /// Prints a resolved palette, or every resolved palette, as JSON
    Show { name: Option<String> },
    /// Renders every target with the selected palette and runs the `after_render` hooks
    Render,
    /// Renders every target with a palette, selects it, and runs the hooks
    Set { name: String },
    /// Sets a string at a dotted key in a palette's file
    Put {
        name: String,
        key: String,
        value: String,
    },
    /// Writes a new palette from a base16 or base24 scheme through the import template
    Import { scheme: PathBuf, name: String },
    /// Serves the palette lab, a page that edits, previews, and applies palettes, on 127.0.0.1
    Lab {
        /// The port on 127.0.0.1
        #[arg(long, default_value_t = 8341)]
        port: u16,
        /// A host name, besides 127.0.0.1 and localhost, at which a proxy on port 80 serves the lab
        #[arg(long = "host", value_name = "NAME")]
        hosts: Vec<String>,
    },
}

/// Parses the arguments and runs the command. Errors print to standard error with their causes
/// and exit with status 1; usage errors exit with status 2.
pub fn run() -> ExitCode {
    let cli = Cli::parse();
    match execute(cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("theme: {}", report(&error));
            ExitCode::FAILURE
        }
    }
}

fn execute(cli: Cli) -> Result<(), Error> {
    let context = Context::load(cli.config.as_deref())?;
    let mut stdout = io::stdout().lock();
    match cli.command {
        Command::List => commands::list::run(&context, &mut stdout),
        Command::Show { name } => commands::show::run(&context, name.as_deref(), &mut stdout),
        Command::Render => commands::render::run(&context, &mut io::stderr()),
        Command::Set { name } => commands::set::run(&context, &name),
        Command::Put { name, key, value } => {
            commands::put::run(&context, &name, &[(key.as_str(), value.as_str())])
        }
        Command::Import { scheme, name } => {
            commands::import::run(&context, &scheme, &name, &mut stdout)
        }
        Command::Lab { port, hosts } => commands::lab::run(cli.config.as_deref(), port, &hosts),
    }
}

/// Joins the error and each of its sources with `: `.
pub fn report(error: &Error) -> String {
    let mut message = error.to_string();
    let mut source = error.source();
    while let Some(cause) = source {
        message.push_str(": ");
        message.push_str(&cause.to_string());
        source = cause.source();
    }
    message
}
