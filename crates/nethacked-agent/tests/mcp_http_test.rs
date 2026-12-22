//! MCP over HTTP (`mcp/http.rs`) and the `nethacked-mcp` binary.

use nethacked_agent::graphql::MAX_BODY_BYTES;
use nethacked_agent::mcp::http::create_router;
use nethacked_agent::netconfig::{check_bind, resolve_bind_addr, resolve_seed, DEFAULT_MCP_BIND};
use nethacked_agent::AgentSession;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

struct Server {
    addr: String,
    task: tokio::task::JoinHandle<()>,
}

impl Drop for Server {
    fn drop(&mut self) {
        self.task.abort();
    }
}

async fn spawn(token: Option<&str>, seed: u64) -> Server {
    let app = create_router(seed, false, token.map(String::from), "127.0.0.1:0").unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap().to_string();
    let task = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    Server { addr, task }
}

fn send(addr: &str, method: &str, headers: &str, body: &str) -> (u16, String) {
    let mut s = TcpStream::connect(addr).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(60))).unwrap();
    let req = format!(
        "{method} /mcp HTTP/1.1\r\nHost: x\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n{headers}\r\n{body}",
        body.len()
    );
    s.write_all(req.as_bytes()).unwrap();
    let mut out = String::new();
    let _ = s.read_to_string(&mut out);
    let code = out.split_whitespace().nth(1).unwrap().parse().unwrap();
    (code, out.split_once("\r\n\r\n").map_or("", |p| p.1).into())
}

impl Server {
    async fn send(&self, method: &str, headers: &str, body: &str) -> (u16, String) {
        let (a, m) = (self.addr.clone(), method.to_string());
        let (h, b) = (headers.to_string(), body.to_string());
        tokio::task::spawn_blocking(move || send(&a, &m, &h, &b))
            .await
            .unwrap()
    }

    async fn post(&self, headers: &str, body: &Value) -> (u16, String) {
        self.send("POST", headers, &body.to_string()).await
    }
}

fn request(method: &str, params: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params})
}

fn result(reply: (u16, String)) -> Value {
    assert_eq!(reply.0, 200, "{}", reply.1);
    serde_json::from_str::<Value>(&reply.1).unwrap()["result"].clone()
}

fn observation(result: &Value) -> Value {
    serde_json::from_str(result["content"][0]["text"].as_str().unwrap()).unwrap()
}

fn observe() -> Value {
    request("tools/call", json!({"name": "nethacked_get_observation"}))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn initialize_list_and_step_over_http() {
    let server = spawn(None, 7).await;
    let init = request("initialize", json!({"protocolVersion": "2025-06-18"}));
    let r = result(server.post("", &init).await);
    assert_eq!(r["protocolVersion"], "2025-06-18");
    assert_eq!(r["serverInfo"]["name"], "nethacked-mcp");

    let version = "MCP-Protocol-Version: 2025-06-18\r\n";
    let list = result(
        server
            .post(version, &request("tools/list", json!({})))
            .await,
    );
    let tools = list["tools"].as_array().unwrap();
    assert!(tools.iter().any(|t| t["name"] == "nethacked_step"));

    // The first game has the router's seed.
    let first = observation(&result(server.post(version, &observe()).await));
    let seeded = AgentSession::new(7).unwrap().get_observation();
    assert_eq!(first["ascii_map"], json!(seeded.ascii_map));

    let step = json!({"name": "nethacked_step", "arguments": {"action": "wait"}});
    let after = result(server.post(version, &request("tools/call", step)).await);
    assert_eq!(observation(&after)["turn"], 2);
    // A second initialize keeps the game.
    result(server.post("", &init).await);
    let still = observation(&result(server.post(version, &observe()).await));
    assert_eq!(still["turn"], 2);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn http_does_not_agree_to_the_stdio_only_version() {
    let server = spawn(None, 42).await;
    for asked in ["2024-11-05", "2026-07-28"] {
        let init = request("initialize", json!({"protocolVersion": asked}));
        let r = result(server.post("", &init).await);
        assert_eq!(r["protocolVersion"], "2025-11-25", "{asked}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_unknown_version_header_is_400_with_no_body() {
    let server = spawn(None, 42).await;
    for version in ["2026-07-28", "2024-11-05", "nonsense"] {
        let header = format!("MCP-Protocol-Version: {version}\r\n");
        let reply = server
            .post(&header, &request("tools/list", json!({})))
            .await;
        assert_eq!(reply, (400, String::new()), "{version}");
    }
    for version in ["2025-11-25", "2025-06-18", "2025-03-26"] {
        let header = format!("MCP-Protocol-Version: {version}\r\n");
        let reply = server.post(&header, &request("ping", json!({}))).await;
        assert_eq!(reply.0, 200, "{version}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn notifications_and_responses_are_202_and_bad_messages_400() {
    let server = spawn(None, 42).await;
    let note = json!({"jsonrpc": "2.0", "method": "notifications/initialized"});
    assert_eq!(server.post("", &note).await, (202, String::new()));
    let response = json!({"jsonrpc": "2.0", "id": 3, "result": {}});
    assert_eq!(server.post("", &response).await, (202, String::new()));
    for bad in ["{oops", "[]", "{\"id\": 1}"] {
        let reply = server.send("POST", "", bad).await;
        assert_eq!(reply.0, 400, "{bad}");
        assert!(reply.1.contains("\"error\""), "{bad}: {}", reply.1);
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn get_and_delete_are_405() {
    let server = spawn(None, 42).await;
    for method in ["GET", "DELETE"] {
        assert_eq!(server.send(method, "", "").await.0, 405, "{method}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_foreign_origin_is_403() {
    let server = spawn(None, 42).await;
    let ping = request("ping", json!({}));
    for origin in [
        "http://evil.example",
        "http://localhost.evil.example",
        "http://127.0.0.1.evil.example:4001",
        "http://localhost:80@evil.example",
        "http://[::1]evil.example",
        "file://localhost",
        "null",
    ] {
        let header = format!("Origin: {origin}\r\n");
        assert_eq!(server.post(&header, &ping).await.0, 403, "{origin}");
        assert_eq!(server.send("GET", &header, "").await.0, 403, "{origin}");
    }
    // A second, foreign, header does not hide behind a local one.
    let two = "Origin: http://localhost\r\nOrigin: http://evil.example\r\n";
    assert_eq!(server.post(two, &ping).await.0, 403);
    for origin in [
        "http://localhost",
        "http://LOCALHOST:8080",
        "https://127.0.0.1:4001",
        "http://[::1]:3000",
    ] {
        let header = format!("Origin: {origin}\r\n");
        assert_eq!(server.post(&header, &ping).await.0, 200, "{origin}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_token_is_required_when_set() {
    let server = spawn(Some("made-up-test-token"), 42).await;
    let ping = request("ping", json!({}));
    for headers in [
        "",
        "Authorization: Bearer wrong\r\n",
        "Authorization: made-up-test-token\r\n",
    ] {
        assert_eq!(server.post(headers, &ping).await.0, 401, "{headers}");
        assert_eq!(server.send("GET", headers, "").await.0, 401);
    }
    let good = "Authorization: Bearer made-up-test-token\r\n";
    assert_eq!(server.post(good, &ping).await.0, 200);
    assert_eq!(server.send("GET", good, "").await.0, 405);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_body_over_the_limit_is_413() {
    let server = spawn(None, 42).await;
    let huge = request("ping", json!({"pad": "x".repeat(MAX_BODY_BYTES)}));
    assert_eq!(server.post("", &huge).await.0, 413);
}

#[test]
fn the_default_bind_is_loopback_and_others_need_a_token() {
    assert_eq!(
        resolve_bind_addr(&[], None, DEFAULT_MCP_BIND),
        "127.0.0.1:4001"
    );
    assert!(check_bind(DEFAULT_MCP_BIND, None).is_ok());
    assert!(check_bind("[::1]:0", None).is_ok());
    for bind in ["0.0.0.0:0", "[::]:0", "192.0.2.1:4001"] {
        let message = check_bind(bind, None).unwrap_err();
        assert!(message.contains("NETHACKED_TOKEN"), "{message}");
        assert!(check_bind(bind, Some("made-up-test-token")).is_ok());
    }
    assert!(check_bind("nonsense", None).is_err());
}

#[test]
fn the_seed_comes_from_the_flag_then_the_env_then_42() {
    let args = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    assert_eq!(resolve_seed(&args(&[]), None), Ok(42));
    assert_eq!(resolve_seed(&args(&[]), Some(String::new())), Ok(42));
    assert_eq!(resolve_seed(&args(&[]), Some("7".into())), Ok(7));
    assert_eq!(
        resolve_seed(&args(&["--seed", "9"]), Some("7".into())),
        Ok(9)
    );
    assert!(resolve_seed(&args(&["--seed"]), None).is_err());
    assert!(resolve_seed(&args(&["--seed", "x"]), None).is_err());
}

/// The binary with none of the caller's settings.
fn binary(args: &[&str]) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_nethacked-mcp"));
    c.args(args)
        .env_remove("NETHACKED_TOKEN")
        .env_remove("NETHACKED_BIND")
        .env_remove("NETHACKED_SEED")
        .env_remove("NETHACKED_DEV")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    c
}

#[test]
fn the_binary_refuses_to_serve_beyond_loopback_without_a_token() {
    let mut child = binary(&["--http", "--bind", "0.0.0.0:0"]).spawn().unwrap();
    let started = Instant::now();
    while child.try_wait().unwrap().is_none() {
        if started.elapsed() > Duration::from_secs(60) {
            let _ = child.kill();
            panic!("the server did not refuse");
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let out = child.wait_with_output().unwrap();
    assert!(!out.status.success());
    let message = String::from_utf8_lossy(&out.stderr);
    assert!(message.contains("set NETHACKED_TOKEN"), "{message}");
    assert!(!message.contains("listening"), "{message}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_origin_may_name_the_bound_host() {
    // The router only reads the host of `bind`; it is served on 127.0.0.1.
    let app = create_router(42, false, None, "192.0.2.1:4001").unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap().to_string();
    let task = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let server = Server { addr, task };
    let ping = request("ping", json!({}));
    let bound = "Origin: http://192.0.2.1:4001\r\n";
    assert_eq!(server.post(bound, &ping).await.0, 200);
    let other = "Origin: http://192.0.2.2:4001\r\n";
    assert_eq!(server.post(other, &ping).await.0, 403);
}

#[test]
fn stdio_is_the_default_and_takes_a_seed() {
    let map_of = |seed| AgentSession::new(seed).unwrap().get_observation().ascii_map;
    assert_ne!(map_of(7), map_of(42));
    for (args, seed) in [(&[][..], 42), (&["--seed", "7"][..], 7)] {
        let mut child = binary(args).spawn().unwrap();
        let init = request("initialize", json!({"protocolVersion": "2024-11-05"}));
        let mut stdin = child.stdin.take().unwrap();
        writeln!(stdin, "{init}\n{}", observe()).unwrap();
        drop(stdin);
        let out = child.wait_with_output().unwrap();
        let lines: Vec<Value> = String::from_utf8(out.stdout)
            .unwrap()
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();
        assert_eq!(lines[0]["result"]["protocolVersion"], "2024-11-05");
        let seeded = AgentSession::new(seed).unwrap().get_observation();
        let map = &observation(&lines[1]["result"])["ascii_map"];
        assert_eq!(map, &json!(seeded.ascii_map));
    }
}
