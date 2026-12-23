//! The commands the panel offers: from her square, the squares beside it and
//! the pack, and never from what the hero does not know.

use nethacked_agent::keymap::command_for_name;
use nethacked_agent::scene::SceneTracker;
use nethacked_agent::AgentSession;
use nethacked_data::{CharacterConfig, RoleId};
use nethacked_types::{Coord, DoorState, Tile, TrapRecord, TrapType};

fn valkyrie(stage: &str) -> AgentSession {
    let config = CharacterConfig {
        role: RoleId::Valkyrie,
        ..CharacterConfig::default()
    };
    let mut s = AgentSession::new_with_character(9, config).unwrap();
    s.set_dev(true);
    s.stage(stage).unwrap();
    s
}

fn has(s: &AgentSession, name: &str) -> bool {
    s.actions().contains(&name)
}

#[test]
fn every_name_is_a_command() {
    let s = valkyrie(
        r#"{"items":[{"name":"wand of digging"},{"name":"scroll of light"},{"name":"potion of water"}],
            "monsters":[{"name":"jackal","dx":-1,"dy":0}]}"#,
    );
    let all = s.actions();
    for name in ["zap", "read", "quaff", "eat", "throw"] {
        assert!(all.contains(&name), "{name} of {all:?}");
    }
    assert!(all.iter().all(|n| command_for_name(n).is_some()), "{all:?}");
}

#[test]
fn the_pack_offers_only_what_is_in_it() {
    let s = valkyrie("{}");
    for name in ["zap", "read", "quaff", "cast", "pay", "throw", "chat"] {
        assert!(!has(&s, name), "{name}");
    }
}

#[test]
fn a_door_beside_her_opens_and_closes_when_she_knows_of_it() {
    let mut s = valkyrie("{}");
    let at = s.world().hero_coord();
    // Her pet starts beside her, and a door it stands in cannot be closed.
    let scene = SceneTracker::new().translate(s.world(), &[], &[]);
    let taken = |c: &Coord| {
        let mut all = scene.creatures.iter();
        all.any(|m| (usize::from(m.at.x), usize::from(m.at.y)) == (c.x, c.y))
    };
    let beside = [at.x + 1, at.x - 1].map(|x| Coord { x, y: at.y });
    let door = beside.into_iter().find(|c| !taken(c)).unwrap();
    assert!(!has(&s, "open") && !has(&s, "close"));
    let mut set = |state: DoorState| {
        let tile = Tile::Door {
            state,
            trapped: false,
        };
        s.world_mut().level.set_tile(door, tile);
        (has(&s, "open"), has(&s, "kick"), has(&s, "close"))
    };
    assert_eq!(set(DoorState::Closed), (true, true, false));
    assert_eq!(set(DoorState::Open), (false, false, true));
    assert_eq!(set(DoorState::Broken), (false, false, false));
}

#[test]
fn an_unknown_trap_is_not_told() {
    let mut s = valkyrie("{}");
    let at = s.world().hero_coord();
    let beside = Coord {
        x: at.x + 1,
        y: at.y,
    };
    s.world_mut().level.set_tile(beside, Tile::Room);
    for (tseen, told) in [(false, false), (true, true)] {
        s.world_mut().level.traps.insert(
            beside,
            TrapRecord {
                tseen,
                ..TrapRecord::new(TrapType::Dart, beside)
            },
        );
        assert_eq!(has(&s, "untrap"), told);
    }
}

#[test]
fn the_peaceful_are_talked_to_and_the_hostile_shot_at() {
    let near = |peaceful: bool| {
        let s = valkyrie(&format!(
            r#"{{"monsters":[{{"name":"gnome","dx":-1,"dy":0,"peaceful":{peaceful}}}]}}"#
        ));
        (has(&s, "chat"), has(&s, "throw"))
    };
    assert_eq!(near(true), (true, false));
    assert_eq!(near(false), (false, true));
}

#[test]
fn asking_changes_nothing() {
    let s = valkyrie("{}");
    let before = serde_json::to_string(&s.get_observation()).unwrap();
    assert_eq!(s.actions(), s.actions());
    assert_eq!(serde_json::to_string(&s.get_observation()).unwrap(), before);
}
