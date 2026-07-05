use askama::Template;
use axum::{response::Html, routing::get, Router};

const STYLE_CSS: &str = include_str!("assets/style.css");
const APP_JS: &str = include_str!("assets/app.js");

#[derive(Template)]
#[template(path = "index.html")]   // 现在会从src/templates查找
struct IndexTemplate {
    style_css: &'static str,
    app_js: &'static str,
}

async fn index_handler() -> impl axum::response::IntoResponse {
    let tmpl = IndexTemplate {
        style_css: STYLE_CSS,
        app_js: APP_JS,
    };
    Html(tmpl.render().unwrap())
}

pub fn routes() -> Router {
    Router::new().route("/", get(index_handler))
}