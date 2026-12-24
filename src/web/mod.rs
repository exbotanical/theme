mod api;
mod guard;

use std::path::PathBuf;
use std::sync::Arc;

use axum::Router;
use axum::body::Body;
use axum::extract::{Request, State};
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{get, post};

pub use guard::Guard;

const INDEX: &str = include_str!("../../lab/index.html");
const SCRIPT: &str = include_str!("../../lab/dist/lab.js");
const STYLE: &str = include_str!("../../lab/lab.css");
const BASE_PLACEHOLDER: &str = "<base href=\"/\">";

/// What every request reads: the configuration file to load, and the request guard.
#[derive(Debug)]
pub struct Lab {
    pub config: Option<PathBuf>,
    pub guard: Guard,
}

/// The lab's routes: the page and its assets, and the JSON API that the page calls.
pub fn router(lab: Arc<Lab>) -> Router {
    Router::new()
        .route("/", get(index))
        .route(
            "/lab.js",
            get(|| async { asset("text/javascript; charset=utf-8", SCRIPT) }),
        )
        .route(
            "/lab.css",
            get(|| async { asset("text/css; charset=utf-8", STYLE) }),
        )
        .route("/api/state", get(state))
        .route("/api/preview", post(preview))
        .route("/api/save", post(save))
        .route("/api/apply", post(apply))
        .layer(middleware::from_fn_with_state(lab.clone(), guard))
        .with_state(lab)
}

/// Refuses a request for another host with 421, and a POST from another origin with 403.
async fn guard(State(lab): State<Arc<Lab>>, request: Request, next: Next) -> Response {
    if let Some(refusal) = refusal(&lab.guard, &request) {
        return refusal.into_response();
    }
    next.run(request).await
}

fn refusal(guard: &Guard, request: &Request) -> Option<StatusCode> {
    let header = |name| {
        request
            .headers()
            .get(name)
            .and_then(|value: &HeaderValue| value.to_str().ok())
    };
    if !header(header::HOST).is_some_and(|host| guard.allows_host(host)) {
        return Some(StatusCode::MISDIRECTED_REQUEST);
    }
    if request.method() == Method::POST
        && !header(header::ORIGIN).is_some_and(|origin| guard.allows_origin(origin))
    {
        return Some(StatusCode::FORBIDDEN);
    }
    None
}

/// The page, with its base URL at the prefix that a proxy serving the lab below a path sends.
async fn index(headers: HeaderMap) -> Html<String> {
    let prefix = guard::prefix(
        headers
            .get("x-forwarded-prefix")
            .and_then(|value| value.to_str().ok()),
    );
    Html(INDEX.replace(BASE_PLACEHOLDER, &format!("<base href=\"{prefix}/\">")))
}

fn asset(content_type: &'static str, body: &'static str) -> Response {
    ([(header::CONTENT_TYPE, content_type)], Body::from(body)).into_response()
}

async fn state(State(lab): State<Arc<Lab>>) -> Result<axum::Json<api::State>, api::ApiError> {
    blocking(move || api::state(lab.config.as_ref()))
        .await
        .map(axum::Json)
}

async fn preview(
    State(lab): State<Arc<Lab>>,
    axum::Json(edit): axum::Json<api::Edit>,
) -> Result<Html<String>, api::ApiError> {
    blocking(move || api::preview(lab.config.as_ref(), &edit)).await
}

async fn save(
    State(lab): State<Arc<Lab>>,
    axum::Json(edit): axum::Json<api::Edit>,
) -> Result<axum::Json<api::State>, api::ApiError> {
    blocking(move || api::save(lab.config.as_ref(), &edit))
        .await
        .map(axum::Json)
}

async fn apply(
    State(lab): State<Arc<Lab>>,
    axum::Json(edit): axum::Json<api::Edit>,
) -> Result<axum::Json<api::State>, api::ApiError> {
    blocking(move || api::apply(lab.config.as_ref(), &edit))
        .await
        .map(axum::Json)
}

/// Runs file and hook work on the blocking pool, off the threads that serve requests.
async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, crate::engine::error::Error> + Send + 'static,
) -> Result<T, api::ApiError> {
    match tokio::task::spawn_blocking(work).await {
        Ok(result) => result.map_err(api::ApiError),
        Err(join) => Err(api::ApiError(crate::engine::error::Error::Worker(
            join.to_string(),
        ))),
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use axum::http::Request;
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    use super::*;

    /// A configuration with two palettes, one target, a preview template, and the selection, all
    /// below a temporary directory.
    struct Fixture {
        dir: tempfile::TempDir,
    }

    impl Fixture {
        fn new(preview: bool) -> Self {
            let fixture = Self {
                dir: tempfile::tempdir().unwrap(),
            };
            let path = |name: &str| fixture.dir.path().join(name).display().to_string();
            let lab = if preview {
                format!("[lab]\npreview = '{}'\n", path("preview.html"))
            } else {
                String::new()
            };
            let config = format!(
                "palettes = '{}'\nselection = '{}'\n{lab}[[targets]]\ntemplate = '{}'\noutput = '{}'\n",
                path("palettes"),
                path("selected"),
                path("out.tmpl"),
                path("out/colors")
            );
            fixture.write("config.toml", &config);
            fixture.write("palettes/base.toml", "default = true\n\n[colors]\n  bg = '#282a36'\n  fg = '#f8f8f2'\n  name = 'not a color'\n");
            fixture.write(
                "palettes/soft.toml",
                "extends = 'base'\n\n[colors]\n  bg = '#424050'\n",
            );
            fixture.write(
                "preview.html",
                "<p style=\"background:{{ palette.colors.bg }}\">{{ name }}</p>",
            );
            fixture.write("out.tmpl", "{{ name }} {{ palette.colors.bg }}\n");
            fixture
        }

        fn write(&self, relative: &str, text: &str) {
            let path = self.dir.path().join(relative);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }

        fn read(&self, relative: &str) -> String {
            fs::read_to_string(self.dir.path().join(relative)).unwrap()
        }

        fn router(&self) -> Router {
            router(Arc::new(Lab {
                config: Some(self.dir.path().join("config.toml")),
                guard: Guard::new(&["system".to_owned()], 8341),
            }))
        }

        async fn send(&self, request: Request<Body>) -> (StatusCode, String) {
            let response = self.router().oneshot(request).await.unwrap();
            let status = response.status();
            let bytes = response.into_body().collect().await.unwrap().to_bytes();
            (status, String::from_utf8(bytes.to_vec()).unwrap())
        }

        async fn post(&self, path: &str, body: &str) -> (StatusCode, String) {
            let request = Request::post(path)
                .header(header::HOST, "system")
                .header(header::ORIGIN, "http://system")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(body.to_owned()))
                .unwrap();
            self.send(request).await
        }
    }

    fn get(path: &str) -> Request<Body> {
        Request::get(path)
            .header(header::HOST, "127.0.0.1:8341")
            .body(Body::empty())
            .unwrap()
    }

    #[tokio::test]
    async fn the_page_takes_its_base_url_from_a_valid_forwarded_prefix() {
        let fixture = Fixture::new(true);
        let cases = [
            (Some("/theme"), "<base href=\"/theme/\">"),
            (None, "<base href=\"/\">"),
            (Some("/x\"><script>"), "<base href=\"/\">"),
        ];
        for (prefix, expected) in cases {
            let mut request = get("/");
            if let Some(prefix) = prefix {
                request
                    .headers_mut()
                    .insert("x-forwarded-prefix", HeaderValue::from_static(prefix));
            }
            let (status, body) = fixture.send(request).await;
            assert_eq!(status, StatusCode::OK);
            assert!(body.contains(expected), "{prefix:?}");
        }
    }

    #[tokio::test]
    async fn the_guard_refuses_other_hosts_and_posts_from_other_origins() {
        let fixture = Fixture::new(true);
        let other_host = Request::get("/api/state")
            .header(header::HOST, "evil.example")
            .body(Body::empty())
            .unwrap();
        assert_eq!(
            fixture.send(other_host).await.0,
            StatusCode::MISDIRECTED_REQUEST
        );
        for origin in [None, Some("http://evil.example")] {
            let mut builder = Request::post("/api/apply")
                .header(header::HOST, "system")
                .header(header::CONTENT_TYPE, "application/json");
            if let Some(origin) = origin {
                builder = builder.header(header::ORIGIN, origin);
            }
            let (status, _) = fixture
                .send(builder.body(Body::from(r#"{"name":"soft"}"#)).unwrap())
                .await;
            assert_eq!(status, StatusCode::FORBIDDEN, "{origin:?}");
        }
        assert!(!fixture.dir.path().join("selected").exists());
    }

    #[tokio::test]
    async fn the_assets_have_their_content_types() {
        let fixture = Fixture::new(true);
        for (path, expected) in [
            ("/lab.js", "text/javascript; charset=utf-8"),
            ("/lab.css", "text/css; charset=utf-8"),
        ] {
            let response = fixture.router().oneshot(get(path)).await.unwrap();
            assert_eq!(response.headers()[header::CONTENT_TYPE], expected, "{path}");
        }
    }

    #[tokio::test]
    async fn state_lists_resolved_palettes_their_own_keys_and_the_selection() {
        let fixture = Fixture::new(false);
        let (status, body) = fixture.send(get("/api/state")).await;
        let state: serde_json::Value = serde_json::from_str(&body).unwrap();
        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            (&state["selected"], &state["preview"]),
            (&serde_json::json!("base"), &serde_json::json!(false))
        );
        assert_eq!(state["palettes"][1]["name"], "soft");
        assert_eq!(
            state["palettes"][1]["own"],
            serde_json::json!(["colors.bg"])
        );
        assert_eq!(state["palettes"][1]["values"]["colors"]["fg"], "#f8f8f2");
    }

    #[tokio::test]
    async fn preview_renders_the_template_with_unsaved_values() {
        let fixture = Fixture::new(true);
        let (status, body) = fixture
            .post(
                "/api/preview",
                r##"{"name":"soft","values":{"colors.bg":"#e6b2cf"}}"##,
            )
            .await;
        assert_eq!(
            (status, body.as_str()),
            (StatusCode::OK, "<p style=\"background:#e6b2cf\">soft</p>")
        );
        assert_eq!(
            fixture.post("/api/preview", r#"{"name":"nope"}"#).await.0,
            StatusCode::NOT_FOUND
        );
        assert_eq!(
            Fixture::new(false)
                .post("/api/preview", r#"{"name":"soft"}"#)
                .await
                .0,
            StatusCode::NOT_FOUND
        );
    }

    #[tokio::test]
    async fn save_writes_colors_into_the_palette_file_and_refuses_anything_else() {
        let fixture = Fixture::new(true);
        let (status, _) = fixture
            .post(
                "/api/save",
                r##"{"name":"soft","values":{"colors.bg":"#e6b2cf","colors.new":"#000000"}}"##,
            )
            .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            fixture.read("palettes/soft.toml"),
            "extends = 'base'\n\n[colors]\n  bg = '#e6b2cf'\n  new = '#000000'\n"
        );

        let before = fixture.read("palettes/soft.toml");
        let cases = [
            (
                r#"{"name":"soft","values":{"colors.bg":"red"}}"#,
                StatusCode::BAD_REQUEST,
            ),
            (
                r##"{"name":"soft","values":{"colors":"#000000"}}"##,
                StatusCode::BAD_REQUEST,
            ),
            (
                r##"{"name":"nope","values":{"colors.bg":"#000000"}}"##,
                StatusCode::NOT_FOUND,
            ),
            (
                r#"{"name":"soft","extra":1}"#,
                StatusCode::UNPROCESSABLE_ENTITY,
            ),
        ];
        for (body, expected) in cases {
            assert_eq!(fixture.post("/api/save", body).await.0, expected, "{body}");
        }
        assert_eq!(fixture.read("palettes/soft.toml"), before);
    }

    #[tokio::test]
    async fn apply_renders_the_targets_and_selects_the_palette() {
        let fixture = Fixture::new(true);
        let (status, body) = fixture.post("/api/apply", r#"{"name":"soft"}"#).await;
        let state: serde_json::Value = serde_json::from_str(&body).unwrap();
        assert_eq!(
            (status, &state["selected"]),
            (StatusCode::OK, &serde_json::json!("soft"))
        );
        assert_eq!(
            (fixture.read("selected"), fixture.read("out/colors")),
            ("soft\n".to_owned(), "soft #424050\n".to_owned())
        );
        assert_eq!(
            fixture.post("/api/apply", r#"{"name":"nope"}"#).await.0,
            StatusCode::NOT_FOUND
        );
    }
}
