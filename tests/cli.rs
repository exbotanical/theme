use std::fmt::Write as _;
use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};

use assert_cmd::Command;
use serde_json::json;
use tempfile::TempDir;

/// A home directory with a configuration, two palettes, and templates, in which each test runs
/// the binary with only `HOME`, `XDG_CONFIG_HOME`, `XDG_STATE_HOME`, and `PATH` set.
struct Fixture {
    home: TempDir,
}

const CONFIG: &str = r#"
[syntax]
variable = ["%{", "}"]
trim_blocks = true

[[targets]]
templates = "templates/cache/*.tmpl"
output_dir = "~/.cache/theme"

[[targets]]
template = "templates/app.conf.tmpl"
output = "~/.config/app/theme.conf"

[hooks]
after_render = ["hooks/log", ["hooks/log", "render-arg"]]
after_set = ["hooks/log"]

[import]
template = "templates/import.toml.tmpl"
"#;

const BASE: &str = "# The base palette.\ndefault = true\n\n[colors]\n  bg = '#282a36'\n  fg = '#f8f8f2'\n\n[tmux]\n  status = true\n  interval = 10\n";
const PASTEL: &str = "extends = 'base'\n\n[colors]\n  # Softer.\n  bg = '#424050'\n";

impl Fixture {
    fn new() -> Self {
        let fixture = Self {
            home: tempfile::tempdir().unwrap(),
        };
        fixture.write("config/theme/config.toml", CONFIG);
        fixture.write("config/theme/palettes/base.toml", BASE);
        fixture.write("config/theme/palettes/pastel.toml", PASTEL);
        fixture.write(
            "config/theme/templates/cache/colors.sh.tmpl",
            "BG=%{ palette.colors.bg }\nRGB=%{ palette.colors.fg | rgb }\n",
        );
        fixture.write(
            "config/theme/templates/cache/tmux.conf.tmpl",
            "{% for key, value in palette.tmux | items %}\nset -g @%{ key } %{ value }\n{% endfor %}\n",
        );
        fixture.write(
            "config/theme/templates/app.conf.tmpl",
            "theme = %{ name }\ndark = %{ palette.colors.bg | scale(0.5) }\n{% for other in palettes %}\nknown = %{ other }\n{% endfor %}\n{{ .Go }}\n",
        );
        fixture.write(
            "config/theme/templates/import.toml.tmpl",
            "# %{ scheme.name or name } by %{ scheme.author or 'unknown' }\n[colors]\n  bg = '%{ scheme.base00 }'\n  dark = '%{ scheme.base08 | scale(0.82) }'\n  bright = '%{ scheme.base12 }'\n",
        );
        fixture.write("config/theme/hooks/log", "#!/bin/sh\nprintf '%s %s %s\\n' \"${0##*/}\" \"$THEME_NAME\" \"$*\" >> \"$HOME/hooks.log\"\n");
        fs::set_permissions(
            fixture.path("config/theme/hooks/log"),
            fs::Permissions::from_mode(0o755),
        )
        .unwrap();
        fixture
    }

    fn path(&self, relative: &str) -> PathBuf {
        self.home.path().join(relative)
    }

    fn write(&self, relative: &str, text: &str) {
        let path = self.path(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn read(&self, relative: &str) -> String {
        fs::read_to_string(self.path(relative)).unwrap()
    }

    fn theme(&self, args: &[&str]) -> assert_cmd::assert::Assert {
        let mut command = Command::cargo_bin("theme").unwrap();
        command
            .env_clear()
            .env("HOME", self.home.path())
            .env("XDG_CONFIG_HOME", self.path("config"))
            .env("XDG_STATE_HOME", self.path("state"))
            .env("PATH", std::env::var_os("PATH").unwrap());
        // A coverage run sets where the instrumented binary writes its profile.
        if let Some(profile) = std::env::var_os("LLVM_PROFILE_FILE") {
            command.env("LLVM_PROFILE_FILE", profile);
        }
        command.args(args).assert()
    }
}

fn exit_code(assert: &assert_cmd::assert::Assert) -> Option<i32> {
    assert.get_output().status.code()
}

/// The lines `base00` to `base0F` of a scheme, each indented by `indent`, with the color `color(index)`.
fn scheme_colors(indent: &str, color: impl Fn(u32) -> String) -> String {
    let mut lines = String::new();
    for index in 0..16 {
        writeln!(lines, "{indent}base{index:02X}: \"{}\"", color(index)).unwrap();
    }
    lines
}

#[test]
fn render_writes_every_target_with_the_default_palette_and_runs_the_render_hooks() {
    let fixture = Fixture::new();
    fixture.theme(&["render"]).success();
    assert_eq!(
        fixture.read(".cache/theme/colors.sh"),
        "BG=#282a36\nRGB=[248, 248, 242]\n"
    );
    assert_eq!(
        fixture.read(".cache/theme/tmux.conf"),
        "set -g @status true\nset -g @interval 10\n"
    );
    assert_eq!(
        fixture.read(".config/app/theme.conf"),
        "theme = base\ndark = #14151b\nknown = base\nknown = pastel\n{{ .Go }}\n"
    );
    assert_eq!(
        fixture.read("hooks.log"),
        "log base \nlog base render-arg\n"
    );
}

#[test]
fn render_uses_the_stored_palette_and_falls_back_from_an_unknown_one() {
    let fixture = Fixture::new();
    fixture.write("state/theme/selected", "pastel\n");
    fixture.theme(&["render"]).success();
    assert_eq!(
        fixture.read(".cache/theme/colors.sh"),
        "BG=#424050\nRGB=[248, 248, 242]\n"
    );

    fixture.write("state/theme/selected", "gone\n");
    let assert = fixture.theme(&["render"]).success();
    assert_ne!(assert.get_output().stderr, Vec::<u8>::new());
    assert_eq!(
        fixture.read(".cache/theme/colors.sh"),
        "BG=#282a36\nRGB=[248, 248, 242]\n"
    );
}

#[test]
fn a_failing_template_leaves_every_output_and_the_selection_unchanged() {
    let fixture = Fixture::new();
    fixture.write(".cache/theme/colors.sh", "old");
    fixture.write(".config/app/theme.conf", "old");
    fixture.write(
        "config/theme/templates/cache/tmux.conf.tmpl",
        "%{ palette.colors.missing }",
    );
    assert_eq!(
        exit_code(&fixture.theme(&["set", "pastel"]).failure()),
        Some(1)
    );
    assert_eq!(
        (
            fixture.read(".cache/theme/colors.sh"),
            fixture.read(".config/app/theme.conf")
        ),
        ("old".into(), "old".into())
    );
    assert!(!fixture.path("state/theme/selected").exists());
    assert!(!fixture.path("hooks.log").exists());
}

#[test]
fn set_renders_stores_the_selection_and_runs_the_render_then_set_hooks() {
    let fixture = Fixture::new();
    fixture.theme(&["set", "pastel"]).success();
    assert_eq!(fixture.read("state/theme/selected"), "pastel\n");
    assert_eq!(
        fixture.read(".cache/theme/colors.sh"),
        "BG=#424050\nRGB=[248, 248, 242]\n"
    );
    assert_eq!(
        fixture.read("hooks.log"),
        "log pastel \nlog pastel render-arg\nlog pastel \n"
    );
}

#[test]
fn set_rejects_an_unknown_palette_and_a_failing_hook_fails_the_command() {
    let fixture = Fixture::new();
    assert_eq!(
        exit_code(&fixture.theme(&["set", "nope"]).failure()),
        Some(1)
    );
    assert!(!fixture.path("state/theme/selected").exists());

    fixture.write("config/theme/hooks/log", "#!/bin/sh\nexit 3\n");
    assert_eq!(
        exit_code(&fixture.theme(&["set", "pastel"]).failure()),
        Some(1)
    );
}

#[test]
fn outputs_through_a_symlinked_directory_are_refused_unless_configured() {
    let fixture = Fixture::new();
    fs::create_dir_all(fixture.path("repo/app")).unwrap();
    fs::create_dir_all(fixture.path(".config")).unwrap();
    symlink(fixture.path("repo/app"), fixture.path(".config/app")).unwrap();
    assert_eq!(exit_code(&fixture.theme(&["render"]).failure()), Some(1));
    assert!(!fixture.path("repo/app/theme.conf").exists());
    assert!(!fixture.path(".cache/theme/colors.sh").exists());

    fixture.write(
        "config/theme/config.toml",
        &format!("follow_symlinks = true\n{CONFIG}"),
    );
    fixture.theme(&["render"]).success();
    assert!(
        fixture
            .read("repo/app/theme.conf")
            .starts_with("theme = base\n")
    );
}

#[test]
fn list_and_show_print_names_and_resolved_palettes() {
    let fixture = Fixture::new();
    fixture.theme(&["list"]).success().stdout("base\npastel\n");

    let output = fixture
        .theme(&["show", "pastel"])
        .success()
        .get_output()
        .stdout
        .clone();
    let expected = json!({"colors": {"bg": "#424050", "fg": "#f8f8f2"}, "tmux": {"status": true, "interval": 10}});
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&output).unwrap(),
        expected
    );

    let output = fixture
        .theme(&["show"])
        .success()
        .get_output()
        .stdout
        .clone();
    let all: serde_json::Value = serde_json::from_slice(&output).unwrap();
    assert_eq!(
        (all["base"]["default"].clone(), all["pastel"].clone()),
        (json!(true), expected)
    );

    assert_eq!(
        exit_code(&fixture.theme(&["show", "nope"]).failure()),
        Some(1)
    );
}

#[test]
fn put_changes_one_value_and_refuses_an_edit_that_breaks_a_palette() {
    let fixture = Fixture::new();
    fixture
        .theme(&["put", "pastel", "colors.bg", "#e6b2cf"])
        .success();
    fixture
        .theme(&["put", "pastel", "colors.accent", "#ff79c6"])
        .success();
    assert_eq!(
        fixture.read("config/theme/palettes/pastel.toml"),
        "extends = 'base'\n\n[colors]\n  # Softer.\n  bg = '#e6b2cf'\n  accent = '#ff79c6'\n"
    );

    let before = fixture.read("config/theme/palettes/pastel.toml");
    assert_eq!(
        exit_code(
            &fixture
                .theme(&["put", "pastel", "extends", "gone"])
                .failure()
        ),
        Some(1)
    );
    assert_eq!(
        exit_code(&fixture.theme(&["put", "pastel", "colors", "x"]).failure()),
        Some(1)
    );
    assert_eq!(
        exit_code(&fixture.theme(&["put", "nope", "colors.bg", "x"]).failure()),
        Some(1)
    );
    assert_eq!(fixture.read("config/theme/palettes/pastel.toml"), before);
}

#[test]
fn import_writes_a_palette_from_a_scheme_through_the_import_template() {
    let fixture = Fixture::new();
    let colors = scheme_colors("  ", |index| format!("#1{index:X}1{index:X}1{index:X}"));
    fixture.write(
        "scheme.yaml",
        &format!("system: \"base16\"\nname: \"Night\"\npalette:\n{colors}"),
    );
    let scheme = fixture.path("scheme.yaml");
    fixture
        .theme(&["import", scheme.to_str().unwrap(), "night"])
        .success();
    assert_eq!(
        fixture.read("config/theme/palettes/night.toml"),
        "# Night by unknown\n[colors]\n  bg = '#101010'\n  dark = '#141414'\n  bright = '#181818'\n"
    );
    assert_eq!(
        exit_code(
            &fixture
                .theme(&["import", scheme.to_str().unwrap(), "night"])
                .failure()
        ),
        Some(1)
    );
    assert_eq!(
        exit_code(
            &fixture
                .theme(&["import", scheme.to_str().unwrap(), "../escape"])
                .failure()
        ),
        Some(1)
    );
}

#[test]
fn import_needs_an_import_template_that_renders_toml() {
    let fixture = Fixture::new();
    let colors = scheme_colors("", |_| "000000".to_owned());
    fixture.write("scheme.yaml", &colors);
    let scheme = fixture.path("scheme.yaml");
    fixture.write("config/theme/templates/import.toml.tmpl", "not = = toml");
    assert_eq!(
        exit_code(
            &fixture
                .theme(&["import", scheme.to_str().unwrap(), "x"])
                .failure()
        ),
        Some(1)
    );
    assert!(!fixture.path("config/theme/palettes/x.toml").exists());

    fixture.write("config/theme/config.toml", "");
    assert_eq!(
        exit_code(
            &fixture
                .theme(&["import", scheme.to_str().unwrap(), "x"])
                .failure()
        ),
        Some(1)
    );
}

#[test]
fn configuration_and_usage_errors_exit_with_their_statuses() {
    let fixture = Fixture::new();
    assert_eq!(
        exit_code(
            &fixture
                .theme(&["--config", "/nonexistent/config.toml", "list"])
                .failure()
        ),
        Some(1)
    );
    assert_eq!(
        exit_code(&fixture.theme(&["frobnicate"]).failure()),
        Some(2)
    );
    fixture.write("config/theme/config.toml", "unknown = 1");
    assert_eq!(exit_code(&fixture.theme(&["list"]).failure()), Some(1));

    let other = fixture.path("elsewhere/config.toml");
    fixture.write(
        "elsewhere/config.toml",
        "palettes = \"../config/theme/palettes\"",
    );
    fixture
        .theme(&["--config", other.to_str().unwrap(), "list"])
        .success()
        .stdout("base\npastel\n");
}

#[test]
fn a_missing_default_configuration_reads_palettes_from_the_default_directory() {
    let fixture = Fixture::new();
    fs::remove_file(fixture.path("config/theme/config.toml")).unwrap();
    fixture.theme(&["render"]).success();
    fixture.theme(&["set", "pastel"]).success();
    assert_eq!(fixture.read("state/theme/selected"), "pastel\n");
    assert!(!Path::new(&fixture.path(".cache/theme")).exists());
}

/// Returns a port that was free a moment ago.
fn free_port() -> u16 {
    std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

/// Sends a bare HTTP/1.1 GET and returns the status line and the body.
fn http_get(port: u16, path: &str) -> std::io::Result<String> {
    use std::io::{Read, Write};
    let mut stream = std::net::TcpStream::connect(("127.0.0.1", port))?;
    write!(
        stream,
        "GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n"
    )?;
    let mut response = String::new();
    stream.read_to_string(&mut response)?;
    Ok(response)
}

#[test]
fn lab_serves_the_palettes_until_stopped_and_fails_on_a_taken_port() {
    let fixture = Fixture::new();
    let port = free_port();
    let mut lab = std::process::Command::new(assert_cmd::cargo::cargo_bin("theme"))
        .env("HOME", fixture.home.path())
        .env("XDG_CONFIG_HOME", fixture.path("config"))
        .env("XDG_STATE_HOME", fixture.path("state"))
        .envs(std::env::var_os("LLVM_PROFILE_FILE").map(|profile| ("LLVM_PROFILE_FILE", profile)))
        .args(["lab", "--port", &port.to_string()])
        .spawn()
        .unwrap();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    let response = loop {
        match http_get(port, "/api/state") {
            Ok(response) => break response,
            Err(_) if std::time::Instant::now() < deadline => std::thread::yield_now(),
            Err(error) => panic!("the lab did not answer: {error}"),
        }
    };
    assert!(response.starts_with("HTTP/1.1 200"));
    assert!(response.contains(r#""name":"pastel""#));

    assert_eq!(
        exit_code(
            &fixture
                .theme(&["lab", "--port", &port.to_string()])
                .failure()
        ),
        Some(1)
    );
    // SIGKILL ends the server, which has no shutdown path, without a profile flush; the profile
    // of the failing run above covers the command's setup.
    lab.kill().unwrap();
    lab.wait().unwrap();
}
