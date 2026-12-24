//! The handbook's data as MCP resources (`mcp/resources.rs`), over stdio (the
//! `nethacked-mcp` binary) and over the port.

use nethacked_agent::mcp::http::create_router;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::process::{Command, Stdio};
use std::time::Duration;

const DATA: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../web/handbook/data");
const ITEMS: &str = "nethacked://handbook/items.json";

fn request(id: u32, method: &str, params: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params})
}

/// What both transports are asked: the list, a read and an unknown address.
fn requests() -> [Value; 5] {
    let unknown = json!({"uri": "nethacked://handbook/no.json"});
    [
        request(1, "initialize", json!({"protocolVersion": "2025-06-18"})),
        request(2, "resources/list", json!({})),
        request(3, "resources/read", json!({"uri": ITEMS})),
        request(4, "resources/read", unknown),
        request(5, "resources/read", json!({})),
    ]
}

fn check(replies: &[Value]) {
    assert!(replies[0]["result"]["capabilities"]["resources"].is_object());
    let listed = replies[1]["result"]["resources"]
        .as_array()
        .expect("a list");
    let names: Vec<&str> = listed.iter().filter_map(|r| r["name"].as_str()).collect();
    let files = ["items", "monsters", "artifacts", "words", "ways", "counts"];
    assert_eq!(names, files.map(|f| format!("{f}.json")));
    assert_eq!(listed[0]["uri"], ITEMS);
    let items = std::fs::read_to_string(format!("{DATA}/items.json")).expect("items.json");
    assert_eq!(listed[0]["size"], items.len());
    let read = &replies[2]["result"]["contents"][0];
    assert_eq!(read["uri"], ITEMS);
    assert_eq!(read["mimeType"], "application/json");
    assert_eq!(read["text"], items);
    assert_eq!(replies[3]["error"]["code"], -32002);
    assert_eq!(replies[4]["error"]["code"], -32602);
}

#[test]
fn resources_over_stdio() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_nethacked-mcp"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("the server");
    let mut stdin = child.stdin.take().expect("stdin");
    for request in requests() {
        writeln!(stdin, "{request}").expect("a request");
    }
    drop(stdin);
    let out = child.wait_with_output().expect("an exit");
    let replies: Vec<Value> = String::from_utf8(out.stdout)
        .expect("text")
        .lines()
        .map(|l| serde_json::from_str(l).expect("json"))
        .collect();
    check(&replies);
}

fn post(addr: &str, body: &str) -> Value {
    let mut s = TcpStream::connect(addr).expect("a connection");
    s.set_read_timeout(Some(Duration::from_secs(60)))
        .expect("a timeout");
    let req = format!(
        "POST /mcp HTTP/1.1\r\nHost: x\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    s.write_all(req.as_bytes()).expect("sent");
    let mut out = String::new();
    s.read_to_string(&mut out).expect("a reply");
    let (head, body) = out.split_once("\r\n\r\n").expect("a response");
    assert!(head.starts_with("HTTP/1.1 200"), "{head}");
    serde_json::from_str(body).expect("json")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn resources_over_the_port() {
    let app = create_router(7, false, None, "127.0.0.1:0").expect("a router");
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("a port");
    let addr = listener.local_addr().expect("an address").to_string();
    let task = tokio::spawn(async move { axum::serve(listener, app).await.expect("served") });
    let replies =
        tokio::task::spawn_blocking(move || requests().map(|r| post(&addr, &r.to_string())));
    check(&replies.await.expect("replies"));
    task.abort();
}
