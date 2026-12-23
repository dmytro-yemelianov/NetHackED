//! A1: the wear and accessory commands at the command API, against C.
//!
//! C reference: `do_wear.c dowear`, `doputon`, `dotakeoff`, `doremring`,
//! `accessory_or_armor_on` (the ring-hand question, do_wear.c:2259-2290),
//! `equip_ok` and its callbacks (do_wear.c:3404-3476), `doddoremarm`,
//! `menu_remarm`; `pickup.c query_category`, `query_objlist`; `invent.c
//! getobj`, `doprwep`, `noarmor`, `doprarm`, `doprring`, `dopramulet`,
//! `doprtool`, `doprinuse`, `display_pickinv`; `botl.c do_statusline2`;
//! `display.c display_warning`, `display_self`; `u_init.c Valkyrie[]`.

use nethacked_agent::{
    AgentSession, Answer, CellKind, Command, MenuItem, Prompt, PromptKind, Reply,
};
use nethacked_arena::ItemLocation;
use nethacked_data::props::intrinsic::FROMOUTSIDE;
use nethacked_data::{ItemKindId as I, MonsterSpeciesId as M, Prop};
use nethacked_sim::{
    ActionAst, CharacterConfig, Coord, EndHow, GameEvent, Gender, RaceId, RoleId, SimulationWorld,
    Tile, WornMask,
};
use nethacked_types::{Alignment, Buc, Locale, RingHand};

/// C's Valkyrie (`u_init.c Valkyrie[]`): a +1 spear wielded, a dagger as
/// the alternate weapon, a +3 small shield worn, a food ration; then
/// `extra`, carried in order.
fn valkyrie(extra: &[I]) -> SimulationWorld {
    let config = CharacterConfig {
        name: "Hero".into(),
        role: RoleId::Valkyrie,
        race: RaceId::Human,
        gender: Gender::Female,
        alignment: Alignment::Neutral,
        pettype: Default::default(),
    };
    let mut w = SimulationWorld::new_with_character(2, config);
    // no luck of the kit's draws in the names
    for item in w.arena.items.values_mut() {
        item.buc = Buc::Uncursed;
    }
    w.set_locale(Locale::En);
    // the commands are the subject, not the names: every type is known
    w.discover_all();
    carry(&mut w, extra);
    w
}

/// A fresh world whose only items are `kinds`, carried in order, nothing
/// worn or wielded.
fn world_with(kinds: &[I]) -> SimulationWorld {
    let mut w = SimulationWorld::new_with_seed(7);
    w.set_locale(Locale::En);
    w.discover_all();
    w.arena.items = Default::default();
    w.set_uwep(None);
    w.set_uquiver(None);
    w.setworn(None, nethacked_sim::ALL_WORN);
    w.set_dressing(None);
    carry(&mut w, kinds);
    w
}

fn carry(w: &mut SimulationWorld, kinds: &[I]) {
    for &kind in kinds {
        let loc = ItemLocation::CarriedBy(w.player_id);
        let item = w.ruleset.create_item_record_by_id(kind, loc, Buc::Uncursed);
        w.arena.spawn_item(item.unwrap());
    }
}

fn id(w: &SimulationWorld, index: usize) -> nethacked_arena::ItemId {
    w.arena.items_carried_by(w.player_id)[index]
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

/// The lines of a reply that took no time.
fn told(reply: Reply) -> Vec<String> {
    match reply {
        Reply::Done {
            events, messages, ..
        } => {
            assert!(events.is_empty(), "took time: {events:?}");
            messages
        }
        other => panic!("expected Done, got {other:?}"),
    }
}

fn menu(p: &Prompt) -> Vec<(String, String)> {
    match &p.kind {
        PromptKind::Menu { items, .. } => items
            .iter()
            .map(|MenuItem { text, keys, .. }| (text.clone(), keys.clone()))
            .collect(),
        other => panic!("expected a menu, got {other:?}"),
    }
}

fn page(p: Prompt) -> Vec<String> {
    match p.kind {
        PromptKind::Page { lines } => lines,
        other => panic!("expected a page, got {other:?}"),
    }
}

/// `cmd` with `answers` steps like `action` on a twin world: the same
/// events, lines and state.
fn assert_reaches(w: SimulationWorld, cmd: Command, answers: &[Answer], action: ActionAst) {
    let mut s = session(w);
    let mut twin = s.world().clone();
    let expected = twin.step_player_action(action.clone());
    match s.command(cmd, answers) {
        Reply::Done { events, .. } => assert_eq!(events, expected, "{action:?}"),
        other => panic!("expected Done for {action:?}, got {other:?}"),
    }
    let json = |w: &SimulationWorld| serde_json::to_value(w).unwrap();
    assert_eq!(json(s.world()), json(&twin), "{action:?}");
}

#[test]
fn valkyrie_with_a_spare_ring_gets_cs_prompts() {
    let w = valkyrie(&[I::RIN_ADORNMENT]);
    let mut s = session(w.clone());
    // wear_ok: the worn shield is EXCLUDE_INACCESS, the ring DOWNPLAY.
    let p = ask(s.command(Command::Wear, &[]));
    assert_eq!(p.text, "What do you want to wear? [*]");
    let p = ask(s.command(Command::PutOn, &[]));
    assert_eq!(p.text, "What do you want to put on? [e or ?*]");
    // doremring: no accessory, one armor piece: remove_ok downplays it.
    let p = ask(s.command(Command::Remove, &[]));
    assert_eq!(p.text, "What do you want to remove? [*]");
    // Both ring fingers free: C asks which.
    let p = ask(s.command(Command::PutOn, &[Answer::Item('e')]));
    assert_eq!(p.text, "Which ring-finger, Right or Left?");
    let left = ActionAst::PutOn {
        item: 4,
        hand: Some(RingHand::Left),
    };
    let answers = [Answer::Item('e'), Answer::YesNo('l')];
    assert_reaches(w.clone(), Command::PutOn, &answers, left);
    // dotakeoff: one armor piece is taken without asking.
    assert_reaches(w, Command::TakeOff, &[], ActionAst::TakeOff(2));
}

#[test]
fn ring_fingers_ask_only_when_both_are_free() {
    let mut w = valkyrie(&[I::RIN_ADORNMENT, I::RIN_PROTECTION, I::RIN_STEALTH]);
    w.setworn(Some(id(&w, 4)), WornMask::W_RINGL);
    let free = ActionAst::PutOn {
        item: 5,
        hand: None,
    };
    assert_reaches(w.clone(), Command::PutOn, &[Answer::Item('f')], free);
    // One accessory: doremring takes it without asking.
    assert_reaches(w.clone(), Command::Remove, &[], ActionAst::Remove(4));
    w.setworn(Some(id(&w, 5)), WornMask::W_RINGR);
    let turn = w.scheduler.turn;
    let mut s = session(w);
    match s.command(Command::PutOn, &[Answer::Item('g')]) {
        Reply::Done { messages, .. } => {
            assert_eq!(messages, ["There are no more ring-fingers to fill."]);
        }
        other => panic!("expected Done, got {other:?}"),
    }
    assert_eq!(s.world().scheduler.turn, turn, "C's ECMD_OK takes no time");
}

#[test]
fn takeoffall_menus_with_three_items() {
    let mut w = world_with(&[I::LONG_SWORD, I::SMALL_SHIELD, I::RIN_ADORNMENT]);
    w.set_uwep(Some(id(&w, 0)));
    w.setworn(Some(id(&w, 1)), WornMask::W_ARMS);
    w.setworn(Some(id(&w, 2)), WornMask::W_RINGL);
    let mut s = session(w.clone());
    let p = ask(s.command(Command::TakeOffAll, &[]));
    assert_eq!(p.text, "What type of things do you want to take off?");
    let want = [
        ("All worn and wielded types", "a"),
        ("Weapons", "b)"),
        ("Armor", "c["),
        ("Rings", "d="),
        ("", ""),
        ("Items known to be Uncursed", "U"),
    ];
    let want: Vec<_> = want
        .iter()
        .map(|(t, k)| (t.to_string(), k.to_string()))
        .collect();
    assert_eq!(menu(&p), want);
    let p = ask(s.command(Command::TakeOffAll, &[Answer::Menu(vec![0])]));
    assert_eq!(p.text, "What do you want to take off?");
    let want = [
        ("Weapons", ""),
        ("a +0 long sword (weapon in right hand)", "a)"),
        ("Armor", ""),
        ("an uncursed +0 small shield (being worn)", "b["),
        ("Rings", ""),
        ("an uncursed +0 ring of adornment (on left hand)", "c="),
    ];
    let want: Vec<_> = want
        .iter()
        .map(|(t, k)| (t.to_string(), k.to_string()))
        .collect();
    assert_eq!(menu(&p), want);
    // One class: only its worn things.
    let p = ask(s.command(Command::TakeOffAll, &[Answer::Menu(vec![3])]));
    assert_eq!(menu(&p).len(), 2);
    // Nothing picked: nothing happens and no time passes.
    assert!(told(s.command(Command::TakeOffAll, &[Answer::Cancel])).is_empty());
    let answers = [Answer::Menu(vec![0]), Answer::Menu(vec![5, 1])];
    let all = ActionAst::TakeOffAll(vec![0, 2]);
    assert_reaches(w, Command::TakeOffAll, &answers, all);
}

#[test]
fn takeoffall_continues_an_interrupted_disrobing_without_menus() {
    // C do_wear.c doddoremarm: takeoff.what || takeoff.mask ->
    // "You continue %s." before any menu
    let mut w = world_with(&[I::HELMET, I::LEATHER_ARMOR]);
    w.setworn(Some(id(&w, 0)), WornMask::W_ARMH);
    w.setworn(Some(id(&w, 1)), WornMask::W_ARM);
    let at = Coord::new(w.hero_coord().x + 1, w.hero_coord().y).unwrap();
    w.level.set_tile(at, Tile::Room);
    let newt = w.spawn_monster_by_name("newt", at).unwrap();
    w.arena.actors.get_mut(newt).unwrap().is_peaceful = false;
    w.arena.actors[newt].speed = 0;
    w.arena.actors[newt].movement = 12;
    w.arena.actors.get_mut(w.player_id).unwrap().hp = 500;
    let stopped = w.step_player_action(ActionAst::TakeOffAll(vec![0, 1]));
    let said = |e: &GameEvent| matches!(e, GameEvent::LogMessage { text } if text == "You stop disrobing.");
    assert!(stopped.iter().any(said), "{stopped:?}");
    assert!(w.takeoff_under_way());
    let mut s = session(w);
    match s.command(Command::TakeOffAll, &[]) {
        Reply::Done { messages, .. } => assert_eq!(messages[0], "You continue disrobing."),
        other => panic!("expected the engine's line, got {other:?}"),
    }
}

#[test]
fn takeoffall_with_nothing_worn_reaches_the_engine() {
    let w = world_with(&[I::LONG_SWORD]);
    let mut s = session(w);
    match s.command(Command::TakeOffAll, &[]) {
        Reply::Done { messages, .. } => assert_eq!(messages, ["You are not wearing anything."]),
        other => panic!("expected Done, got {other:?}"),
    }
}

#[test]
fn seearmor_with_nothing_worn_says_noarmor() {
    let mut s = session(world_with(&[I::SMALL_SHIELD]));
    let lines = told(s.command(Command::SeeArmor, &[]));
    assert_eq!(lines, ["You are not wearing any armor."]);
}

#[test]
fn see_worn_commands_print_cs_lines() {
    let mut s = session(world_with(&[I::DAGGER]));
    let none = [
        (Command::SeeWeapon, "You are bare handed."),
        (Command::SeeRings, "You are not wearing any rings."),
        (Command::SeeAmulet, "You are not wearing an amulet."),
        (Command::SeeTools, "You are not using any tools."),
        (Command::SeeAll, "You are not wearing or wielding anything."),
    ];
    for (cmd, line) in none {
        assert_eq!(told(s.command(cmd.clone(), &[])), [line], "{cmd:?}");
    }
    let mut s = session(valkyrie(&[]));
    let lines = told(s.command(Command::SeeWeapon, &[]));
    assert_eq!(lines, ["a - a +1 spear (weapon in right hand)."]);
    let lines = told(s.command(Command::SeeArmor, &[]));
    assert_eq!(lines, ["c - an uncursed +3 small shield (being worn)."]);
    let p = ask(s.command(Command::SeeAll, &[]));
    assert_eq!(p.id, "display_inventory:seeall");
    let want = [
        "Inventory in use",
        "Wielded/Readied Weapons",
        "a - a +1 spear (weapon in right hand)",
        "b - a +0 dagger (alternate weapon; not wielded)",
        "Worn Armor",
        "c - an uncursed +3 small shield (being worn)",
    ];
    assert_eq!(page(p), want);
    assert!(told(s.command(Command::SeeAll, &[Answer::Cancel])).is_empty());
}

#[test]
fn two_rings_and_bare_hands_show_as_c_sorts_them() {
    let mut w = world_with(&[I::RIN_ADORNMENT, I::RIN_PROTECTION, I::LEATHER_GLOVES]);
    w.setworn(Some(id(&w, 0)), WornMask::W_RINGL);
    w.setworn(Some(id(&w, 1)), WornMask::W_RINGR);
    w.setworn(Some(id(&w, 2)), WornMask::W_ARMG);
    let mut s = session(w);
    let want = [
        "Inventory in use",
        "Rings",
        "b - an uncursed +0 ring of protection (on right hand)",
        "a - an uncursed +0 ring of adornment (on left hand)",
    ];
    assert_eq!(page(ask(s.command(Command::SeeRings, &[]))), want);
    let want = [
        "Inventory in use",
        "Accessories",
        "b - an uncursed +0 ring of protection (on right hand)",
        "a - an uncursed +0 ring of adornment (on left hand)",
        "Wielded/Readied Weapons",
        "- - gloved hands (no weapon)",
        "Worn Armor",
    ];
    // C xname says "pair of leather gloves"; the shared naming does not
    // add "pair of" yet (report A1A2.md).
    let lines = page(ask(s.command(Command::SeeAll, &[])));
    assert_eq!(lines[..7], want);
    assert_eq!(
        lines[7],
        "c - an uncursed +0 pair of leather gloves (being worn)"
    );
    let lines = told(s.command(Command::SeeWeapon, &[]));
    assert_eq!(lines, ["You are empty handed."]);
}

#[test]
fn levitation_ring_shows_lev() {
    let w = world_with(&[I::RIN_LEVITATION]);
    let mut s = session(w);
    let answers = [Answer::Item('a'), Answer::YesNo('r')];
    assert!(matches!(
        s.command(Command::PutOn, &answers),
        Reply::Done { .. }
    ));
    assert!(s.world().levitation());
    assert!(s.status().conditions.contains(&"Lev".to_string()));
    let [_, second] = s.status_lines(80, false, false);
    assert!(second.ends_with(" Lev"), "{second}");
}

#[test]
fn strangulation_death_runs_end_flow_once() {
    // Review Focus 5: C Strangled = 6; the putting-on turn is the first.
    let mut s = session(world_with(&[I::AMULET_OF_STRANGULATION]));
    let lines = match s.command(Command::PutOn, &[Answer::Item('a')]) {
        Reply::Done { messages, .. } => messages,
        other => panic!("expected Done, got {other:?}"),
    };
    assert!(lines.contains(&"It constricts your throat!".to_string()));
    assert_eq!(s.status().conditions, ["Strngl"]);
    let mut lines = Vec::new();
    for _ in 0..10 {
        // a count: C refuses a lone search to a strangled hero
        // (do.c cmd_safety_prevention, danger_uprops)
        s.command(Command::Count(9), &[]);
        if let Reply::Done { messages, .. } = s.command(Command::Search, &[]) {
            lines.extend(messages);
        }
        if s.world().game_end().is_some() {
            break;
        }
    }
    let end = s.world().game_end().cloned().expect("strangled to death");
    assert_eq!(end.how, EndHow::Died);
    let suffocated = lines
        .iter()
        .filter(|l| l.contains("You suffocate."))
        .count();
    assert_eq!(suffocated, 1, "{lines:?}");
    // The end flow ran once: a step after it does nothing.
    match s.command(Command::Search, &[]) {
        Reply::Done { events, .. } => assert!(events.is_empty(), "{events:?}"),
        other => panic!("expected Done, got {other:?}"),
    }
    let mut answers = Vec::new();
    let ended = (0..30).find_map(|_| match s.command(Command::Disclose, &answers) {
        Reply::Ask(p) => {
            answers.push(match p.kind {
                PromptKind::YesNo { .. } => Answer::YesNo('n'),
                _ => Answer::Cancel,
            });
            None
        }
        Reply::Ended(summary) => Some(summary),
        other => panic!("unexpected {other:?}"),
    });
    let summary = ended.expect("the end flow ends");
    assert!(summary.how.contains("strangulation"), "{}", summary.how);
}

#[test]
fn warning_digits_and_an_unseen_hero_on_the_screen() {
    let mut w = world_with(&[]);
    let hero = w.arena.actors.get(w.player_id).unwrap().coord;
    let at = Coord::new_unchecked(hero.x + 2, hero.y);
    w.level.set_tile(at, Tile::Room);
    let id = w.spawn_monster_near(M::SOLDIER_ANT, at).unwrap();
    let m = w.arena.actors.get_mut(id).unwrap();
    (m.coord, m.is_peaceful, m.level) = (at, false, 8);
    w.set_intrinsic(Prop::Warning, FROMOUTSIDE);
    w.set_itimeout(Prop::Blinded, 50);
    let s = session(w.clone());
    let cell = s.screen().rows[at.y][at.x];
    assert_eq!(
        (cell.ch, cell.kind, cell.color),
        ('2', CellKind::Warning, 1)
    );
    // C display_self: an invisible hero who cannot see invisible is not
    // drawn.
    let mut w = world_with(&[]);
    w.set_intrinsic(Prop::Invis, FROMOUTSIDE);
    let s = session(w);
    assert!(s
        .screen()
        .rows
        .iter()
        .flatten()
        .all(|c| c.kind != CellKind::Hero));
    let _ = GameEvent::TurnAdvanced { turn: 0 };
}

/// What an item prompt's `?` lists, by letter and name.
fn offered(p: &Prompt) -> Vec<(char, String)> {
    match &p.kind {
        PromptKind::Item { candidates, .. } => candidates
            .iter()
            .map(|c| (c.letter, c.name.clone()))
            .collect(),
        other => panic!("expected an item prompt, got {other:?}"),
    }
}

#[test]
fn a_worn_ring_is_named_by_its_hand() {
    // objnam.c doname: RING_CLASS says the hand (1492-1499); " (being
    // worn)" is for amulets, armor and worn tools only (1385-1396, 1428).
    let mut w = valkyrie(&[I::RIN_SEARCHING, I::RIN_ADORNMENT]);
    w.setworn(Some(id(&w, 4)), WornMask::W_RINGL);
    let s = session(w);
    let names: Vec<String> = s.inventory().into_iter().map(|c| c.name).collect();
    assert_eq!(names[4], "an uncursed ring of searching (on left hand)");
    assert_eq!(names[2], "an uncursed +3 small shield (being worn)");
    assert_eq!(names[5], "an uncursed +0 ring of adornment");
}

#[test]
fn worn_armor_is_named_as_it_goes_on_and_comes_off() {
    // objnam.c doname (1388-1396): " (being doffed)" when doffing(), else
    // " (being donned)" when donning() (true for both), else " (being
    // worn)". Plate mail's delay is 5 (do_wear.c:1574 donning, :1603
    // doffing).
    let mut w = world_with(&[I::PLATE_MAIL]);
    let name = |w: &SimulationWorld| session(w.clone()).inventory()[0].name.clone();
    let finish = |w: &mut SimulationWorld| {
        while w.dressing().is_some() {
            w.step_player_action(ActionAst::Wait);
        }
    };
    w.step_player_action(ActionAst::Wear(0));
    assert!(w.dressing().is_some(), "plate mail takes turns to put on");
    assert_eq!(name(&w), "an uncursed +0 plate mail (being donned)");
    finish(&mut w);
    assert_eq!(name(&w), "an uncursed +0 plate mail (being worn)");
    w.step_player_action(ActionAst::TakeOff(0));
    assert!(w.doffing(id(&w, 0)) && w.donning(id(&w, 0)));
    assert_eq!(name(&w), "an uncursed +0 plate mail (being doffed)");
    finish(&mut w);
    assert_eq!(name(&w), "an uncursed +0 plate mail");
}

#[test]
fn remove_offers_the_worn_accessories_as_doremring_does() {
    // doremring: no accessory and one armor piece still asks (do_wear.c:1883,
    // Naccessories != 1); remove_ok downplays armor (do_wear.c:3424), so the
    // prompt reads [*] and `?` lists it (invent.c:1969 altlets).
    let w = valkyrie(&[I::RIN_SEARCHING, I::RIN_ADORNMENT]);
    let mut s = session(w.clone());
    let p = ask(s.command(Command::Remove, &[]));
    assert_eq!(p.text, "What do you want to remove? [*]");
    let shield = ('c', "an uncursed +3 small shield (being worn)".to_string());
    assert_eq!(offered(&p), [shield]);
    // Two worn rings: only they are suggested, each by its hand.
    let mut w = w;
    w.setworn(Some(id(&w, 4)), WornMask::W_RINGL);
    w.setworn(Some(id(&w, 5)), WornMask::W_RINGR);
    let mut s = session(w);
    let p = ask(s.command(Command::Remove, &[]));
    assert_eq!(p.text, "What do you want to remove? [ef or ?*]");
    let hand = |l, n: &str, h: &str| (l, format!("an uncursed {n} (on {h} hand)"));
    let rings = [
        hand('e', "ring of searching", "left"),
        hand('f', "+0 ring of adornment", "right"),
    ];
    assert_eq!(offered(&p), rings);
}
