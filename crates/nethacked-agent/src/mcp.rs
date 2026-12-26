//! JSON-RPC 2.0 message parser and dispatcher for Model Context Protocol (MCP):
//! the stdio server here, the HTTP one in [`http`].

use serde_json::{json, Value};

use crate::choose_new_game;
use crate::commands::action_args_from_json;
use crate::rpc::{
    self, error_response, result_response, RpcRequest, INVALID_PARAMS, METHOD_NOT_FOUND,
};
use crate::session::AgentSession;
use nethacked_data::ruleset::{Ruleset, RulesetRef};

#[cfg(not(target_arch = "wasm32"))]
pub mod http;
mod resources;

/// Every action string `nethacked_step` accepts; also used as the schema enum.
pub const STEP_ACTIONS: &[&str] = &[
    "move_north",
    "move_east",
    "move_south",
    "move_west",
    "move_northeast",
    "move_northwest",
    "move_southeast",
    "move_southwest",
    "wait",
    "pickup",
    "pay",
    "pray",
    "sacrifice",
    "eat",
    "cast",
    "ascend",
    "descend",
    "kick_north",
    "kick_east",
    "kick_south",
    "kick_west",
];

/// The equipment actions `nethacked_step` accepts besides [`STEP_ACTIONS`]
/// (M3), also in the schema enum. The item is `index`; `text` carries what
/// `index` and `direction` cannot (`commands/m3.rs`): the ring hand of
/// `puton`, the indices of `takeoffall`, the count of `wieldcount` and
/// `quivercount`, `throw`'s shot limit, `enhance`'s skill; `quiver` and
/// `quivercount` take `index` or the `expected_item` token.
pub const M3_STEP_ACTIONS: &[&str] = &[
    "wield",
    "wear",
    "remove",
    "takeoff",
    "puton",
    "takeoffall",
    "wieldhands",
    "wieldcount",
    "quiver",
    "quiverempty",
    "quivercount",
    "swap",
    "twoweapon",
    "throw",
    "fire",
    "enhance",
];

/// The talk, rush, travel and bill actions `nethacked_step` accepts besides `pay`, also in
/// the schema enum: `chat`, `run` and `rush` take `direction`, `travel` takes `x` and `y`;
/// `run<dir>` is the shifted walk key.
#[rustfmt::skip]
pub const M5C_STEP_ACTIONS: &[&str] = &[
    "chat", "run", "rush", "travel", "retravel", "inventorybill",
    "runwest", "runnorthwest", "runnorth", "runnortheast",
    "runeast", "runsoutheast", "runsouth", "runsouthwest",
];

/// The naming, dropping and picking actions `nethacked_step` accepts besides
/// [`STEP_ACTIONS`] and [`M3_STEP_ACTIONS`], also in the schema enum.
/// `text` carries what `index` cannot (`commands/m4.rs`): the count, the
/// picks, the name, the letters.
pub const M4_STEP_ACTIONS: &[&str] = &[
    "drop_count",
    "pickup_some",
    "call_type",
    "name_item",
    "call_floor",
    "rename_discovery",
    "adjust",
];

/// M6A: the actions at the square underfoot, also in the schema enum.
/// `quaff` without `index` drinks from the fountain or the sink; `dip` takes
/// `text` "index:here" for the feature underfoot.
pub const M6A_STEP_ACTIONS: &[&str] = &[
    "sit", "force", "loot", "tip", "quaff", "dip", "teleport", "overview", "annotate",
];

/// M7a and M7b: the commands of magic and of items, also in the schema enum. The item is `index`,
/// the square `target`.
pub const M7_STEP_ACTIONS: &[&str] = &[
    "cast_at",
    "cast_ask",
    "turn",
    "jump",
    "monster",
    "ride",
    "spells",
    "offer",
    "engrave_with",
    "break_wand",
    "invoke",
    "eat_here",
    "tin_here",
    "terrain",
    "genocided",
];

/// The tools, scrolls, wands and doors, also in the schema enum: without
/// `apply` and `read` a client that keeps to the schema cannot do the
/// invocation. The item is `index`; the doors and `untrap` take a `direction`.
#[rustfmt::skip]
pub const TOOL_STEP_ACTIONS: &[&str] = &[
    "apply", "read", "zap_selected", "rub", "drop", "engrave", "search",
    "open_door", "close_door", "untrap",
];

/// The protocol versions `initialize` agrees to, the latest first; the last
/// one is served over stdio only.
pub const PROTOCOL_VERSIONS: &[&str] = &["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

/// The versions of [`PROTOCOL_VERSIONS`] that the Streamable HTTP transport has.
pub const HTTP_PROTOCOL_VERSIONS: &[&str] = PROTOCOL_VERSIONS.split_at(3).0;

/// The version the client asks for when the server knows it, else the latest.
fn initialize_result(params: &Value) -> Value {
    let asked = params.get("protocolVersion").and_then(Value::as_str);
    let version = PROTOCOL_VERSIONS
        .iter()
        .find(|v| Some(**v) == asked)
        .unwrap_or(&PROTOCOL_VERSIONS[0]);
    json!({
        "protocolVersion": version,
        "capabilities": { "tools": {}, "resources": {} },
        "serverInfo": { "name": "nethacked-mcp", "version": env!("CARGO_PKG_VERSION") }
    })
}

pub fn handle_mcp_request(session: &mut AgentSession, line: &str) -> Option<Value> {
    handle_mcp_line(session, Ok(line))
}

pub fn handle_mcp_line(session: &mut AgentSession, line: Result<&str, ()>) -> Option<Value> {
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
        "initialize" => Ok(initialize_result(params)),
        "notifications/initialized" => Ok(Value::Null),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(with_list_tools(tools_list())),
        "resources/list" => Ok(resources::list()),
        "resources/read" => resources::read(params),
        "tools/call" => {
            let tool_name = params.get("name").and_then(|n| n.as_str()).ok_or((
                INVALID_PARAMS,
                "tools/call requires params.name".to_string(),
            ))?;
            let args = params.get("arguments").cloned().unwrap_or(json!({}));
            let text = call_list_tool(session, tool_name, &args)
                .unwrap_or_else(|| call_tool(session, tool_name, &args))
                .map_err(|m| (INVALID_PARAMS, m))?;
            Ok(json!({ "content": [ { "type": "text", "text": text } ] }))
        }
        _ => Err((METHOD_NOT_FOUND, format!("Method '{method}' not found"))),
    }
}

fn tools_list() -> Value {
    json!({
        "tools": [
            {
                "name": "nethacked_get_observation",
                "description": "Get the current structured game observation, player stats, visible monsters, and ASCII viewport.",
                "inputSchema": {
                    "type": "object",
                    "properties": {}
                }
            },
            step_tool(),
            {
                "name": "nethacked_inspect_tile",
                "description": "Inspect tile properties and occupant at specific (x, y) coordinate.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "x": { "type": "integer" },
                        "y": { "type": "integer" }
                    },
                    "required": ["x", "y"]
                }
            },
            {
                "name": "nethacked_render_map",
                "description": "Render the full 80x21 ASCII dungeon map as visible to the player.",
                "inputSchema": {
                    "type": "object",
                    "properties": {}
                }
            },
            {
                "name": "nethacked_reset_game",
                "description": "Reset the game session with a new seed.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "seed": { "type": "integer" }
                    }
                }
            },
            {
                "name": "nethacked_get_roles",
                "description": "Get available NetHack player roles, races, and their attributes.",
                "inputSchema": {
                    "type": "object",
                    "properties": {}
                }
            },
            {
                "name": "nethacked_reset_with_character",
                "description": "Reset the game simulation with customized character role, race, and alignment.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "seed": { "type": "integer" },
                        "name": { "type": "string" },
                        "role": { "type": "string", "enum": nethacked_data::ROLES.iter().map(|r| r.name.to_lowercase()).collect::<Vec<_>>() }, // static-ok: no world yet
                        "race": { "type": "string", "enum": ["human", "elf", "dwarf", "gnome", "orc"] },
                        "gender": { "type": "string", "enum": ["male", "female"] },
                        "alignment": { "type": "string", "enum": ["lawful", "neutral", "chaotic"] }, "pettype": { "type": "string", "enum": ["dog", "cat", "horse", "none", "random"] }
                    }
                }
            }
        ]
    })
}

/// `nethacked_step`: one action, with the item, direction, text and item
/// token it takes.
fn step_tool() -> Value {
    json!({
        "name": "nethacked_step",
        "description": "Execute a game action and return the next observation. 'sacrifice'/'eat'/'cast' and the equipment actions take an optional 'index' (the item); 'cast', 'throw' and 'fire' take a 'direction' (8 compass names). 'text' carries the rest: 'puton' left|right, 'takeoffall' item indices, 'wieldcount'/'quivercount' the count, 'throw' the shot limit, 'enhance' the skill (C name, e.g. 'long sword'). The M4 actions: 'drop_count' (index, text count), 'pickup_some' (text 'index:count ...'), 'call_type'/'name_item' (index, text name), 'call_floor' (text name; optional x and y together, the map square, else the hero's own), 'rename_discovery' (text 'row name': 'row' is the 'number' a row of nethacked_get_discoveries carries (the `\\` command's list), the type's place in C's disco[]: its class's base and the order in which you met it), 'adjust' (text 'from to [count]'). 'quiver' and 'quivercount' take 'index' or the 'expected_item' token. When the observation carries a 'question' (text, kind YesNo|YesNoQuit|Text|Menu|Position, rows, and heads: titles that stand before the row of their number, shown and never chosen; rows keep their order), nothing else is accepted: 'answer' takes 'text' (yesno: y or n, and q for YesNoQuit; text: the line; menu: row numbers from 0, each 'row' or 'row:count', empty for none; position: 'x,y') and 'answer_quit' leaves it (Escape). Dropping a thing in a shop asks the shopkeeper's offer (YesNoQuit): y sells it. The shop, travel and talk actions: 'chat' (direction), 'run' (direction), 'rush' (direction), 'runwest' and the other 'run<dir>' (shifted walk), 'travel' (x and y, the goal), 'retravel' (the last goal), 'inventorybill', and 'pay'. The terrain actions: 'sit', 'force' and 'teleport' take nothing; 'quaff' takes an optional 'index', and without it drinks from the fountain or sink underfoot; 'dip' takes 'index' (or 'text', an index with or without ':here', as in 'index:here') and dips that item into the feature underfoot. The tools and doors: 'apply', 'read', 'rub' and 'drop' take 'index'; 'zap_selected' takes 'index' (the wand) and 'direction'; 'engrave' takes 'text' and writes it in the dust; 'search' takes nothing; 'open_door', 'close_door' and 'untrap' take a 'direction'. Dev mode only (NETHACKED_DEV=1) and not in the enum: 'stage' sets up a game state from a JSON object in 'stage' (see docs/workflow.md).",
        "inputSchema": {
            "type": "object",
            "properties": {
                "action": {
                    "type": "string",
                    "enum": STEP_ACTIONS.iter().chain(M3_STEP_ACTIONS).chain(M4_STEP_ACTIONS).chain(M5C_STEP_ACTIONS).chain(M6A_STEP_ACTIONS).chain(M7_STEP_ACTIONS).chain(TOOL_STEP_ACTIONS).chain(crate::QUESTION_STEP_ACTIONS).collect::<Vec<_>>()
                },
                "index": { "type": "integer" },
                "direction": { "type": "string" },
                "text": { "type": "string" },
                "x": { "type": "integer" },
                "y": { "type": "integer" },
                "expected_item": { "type": "object" }
            },
            "required": ["action"]
        }
    })
}

/// A fresh default game; dev mode stays as it was.
fn reset_keeping_dev(session: &mut AgentSession, seed: u64) -> Result<(), String> {
    *session = AgentSession::new(seed)?.replacing(session);
    Ok(())
}

fn call_tool(session: &mut AgentSession, name: &str, args: &Value) -> Result<String, String> {
    match name {
        "nethacked_get_observation" => {
            let obs = session.get_observation();
            Ok(serde_json::to_string_pretty(&obs).unwrap_or_default())
        }
        "nethacked_step" => {
            let act_str = args
                .get("action")
                .and_then(|a| a.as_str())
                .ok_or("missing 'action'")?;
            let a = action_args_from_json(args, session.player_coord())?;
            let obs = session.step_named(act_str, &a)?;
            Ok(serde_json::to_string_pretty(&obs).unwrap_or_default())
        }
        "nethacked_inspect_tile" => {
            let x = args
                .get("x")
                .and_then(|v| v.as_u64())
                .ok_or("missing integer 'x'")? as usize;
            let y = args
                .get("y")
                .and_then(|v| v.as_u64())
                .ok_or("missing integer 'y'")? as usize;
            let insp = session.inspect_tile(x, y)?;
            Ok(serde_json::to_string_pretty(&insp).unwrap_or_default())
        }
        "nethacked_render_map" => Ok(crate::ascii::render_ascii_map(session.world())),
        "nethacked_reset_game" => {
            let seed = args.get("seed").and_then(|v| v.as_u64()).unwrap_or(42);
            reset_keeping_dev(session, seed)?;
            let obs = session.get_observation();
            Ok(serde_json::to_string_pretty(&obs).unwrap_or_default())
        }
        "nethacked_get_roles" => {
            let rs = std::sync::Arc::clone(&session.world().ruleset);
            let data = json!({
                "roles": rs.roles.iter().map(|r| json!({
                    "id": format!("{:?}", r.id),
                    "name": r.name,
                    "base_hp": r.base_hp,
                    "ac": r.ac,
                    "speed": r.speed,
                    "default_alignment": format!("{:?}", r.default_alignment),
                })).collect::<Vec<_>>(),
                "races": rs.races.iter().map(|r| json!({
                    "id": format!("{:?}", r.id),
                    "name": r.name,
                })).collect::<Vec<_>>()
            });
            Ok(serde_json::to_string_pretty(&data).unwrap_or_default())
        }
        "nethacked_reset_with_character" => {
            let seed = args.get("seed").and_then(|v| v.as_u64()).unwrap_or(42);
            let name = args
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("Hero")
                .to_string();
            let field = |k: &str| args.get(k).and_then(|v| v.as_str());
            let choice = choose_new_game(seed, Some(name.as_str()), field)?;
            let (rs, rref) = (Ruleset::vanilla(), RulesetRef::vanilla());
            *session = AgentSession::new_with_choice(choice, rs, rref)?.replacing(session);
            let obs = session.get_observation();
            Ok(serde_json::to_string_pretty(&obs).unwrap_or_default())
        }
        _ => Err(format!("Tool '{name}' not found")),
    }
}

/// Run Model Context Protocol server over standard I/O.
pub fn run_mcp_server(seed: u64) -> std::io::Result<()> {
    let mut session = AgentSession::new(seed).map_err(std::io::Error::other)?;
    session.set_dev(crate::stage::dev_from_env());
    #[cfg(not(target_arch = "wasm32"))]
    session.start_host_clock();
    let stdin = std::io::stdin();
    crate::stdio::serve_lines(stdin.lock(), std::io::stdout(), |line| {
        handle_mcp_line(&mut session, line).map(|v| v.to_string())
    })
}

/// The tools that list what the hero sees: the pack and the discoveries.
fn with_list_tools(mut list: Value) -> Value {
    let tools = json!([
            {
                "name": "nethacked_get_inventory",
                "description": "The pack by class, each object named as the hero sees it (C display_inventory), with the glyph and colour of its look.",
                "inputSchema": { "type": "object", "properties": {} }
            },
            {
                "name": "nethacked_get_discoveries",
                "description": "The discoveries list (C `\\`, or `` ` `` with 'class': an item class symbol, or u for the unique items). A row carries 'number', the one rename_discovery takes; it tells the class and the order of discovery, not the type.",
                "inputSchema": {
                    "type": "object",
                    "properties": { "class": { "type": "string" } }
                }
            }
    ]);
    if let (Some(all), Some(more)) = (list["tools"].as_array_mut(), tools.as_array()) {
        all.extend(more.iter().cloned());
    }
    list
}

/// `nethacked_get_inventory` and `nethacked_get_discoveries`; `None` for
/// any other tool.
fn call_list_tool(
    session: &mut AgentSession,
    name: &str,
    args: &Value,
) -> Option<Result<String, String>> {
    let rows = match name {
        "nethacked_get_inventory" => json!(session.inventory_rows()),
        "nethacked_get_discoveries" => {
            let class = args.get("class").and_then(|c| c.as_str());
            json!(session.discovery_rows(class.and_then(|c| c.chars().next())))
        }
        _ => return None,
    };
    Some(Ok(rows.to_string()))
}
