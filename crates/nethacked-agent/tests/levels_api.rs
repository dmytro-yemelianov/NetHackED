//! The APIs and the dungeon: a level by its name, the status line, the
//! overview, the level's own name and the depth that is told.

use nethacked_agent::AgentSession;
use nethacked_types::BranchId;
use serde_json::json;

fn dev() -> AgentSession {
    let mut s = AgentSession::new(1).expect("session");
    s.set_dev(true);
    s
}

fn goto(s: &mut AgentSession, name: &str) {
    s.stage(&json!({ "goto": name }).to_string()).expect(name);
}

#[test]
fn a_stage_takes_a_level_by_its_name() {
    let mut s = dev();
    goto(&mut s, "oracle");
    assert_eq!(s.world().current_branch, BranchId::DungeonsOfDoom);
    assert!((5..=9).contains(&s.world().shown_level()));
    // the first level of a dungeon, by the dungeon's name
    goto(&mut s, "the Gnomish Mines");
    assert_eq!(s.world().current_branch, BranchId::GnomishMines);
    goto(&mut s, "castle");
    assert_eq!(s.world().current_branch, BranchId::DungeonsOfDoom);
}

#[test]
fn a_stage_refuses_a_level_before_anything_changes() {
    let mut s = dev();
    let at = s.world().u_uz();
    let dagger = s.world().invent().len();
    for stage in [
        json!({"goto": "nowhere", "items": [{"name": "dagger"}]}),
        json!({"goto": "astral"}),
        json!({"goto": "oracle", "room": {"vault": {}}}),
    ] {
        assert!(s.stage(&stage.to_string()).is_err(), "{stage}");
    }
    assert_eq!(s.world().u_uz(), at);
    assert_eq!(s.world().invent().len(), dagger);
}
