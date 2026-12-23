//! Shared network server configuration: bind address resolution and bearer-token auth.

use axum::http::{header::AUTHORIZATION, HeaderMap};
use std::net::{SocketAddr, ToSocketAddrs};

/// Where `nethacked-mcp --http` listens unless told otherwise.
pub const DEFAULT_MCP_BIND: &str = "127.0.0.1:4001";

/// The first game's seed unless told otherwise.
pub const DEFAULT_SEED: u64 = 42;

/// `--bind <addr>` on the command line wins, then a non-empty env value, else the default.
pub fn resolve_bind_addr(
    cli_args: &[String],
    env_bind: Option<String>,
    default_addr: &str,
) -> String {
    if let Some(pos) = cli_args.iter().position(|a| a == "--bind") {
        if let Some(addr) = cli_args.get(pos + 1) {
            return addr.clone();
        }
    }
    match env_bind {
        Some(addr) if !addr.trim().is_empty() => addr,
        _ => default_addr.to_string(),
    }
}

/// The shared secret from `NETHACKED_TOKEN`, if set and non-empty.
pub fn token_from_env() -> Option<String> {
    std::env::var("NETHACKED_TOKEN")
        .ok()
        .filter(|t| !t.is_empty())
}

/// True when no token is configured, or the request carries `Authorization: Bearer <token>`.
pub fn bearer_ok(headers: &HeaderMap, token: Option<&str>) -> bool {
    let Some(expected) = token else { return true };
    headers
        .get(AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .map(|got| got == expected)
        .unwrap_or(false)
}

/// The addresses of `bind`. Without a token every one must be loopback: any
/// other is refused, and nothing has been bound yet.
pub fn check_bind(bind: &str, token: Option<&str>) -> Result<Vec<SocketAddr>, String> {
    let addrs: Vec<SocketAddr> = bind
        .to_socket_addrs()
        .map_err(|e| format!("bad bind address '{bind}': {e}"))?
        .collect();
    if addrs.is_empty() {
        return Err(format!("bind address '{bind}' names no address"));
    }
    if token.is_none() && !addrs.iter().all(|a| a.ip().is_loopback()) {
        return Err(format!(
            "refusing to listen on {bind} without a token: set NETHACKED_TOKEN to a secret \
             of your own, or bind a loopback address such as {DEFAULT_MCP_BIND}"
        ));
    }
    Ok(addrs)
}

/// `--seed <n>` on the command line wins, then a non-empty env value, else 42.
pub fn resolve_seed(cli_args: &[String], env_seed: Option<String>) -> Result<u64, String> {
    let given = match cli_args.iter().position(|a| a == "--seed") {
        Some(pos) => Some(
            cli_args
                .get(pos + 1)
                .cloned()
                .ok_or("--seed takes a number")?,
        ),
        None => env_seed.filter(|s| !s.trim().is_empty()),
    };
    match given {
        Some(s) => s
            .trim()
            .parse()
            .map_err(|_| format!("bad seed '{s}': a number from 0 to {}", u64::MAX)),
        None => Ok(DEFAULT_SEED),
    }
}
