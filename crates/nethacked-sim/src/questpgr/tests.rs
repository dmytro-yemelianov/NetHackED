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
    assert_eq!(w.role_name, "Valkyrie");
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
