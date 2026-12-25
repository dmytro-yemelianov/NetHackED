use nethacked_data::{CharacterConfig, RoleId};
use nethacked_types::Alignment;

use super::*;

/// `quest.lua` in small: its shape, not its words.
const TEXTS: &str = r#"questtext = {
  msg_fallbacks = { goal_alt = "goal_next" },
  common = {
    lines = { "one", "two %s", "three" },
    call = { text = "Go to %H for %o!\nAsk %l; %lC is %oh.%%" },
    lone = { "alone" },
  },
  Val = { goal_next = { synopsis = "[]", output = "text", text = "%nS %Ra of %d." } },
}"#;

fn pages(w: &mut SimulationWorld, section: &str, msgid: &str) -> Option<Vec<String>> {
    let mut events = Vec::new();
    let found = w.com_pager_core(section, msgid, Some(TEXTS), &mut events);
    let text = |e: GameEvent| match e {
        GameEvent::LogMessage { text } => Some(text),
        _ => None,
    };
    found.then(|| events.into_iter().filter_map(text).collect())
}

// C: questpgr.c com_pager_core
#[test]
fn a_text_comes_from_the_table_of_the_file() {
    let mut w = SimulationWorld::new_with_seed(1);
    assert_eq!(w.role_name(), "Valkyrie");
    let call = pages(&mut w, "common", "call").unwrap();
    assert_eq!(
        call,
        [
            "Go to the Shrine of Destiny for the Orb of Fate!",
            "Ask the Norn; The Norn is it.%"
        ]
    );
    let alt = pages(&mut w, "Val", "goal_alt").unwrap(); // by msg_fallbacks
    assert_eq!(alt, ["Lord Surtur's a Warrior of Odin."]);
    let lines = pages(&mut w, "common", "lines").unwrap();
    assert!(["one", "two sister", "three"].contains(&lines[0].as_str()));
    // no such section, no such text, an array of one
    for (section, msgid) in [("Wiz", "call"), ("common", "goal_alt"), ("common", "lone")] {
        assert_eq!(pages(&mut w, section, msgid), None, "{section} {msgid}");
    }
}

// C: questpgr.c deliver_splev_message
#[test]
fn a_levels_message_is_told_once() {
    let mut w = SimulationWorld::new_with_seed(1);
    w.lev_message = Some("Beware, %p!\nTurn back.".into());
    let mut events = Vec::new();
    w.deliver_splev_message(&mut events);
    assert_eq!(events.len(), 2);
    assert!(w.lev_message.is_none());
    w.deliver_splev_message(&mut events);
    assert_eq!(events.len(), 2);
}

/// Each text that quest.c asks for of a role is in the shipped `quest.lua`, its codes all known.
// C: questpgr.c qt_pager, com_pager
#[test]
fn the_games_file_has_every_text_that_quest_c_asks_for() {
    let roles = [
        "Archeologist",
        "Barbarian",
        "Caveman",
        "Healer",
        "Knight",
        "Monk",
        "Priest",
        "Rogue",
        "Ranger",
        "Samurai",
        "Tourist",
        "Valkyrie",
        "Wizard",
    ];
    let texts =
        "firsttime nexttime othertime locate_first locate_next goal_first goal_next goal_alt \
        killed_nemesis gotit hasamulet offeredit posthanks encourage leader_first leader_next \
        badlevel badalign assignquest leader_last discourage nemesis_wantsit nemesis_first \
        nemesis_next nemesis_other guardtalk_after guardtalk_before banished \
        quest_complete_no_bell quest_portal quest_portal_again quest_portal_demand";
    let mut w = SimulationWorld::new_with_seed(1);
    for role in roles {
        w.role_id = nethacked_data::choice_ok::str2role(role).is();
        for msgid in texts.split_whitespace() {
            let mut events = Vec::new();
            w.qt_pager(msgid, &mut events);
            let told =
                |e: &GameEvent| matches!(e, GameEvent::LogMessage { text } if !text.contains('%'));
            assert!(
                !events.is_empty() && events.iter().all(told),
                "{role} {msgid}: {events:?}"
            );
        }
    }
}

// C: questpgr.c qtext_pronoun; pray.c align_gtitle
#[test]
fn a_text_has_the_genders_of_the_god_the_leader_and_the_nemesis() {
    let config = |role, alignment| CharacterConfig {
        role,
        alignment,
        ..CharacterConfig::default()
    };
    let told = |role, alignment, nemgend, line: &str| {
        let mut w = SimulationWorld::new_with_character(1, config(role, alignment));
        w.quest_state.nemgend = nemgend;
        w.convert_line(line)
    };
    let line = "Your %G %d, %dh; %lh, %lj; %nH, %ni, %nj";
    let healer = told(RoleId::Healer, Alignment::Neutral, 0, line);
    assert_eq!(healer, "Your god Hermes, he; he, his; He, him, his");
    let tourist = told(RoleId::Tourist, Alignment::Neutral, 1, line);
    assert_eq!(
        tourist,
        "Your goddess The Lady, she; he, his; She, her, her"
    );
}
