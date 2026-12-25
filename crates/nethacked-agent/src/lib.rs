//! Agent and LLM Interfaces for NetHackED.
//!
//! Provides structured observations, ASCII viewport rendering, JSON-RPC streaming,
//! Model Context Protocol (MCP) server support, and automated evaluation arena.

mod actions;
pub mod arena;
mod arms;
pub mod ascii;
pub mod batch;
pub mod bones;
mod bot_step;
pub mod command;
pub mod commands;
pub mod conducts;
mod count;
mod dumplog;
pub mod effects;
mod ending;
mod endpages;
mod filters;
pub mod getobj;
mod here;
pub mod host_time;
pub mod jsonrpc;
pub mod keymap;
mod look;
pub mod mcp;
mod menus;
pub mod messages;
mod naming;
pub mod observation;
mod pettype;
mod question;
mod queue;
mod rip;
pub mod rpc;
pub mod save;
pub mod scene;
mod scene_detect;
mod scene_effects;
mod scene_hero;
mod scene_look;
mod scene_state;
pub mod screen;
pub mod session;
pub mod stage;
mod stage_goto;
mod stage_hero;
mod stage_monster;
mod stage_question;
mod stage_rooms;
mod stage_terrain;
pub use pettype::{choose_new_game, parse_new_game, parse_pettype};
pub mod chooser;
pub mod status;
pub mod stdio;
mod topten;
mod valuables;

#[cfg(not(target_arch = "wasm32"))]
pub mod graphql;
#[cfg(not(target_arch = "wasm32"))]
mod graphql_actor;
#[cfg(not(target_arch = "wasm32"))]
mod graphql_types;

#[cfg(not(target_arch = "wasm32"))]
pub mod netconfig;

pub use arena::{
    run_evaluation_suite, run_game_with_trajectory, run_seed_games, run_seed_games_with_ruleset,
    run_single_game, run_single_game_with_ruleset, summarize, AgentPolicy, ArenaSummary,
    BenchmarkReport, PetTesterTacticalPolicy, PolicyStats, RandomPolicy, RunResult, SpeedrunPolicy,
    SurvivalPolicy, TrajectoryRecording, TrajectoryStep,
};
pub use ascii::render_ascii_map;
pub use chooser::{Chooser, ChooserLine, ChooserStep, ChooserView};
pub use command::{
    inventory_letter, Answer, Command, EndSummary, ItemChoice, MenuItem, MenuMode, Prompt,
    PromptKind, Reply,
};
pub use commands::{parse_action, parse_character, role_of, ActionArgs, ZAP_ENERGY};
pub use getobj::{ask_item, Answers, Fit, ItemPick, ItemQuery};
pub use jsonrpc::{handle_jsonrpc_request, run_jsonrpc_server};
pub use keymap::{
    command_for_key, command_for_name, command_help, default_keymap, direction_for_key,
    unknown_command_text,
};
pub use mcp::{handle_mcp_request, run_mcp_server};
pub use menus::window::{MenuStep, MenuWindow};
pub use messages::{messages_for, pack_messages, step_messages, MessageRing};
pub use naming::{DiscoveryRow, InventoryRow};
pub use observation::{ActorObservation, GameObservation, TileInspection};
#[doc(hidden)]
pub use question::reply_of as question_reply_for_test;
pub use question::QUESTION_STEP_ACTIONS;
pub use save::SAVE_FORMAT_VERSION;
pub use screen::{Cell, CellKind, Screen};
pub use session::AgentSession;
pub use status::Status;
pub use topten::{insert_entry, parse_record, record_text, TopTenEntry};

#[cfg(test)]
mod tests {
    use super::*;
    use nethacked_sim::ActionAst;
    use serde_json::json;

    #[test]
    fn test_agent_session_observation() {
        let session = AgentSession::new(42).unwrap();
        let obs = session.get_observation();

        assert_eq!(obs.turn, 1);
        assert_eq!(obs.player_hp, 16); // C u_init: role infix + race infix (Valkyrie 14 + human 2)
        assert!(!obs.ascii_map.is_empty());
        assert!(!obs.is_game_over);
    }

    #[test]
    fn test_agent_session_step() {
        let mut session = AgentSession::new(42).unwrap();
        let next_obs = session.step(ActionAst::Wait).unwrap();

        assert_eq!(next_obs.turn, 2);
    }

    #[test]
    fn test_mcp_initialize_and_tools_list() {
        let mut session = AgentSession::new(42).unwrap();

        let init_req = json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {}
        })
        .to_string();

        let resp = mcp::handle_mcp_request(&mut session, &init_req).unwrap();
        assert_eq!(resp["result"]["serverInfo"]["name"], "nethacked-mcp");

        let list_req = json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/list",
            "params": {}
        })
        .to_string();

        let resp2 = mcp::handle_mcp_request(&mut session, &list_req).unwrap();
        let tools = resp2["result"]["tools"].as_array().unwrap();
        assert!(tools
            .iter()
            .any(|t| t["name"] == "nethacked_get_observation"));
        assert!(tools.iter().any(|t| t["name"] == "nethacked_step"));
    }

    #[test]
    fn test_mcp_tool_call_observation() {
        let mut session = AgentSession::new(42).unwrap();

        let call_req = json!({
            "jsonrpc": "2.0",
            "id": 3,
            "method": "tools/call",
            "params": {
                "name": "nethacked_get_observation",
                "arguments": {}
            }
        })
        .to_string();

        let resp = mcp::handle_mcp_request(&mut session, &call_req).unwrap();
        let content_text = resp["result"]["content"][0]["text"].as_str().unwrap();
        assert!(content_text.contains("player_hp"));
    }
}
