use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use axum::Json;
use axum::http::StatusCode;
use axum::response::{Html, IntoResponse, Response};
use minijinja::context;
use minijinja::value::{Serde, Value};
use serde::{Deserialize, Serialize};
use toml::Table;

use crate::commands::{self, Context};
use crate::engine::color::Rgb;
use crate::engine::error::Error;
use crate::engine::palette::{self, Palettes};
use crate::engine::{selection, template};

/// The palettes as the page edits them: each resolved palette with the keys its own file sets,
/// the selected palette, and whether a preview template is configured.
#[derive(Debug, Serialize)]
pub struct State {
    pub selected: String,
    pub preview: bool,
    pub palettes: Vec<PaletteState>,
}

#[derive(Debug, Serialize)]
pub struct PaletteState {
    pub name: String,
    pub own: Vec<String>,
    pub values: Table,
}

/// A palette and colors at dotted keys, which replace the palette's for a preview or a save.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Edit {
    pub name: String,
    #[serde(default)]
    pub values: BTreeMap<String, String>,
}

/// An error as a JSON body `{"error": "..."}` with the status its kind implies.
#[derive(Debug)]
pub struct ApiError(pub Error);

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let status = match self.0 {
            Error::UnknownPalette { .. } | Error::NoLabPreview => StatusCode::NOT_FOUND,
            Error::InvalidKey { .. }
            | Error::NotAValue { .. }
            | Error::InvalidColor { .. }
            | Error::MissingParent { .. }
            | Error::ExtendsCycle { .. }
            | Error::InvalidExtends { .. }
            | Error::InvalidDefault { .. } => StatusCode::BAD_REQUEST,
            _ => StatusCode::INTERNAL_SERVER_ERROR,
        };
        (
            status,
            Json(serde_json::json!({ "error": crate::cli::report(&self.0) })),
        )
            .into_response()
    }
}

pub fn state(config: Option<&PathBuf>) -> Result<State, Error> {
    let context = Context::load(config.map(PathBuf::as_path))?;
    let palettes = Palettes::load(&context.config.palettes)?;
    let selected = selection::choose(selection::read(&context.config.selection)?, &palettes)?.name;
    let palettes_state = palettes
        .resolved()
        .iter()
        .map(|(name, values)| {
            Ok(PaletteState {
                name: name.clone(),
                own: palettes.own_keys(name)?,
                values: values.clone(),
            })
        })
        .collect::<Result<_, Error>>()?;
    Ok(State {
        selected,
        preview: context.config.lab_preview.is_some(),
        palettes: palettes_state,
    })
}

/// Renders the preview template with the palette of `edit` and its unsaved values.
pub fn preview(config: Option<&PathBuf>, edit: &Edit) -> Result<Html<String>, Error> {
    let context = Context::load(config.map(PathBuf::as_path))?;
    let path = context
        .config
        .lab_preview
        .clone()
        .ok_or(Error::NoLabPreview)?;
    let palettes = Palettes::load(&context.config.palettes)?;
    let palette = palette::with_values(palettes.get(&edit.name)?, &edit.values)?;
    let source = fs::read_to_string(&path).map_err(|source| Error::Read {
        path: path.clone(),
        source,
    })?;
    let environment = template::environment(&context.config.syntax)?;
    let html = environment
        .render_named_str(
            &path.to_string_lossy(),
            &source,
            context! { name => edit.name.clone(), palette => Value::from(Serde(&palette)), palettes => Value::from(Serde(palettes.resolved())) },
        )
        .map_err(|source| Error::Render { path, source })?;
    Ok(Html(html))
}

/// Writes the colors of `edit` into its palette's file.
pub fn save(config: Option<&PathBuf>, edit: &Edit) -> Result<State, Error> {
    let context = Context::load(config.map(PathBuf::as_path))?;
    for value in edit.values.values() {
        Rgb::parse(value)?;
    }
    let values: Vec<(&str, &str)> = edit
        .values
        .iter()
        .map(|(key, value)| (key.as_str(), value.as_str()))
        .collect();
    commands::put::run(&context, &edit.name, &values)?;
    state(config)
}

/// Selects the palette of `edit` as `theme set` does.
pub fn apply(config: Option<&PathBuf>, edit: &Edit) -> Result<State, Error> {
    let context = Context::load(config.map(PathBuf::as_path))?;
    commands::set::run(&context, &edit.name)?;
    state(config)
}
