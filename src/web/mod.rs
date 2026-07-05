use askama::Template;
use axum::{extract::State, response::Html};
use std::sync::Arc;

use crate::api::AppState;

const STYLE_CSS: &str = include_str!("assets/style.css");
const APP_JS: &str = include_str!("assets/app.js");

#[derive(Template)]
#[template(path = "index.html")]
struct IndexTemplate {
    style_css: &'static str,
    app_js: &'static str,
    scan_dirs: String,
}

pub async fn index_handler(
    State(state): State<Arc<AppState>>,
) -> impl axum::response::IntoResponse {
    let dirs = state.scan_dirs.lock().await;
    let scan_dirs = dirs.iter()
        .map(|p| p.display().to_string())
        .collect::<Vec<_>>()
        .join(", ");
    drop(dirs);

    let tmpl = IndexTemplate {
        style_css: STYLE_CSS,
        app_js: APP_JS,
        scan_dirs,
    };
    Html(tmpl.render().unwrap())
}