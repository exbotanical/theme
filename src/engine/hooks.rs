use std::env;
use std::io::Write;
use std::process::{self, Stdio};

use tempfile::NamedTempFile;
use toml::Table;

use super::config::Command;
use super::error::Error;

/// Runs each command in order with `THEME_NAME` set to the palette's name and `THEME_PALETTE` to
/// a JSON file of the resolved palette; the first command that fails stops the run.
pub fn run(commands: &[Command], name: &str, palette: &Table) -> Result<(), Error> {
    if commands.is_empty() {
        return Ok(());
    }
    let json = palette_file(palette)?;
    for command in commands {
        let spawn_error = |source| Error::HookSpawn {
            program: command.program.clone(),
            source,
        };
        let status = process::Command::new(&command.program)
            .args(&command.args)
            .env("THEME_NAME", name)
            .env("THEME_PALETTE", json.path())
            .stdin(Stdio::null())
            .status()
            .map_err(spawn_error)?;
        if !status.success() {
            return Err(Error::HookFailed {
                program: command.program.clone(),
                status,
            });
        }
    }
    Ok(())
}

fn palette_file(palette: &Table) -> Result<NamedTempFile, Error> {
    let write_error = |source| Error::Write {
        path: env::temp_dir(),
        source,
    };
    let mut file = NamedTempFile::new().map_err(write_error)?;
    serde_json::to_writer_pretty(&mut file, palette).map_err(Error::Json)?;
    file.flush().map_err(write_error)?;
    Ok(file)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use super::*;

    fn command(program: &str, args: &[&str]) -> Command {
        Command {
            program: PathBuf::from(program),
            args: args.iter().map(ToString::to_string).collect(),
        }
    }

    #[test]
    fn hooks_run_in_order_with_the_palette_in_their_environment() {
        let dir = tempfile::tempdir().unwrap();
        let log = dir.path().join("log");
        let script = format!(
            "printf '%s %s ' \"$0\" \"$THEME_NAME\" >> {0}; cat \"$THEME_PALETTE\" >> {0}",
            log.display()
        );
        let commands = [
            command("sh", &["-c", &script, "first"]),
            command("sh", &["-c", &script, "second"]),
        ];
        run(&commands, "dark", &toml::from_str("[c]\na = 'b'").unwrap()).unwrap();
        let expected = "first dark {\n  \"c\": {\n    \"a\": \"b\"\n  }\n}second dark {\n  \"c\": {\n    \"a\": \"b\"\n  }\n}";
        assert_eq!(fs::read_to_string(log).unwrap(), expected);
    }

    #[test]
    fn a_failing_hook_stops_the_run() {
        let dir = tempfile::tempdir().unwrap();
        let marker = dir.path().join("marker");
        let commands = [
            command("false", &[]),
            command("touch", &[marker.to_str().unwrap()]),
        ];
        assert!(matches!(
            run(&commands, "x", &Table::new()),
            Err(Error::HookFailed { .. })
        ));
        assert!(!marker.exists());
        assert!(matches!(
            run(&[command("/nonexistent/hook", &[])], "x", &Table::new()),
            Err(Error::HookSpawn { .. })
        ));
    }
}
