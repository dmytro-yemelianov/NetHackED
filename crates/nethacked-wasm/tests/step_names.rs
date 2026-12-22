//! Wasm `step` takes the names of the talk, travel and bill actions, as the other APIs do.

use nethacked_agent::mcp::M5C_STEP_ACTIONS;
use nethacked_wasm::WasmGameSession;

#[test]
fn step_knows_the_talk_travel_and_bill_names() {
    let mut game = WasmGameSession::new(5).unwrap();
    for name in M5C_STEP_ACTIONS {
        let (arg, at) = match *name {
            "travel" => (None, Some(3)),
            _ => (Some("east".into()), None),
        };
        let out = game.step(name, arg, at, at);
        assert!(!out.starts_with("{\"error\""), "{name}: {out}");
    }
}
