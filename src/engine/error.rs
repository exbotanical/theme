use std::io;
use std::path::PathBuf;

/// Every failure a command reports; the binary prints it and exits with status 1.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("HOME is unset or empty")]
    NoHome,

    #[error("reading {path}")]
    Read { path: PathBuf, source: io::Error },

    #[error("writing {path}")]
    Write { path: PathBuf, source: io::Error },

    #[error("parsing the configuration {path}")]
    ConfigParse {
        path: PathBuf,
        source: toml::de::Error,
    },

    #[error(
        "target {index} of the configuration must set either template and output, or templates and output_dir"
    )]
    InvalidTarget { index: usize },

    #[error("a hook names no program")]
    EmptyHook,

    #[error("invalid template syntax configuration")]
    InvalidSyntax(#[source] minijinja::Error),

    #[error("{path} is not valid UTF-8")]
    NonUtf8Path { path: PathBuf },

    #[error("invalid glob pattern {pattern}")]
    InvalidGlob {
        pattern: String,
        source: glob::PatternError,
    },

    #[error("the glob pattern {pattern} matches no file")]
    EmptyGlob { pattern: String },

    #[error("two targets write {path}")]
    DuplicateOutput { path: PathBuf },

    #[error("no palettes in {dir}")]
    NoPalettes { dir: PathBuf },

    #[error("parsing the palette {name}")]
    PaletteParse {
        name: String,
        source: toml::de::Error,
    },

    #[error("the palette {name} sets extends to a value that is not a string")]
    InvalidExtends { name: String },

    #[error("the palette {name} sets default to a value that is not a boolean")]
    InvalidDefault { name: String },

    #[error("the palette {name} extends {parent}, which does not exist")]
    MissingParent { name: String, parent: String },

    #[error("the palette {name} extends itself through its parents")]
    ExtendsCycle { name: String },

    #[error("no palette sets default = true")]
    NoDefault,

    #[error("more than one palette sets default = true: {names:?}")]
    MultipleDefaults { names: Vec<String> },

    #[error("no palette {name}")]
    UnknownPalette { name: String },

    #[error("{name} is not a valid palette name")]
    InvalidName { name: String },

    #[error("the palette {path} exists")]
    PaletteExists { path: PathBuf },

    #[error("rendering {path}")]
    Render {
        path: PathBuf,
        source: minijinja::Error,
    },

    #[error("{path} is a symbolic link, or a directory on its path is one")]
    SymlinkedOutput { path: PathBuf },

    #[error("running the hook {program}")]
    HookSpawn { program: PathBuf, source: io::Error },

    #[error("the hook {program} exited with {status}")]
    HookFailed {
        program: PathBuf,
        status: std::process::ExitStatus,
    },

    #[error("{key} is not a valid key path")]
    InvalidKey { key: String },

    #[error("{key} is a table, or a value on its path is not a table")]
    NotAValue { key: String },

    #[error("editing {path} would make it invalid TOML")]
    EditParse {
        path: PathBuf,
        source: toml_edit::TomlError,
    },

    #[error("parsing the scheme {path}")]
    SchemeParse {
        path: PathBuf,
        source: yaml_serde::Error,
    },

    #[error("the scheme lacks the color {key}")]
    MissingSchemeColor { key: String },

    #[error("{value} is not a color of the form #rrggbb")]
    InvalidColor { value: String },

    #[error("the configuration sets no import template")]
    NoImportTemplate,

    #[error("the import template renders invalid TOML")]
    ImportParse(#[source] toml::de::Error),

    #[error("serializing a palette as JSON")]
    Json(#[source] serde_json::Error),

    #[error("writing to standard output")]
    Stdout(#[source] io::Error),

    #[error("the configuration sets no lab preview template")]
    NoLabPreview,

    #[error("serving the lab on {address}")]
    Serve {
        address: std::net::SocketAddr,
        source: io::Error,
    },

    #[error("a lab request failed: {0}")]
    Worker(String),
}
