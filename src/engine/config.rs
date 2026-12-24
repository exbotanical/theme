use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use super::error::Error;
use super::paths::Dirs;

/// The configuration of a run, with every path resolved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    pub palettes: PathBuf,
    pub selection: PathBuf,
    pub syntax: Syntax,
    pub targets: Vec<Target>,
    pub hooks: Hooks,
    pub import_template: Option<PathBuf>,
    pub lab_preview: Option<PathBuf>,
    pub follow_symlinks: bool,
}

/// A template and the file it renders to, or a glob of templates that each render to a file of
/// the same name, minus its last extension, in a directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    File {
        template: PathBuf,
        output: PathBuf,
    },
    Glob {
        pattern: PathBuf,
        output_dir: PathBuf,
    },
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Hooks {
    pub after_render: Vec<Command>,
    pub after_set: Vec<Command>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Command {
    pub program: PathBuf,
    pub args: Vec<String>,
}

/// The template delimiters, each an opening and a closing string, and the whitespace options of
/// the template engine. Unset delimiters keep the Jinja defaults.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Syntax {
    pub variable: Option<[String; 2]>,
    pub block: Option<[String; 2]>,
    pub comment: Option<[String; 2]>,
    #[serde(default)]
    pub trim_blocks: bool,
    #[serde(default)]
    pub lstrip_blocks: bool,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawConfig {
    palettes: Option<String>,
    selection: Option<String>,
    #[serde(default)]
    syntax: Syntax,
    #[serde(default)]
    targets: Vec<RawTarget>,
    #[serde(default)]
    hooks: RawHooks,
    import: Option<RawImport>,
    lab: Option<RawLab>,
    #[serde(default)]
    follow_symlinks: bool,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawTarget {
    template: Option<String>,
    output: Option<String>,
    templates: Option<String>,
    output_dir: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawHooks {
    #[serde(default)]
    after_render: Vec<RawCommand>,
    #[serde(default)]
    after_set: Vec<RawCommand>,
}

/// A program, or a program and its arguments.
#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum RawCommand {
    Program(String),
    Argv(Vec<String>),
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawImport {
    template: String,
}

/// The lab's preview: an HTML template rendered with the palette being edited.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawLab {
    preview: String,
}

impl Config {
    /// Loads the file at `explicit`, which must exist, or else `theme/config.toml` in the
    /// configuration directory, whose absence means the defaults.
    pub fn load(explicit: Option<&Path>, dirs: &Dirs) -> Result<Self, Error> {
        let path =
            explicit.map_or_else(|| dirs.config.join("theme/config.toml"), Path::to_path_buf);
        let text = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) if error.kind() == io::ErrorKind::NotFound && explicit.is_none() => {
                String::new()
            }
            Err(source) => return Err(Error::Read { path, source }),
        };
        let raw = toml::from_str(&text).map_err(|source| Error::ConfigParse {
            path: path.clone(),
            source,
        })?;
        let base = path.parent().unwrap_or(Path::new("/"));
        resolve(raw, base, dirs)
    }
}

fn resolve(raw: RawConfig, base: &Path, dirs: &Dirs) -> Result<Config, Error> {
    let expand = |path: &str| dirs.expand(path, base);
    let targets = raw
        .targets
        .into_iter()
        .enumerate()
        .map(|(index, target)| resolve_target(index, target, &expand));
    Ok(Config {
        palettes: raw
            .palettes
            .as_deref()
            .map_or_else(|| base.join("palettes"), expand),
        selection: raw
            .selection
            .as_deref()
            .map_or_else(|| dirs.state.join("theme/selected"), expand),
        syntax: raw.syntax,
        targets: targets.collect::<Result<_, _>>()?,
        hooks: Hooks {
            after_render: resolve_commands(raw.hooks.after_render, &expand)?,
            after_set: resolve_commands(raw.hooks.after_set, &expand)?,
        },
        import_template: raw.import.map(|import| expand(&import.template)),
        lab_preview: raw.lab.map(|lab| expand(&lab.preview)),
        follow_symlinks: raw.follow_symlinks,
    })
}

fn resolve_target(
    index: usize,
    raw: RawTarget,
    expand: &impl Fn(&str) -> PathBuf,
) -> Result<Target, Error> {
    match (raw.template, raw.output, raw.templates, raw.output_dir) {
        (Some(template), Some(output), None, None) => Ok(Target::File {
            template: expand(&template),
            output: expand(&output),
        }),
        (None, None, Some(pattern), Some(output_dir)) => Ok(Target::Glob {
            pattern: expand(&pattern),
            output_dir: expand(&output_dir),
        }),
        _ => Err(Error::InvalidTarget { index }),
    }
}

fn resolve_commands(
    raw: Vec<RawCommand>,
    expand: &impl Fn(&str) -> PathBuf,
) -> Result<Vec<Command>, Error> {
    raw.into_iter()
        .map(|command| resolve_command(command, expand))
        .collect()
}

/// A program named with a `/` or a leading `~` is a path; any other name is looked up in `PATH`.
fn resolve_command(raw: RawCommand, expand: &impl Fn(&str) -> PathBuf) -> Result<Command, Error> {
    let (program, args) = match raw {
        RawCommand::Program(program) => (program, Vec::new()),
        RawCommand::Argv(mut argv) if !argv.is_empty() => (argv.remove(0), argv),
        RawCommand::Argv(_) => return Err(Error::EmptyHook),
    };
    if program.is_empty() {
        return Err(Error::EmptyHook);
    }
    let program = if program.contains('/') || program.starts_with('~') {
        expand(&program)
    } else {
        PathBuf::from(program)
    };
    Ok(Command { program, args })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dirs() -> Dirs {
        Dirs {
            home: "/home/u".into(),
            config: "/home/u/.config".into(),
            state: "/home/u/.local/state".into(),
        }
    }

    fn parse(text: &str) -> Result<Config, Error> {
        resolve(
            toml::from_str(text).map_err(|source| Error::ConfigParse {
                path: PathBuf::new(),
                source,
            })?,
            Path::new("/cfg"),
            &dirs(),
        )
    }

    #[test]
    fn an_empty_configuration_has_the_defaults() {
        let config = parse("").unwrap();
        assert_eq!(
            config,
            Config {
                palettes: "/cfg/palettes".into(),
                selection: "/home/u/.local/state/theme/selected".into(),
                syntax: Syntax::default(),
                targets: Vec::new(),
                hooks: Hooks::default(),
                import_template: None,
                lab_preview: None,
                follow_symlinks: false,
            }
        );
    }

    #[test]
    fn paths_resolve_against_the_configuration_directory_and_home() {
        let config = parse(
            r#"
            palettes = "p"
            selection = "~/s"
            follow_symlinks = true
            [import]
            template = "/abs/import.j2"
            [lab]
            preview = "lab.html"
            [[targets]]
            template = "t/a.j2"
            output = "~/out/a"
            [[targets]]
            templates = "t/*.j2"
            output_dir = "~/out"
            "#,
        )
        .unwrap();
        assert_eq!(config.palettes, PathBuf::from("/cfg/p"));
        assert_eq!(config.selection, PathBuf::from("/home/u/s"));
        assert_eq!(config.import_template, Some("/abs/import.j2".into()));
        assert_eq!(config.lab_preview, Some("/cfg/lab.html".into()));
        assert!(config.follow_symlinks);
        assert_eq!(
            config.targets,
            [
                Target::File {
                    template: "/cfg/t/a.j2".into(),
                    output: "/home/u/out/a".into()
                },
                Target::Glob {
                    pattern: "/cfg/t/*.j2".into(),
                    output_dir: "/home/u/out".into()
                },
            ]
        );
    }

    #[test]
    fn hook_programs_with_a_path_resolve_and_bare_names_stay_for_path_lookup() {
        let config = parse(
            r#"
            [hooks]
            after_render = ["hooks/a", "~/b"]
            after_set = [["i3-msg", "restart"]]
            "#,
        )
        .unwrap();
        let command = |program: &str, args: &[&str]| Command {
            program: program.into(),
            args: args.iter().map(ToString::to_string).collect(),
        };
        assert_eq!(
            config.hooks.after_render,
            [command("/cfg/hooks/a", &[]), command("/home/u/b", &[])]
        );
        assert_eq!(config.hooks.after_set, [command("i3-msg", &["restart"])]);
    }

    #[test]
    fn an_empty_hook_is_an_error() {
        for hooks in [
            r"after_set = [[]]",
            r#"after_render = [""]"#,
            r#"after_render = [["", "x"]]"#,
        ] {
            assert!(
                matches!(parse(&format!("[hooks]\n{hooks}")), Err(Error::EmptyHook)),
                "{hooks}"
            );
        }
    }

    #[test]
    fn a_target_needs_exactly_one_of_its_two_shapes() {
        let cases = [
            r#"template = "a""#,
            r#"templates = "a""#,
            r#"template = "a"
               output = "b"
               output_dir = "c""#,
            "",
        ];
        for target in cases {
            let result = parse(&format!("[[targets]]\n{target}"));
            assert!(
                matches!(result, Err(Error::InvalidTarget { index: 0 })),
                "{target}"
            );
        }
    }

    #[test]
    fn unknown_keys_are_errors() {
        for text in [
            "colour = 1",
            "[syntax]\nvariables = [\"a\", \"b\"]",
            "[hooks]\nbefore = []",
            "[[targets]]\nout = \"x\"",
        ] {
            assert!(
                matches!(parse(text), Err(Error::ConfigParse { .. })),
                "{text}"
            );
        }
    }

    #[test]
    fn load_reads_the_explicit_or_default_file() {
        let dir = tempfile::tempdir().unwrap();
        let dirs = Dirs {
            home: dir.path().into(),
            config: dir.path().join("config"),
            state: dir.path().join("state"),
        };
        assert_eq!(
            Config::load(None, &dirs).unwrap().palettes,
            dir.path().join("config/theme/palettes")
        );
        assert!(matches!(
            Config::load(Some(&dir.path().join("missing.toml")), &dirs),
            Err(Error::Read { .. })
        ));

        let explicit = dir.path().join("elsewhere/config.toml");
        fs::create_dir_all(explicit.parent().unwrap()).unwrap();
        fs::write(&explicit, "palettes = \"mine\"").unwrap();
        assert_eq!(
            Config::load(Some(&explicit), &dirs).unwrap().palettes,
            dir.path().join("elsewhere/mine")
        );
    }
}
