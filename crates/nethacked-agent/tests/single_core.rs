//! The agent session runs the one legacy core: `SimulationWorld::step_player_action`.

use nethacked_agent::AgentSession;
use nethacked_sim::{ActionAst, SimulationWorld};

#[test]
fn session_steps_the_legacy_core() {
    let mut s = AgentSession::new(7).unwrap();
    let mut w = SimulationWorld::new_with_seed(7);
    // the session draws the map when it starts; a kobold next to the hero
    // has the rest refused (do.c cmd_safety_prevention), which draws nothing
    w.update_memory();
    let obs = s.step(ActionAst::Wait).unwrap();
    let events = w.step_player_action(ActionAst::Wait);
    assert_eq!(s.last_events, events);
    // to_value, not to_string: SkillTree.skills is a HashMap whose order differs between worlds
    assert_eq!(
        serde_json::to_value(s.world()).unwrap(),
        serde_json::to_value(&w).unwrap()
    );
    assert_eq!(obs.turn, w.scheduler.turn);
}

#[test]
fn world_mut_is_seen_by_the_next_observation() {
    let mut s = AgentSession::new(7).unwrap();
    s.world_mut().player_gold = 5;
    assert_eq!(s.get_observation().player_gold, 5);
}
