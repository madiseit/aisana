pub mod api_auth;
pub mod host;
pub mod http;
pub mod mcp;
pub mod static_files;
pub mod ws;

use std::path::PathBuf;

use axum::extract::{ConnectInfo, DefaultBodyLimit, Request, State};
use axum::http::{header, HeaderValue, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use axum::routing::{any, delete, get, post, put};
use axum::{middleware, Router};
use tower_http::set_header::SetResponseHeaderLayer;

use crate::agent::Agent;
use crate::netpolicy::{ConnInfo, Verdict};

/// Request body limit for HTTP endpoints (PROTOCOL.md 1).
pub const MAX_BODY_BYTES: usize = 16384;

/// The network policy for plain HTTP (DATA_MODEL.md 11.2): on a public network the web client and `/api/*` do not exist.
/// `/ws` decides for itself, because it needs the handshake mode.
async fn network_policy(State(agent): State<Agent>, req: Request, next: Next) -> Response {
    let path = req.uri().path();
    // "/mcp" decides for itself (PROTOCOL.md 11): this PC only.
    let kind = if path == "/ws" || path == "/mcp" {
        return next.run(req).await;
    } else if path == "/api" || path.starts_with("/api/") {
        crate::netpolicy::Request::Api
    } else {
        crate::netpolicy::Request::Static
    };
    let Some(conn) = req.extensions().get::<ConnectInfo<ConnInfo>>().map(|c| c.0) else { return next.run(req).await };
    // The first lookup of a network asks Windows: keep it off the async threads.
    let verdict = tokio::task::spawn_blocking(move || agent.network_verdict(&conn, kind)).await.unwrap_or(Verdict::NotFound);
    match verdict {
        Verdict::Allow => next.run(req).await,
        _ => StatusCode::NOT_FOUND.into_response(),
    }
}

/// T29.P: the `Host` of every request, the socket included, must name this PC (see `host`).
async fn host_policy(State(agent): State<Agent>, req: Request, next: Next) -> Response {
    // "/mcp" is stricter, and says nothing while it is off (PROTOCOL.md 11).
    if req.uri().path() == "/mcp" {
        return next.run(req).await;
    }
    let named = req.headers().get(header::HOST).and_then(|h| h.to_str().ok());
    if named.is_some_and(|name| host::allowed(name, host::pc_names(), &agent.allowed_hosts())) {
        return next.run(req).await;
    }
    (StatusCode::FORBIDDEN, "this address is not allowed: add the name to server.allowedHosts in config.json").into_response()
}

pub fn router(agent: Agent, client_dist: Option<PathBuf>) -> Router {
    let policy_state = agent.clone();
    let host_state = agent.clone();
    // T74.1: the wallpapers of the web client: the one that came with the program and those downloaded since.
    let bundled = crate::wallpapers::bundled(client_dist.as_deref());
    let config_dir = agent.config_dir().to_path_buf();
    let wallpaper = move |axum::extract::Path(file): axum::extract::Path<String>| async move {
        match crate::wallpapers::find(&config_dir, bundled.as_deref(), &file).map(std::fs::read) {
            Some(Ok(bytes)) => ([(header::CONTENT_TYPE, "image/webp")], bytes).into_response(),
            _ => StatusCode::NOT_FOUND.into_response(),
        }
    };
    let router = Router::new()
        .route("/wallpapers/{file}", get(wallpaper))
        .route("/ws", get(ws::handler))
        .route("/api/health", get(http::health))
        .route("/api/notify", post(http::notify))
        .route("/api/status", post(http::status_upsert))
        .route("/api/status/{id}", delete(http::status_delete))
        .route("/api/vars/{name}", put(http::var_put).delete(http::var_delete))
        .route("/api/cc/statusline", post(http::cc_statusline))
        .route("/api/cc/permission", post(http::cc_permission))
        .route("/mcp", any(mcp::handler))
        .route("/api", any(http::api_not_found))
        .route("/api/{*rest}", any(http::api_not_found));
    static_files::attach(router, client_dist)
        .layer(middleware::from_fn(static_files::no_cache_html))
        .layer(SetResponseHeaderLayer::overriding(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff")))
        .layer(DefaultBodyLimit::max(MAX_BODY_BYTES))
        .layer(middleware::from_fn_with_state(policy_state, network_policy))
        .layer(middleware::from_fn_with_state(host_state, host_policy))
        .with_state(agent)
}
