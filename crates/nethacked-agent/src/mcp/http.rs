//! MCP's Streamable HTTP transport (specification 2025-11-25) at `/mcp`: one
//! JSON-RPC message a POST, answered as JSON (no SSE), no session id, one game
//! per process.

use std::sync::{mpsc, Arc};

use axum::{
    body::{to_bytes, Body},
    extract::{Request, State},
    http::{header, HeaderMap, StatusCode},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::post,
    Json, Router,
};
use serde_json::{json, Value};
use tokio::sync::oneshot;

use super::{handle_mcp_line, HTTP_PROTOCOL_VERSIONS};
use crate::graphql::MAX_BODY_BYTES;
use crate::netconfig::{bearer_ok, check_bind};
use crate::rpc::parse_request;
use crate::session::AgentSession;

const VERSION_HEADER: &str = "mcp-protocol-version";

/// One message for the session thread, and where its reply goes.
struct Job {
    line: Result<String, ()>,
    reply: oneshot::Sender<Option<Value>>,
}

#[derive(Clone)]
struct McpApp {
    session: mpsc::Sender<Job>,
    token: Option<Arc<str>>,
    bound_host: Arc<str>,
}

/// The thread that owns the game, as `SessionActor` of `graphql.rs` does.
/// `dev` is the caller's, read before the thread starts.
fn spawn_session(seed: u64, dev: bool, live: bool) -> Result<mpsc::Sender<Job>, String> {
    let (tx, rx) = mpsc::channel::<Job>();
    let (ready_tx, ready_rx) = mpsc::channel::<Result<(), String>>();
    std::thread::Builder::new()
        .name("nethacked-mcp-session".to_string())
        .spawn(move || {
            let mut session = match AgentSession::new(seed) {
                Ok(session) => session,
                Err(e) => {
                    let _ = ready_tx.send(Err(e));
                    return;
                }
            };
            session.set_dev(dev);
            if live {
                session.start_host_clock();
            }
            let _ = ready_tx.send(Ok(()));
            while let Ok(job) = rx.recv() {
                let line = job.line.as_deref().map_err(|_| ());
                let _ = job.reply.send(handle_mcp_line(&mut session, line));
            }
        })
        .map_err(|e| format!("failed to start the session thread: {e}"))?;
    ready_rx
        .recv()
        .map_err(|_| "the session thread ended".to_string())??;
    Ok(tx)
}

/// The router of `/mcp`. `bind` is the address it is served on: its host is,
/// with the loopback names, what an `Origin` header may name.
pub fn create_router(
    seed: u64,
    dev: bool,
    token: Option<String>,
    bind: &str,
) -> Result<Router, String> {
    router((seed, dev, false), token, bind)
}

/// [`create_router`]; `live` starts the session at the host's time.
fn router(
    (seed, dev, live): (u64, bool, bool),
    token: Option<String>,
    bind: &str,
) -> Result<Router, String> {
    let bound_host = bind.rsplit_once(':').map_or(bind, |(host, _)| host);
    let app = McpApp {
        session: spawn_session(seed, dev, live)?,
        token: token.map(Arc::from),
        bound_host: Arc::from(bound_host),
    };
    // Only POST: axum answers 405 to GET and DELETE.
    Ok(Router::new()
        .route("/mcp", post(post_mcp))
        .layer(middleware::from_fn_with_state(app.clone(), guard))
        .with_state(app))
}

/// Serve `/mcp` on `bind` until the process ends. Refuses, before it binds, an
/// address beyond loopback when there is no token.
pub fn run_http_server(
    bind: &str,
    seed: u64,
    dev: bool,
    token: Option<String>,
) -> Result<(), String> {
    let addrs = check_bind(bind, token.as_deref())?;
    let app = router((seed, dev, true), token, bind)?;
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(|e| format!("failed to start the async runtime: {e}"))?;
    runtime.block_on(async {
        let listener = tokio::net::TcpListener::bind(&addrs[..])
            .await
            .map_err(|e| format!("failed to bind {bind}: {e}"))?;
        let local = listener.local_addr().map_err(|e| e.to_string())?;
        eprintln!("nethacked-mcp listening on http://{local}/mcp");
        axum::serve(listener, app)
            .await
            .map_err(|e| format!("HTTP server error: {e}"))
    })
}

/// Whether `origin` (`scheme://host[:port]`) names a loopback host or `bound`.
fn origin_allowed(origin: &str, bound: &str) -> bool {
    let Some(rest) = origin
        .strip_prefix("http://")
        .or_else(|| origin.strip_prefix("https://"))
    else {
        return false;
    };
    let end = match rest.strip_prefix('[') {
        Some(v6) => v6.find(']').map(|i| i + 2),
        None => Some(rest.find(':').unwrap_or(rest.len())),
    };
    let Some((host, port)) = end.map(|i| rest.split_at(i)) else {
        return false;
    };
    let port_ok = port.is_empty()
        || port
            .strip_prefix(':')
            .is_some_and(|p| p.parse::<u16>().is_ok());
    let loopback = host.eq_ignore_ascii_case("localhost")
        || host
            .trim_start_matches('[')
            .trim_end_matches(']')
            .parse::<std::net::IpAddr>()
            .is_ok_and(|ip| ip.is_loopback());
    port_ok && (loopback || host.eq_ignore_ascii_case(bound))
}

/// Every request, whatever its method: a foreign `Origin` is 403 (DNS
/// rebinding), then a missing or wrong token 401.
async fn guard(State(app): State<McpApp>, request: Request, next: Next) -> Response {
    let foreign = request
        .headers()
        .get_all(header::ORIGIN)
        .iter()
        .any(|o| !o.to_str().is_ok_and(|o| origin_allowed(o, &app.bound_host)));
    if foreign {
        return StatusCode::FORBIDDEN.into_response();
    }
    if !bearer_ok(request.headers(), app.token.as_deref()) {
        let challenge = [(header::WWW_AUTHENTICATE, "Bearer")];
        return (StatusCode::UNAUTHORIZED, challenge).into_response();
    }
    next.run(request).await
}

/// Without the header the version is 2025-03-26, which is served.
fn version_served(headers: &HeaderMap) -> bool {
    headers.get_all(VERSION_HEADER).iter().all(|v| {
        v.to_str()
            .is_ok_and(|v| HTTP_PROTOCOL_VERSIONS.contains(&v))
    })
}

/// A client's answer to a request of the server: no method, and an outcome.
fn is_response(line: &str) -> bool {
    serde_json::from_str::<Value>(line).is_ok_and(|v| {
        v.get("method").is_none() && (v.get("result").is_some() || v.get("error").is_some())
    })
}

/// `initialize` may agree to a version that only stdio serves: HTTP does not.
fn keep_to_http_versions(reply: &mut Value) {
    if let Some(version) = reply.pointer_mut("/result/protocolVersion") {
        if !version
            .as_str()
            .is_some_and(|v| HTTP_PROTOCOL_VERSIONS.contains(&v))
        {
            *version = json!(HTTP_PROTOCOL_VERSIONS[0]);
        }
    }
}

async fn post_mcp(State(app): State<McpApp>, headers: HeaderMap, body: Body) -> Response {
    if !version_served(&headers) {
        return StatusCode::BAD_REQUEST.into_response();
    }
    let Ok(bytes) = to_bytes(body, MAX_BODY_BYTES).await else {
        return (StatusCode::PAYLOAD_TOO_LARGE, "request body too large").into_response();
    };
    let line = String::from_utf8(bytes.to_vec()).map_err(|_| ());
    if line.as_deref().is_ok_and(is_response) {
        return StatusCode::ACCEPTED.into_response();
    }
    // A message that is no JSON-RPC request is 400, with the error as its body.
    let malformed = parse_request(line.as_deref().map_err(|_| ())).is_err();
    let (reply, answer) = oneshot::channel();
    if app.session.send(Job { line, reply }).is_err() {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    }
    match answer.await {
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
        Ok(None) => StatusCode::ACCEPTED.into_response(),
        Ok(Some(error)) if malformed => (StatusCode::BAD_REQUEST, Json(error)).into_response(),
        Ok(Some(mut reply)) => {
            keep_to_http_versions(&mut reply);
            Json(reply).into_response()
        }
    }
}
