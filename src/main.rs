use axum::{
    Router, http::header, response::IntoResponse, routing::get,
};
use std::net::SocketAddr;

const INDEX: &str = include_str!("public/index.html");
const CSS: &str = include_str!("public/style.css");

const WARN: &str = "[\x1b[33mWARN\x1b[0m]";
const OK: &str = "[\x1b[32mOK\x1b[0m]";
const FAIL: &str = "[\x1b[31mFAIL\x1b[0m]";
const GET: &str = "[\x1b[35mGET\x1b[0m]";
const POST: &str = "[\x1b[35mPOST\x1b[0m]";


#[tokio::main]
async fn main() {
    #[cfg(debug_assertions)]
    test_color_output();


    println!("{} listening on 127.0.0.1:3000", OK);
    let app = Router::new()
        .route("/", get(serve_index))
        .route("/style.css", get(serve_style));
    let addr = SocketAddr::from(([127, 0, 0, 1], 3000));
    let listener = tokio::net::TcpListener::bind(addr).await.unwrap();
    axum::serve(listener, app).await.unwrap();
}

#[cfg(debug_assertions)]
fn test_color_output() {
    println!("COMPILED AS DEBUG");
    println!("testing color output");
    println!("{} YELLOW", WARN);
    println!("{} GREEN", OK);
    println!("{} RED", FAIL);
    println!("{} MAGENTA", GET);
    println!("{} MAGENTA", POST);
}

async fn serve_index() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "text/html; charset=utf-8")],
        INDEX,
    )
}

async fn serve_style() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "text/css; charset=utf8")],
        CSS,
    )
}