//! `/mcp` (PROTOCOL.md 11): who may talk to the MCP server at all, in the order of the protocol. It decides for itself, before the
//! common rules of the hosts and the networks: they would tell a stranger that something is here.

use axum::body::to_bytes;
use axum::extract::{ConnectInfo, Request, State};
use axum::http::{header, HeaderValue, Method, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;

use crate::agent::Agent;
use crate::netpolicy::ConnInfo;

pub async fn handler(State(agent): State<Agent>, req: Request) -> Response {
    let hub = agent.mcp().clone();
    let conn = req.extensions().get::<ConnectInfo<ConnInfo>>().map(|c| c.0);
    // 1. Off, or not from this PC: there is nothing here.
    let Some(conn) = conn.filter(|c| hub.is_on() && c.remote.ip().to_canonical().is_loopback()) else { return StatusCode::NOT_FOUND.into_response() };
    // 2. A page of a browser (`Origin`), or another name of this PC.
    let port = conn.local.port();
    let named = req.headers().get(header::HOST).and_then(|h| h.to_str().ok()).is_some_and(|h| h == format!("127.0.0.1:{port}") || h.eq_ignore_ascii_case(&format!("localhost:{port}")));
    if req.headers().contains_key(header::ORIGIN) || !named {
        hub.refused();
        return StatusCode::FORBIDDEN.into_response();
    }
    // 3. The token of this server; the other tokens of Aisana do not fit.
    let token = req.headers().get(header::AUTHORIZATION).and_then(|v| v.to_str().ok()).and_then(|v| v.split_once(' ')).filter(|(scheme, _)| scheme.eq_ignore_ascii_case("bearer")).map(|(_, t)| t.trim());
    let expected = agent.mcp_token();
    // Without a stored token nothing fits.
    let given = token.filter(|_| expected.is_some());
    if let Err(refusal) = hub.guard().authorize(&conn.remote.ip().to_canonical().to_string(), given, expected.as_deref().unwrap_or("-")) {
        if refusal.status() == StatusCode::UNAUTHORIZED {
            hub.refused();
        }
        return refusal;
    }
    if req.method() != Method::POST {
        return (StatusCode::METHOD_NOT_ALLOWED, [(header::ALLOW, "POST")]).into_response();
    }
    let session = req.headers().get(crate::mcp::SESSION_HEADER).and_then(|v| v.to_str().ok()).map(str::to_string);
    let Ok(body) = to_bytes(req.into_body(), crate::mcp::MAX_BODY).await else { return StatusCode::PAYLOAD_TOO_LARGE.into_response() };
    let out = hub.message(&body, session.as_deref()).await;
    let status = StatusCode::from_u16(out.status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    let mut res = match out.body {
        Some(body) => (status, Json(body)).into_response(),
        None => status.into_response(),
    };
    res.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    if let Some(id) = out.session.and_then(|s| HeaderValue::from_str(&s).ok()) {
        res.headers_mut().insert(crate::mcp::SESSION_HEADER, id);
    }
    res
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actions::DryRunner;
    use crate::agent::AgentOptions;
    use std::net::SocketAddr;
    use std::sync::Arc;

    /// 404 for everybody who is not this PC. The connection is faked: a test that listened on the address of the network card
    /// would raise the firewall prompt of Windows on a developer PC.
    #[tokio::test(flavor = "multi_thread")]
    async fn t731_another_address_is_not_let_in() {
        let dir = tempfile::tempdir().unwrap();
        let agent = Agent::start(AgentOptions { bind_override: Some("127.0.0.1".into()), config_dir: Some(dir.path().to_path_buf()), client_dist: None, port_override: Some(0), runner: Arc::new(DryRunner), fixed_pair_code: None }).await.unwrap();
        agent.mcp_set(true).unwrap();
        let token = agent.mcp_token().unwrap();
        let ask = |remote: &str| {
            let conn = ConnInfo { remote: remote.parse::<SocketAddr>().unwrap(), local: "127.0.0.1:9000".parse().unwrap() };
            let mut req = Request::builder().method("POST").uri("/mcp").header("Host", "127.0.0.1:9000").header("Authorization", format!("Bearer {token}")).body(axum::body::Body::from("{}")).unwrap();
            req.extensions_mut().insert(ConnectInfo(conn));
            handler(State(agent.clone()), req)
        };
        for stranger in ["192.168.1.20:50000", "8.8.8.8:50000", "[::ffff:192.168.1.20]:50000", "[fe80::1]:50000"] {
            assert_eq!(ask(stranger).await.status(), StatusCode::NOT_FOUND, "{stranger}");
        }
        // The same request from this PC gets past the door: the address alone made the difference.
        for own in ["127.0.0.1:50000", "[::ffff:127.0.0.1]:50000"] {
            assert_eq!(ask(own).await.status(), StatusCode::BAD_REQUEST, "{own}");
        }
        agent.shutdown().await;
    }
}
