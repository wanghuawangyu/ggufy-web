use askama::Template;
use axum::response::Html;

const STYLE_CSS: &str = include_str!("assets/style.css");
const APP_JS: &str = include_str!("assets/app.js");

#[derive(Template)]
#[template(path = "index.html")]   // 模板位于项目根目录的 templates/ 下
struct IndexTemplate {
    style_css: &'static str,
    app_js: &'static str,
}

pub async fn index_handler() -> impl axum::response::IntoResponse {
    let tmpl = IndexTemplate {
        style_css: STYLE_CSS,
        app_js: APP_JS,
    };
        Html(tmpl.render().unwrap())
}