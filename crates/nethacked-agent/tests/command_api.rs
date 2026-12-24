//! E0b: the command API (`AgentSession::command`) and the engine's messages.
//!
//! C reference: `invent.c getobj`, `compactify`; `cmd.c getdir`; `zap.c dozap`,
//! `zap_ok`; `win/tty/topl.c update_topl`; `lock.c:906`, `:1040`.

use nethacked_agent::{
    inventory_letter, messages_for, pack_messages, AgentSession, Answer, Command, MenuMode,
    PromptKind, Reply, ZAP_ENERGY,
};
use nethacked_arena::{ActorId, ItemLocation};
use nethacked_data::{create_monster_record, ItemKindId as I, MonsterSpeciesId};
use nethacked_i18n::{t, Messages};
use nethacked_sim::{ActionAst, GameEvent, SimulationWorld};
use nethacked_types::{Buc, Coord, Direction, DoorState, Locale, Tile};

const POTION_SCROLL_WAND: [I; 3] = [I::POT_WATER, I::SCR_IDENTIFY, I::WAN_STRIKING];

/// A fresh world whose only items are `kinds`, carried, lettered in order.
fn world_with(kinds: &[I]) -> SimulationWorld {
    let mut w = SimulationWorld::new_with_seed(7);
    w.set_locale(Locale::En);
    // Default, not clear(): a cleared arena keeps its slots and reuses them last-in-first-out.
    w.arena.items = Default::default();
    w.set_uwep(None);
    w.setworn(None, nethacked_sim::ALL_WORN);
    w.set_dressing(None);
    w.set_uquiver(None);
    for &kind in kinds {
        let loc = ItemLocation::CarriedBy(w.player_id);
        let item = w
            .ruleset
            .create_item_record_by_id(kind, loc, Buc::Uncursed)
            .unwrap();
        w.arena.spawn_item(item);
    }
    w
}

fn session(kinds: &[I]) -> AgentSession {
    AgentSession::new_with_world(world_with(kinds)).unwrap()
}

fn json(s: &AgentSession) -> serde_json::Value {
    serde_json::to_value(s.world()).unwrap()
}

fn ask(reply: Reply) -> nethacked_agent::Prompt {
    match reply {
        Reply::Ask(p) => p,
        other => panic!("expected Ask, got {other:?}"),
    }
}

fn refused(reply: Reply) -> String {
    match reply {
        Reply::Refused { message } => message,
        other => panic!("expected Refused, got {other:?}"),
    }
}

/// `answers` reach `Done` with the events and world of stepping `action` on a twin.
fn assert_done_like(kinds: &[I], answers: &[Answer], action: ActionAst) {
    let mut s = session(kinds);
    let mut twin = s.world().clone();
    let expected = twin.step_player_action(action);
    match s.command(Command::Zap, answers) {
        Reply::Done {
            events,
            observation,
            ..
        } => {
            assert_eq!(events, expected);
            assert_eq!(observation.turn, twin.scheduler.turn);
        }
        other => panic!("expected Done, got {other:?}"),
    }
    assert_eq!(json(&s), serde_json::to_value(&twin).unwrap());
}

fn zap_selected(dir: Direction) -> ActionAst {
    ActionAst::ZapSelectedWand {
        item_index: 2,
        expected_item: None,
        dir,
        energy: ZAP_ENERGY,
    }
}

#[test]
fn zap_asks_for_the_wand() {
    let mut s = session(&POTION_SCROLL_WAND);
    let (before, turn) = (json(&s), s.world().scheduler.turn);
    let p = ask(s.command(Command::Zap, &[]));
    assert_eq!(p.id, "getobj:zap");
    assert_eq!(p.text, "What do you want to zap? [c or ?*]");
    let PromptKind::Item {
        verb,
        candidates,
        all,
    } = p.kind
    else {
        panic!("item prompt expected");
    };
    assert_eq!(verb, "zap");
    assert_eq!((candidates.len(), all.len()), (1, 3));
    assert_eq!((candidates[0].letter, candidates[0].index), ('c', Some(2)));
    // by its look, which each game draws anew
    let name = &candidates[0].name;
    assert!(name.ends_with(" wand (0:6)"), "{name}");
    assert_eq!(all[0].letter, 'a');
    assert_eq!(json(&s), before);
    assert_eq!(s.world().scheduler.turn, turn);
}

#[test]
fn zap_asks_direction_then_acts() {
    let mut s = session(&POTION_SCROLL_WAND);
    let before = json(&s);
    let p = ask(s.command(Command::Zap, &[Answer::Item('c')]));
    assert_eq!(p.id, "getdir:zap");
    assert_eq!(p.text, "In what direction?");
    assert_eq!(p.kind, PromptKind::Direction);
    assert_eq!(json(&s), before);
    assert_done_like(
        &POTION_SCROLL_WAND,
        &[Answer::Item('c'), Answer::Direction(Direction::East)],
        zap_selected(Direction::East),
    );
}

#[test]
fn nondirectional_wand_asks_no_direction() {
    let kinds = [I::POT_WATER, I::SCR_IDENTIFY, I::WAN_LIGHT];
    assert_done_like(&kinds, &[Answer::Item('c')], zap_selected(Direction::East));
    // A direction after a NODIR wand is a surplus answer.
    let mut s = session(&kinds);
    let before = json(&s);
    let r = s.command(
        Command::Zap,
        &[Answer::Item('c'), Answer::Direction(Direction::East)],
    );
    assert_eq!(refused(r), "");
    assert_eq!(json(&s), before);
}

#[test]
fn cancel_at_the_item_prompt_changes_nothing() {
    let mut s = session(&POTION_SCROLL_WAND);
    let before = json(&s);
    assert_eq!(
        refused(s.command(Command::Zap, &[Answer::Cancel])),
        "Never mind."
    );
    assert_eq!(json(&s), before);
}

#[test]
fn cancel_at_the_direction_is_cancel_zap_selection() {
    assert_done_like(
        &POTION_SCROLL_WAND,
        &[Answer::Item('c'), Answer::Cancel],
        ActionAst::CancelZapSelection,
    );
}

#[test]
fn letters_follow_getobj() {
    let mut s = session(&POTION_SCROLL_WAND);
    let p = ask(s.command(Command::Zap, &[Answer::Item('Z')]));
    assert_eq!(p.id, "getobj:zap");
    assert!(
        p.text
            .starts_with("You don't have that object.  What do you want to zap?"),
        "{}",
        p.text
    );
    let p = ask(s.command(Command::Zap, &[Answer::Item('Z'), Answer::Item('c')]));
    assert_eq!(p.id, "getdir:zap");
    assert_eq!(
        refused(s.command(Command::Zap, &[Answer::Item('a')])),
        "That is a silly thing to zap."
    );
    // A wrong-kind answer.
    assert_eq!(refused(s.command(Command::Zap, &[Answer::YesNo('y')])), "");
    let mut s = session(&[I::WAN_STRIKING; 3]);
    assert!(ask(s.command(Command::Zap, &[]))
        .text
        .ends_with("[abc or ?*]"));
    let mut s = session(&[I::WAN_STRIKING; 6]);
    assert!(ask(s.command(Command::Zap, &[]))
        .text
        .ends_with("[a-f or ?*]"));
}

#[test]
fn empty_and_huge_inventories() {
    let mut s = session(&[]);
    assert_eq!(
        refused(s.command(Command::Zap, &[])),
        "You don't have anything to zap."
    );
    let mut s = session(&[I::WAN_STRIKING; 60]);
    let inv = s.inventory();
    assert_eq!(inv.len(), 60);
    assert_eq!((inv[25].letter, inv[26].letter), ('z', 'A'));
    assert_eq!((inv[51].letter, inv[52].letter), ('Z', '#'));
    assert_eq!(inventory_letter(59), '#');
    let p = ask(s.command(Command::Zap, &[]));
    assert!(p.text.ends_with("[a-zA-Z#-# or ?*]"), "{}", p.text);
    let p = ask(s.command(Command::Zap, &[Answer::Item('#')]));
    assert_eq!(p.id, "getdir:zap");
}

#[test]
fn commands_without_prompts_and_read_only_commands() {
    let mut s = session(&POTION_SCROLL_WAND);
    let mut twin = s.world().clone();
    let expected = twin.step_player_action(ActionAst::Search);
    let Reply::Done { events, .. } = s.command(Command::Search, &[]) else {
        panic!("Search is done at once");
    };
    assert_eq!(events, expected);
    // C display_inventory: a menu that picks nothing; any answer ends it
    let menu = ask(s.command(Command::Inventory, &[]));
    assert_eq!(menu.id, "display_inventory:inventory");
    let PromptKind::Menu { items, mode } = menu.kind else {
        panic!("a menu");
    };
    assert_eq!(mode, MenuMode::None);
    let rows: Vec<_> = items.iter().map(|i| (i.heading, i.keys.as_str())).collect();
    assert_eq!(
        rows,
        [
            (true, ""),
            (false, "b"),
            (true, ""),
            (false, "a"),
            (true, ""),
            (false, "c")
        ]
        .map(|(h, k)| (h, k)),
    );
    let Reply::Done {
        events, messages, ..
    } = s.command(Command::Inventory, &[Answer::Cancel])
    else {
        panic!("Inventory ends with its answer");
    };
    assert!(events.is_empty() && messages.is_empty());
    // it stored what the hero saw (C `doname`); seeing it again changes nothing
    let before = json(&s);
    ask(s.command(Command::Inventory, &[]));
    assert_eq!(json(&s), before);
    let Reply::Done { messages, .. } = s.command(Command::PrevMsg, &[]) else {
        panic!("PrevMsg is done at once");
    };
    assert_eq!(messages, s.messages());
    assert_eq!(json(&s), before);
    let Reply::Done { messages, .. } = s.command(Command::Look, &[]) else {
        panic!("Look is done at once");
    };
    assert_eq!(messages, s.look_here());
    assert_eq!(refused(s.command(Command::Wait, &[Answer::Cancel])), "");
    assert_eq!(json(&s), before);
}

#[test]
fn pack_follows_the_tty_top_line() {
    let l: Vec<String> = (1..=5).map(|i| format!("l{i}{}", "x".repeat(28))).collect();
    let pages = pack_messages(&l, 80, Locale::En);
    assert_eq!(
        pages,
        vec![
            format!("{}  {} --More--", l[0], l[1]),
            format!("{}  {} --More--", l[2], l[3]),
            l[4].clone(),
        ]
    );
    let words: Vec<String> = (0..40).map(|i| format!("w{i:03}")).collect();
    let long = words.join(" ");
    assert!(long.chars().count() >= 199);
    let pages = pack_messages(std::slice::from_ref(&long), 40, Locale::En);
    assert!(pages.len() > 1);
    assert!(pages.iter().all(|p| p.chars().count() <= 40), "{pages:?}");
    let text: Vec<&str> = pages
        .iter()
        .map(|p| p.strip_suffix(" --More--").unwrap_or(p))
        .collect();
    assert_eq!(text.join(" "), long, "every word once");
    let uk = pack_messages(&l, 80, Locale::Uk);
    assert!(uk[0].ends_with(" --Далі--"), "{uk:?}");
}

// --- messages_for, ported from the October run (fc5fd02 messages_tests.rs) ---

fn c(x: usize, y: usize) -> Coord {
    Coord::new_unchecked(x, y)
}

/// Only the hero at (40, 10) in an empty room (x 30..=50, y 5..=15).
/// C `doopen_indir` opens a door when `rnl(20)` is below the mean of Str, Dex
/// and Con. All three at 25 make that certain, so these tests do not depend on
/// the draw.
fn sure_to_open_doors(w: &mut SimulationWorld) {
    use nethacked_sim::progress::{A_CON, A_DEX, A_STR};
    w.progress.attr_base[A_STR] = 125; // C's encoding of St 25
    w.progress.attr_base[A_DEX] = 25;
    w.progress.attr_base[A_CON] = 25;
}

fn arena(seed: u64) -> SimulationWorld {
    let mut w = SimulationWorld::new_with_seed(seed);
    w.set_locale(Locale::En);
    let others: Vec<ActorId> = w
        .arena
        .actors
        .iter()
        .filter(|(_, a)| !a.is_player)
        .map(|(id, _)| id)
        .collect();
    for id in others {
        w.arena.destroy_actor(id);
    }
    let floor: Vec<_> = w
        .arena
        .items
        .iter()
        .filter(|(_, it)| matches!(it.location, ItemLocation::Floor(_)))
        .map(|(id, _)| id)
        .collect();
    for id in floor {
        w.arena.destroy_item(id);
    }
    w.level.traps.clear();
    w.level.engravings.clear();
    for x in 30..=50 {
        for y in 5..=15 {
            w.level.set_tile(c(x, y), Tile::Room);
        }
    }
    w.arena.actors.get_mut(w.player_id).unwrap().coord = c(40, 10);
    w
}

fn log(text: &str) -> GameEvent {
    GameEvent::LogMessage { text: text.into() }
}

fn log_texts(events: &[GameEvent]) -> Vec<String> {
    events
        .iter()
        .filter_map(|e| match e {
            GameEvent::LogMessage { text } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

fn monster(id: MonsterSpeciesId, at: Coord) -> nethacked_arena::ActorRecord {
    create_monster_record(id, at, &mut nethacked_sim::default_rng())
}

#[test]
fn messages_for_skips_attack_event_paired_with_log_message() {
    let mut w = arena(1);
    let east = c(41, 10);
    let mut jackal = monster(MonsterSpeciesId::JACKAL, east);
    jackal.hp = 1000;
    jackal.max_hp = 1000;
    w.arena.spawn_actor(jackal);
    // `find_mac` reads the species' armor class (F1): luck makes the hero's
    // blow a sure hit
    w.player_luck = 13;
    let events = w.step_player_action(ActionAst::MeleeAttack(east));
    let landed = events
        .iter()
        .position(|e| matches!(e, GameEvent::AttackLanded { .. }))
        .expect("a real melee step emits AttackLanded");
    assert!(matches!(events[landed + 1], GameEvent::LogMessage { .. }));
    let out = messages_for(&events, Locale::En);
    assert_eq!(out, log_texts(&events), "only the engine's own lines");
}

#[test]
fn messages_for_attack_events_pair_only_with_their_own_line() {
    let p = arena(12).player_id;
    let en = Locale::En;
    let hit = |damage| GameEvent::AttackLanded {
        attacker: p,
        target: p,
        damage,
        lethal: false,
    };
    let kill = GameEvent::AttackLanded {
        attacker: p,
        target: p,
        damage: 3,
        lethal: true,
    };
    let miss = GameEvent::AttackMissed {
        attacker: p,
        target: p,
    };
    let generic_miss = t("tui.miss", en).to_string();
    assert_eq!(
        messages_for(&[hit(7)], en),
        [Messages::tui_hit(7, false, en)]
    );
    assert_eq!(messages_for(&[kill], en), [Messages::tui_hit(3, true, en)]);
    assert_eq!(messages_for(&[miss.clone()], en), [generic_miss.clone()]);
    let turn = GameEvent::TurnAdvanced { turn: 2 };
    assert_eq!(messages_for(&[hit(7), turn], en).len(), 1);
    // combat.rs's own pair line (any names) hides the generic text.
    let pair = Messages::attack_hit("jackal", "hero", 7, en);
    assert_eq!(messages_for(&[hit(7), log(&pair)], en), [pair]);
    let pair = Messages::attack_miss("jackal", "hero", en);
    assert_eq!(messages_for(&[miss.clone(), log(&pair)], en), [pair]);
    // An unrelated line or another damage is not this exchange.
    let breaks = Messages::projectile_breaks(en).to_string();
    assert_eq!(
        messages_for(&[hit(2), log(&breaks)], en),
        [Messages::tui_hit(2, false, en), breaks]
    );
    let other = Messages::attack_hit("jackal", "hero", 9, en);
    assert_eq!(
        messages_for(&[hit(2), log(&other)], en),
        [Messages::tui_hit(2, false, en), other]
    );
    let yelp = "The goblin yelps.".to_string();
    assert_eq!(messages_for(&[miss, log(&yelp)], en), [generic_miss, yelp]);
    let pair = Messages::attack_hit("jackal", "hero", 4, Locale::Uk);
    assert_eq!(messages_for(&[hit(4), log(&pair)], Locale::Uk), [pair]);
}

#[test]
fn messages_for_door_open_close_and_broken() {
    let d = c(41, 10);
    let en = Locale::En;
    let toggled = |s| GameEvent::DoorToggled {
        coord: d,
        new_state: s,
    };
    assert_eq!(
        messages_for(&[toggled(DoorState::Open)], en),
        ["The door opens."]
    );
    assert_eq!(
        messages_for(&[toggled(DoorState::Closed)], en),
        ["The door closes."]
    );
    assert!(messages_for(&[toggled(DoorState::Broken)], en).is_empty());
    // Nothing pairs a log line with Open/Closed (lock.c:906, :1040 always print).
    assert_eq!(
        messages_for(&[toggled(DoorState::Open), log("It is stuck.")], en),
        ["The door opens.", "It is stuck."]
    );
    assert_eq!(
        messages_for(
            &[toggled(DoorState::Closed), log("The kitten whimpers.")],
            en
        ),
        ["The door closes.", "The kitten whimpers."]
    );
    assert_eq!(
        messages_for(&[toggled(DoorState::Open)], Locale::Uk),
        ["Двері відчиняються."]
    );
    assert_eq!(
        messages_for(&[toggled(DoorState::Closed)], Locale::Uk),
        ["Двері зачиняються."]
    );
    // Real steps: open, close, kick.
    let mut w = arena(13);
    sure_to_open_doors(&mut w);
    let closed = Tile::Door {
        state: DoorState::Closed,
        trapped: false,
    };
    w.level.set_tile(d, closed);
    let ev = w.step_player_action(ActionAst::OpenDoor(d));
    assert_eq!(messages_for(&ev, en), ["The door opens."]);
    let ev = w.step_player_action(ActionAst::CloseDoor(d));
    assert_eq!(messages_for(&ev, en), ["The door closes."]);
    let ev = w.step_player_action(ActionAst::Kick(d));
    assert!(!log_texts(&ev).is_empty());
    assert_eq!(
        messages_for(&ev, en),
        log_texts(&ev),
        "kick pairs its own text"
    );
}

#[test]
fn messages_for_ignores_level_changed_and_movement() {
    let mut w = arena(14);
    let p = w.player_id;
    let events = vec![
        GameEvent::ActorMoved {
            actor: p,
            from: c(40, 10),
            to: c(41, 10),
        },
        GameEvent::LevelChanged {
            from_depth: 1,
            to_depth: 2,
        },
        GameEvent::TurnAdvanced { turn: 3 },
        GameEvent::BeamPropagated { path: vec![] },
        GameEvent::Victory,
    ];
    assert!(messages_for(&events, Locale::En).is_empty());
    let ev = w.step_player_action(ActionAst::Move(Direction::East));
    assert!(ev.iter().any(|e| matches!(e, GameEvent::ActorMoved { .. })));
    assert_eq!(messages_for(&ev, Locale::En), log_texts(&ev));
}

#[test]
fn command_pushes_each_line_to_the_ring() {
    let d = c(41, 10);
    let mut w = arena(13);
    let closed = Tile::Door {
        state: DoorState::Closed,
        trapped: false,
    };
    w.level.set_tile(d, closed);
    w.arena.items = Default::default();
    w.set_uwep(None);
    w.setworn(None, nethacked_sim::ALL_WORN);
    w.set_dressing(None);
    sure_to_open_doors(&mut w);
    let mut s = AgentSession::new_with_world(w).unwrap();
    s.step(ActionAst::OpenDoor(d)).unwrap();
    assert_eq!(s.messages(), ["The door opens."]);
    let Reply::Done { messages, .. } = s.command(Command::Wait, &[]) else {
        panic!("Wait is done at once");
    };
    let mut ring = vec!["The door opens.".to_string()];
    ring.extend(messages);
    assert_eq!(s.messages(), ring);
}

/// C `remember_topl` keeps every pline, refusals and repeats included;
/// "You don't have that object." is kept once, with the prompt it precedes.
#[test]
fn refusals_go_to_the_ring() {
    let mut s = session(&POTION_SCROLL_WAND);
    refused(s.command(Command::Zap, &[Answer::Cancel]));
    refused(s.command(Command::Zap, &[Answer::Cancel]));
    assert_eq!(s.messages(), ["Never mind.", "Never mind."]);
    ask(s.command(Command::Zap, &[Answer::Item('Z')]));
    ask(s.command(Command::Zap, &[Answer::Item('Z'), Answer::Item('c')]));
    assert_eq!(s.messages()[2..], ["You don't have that object."]);
    refused(s.command(Command::Zap, &[Answer::Item('a')]));
    assert_eq!(s.messages()[3], "That is a silly thing to zap.");
    refused(s.command(Command::Zap, &[Answer::YesNo('y')]));
    assert_eq!(
        s.messages().len(),
        4,
        "C says nothing, the ring keeps nothing"
    );

    let mut s = session(&[]);
    refused(s.command(Command::Zap, &[]));
    assert_eq!(s.messages(), ["You don't have anything to zap."]);
}

/// C `getobj`: with nothing suggested, `?` lists the downplayed items
/// (`altlets`, invent.c:1969); the prompt letters stay the suggested ones.
#[test]
fn query_lists_downplayed_items_when_none_is_suggested() {
    let candidates = |s: &mut AgentSession| -> String {
        match ask(s.command(Command::Read, &[])).kind {
            PromptKind::Item { candidates, .. } => candidates.iter().map(|c| c.letter).collect(),
            other => panic!("item prompt expected, got {other:?}"),
        }
    };
    let mut s = session(&[I::POT_WATER]);
    assert_eq!(
        ask(s.command(Command::Read, &[])).text,
        "What do you want to read? [*]"
    );
    assert_eq!(candidates(&mut s), "a");
    let mut s = session(&POTION_SCROLL_WAND);
    assert_eq!(candidates(&mut s), "b", "a suggestion hides the downplayed");
}

#[test]
fn cancel_at_the_direction_speaks_the_locale() {
    let mut s = session(&POTION_SCROLL_WAND);
    s.set_locale(Locale::Uk).unwrap();
    let Reply::Done { messages, .. } =
        s.command(Command::Zap, &[Answer::Item('c'), Answer::Cancel])
    else {
        panic!("the cancel steps the world");
    };
    assert_eq!(messages, [Messages::never_mind(Locale::Uk)]);
}
