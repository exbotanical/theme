# theme

`theme` renders configuration files from color palettes and switches between palettes. A
palette is a TOML file of any tables and values; templates written in Jinja syntax turn the
selected palette into the files that programs read, and hooks run after each render or switch.

## Install

Prerequisites: Rust 1.99 or later.

```bash
cargo install --locked --git https://github.com/exbotanical/theme
```

Each [release](https://github.com/exbotanical/theme/releases) also has a static x86_64 Linux
binary, `theme-<tag>-x86_64-unknown-linux-musl.tar.gz`, with its SHA-256 checksum.

## Usage

```text
theme list                       Prints the name of each palette
theme show [NAME]                Prints a resolved palette, or every resolved palette, as JSON
theme render                     Renders every target with the selected palette
theme set NAME                   Renders every target with NAME, selects it, and runs the hooks
theme put NAME KEY VALUE         Sets the string at the dotted KEY in the file of NAME
theme import SCHEME NAME         Writes the palette NAME from a base16 or base24 scheme
```

Every command reads `theme/config.toml` in `$XDG_CONFIG_HOME` (default `~/.config`), or the
file that `--config PATH` names. A missing default file means the defaults. Errors exit with
status 1, and usage errors with status 2.

## Configuration

Relative paths resolve against the directory of the configuration file, and a leading `~`
against the home directory.

```toml
palettes = "palettes"                    # default: palettes beside config.toml
selection = "~/.local/state/theme/name"  # default: $XDG_STATE_HOME/theme/selected
follow_symlinks = false                  # see Outputs

[syntax]
variable = ["%{", "}"]   # default: {{ }}; block {% %} and comment {# #} are also settable
trim_blocks = true       # default: false
lstrip_blocks = true     # default: false

# A template and its output.
[[targets]]
template = "templates/dunst.conf.j2"
output = "~/.config/dunst/dunstrc.d/50-theme.conf"

# A glob of templates, each rendered into output_dir under its file name minus the last
# extension.
[[targets]]
templates = "templates/cache/*.j2"
output_dir = "~/.cache/theme"

# A program, or a program and its arguments. A program named with a / or a leading ~ is a
# path; any other name is looked up in PATH.
[hooks]
after_render = ["hooks/obsidian"]
after_set = [["i3-msg", "restart"]]

[import]
template = "templates/import.toml.j2"
```

## Palettes

Each `*.toml` file in the palettes directory is a palette, named by its file name without
`.toml`. Two top-level keys are reserved:

- `extends` names a palette that this one merges over: tables merge key by key, and any other
  value replaces the inherited one.
- `default = true` marks the palette that `render` uses when the selection file names none, or
  names a palette that does not exist. Exactly one palette may set it; it is not inherited.

## Templates

A template is rendered with three variables: `name`, the palette's name; `palette`, the
resolved palette; and `palettes`, every resolved palette by name. A reference to a value that
the palette does not set is an error. Booleans render as `true` and `false`. Besides the
built-in Jinja filters and `tojson`, three filters take a color of the form `#rrggbb`:

| Filter         | Output for `#ff8000` |
| -------------- | -------------------- |
| `rgb`          | `[255, 128, 0]`      |
| `channels`     | `255, 128, 0`        |
| `scale(0.5)`   | `#804000`            |

## Outputs

`render` and `set` render every template before writing any output, so a failing template
leaves every output unchanged. Each output replaces its file in one rename and keeps the file's
mode; a new file gets mode 0644. An output that is a symbolic link, or whose path below the home
directory passes through one, is an error, which keeps outputs out of directories that a link
points elsewhere. With `follow_symlinks = true`, such outputs are written, and an output that is
a link replaces the file it points to.

## Hooks

`set` runs the `after_render` hooks and then the `after_set` hooks; `render` runs the
`after_render` hooks. Each hook runs with `THEME_NAME` set to the palette's name and
`THEME_PALETTE` to a JSON file of the resolved palette. A hook that exits with a nonzero
status stops the command, which then exits with status 1.

## Editing palettes

`theme put NAME KEY VALUE` sets a string in the palette's own file and keeps the file's comments
and formatting: an existing value keeps its quote style, and a new key copies the indentation
and quote style of the key before it. An edit that would make any palette unresolvable is not
written.

## Importing schemes

`theme import SCHEME NAME` reads a [tinted-theming](https://github.com/tinted-theming/schemes)
base16 or base24 YAML scheme and renders the `[import]` template into `NAME.toml` in the
palettes directory. The template receives `name` and `scheme`: its `system`, `name`, `author`,
and `variant`, which may be none, and the colors `base00` to `base17` as `#rrggbb`. A base16
scheme's `base10` to `base17` fall back to base16 colors, as the base24 styling guide maps them.
An existing palette is never replaced.

## Development

```bash
scripts/check.bash
```

The script checks the lock file, formatting, and lints, and runs the tests with
[cargo-llvm-cov](https://github.com/taiki-e/cargo-llvm-cov), failing below 90% line coverage.
