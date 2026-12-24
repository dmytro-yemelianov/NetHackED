//! JSON-RPC 2.0 standard protocol streaming over stdio for autonomous AI pairs.

use serde_json::{json, Value};

use crate::commands::action_args_from_json;
use crate::rpc::{
    self, error_response, result_response, RpcRequest, INTERNAL_ERROR, INVALID_PARAMS,
    METHOD_NOT_FOUND,
};
use crate::session::AgentSession;

pub fn handle_jsonrpc_request(session: &mut AgentSession, line: &str) -> Option<Value> {
    handle_jsonrpc_line(session, Ok(line))
}

pub fn handle_jsonrpc_line(session: &mut AgentSession, line: Result<&str, ()>) -> Option<Value> {
    let req = match rpc::parse_request(line) {
        Ok(r) => r,
        Err(err) => return Some(err),
    };
    let RpcRequest { id, method, params } = req;
    let reply = dispatch(session, &method, &params);
    // Notifications (no id) never get a response.
    let id = id?;
    Some(match reply {
        Ok(result) => result_response(id, result),
        Err((code, msg)) => error_response(id, code, msg),
    })
}

fn dispatch(
    session: &mut AgentSession,
    method: &str,
    params: &Value,
) -> Result<Value, (i64, String)> {
    match method {
        "nethacked.getObservation" => Ok(json!(session.get_observation())),
        "nethacked.renderAscii" => {
            Ok(json!({ "ascii": crate::ascii::render_ascii_map(session.world()) }))
        }
        "nethacked.step" => {
            let action_str = params
                .get("action")
                .and_then(|a| a.as_str())
                .unwrap_or("wait");
            let args = action_args_from_json(params, session.player_coord())
                .map_err(|m| (INVALID_PARAMS, m))?;
            let action = session
                .parse_named(action_str, &args)
                .map_err(|m| (INVALID_PARAMS, m))?;
            let obs = session.step(action).map_err(|m| (INTERNAL_ERROR, m))?;
            Ok(json!(obs))
        }
        "nethacked.getInventory" => Ok(json!(session.inventory_rows())),
        "nethacked.getDiscoveries" => {
            let class = params.get("class").and_then(|c| c.as_str());
            Ok(json!(
                session.discovery_rows(class.and_then(|c| c.chars().next()))
            ))
        }
        "nethacked.inspectTile" => {
            let x = params
                .get("x")
                .and_then(|v| v.as_u64())
                .ok_or((INVALID_PARAMS, "missing integer 'x'".to_string()))?
                as usize;
            let y = params
                .get("y")
                .and_then(|v| v.as_u64())
                .ok_or((INVALID_PARAMS, "missing integer 'y'".to_string()))?
                as usize;
            session
                .inspect_tile(x, y)
                .map(|i| json!(i))
                .map_err(|e| (INVALID_PARAMS, e))
        }
        _ => Err((METHOD_NOT_FOUND, format!("Method '{method}' not found"))),
    }
}

/// Run streaming JSON-RPC 2.0 loop over stdin/stdout.
pub fn run_jsonrpc_server(seed: u64) -> std::io::Result<()> {
    let mut session = AgentSession::new(seed).map_err(std::io::Error::other)?;
    #[cfg(not(target_arch = "wasm32"))]
    session.start_host_clock();
    let stdin = std::io::stdin();
    crate::stdio::serve_lines(stdin.lock(), std::io::stdout(), |line| {
        handle_jsonrpc_line(&mut session, line).map(|v| v.to_string())
    })
}
