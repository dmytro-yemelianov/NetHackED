//! A0: M3's commands on C's keys: `w -`, `Q -`, `x` and `X` reach their
//! actions; `W` and `P` on a ring ask C's ring-hand question and reach
//! `PutOn`. A1's commands are in tests/wear_commands.rs, A2's in
//! tests/weapons_commands.rs.
//!
//! C reference: `cmd.c extcmdlist[]` (the generated `EXT_COMMANDS`);
//! `wield.c dowield`, `doquiver_core`, `doswapweapon`, `dotwoweapon`;
//! `do_wear.c dowear`, `doputon` -> `accessory_or_armor_on` (do_wear.c:2270).

use nethacked_agent::{
    command_for_key, command_for_name, default_keymap, AgentSession, Answer, Command, Prompt,
    PromptKind, Reply,
};
use nethacked_arena::ItemLocation;
use nethacked_data::commands::EXT_COMMANDS;
use nethacked_data::{ItemKindId as I, MonsterSpeciesId as M};
use nethacked_i18n::Messages;
use nethacked_sim::{ActionAst, GameEvent, SimulationWorld};
use nethacked_types::{Buc, Locale, RingHand};

/// A fresh world whose only items are `kinds`, carried in order.
fn world_with(kinds: &[I]) -> SimulationWorld {
    let mut w = SimulationWorld::new_with_seed(7);
    w.set_locale(Locale::En);
    w.arena.items = Default::default();
    w.set_uwep(None);
    w.set_uquiver(None);
    w.setworn(None, nethacked_sim::ALL_WORN);
    w.set_dressing(None);
    for &kind in kinds {
        let loc = ItemLocation::CarriedBy(w.player_id);
        let item = w.ruleset.create_item_record_by_id(kind, loc, Buc::Uncursed);
        w.arena.spawn_item(item.unwrap());
    }
    w
}

fn session(w: SimulationWorld) -> AgentSession {
    AgentSession::new_with_world(w).unwrap()
}

fn ask(reply: Reply) -> Prompt {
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

/// `cmd` with `answers` steps like `action` on a twin world: the same
/// events and the same equipment (K2 ported these actions).
fn assert_steps(w: SimulationWorld, cmd: Command, answers: &[Answer], action: ActionAst) {
    let mut s = session(w);
    let mut twin = s.world().clone();
    let expected = twin.step_player_action(action.clone());
    match s.command(cmd, answers) {
        Reply::Done { events, .. } => assert_eq!(events, expected, "{action:?}"),
        other => panic!("expected Done for {action:?}, got {other:?}"),
    }
    let gear = |w: &SimulationWorld| (w.uwep(), w.uswapwep(), w.uquiver(), w.worn().twoweap());
    assert_eq!(gear(s.world()), gear(&twin), "{action:?}");
    assert_eq!(s.world().scheduler.turn, twin.scheduler.turn, "{action:?}");
}

/// `cmd` with `answers` steps like `action` on a twin world: the same
/// events, lines and state.
fn assert_reaches(w: SimulationWorld, cmd: Command, answers: &[Answer], action: ActionAst) {
    let mut s = session(w);
    let mut twin = s.world().clone();
    let expected = twin.step_player_action(action.clone());
    let lines: Vec<String> = expected
        .iter()
        .filter_map(|e| match e {
            GameEvent::LogMessage { text } => Some(text.clone()),
            _ => None,
        })
        .collect();
    match s.command(cmd, answers) {
        Reply::Done {
            events, messages, ..
        } => {
            assert_eq!(events, expected, "{action:?}");
            assert_eq!(messages, lines, "{action:?}");
        }
        other => panic!("expected Done for {action:?}, got {other:?}"),
    }
    let json = |w: &SimulationWorld| serde_json::to_value(w).unwrap();
    assert_eq!(json(s.world()), json(&twin));
}

#[test]
fn each_key_resolves_to_its_command() {
    use Command::*;
    // C's keys: `M('e')` is 0xe5 (`'e' | 0x80`).
    let keys = [
        ('A', TakeOffAll),
        ('x', Swap),
        ('X', TwoWeapon),
        ('t', Throw),
        ('\u{e5}', Enhance),
        ('*', SeeAll),
        (')', SeeWeapon),
        ('[', SeeArmor),
        ('=', SeeRings),
        ('"', SeeAmulet),
        ('(', SeeTools),
    ];
    let map = default_keymap();
    for (key, cmd) in keys {
        assert_eq!(command_for_key(key), Some(cmd.clone()), "{key:?}");
        assert!(map.contains(&(key, cmd.clone())), "{key:?} not in the map");
        // The command's name is the `extcmdlist[]` name C binds to the key.
        let name = serde_json::to_value(&cmd).unwrap();
        let name = name.as_str().unwrap();
        let row = EXT_COMMANDS.iter().find(|c| c.name == name).unwrap();
        assert_eq!(row.key.map(char::from), Some(key), "{name}");
        assert_eq!(command_for_name(name), Some(cmd));
    }
    // `T` and `R` stay their own commands.
    assert_eq!(command_for_key('T'), Some(TakeOff));
    assert_eq!(command_for_key('R'), Some(Remove));
}

#[test]
fn hands_reach_wieldhands_and_quiverempty() {
    let mut w = world_with(&[I::DAGGER, I::ARROW]);
    let ids = w.arena.items_carried_by(w.player_id);
    w.set_uwep(Some(ids[0]));
    w.set_uquiver(Some(ids[1]));
    let hands = [Answer::Item('-')];
    assert_steps(w.clone(), Command::Wield, &hands, ActionAst::WieldHands);
    assert_steps(w, Command::Quiver, &hands, ActionAst::QuiverEmpty);
}

#[test]
fn ring_hand_prompt_round_trips_a_reply() {
    let w = world_with(&[I::RIN_ADORNMENT]);
    let mut s = session(w.clone());
    let ring = Answer::Item('a');
    let p = ask(s.command(Command::PutOn, std::slice::from_ref(&ring)));
    assert_eq!(p.id, "yn_function:puton");
    assert_eq!(p.text, "Which ring-finger, Right or Left?");
    let rl = PromptKind::YesNo {
        choices: "rl".into(),
    };
    assert_eq!(p.kind, rl);
    for (letter, hand) in [('r', RingHand::Right), ('L', RingHand::Left)] {
        let answers = [ring.clone(), Answer::YesNo(letter)];
        let action = ActionAst::PutOn {
            item: 0,
            hand: Some(hand),
        };
        assert_reaches(w.clone(), Command::PutOn, &answers, action);
    }
    // Another letter asks again; a cancel says nothing (C `ECMD_OK`).
    let again = ask(s.command(Command::PutOn, &[ring.clone(), Answer::YesNo('x')]));
    assert_eq!(again.kind, rl);
    let cancel = s.command(Command::PutOn, &[ring.clone(), Answer::Cancel]);
    assert_eq!(refused(cancel), "");
    // C's `W` reaches the same question for a ring.
    let p = ask(s.command(Command::Wear, &[ring]));
    assert_eq!((p.id.as_str(), p.kind), ("yn_function:wear", rl));
    let mut uk = w;
    uk.set_locale(Locale::Uk);
    let p = ask(session(uk).command(Command::PutOn, &[Answer::Item('a')]));
    assert_eq!(
        p.text,
        Messages::which_ring_finger(true, "finger", Locale::Uk)
    );
}

#[test]
fn an_amulet_is_put_on_through_puton() {
    // A1: `P` sends `PutOn` (doputon), `W` sends `Wear` (dowear).
    let w = world_with(&[I::AMULET_OF_LIFE_SAVING]);
    let mut twin = w.clone();
    let expected = twin.step_player_action(ActionAst::PutOn {
        item: 0,
        hand: None,
    });
    match session(w).command(Command::PutOn, &[Answer::Item('a')]) {
        Reply::Done { events, .. } => assert_eq!(events, expected),
        other => panic!("expected Done, got {other:?}"),
    }
}

#[test]
fn swap_and_twoweapon_reach_their_actions() {
    let w = world_with(&[I::DAGGER]);
    assert_steps(w.clone(), Command::Swap, &[], ActionAst::Swap);
    assert_steps(w, Command::TwoWeapon, &[], ActionAst::TwoWeapon);
    // A1 built `A` and the see-worn commands (tests/wear_commands.rs), A2
    // `t`, `f` and `#enhance` (tests/weapons_commands.rs): no M3 command
    // says "not yet" any more.
}

/// [`world_with`] in the form of `pm`.
fn world_as(pm: M, kinds: &[I]) -> SimulationWorld {
    let mut w = world_with(kinds);
    let mndx = w.ruleset.monsters.iter().position(|d| d.id == Some(pm));
    w.hero.set_form(mndx.unwrap(), 30, 500);
    w
}

// C: do_wear.c dowear, accessory_or_armor_on, canwearobj; wield.c empty_handed
#[test]
fn a_form_is_not_asked_for_what_it_cannot_wear() {
    let wear = |pm, kinds: &[I], cmd, answers: &[Answer]| {
        session(world_as(pm, kinds)).command(cmd, answers)
    };
    let mail = [I::LEATHER_ARMOR];
    let bother = wear(M::JACKAL, &mail, Command::Wear, &[]);
    assert_eq!(refused(bother), "Don't even bother.");
    // the mail does not fit a troll, so it is no letter of the question
    let p = ask(wear(M::TROLL, &mail, Command::Wear, &[]));
    assert!(!p.text.contains("[a"), "{}", p.text);
    // the finger of a form that is no humanoid; none to ask about without limbs
    let ring = [Answer::Item('a')];
    let p = ask(wear(M::OWLBEAR, &[I::RIN_ADORNMENT], Command::PutOn, &ring));
    assert_eq!(p.text, "Which ring-finger, Right or Left?");
    let p = ask(wear(M::JACKAL, &[I::RIN_ADORNMENT], Command::PutOn, &ring));
    assert_eq!(p.text, "Which foreclaw, Right or Left?");
    match wear(M::ACID_BLOB, &[I::RIN_ADORNMENT], Command::PutOn, &ring) {
        Reply::Done { events, .. } => assert!(events.contains(&GameEvent::LogMessage {
            text: "You cannot make the ring stick to your body.".into()
        })),
        other => panic!("{other:?}"),
    }
}

// C: dothrow.c ok_to_throw, throw_ok; do_wear.c do_takeoff
#[test]
fn a_form_is_asked_for_what_it_can_throw() {
    let throw = |pm, kinds: &[I]| session(world_as(pm, kinds)).command(Command::Throw, &[]);
    let line = "You are physically incapable of throwing or shooting anything.";
    match throw(M::LICHEN, &[I::DAGGER]) {
        Reply::Done { messages, .. } => assert_eq!(messages, [line]),
        other => panic!("{other:?}"),
    }
    // a boulder, which a giant carries for nothing, is suggested to her
    let asked = ask(throw(M::HILL_GIANT, &[I::BOULDER])).text;
    assert!(asked.contains("[a"), "{asked}");
}
