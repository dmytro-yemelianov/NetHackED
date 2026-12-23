//! NetHackED Model Context Protocol (MCP) Server.
//!
//! Standard JSON-RPC 2.0 server providing LLMs/agents direct tool control over
//! the deterministic NetHack simulation engine: over stdio, or with `--http`
//! over the Streamable HTTP transport (`--bind`, `NETHACKED_BIND`,
//! `NETHACKED_TOKEN`). `--seed` or `NETHACKED_SEED` sets the first game's seed.

use std::process::ExitCode;

use nethacked_agent::mcp::http::run_http_server;
use nethacked_agent::netconfig::{
    resolve_bind_addr, resolve_seed, token_from_env, DEFAULT_MCP_BIND,
};

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().collect();
    let seed = resolve_seed(&args, std::env::var("NETHACKED_SEED").ok())?;
    if !args.iter().any(|a| a == "--http") {
        return nethacked_agent::run_mcp_server(seed).map_err(|e| e.to_string());
    }
    let bind = resolve_bind_addr(
        &args,
        std::env::var("NETHACKED_BIND").ok(),
        DEFAULT_MCP_BIND,
    );
    // Every env value is read here: the session thread would race with it.
    let dev = nethacked_agent::stage::dev_from_env();
    run_http_server(&bind, seed, dev, token_from_env())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("nethacked-mcp: {e}");
            ExitCode::FAILURE
        }
    }
}
