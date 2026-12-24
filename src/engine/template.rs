use minijinja::syntax::SyntaxConfig;
use minijinja::value::ValueKind;
use minijinja::{
    AutoEscape, Environment, ErrorKind, Output, State, UndefinedBehavior, Value, escape_formatter,
};

use super::color::Rgb;
use super::config::Syntax;
use super::error::Error;

/// Builds the template engine: strict about undefined values, without escaping, with each
/// template's trailing newline kept, booleans written as `true` and `false`, and with the color
/// filters `rgb`, `channels`, and `scale`.
pub fn environment(syntax: &Syntax) -> Result<Environment<'static>, Error> {
    let mut environment = Environment::new();
    environment.set_undefined_behavior(UndefinedBehavior::Strict);
    environment.set_auto_escape_callback(|_| AutoEscape::None);
    environment.set_formatter(format_value);
    environment.set_syntax(syntax_config(syntax)?);
    environment.add_filter("rgb", rgb);
    environment.add_filter("channels", channels);
    environment.add_filter("scale", scale);
    Ok(environment)
}

/// Writes booleans as configuration formats spell them, where Jinja writes `True` and `False`.
fn format_value(
    out: &mut Output,
    state: &mut State,
    value: &Value,
) -> Result<(), minijinja::Error> {
    if value.kind() == ValueKind::Bool {
        let text = if value.is_true() { "true" } else { "false" };
        return out
            .write_str(text)
            .map_err(|_| minijinja::Error::new(ErrorKind::WriteFailure, "writing a boolean"));
    }
    escape_formatter(out, state, value)
}

fn syntax_config(syntax: &Syntax) -> Result<SyntaxConfig, Error> {
    let mut builder = SyntaxConfig::builder();
    if let Some([start, end]) = syntax.variable.clone() {
        builder.variable_delimiters(start, end);
    }
    if let Some([start, end]) = syntax.block.clone() {
        builder.block_delimiters(start, end);
    }
    if let Some([start, end]) = syntax.comment.clone() {
        builder.comment_delimiters(start, end);
    }
    builder
        .trim_blocks(syntax.trim_blocks)
        .lstrip_blocks(syntax.lstrip_blocks)
        .keep_trailing_newline(true);
    builder.build().map_err(Error::InvalidSyntax)
}

/// Formats `#rrggbb` as `[r, g, b]`.
fn rgb(value: &str) -> Result<String, minijinja::Error> {
    Ok(format!("[{}]", parse(value)?.channels()))
}

/// Formats `#rrggbb` as `r, g, b`.
fn channels(value: &str) -> Result<String, minijinja::Error> {
    Ok(parse(value)?.channels())
}

/// Multiplies each channel of `#rrggbb` by `factor`.
fn scale(value: &str, factor: f64) -> Result<String, minijinja::Error> {
    Ok(parse(value)?.scale(factor).to_string())
}

fn parse(value: &str) -> Result<Rgb, minijinja::Error> {
    Rgb::parse(value)
        .map_err(|error| minijinja::Error::new(ErrorKind::InvalidOperation, error.to_string()))
}

#[cfg(test)]
mod tests {
    use minijinja::context;

    use super::*;

    fn render(syntax: &Syntax, source: &str) -> Result<String, minijinja::Error> {
        let palette = context! { colors => context! { bg => "#282a36", name => "<b>" } };
        environment(syntax)
            .unwrap()
            .render_named_str("t", source, context! { palette => palette })
    }

    #[test]
    fn filters_format_colors() {
        let cases = [
            ("{{ palette.colors.bg }}", "#282a36"),
            ("{{ palette.colors.bg | rgb }}", "[40, 42, 54]"),
            ("{{ palette.colors.bg | channels }}", "40, 42, 54"),
            ("{{ palette.colors.bg | scale(0.5) }}", "#14151b"),
            ("{{ palette.colors.name }}", "<b>"),
            (
                "{{ true }} {{ false }} {{ [true, 1] | tojson }}",
                "true false [true, 1]",
            ),
            ("a\n", "a\n"),
        ];
        for (source, expected) in cases {
            assert_eq!(
                render(&Syntax::default(), source).unwrap(),
                expected,
                "{source}"
            );
        }
    }

    #[test]
    fn undefined_values_and_invalid_colors_are_errors() {
        for source in [
            "{{ palette.colors.missing }}",
            "{{ palette.nope.x }}",
            "{{ palette.colors.name | rgb }}",
        ] {
            assert!(render(&Syntax::default(), source).is_err(), "{source}");
        }
    }

    #[test]
    fn custom_delimiters_leave_the_default_ones_as_text() {
        let syntax = Syntax {
            variable: Some(["%{".into(), "}".into()]),
            block: Some(["%%".into(), "%%".into()]),
            comment: Some(["%#".into(), "#%".into()]),
            ..Syntax::default()
        };
        let source = "{{ .Path }} %{ palette.colors.bg }%# note #%%% if true %%!%% endif %%";
        assert_eq!(render(&syntax, source).unwrap(), "{{ .Path }} #282a36!");
    }

    #[test]
    fn whitespace_options_strip_block_lines() {
        let syntax = Syntax {
            trim_blocks: true,
            lstrip_blocks: true,
            ..Syntax::default()
        };
        let source = "  {% for x in [1, 2] %}\n{{ x }}\n  {% endfor %}\n";
        assert_eq!(render(&syntax, source).unwrap(), "1\n2\n");
        assert_eq!(
            render(&Syntax::default(), source).unwrap(),
            "  \n1\n  \n2\n  \n"
        );
    }

    #[test]
    fn conflicting_delimiters_are_an_error() {
        let syntax = Syntax {
            variable: Some(["{%".into(), "%}".into()]),
            ..Syntax::default()
        };
        assert!(matches!(environment(&syntax), Err(Error::InvalidSyntax(_))));
    }
}
