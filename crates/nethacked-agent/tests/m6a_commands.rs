//! M6A A1: `q`, `#dip`, `#sit` and `#force` by the command API, and by their
//! text actions.

use nethacked_agent::{command_for_key, command_for_name, command_help, parse_action};
use nethacked_agent::{ActionArgs, AgentSession};
use nethacked_agent::{Answer, Command, Prompt, PromptKind, Reply};
use nethacked_i18n::Messages;
use nethacked_sim::ActionAst;
use nethacked_types::{Direction, Locale, Tile, TrapType};
use serde_json::json;

fn staged(stage: serde_json::Value) -> AgentSession {
    let mut s = AgentSession::new(42).unwrap();
    s.set_dev(true);
    s.stage(&stage.to_string()).unwrap();
    s
}

fn asked(r: Reply) -> Prompt {
    match r {
        Reply::Ask(p) => p,
        other => panic!("expected a prompt, got {other:?}"),
    }
}

fn turn(s: &AgentSession) -> u64 {
    s.world().scheduler.turn
}

/// The hero with a potion over a `kind` of square.
fn with_potion(kind: &str) -> (AgentSession, char) {
    let potion = json!({"name": "potion of water"});
    let s = staged(json!({"items": [potion], "terrain": [{"kind": kind}]}));
    let letter = s.inventory().last().unwrap().letter;
    (s, letter)
}

// C: potion.c dodrink
#[test]
fn quaff_asks_about_the_fountain_before_the_potion() {
    let (mut s, letter) = with_potion("fountain");
    let p = asked(s.command(Command::Quaff, &[]));
    assert_eq!(p.text, "Drink from the fountain?");
    assert!(matches!(p.kind, PromptKind::YesNo { .. }));
    assert!(s.pending_question().is_none(), "nothing has happened");
    let p = asked(s.command(Command::Quaff, &[Answer::YesNo('n')]));
    assert!(matches!(p.kind, PromptKind::Item { .. }), "{p:?}");
    let answers = [Answer::YesNo('n'), Answer::Item(letter)];
    let r = s.command(Command::Quaff, &answers);
    assert!(matches!(r, Reply::Done { .. }), "{r:?}");
    assert!(s.inventory().iter().all(|i| i.letter != letter), "drunk");
}

#[test]
fn a_yes_drinks_from_the_sink() {
    let (mut s, letter) = with_potion("sink");
    let before = turn(&s);
    let r = s.command(Command::Quaff, &[Answer::YesNo('y')]);
    let Reply::Done { messages, .. } = r else {
        panic!("{r:?}");
    };
    assert!(!messages.is_empty());
    assert!(s.pending_question().is_none() && turn(&s) > before);
    assert!(s.inventory().iter().any(|i| i.letter == letter), "kept");
}

#[test]
fn no_fountain_and_no_potion_refuses_in_the_engines_words() {
    let mut s = staged(json!({"terrain": [{"kind": "fountain"}]}));
    let r = s.command(Command::Quaff, &[Answer::YesNo('n')]);
    let want = Messages::nothing_else_to("drink", s.world().locale);
    assert!(matches!(r, Reply::Refused { message } if message == want));
}

// C: potion.c dodip
#[test]
fn dip_picks_the_object_then_asks_about_the_fountain() {
    let (mut s, letter) = with_potion("fountain");
    let p = asked(s.command(Command::Dip, &[]));
    assert!(matches!(p.kind, PromptKind::Item { .. }), "{p:?}");
    let p = asked(s.command(Command::Dip, &[Answer::Item(letter)]));
    assert!(p.text.contains("into the fountain?"), "{}", p.text);
    let r = s.command(Command::Dip, &[Answer::Item(letter), Answer::YesNo('y')]);
    assert!(matches!(r, Reply::Done { .. }), "{r:?}");
}

// C: potion.c dodip, its second getobj
#[test]
fn past_the_fountain_dip_asks_for_the_potion() {
    let mut s = staged(json!({
        "items": [{"name": "long sword"}, {"name": "potion of water"}],
        "terrain": [{"kind": "fountain"}],
    }));
    let letters: Vec<char> = s.inventory().iter().map(|i| i.letter).collect();
    let [.., sword, potion] = letters[..] else {
        panic!("{letters:?}");
    };
    let mut answers = vec![Answer::Item(sword), Answer::YesNo('n')];
    let p = asked(s.command(Command::Dip, &answers));
    assert!(matches!(p.kind, PromptKind::Item { .. }), "{p:?}");
    assert!(p.text.starts_with("What do you want to dip "), "{p:?}");
    assert!(p.text.contains(" into? ["), "{p:?}");
    answers.push(Answer::Item(potion));
    let r = s.command(Command::Dip, &answers);
    assert!(matches!(r, Reply::Done { .. }), "{r:?}");
}

#[test]
fn sit_and_force_are_commands() {
    assert_eq!(command_for_name("sit"), Some(Command::Sit));
    assert_eq!(command_for_name("force"), Some(Command::Force));
    assert_eq!(command_for_name("dip"), Some(Command::Dip));
    let mut s = staged(json!({"terrain": [{"kind": "throne"}]}));
    let r = s.command(Command::Sit, &[]);
    assert!(matches!(&r, Reply::Done { messages, .. } if !messages.is_empty()));
    let dagger = json!({"name": "dagger", "worn": "wield"});
    let mut s = staged(json!({"items": [dagger], "terrain": [{"kind": "box"}]}));
    let r = s.command(Command::Force, &[]);
    assert!(matches!(r, Reply::Done { .. }), "{r:?}");
    assert!(s.pending_question().is_some());
}

#[test]
fn the_text_actions() {
    let parse = |name: &str, args: ActionArgs| parse_action(name, &args).unwrap();
    let none = ActionArgs::default;
    assert_eq!(parse("quaff", none()), ActionAst::Quaff(None));
    assert_eq!(parse("sit", none()), ActionAst::Sit);
    assert_eq!(parse("force", none()), ActionAst::Force);
    let here = ActionArgs {
        text: Some("2:here".into()),
        ..none()
    };
    let want = ActionAst::Dip {
        item_index: Some(2),
        potion: None,
    };
    assert_eq!(parse("dip", here), want);
}

// C: cmd.c getdir
#[test]
fn a_direction_question_is_asked_for_one_direction() {
    let tool = json!({"name": "pick-axe"});
    let mut s = staged(json!({"items": [tool]}));
    let letter = s.inventory().last().unwrap().letter;
    s.command(Command::Apply, &[Answer::Item(letter)]);
    let p = asked(s.command(Command::Answer, &[]));
    assert!(matches!(p.kind, PromptKind::Direction), "{p:?}");
    let down = Answer::Direction(Direction::Down);
    let r = s.command(Command::Answer, &[down]);
    assert!(matches!(r, Reply::Done { .. }), "{r:?}");
}

// C: teleport.c scrolltele, getpos.c getpos
#[test]
fn a_controlled_teleport_asks_for_a_position() {
    let scroll = json!({"name": "scroll of teleportation", "buc": "uncursed", "type_known": true});
    let mut s = staged(json!({"items": [scroll], "intrinsics": [{"prop": "TeleportControl"}]}));
    let letter = s.inventory().last().unwrap().letter;
    let read = s.command(Command::Read, &[Answer::Item(letter)]);
    let p = asked(s.command(Command::Answer, &[]));
    assert!(matches!(p.kind, PromptKind::Position), "{p:?}");
    // C prints the question once (teleport.c scrolltele): the prompt has it
    let Reply::Done {
        messages, events, ..
    } = read
    else {
        panic!("{read:?}");
    };
    assert!(!messages.contains(&p.text), "{messages:?}");
    assert!(!messages.is_empty(), "the reading is still told");
    assert!(format!("{events:?}").contains(&p.text), "the event stays");
    let r = s.command(Command::Answer, &[Answer::Cancel]);
    assert!(matches!(r, Reply::Done { .. }), "{r:?}");
    assert!(s.pending_question().is_none());
}

// C: teleport.c scrolltele (getpos)
#[test]
fn a_controlled_teleport_asks_for_a_square_and_takes_it() {
    let scroll = json!({"name": "scroll of teleportation", "buc": "uncursed"});
    let control = json!({"prop": "Teleport_control"});
    let mut s = staged(json!({"items": [scroll], "intrinsics": [control]}));
    let letter = s.inventory().last().unwrap().letter;
    s.command(Command::Read, &[Answer::Item(letter)]);
    let p = asked(s.command(Command::Answer, &[]));
    assert_eq!(p.kind, PromptKind::Position);
    let here = s.world().hero_coord();
    assert_eq!(s.cursor_start(&p.id), here);
    let r = s.command(Command::Answer, &[Answer::Position(here)]);
    assert!(matches!(r, Reply::Done { .. }), "{r:?}");
    assert!(s.pending_question().is_none());
}

// C: cmd.c dotelecmd, teleport.c dotele
#[test]
fn ctrl_t_teleports_and_without_the_intrinsic_says_so() {
    assert_eq!(command_for_name("teleport"), Some(Command::Teleport));
    assert_eq!(command_for_key('\x14'), Some(Command::Teleport));
    let action = parse_action("teleport", &ActionArgs::default());
    assert!(matches!(action, Ok(ActionAst::Teleport)), "{action:?}");
    for locale in [Locale::En, Locale::Uk] {
        assert!(!command_help(&Command::Teleport, locale).is_empty());
    }
    let mut s = staged(json!({}));
    let r = s.command(Command::Teleport, &[]);
    let Reply::Done { messages, .. } = r else {
        panic!("{r:?}");
    };
    assert_eq!(messages, ["You don't know that spell."]);
}

// C: trap.c disarm_squeaky_board getobj, unsqueak_ok
#[test]
fn the_tool_for_a_squeaky_board_is_asked_as_an_item() {
    let grease = json!({"name": "can of grease", "spe": 5});
    let mut s = staged(json!({"items": [grease]}));
    let letter = s.inventory().last().unwrap().letter;
    let mut at = s.world().hero_coord();
    at.x += 1;
    let w = s.world_mut();
    w.level.set_tile(at, Tile::Room);
    w.level.traps.remove(&at);
    assert!(w.maketrap(at, TrapType::SqueakyBoard, &mut Vec::new()));
    w.level.traps.get_mut(&at).unwrap().tseen = true;
    s.command(Command::Untrap, &[Answer::Direction(Direction::East)]);
    let p = asked(s.command(Command::Answer, &[]));
    let PromptKind::Item { candidates, .. } = &p.kind else {
        panic!("{p:?}");
    };
    assert_eq!(
        candidates.iter().map(|c| c.letter).collect::<String>(),
        letter.to_string()
    );
    assert!(p.text.contains("untrap with"), "{}", p.text);
    // C: invent.c getobj, "No count allowed with this command."
    let counted = Answer::ItemCount(letter, 2);
    let again = asked(s.command(Command::Answer, std::slice::from_ref(&counted)));
    let no_count = Messages::no_count_allowed(Locale::En);
    assert_eq!(again.text, format!("{no_count}  {}", p.text));
    let r = s.command(Command::Answer, &[counted, Answer::Item(letter)]);
    assert!(matches!(r, Reply::Done { .. }), "{r:?}");
    assert!(s.pending_question().is_none());
}

// C: read.c seffect_charging, charge_ok, invent.c getobj
#[test]
fn what_to_charge_is_asked_as_an_item() {
    for locale in [Locale::En, Locale::Uk] {
        let mut s = staged(json!({"items": [
            {"name": "wand of light", "spe": 0},
            {"name": "apple", "qty": 3},
            {"name": "scroll of charging", "buc": "uncursed"},
        ]}));
        s.world_mut().locale = locale;
        let letters: Vec<char> = s.inventory().iter().map(|i| i.letter).collect();
        let [.., wand, apples, scroll] = letters[..] else {
            panic!("{letters:?}");
        };
        s.command(Command::Read, &[Answer::Item(scroll)]);
        let p = asked(s.command(Command::Answer, &[]));
        let PromptKind::Item { candidates, .. } = &p.kind else {
            panic!("{p:?}");
        };
        let offered: Vec<char> = candidates.iter().map(|c| c.letter).collect();
        assert!(offered.contains(&wand) && !offered.contains(&apples));
        assert!(!offered.contains(&scroll), "it is used up");
        let word = if locale == Locale::En {
            "charge"
        } else {
            "зарядити"
        };
        assert!(p.text.contains(word), "{}", p.text);

        // C splits the counted ones off, and they are a loss
        let picks = match locale {
            Locale::En => Answer::Item(wand),
            Locale::Uk => Answer::ItemCount(apples, 2),
        };
        let Reply::Done { messages, .. } = s.command(Command::Answer, &[picks]) else {
            panic!("asked again");
        };
        assert!(s.pending_question().is_none());
        let w = s.world();
        let light = w.invent()[letters.len() - 3];
        let charged = w.arena.items[light].enchantment > 0;
        assert_eq!(charged, locale == Locale::En, "{messages:?}");
        if locale == Locale::Uk {
            let loss = Messages::feeling_of_loss(locale).to_string();
            assert!(messages.contains(&loss), "{messages:?}");
            assert_eq!(s.inventory().len(), letters.len());
        }
    }
}

#[test]
fn escape_leaves_the_question_for_a_square() {
    let scroll = json!({"name": "scroll of teleportation", "buc": "uncursed"});
    let control = json!({"prop": "Teleport_control"});
    let mut s = staged(json!({"items": [scroll], "intrinsics": [control]}));
    let letter = s.inventory().last().unwrap().letter;
    s.command(Command::Read, &[Answer::Item(letter)]);
    let r = s.command(Command::Answer, &[Answer::Cancel]);
    assert!(matches!(r, Reply::Done { .. }), "{r:?}");
    assert!(s.pending_question().is_none());
}

// C: potion.c dodip, which takes the water from a feature or a potion
#[test]
fn no_client_names_a_water() {
    let sword = json!({"name": "long sword", "buc": "uncursed"});
    let mut s = staged(json!({"items": [sword]}));
    s.set_dev(false);
    let index = s.inventory().len() - 1;
    // the staged sword is the only long sword of a new game
    let bucs = |s: &AgentSession| -> Vec<_> {
        let all = s.world().arena.items.iter();
        all.filter(|(_, i)| i.name == "long sword")
            .map(|(_, i)| i.buc)
            .collect()
    };
    let before = bucs(&s);
    assert!(!before.is_empty());
    let water = |w| Some(format!("{index}:{w}"));
    let texts = ["holy", "blessed", "unholy", "cursed", "plain", "uncursed"].map(water);
    for text in texts.into_iter().chain([Some("holy".into()), None]) {
        let args = ActionArgs {
            text: text.clone(),
            ..ActionArgs::default()
        };
        assert!(s.step_named("dip", &args).is_err(), "{text:?}");
        assert_eq!(bucs(&s), before, "{text:?}");
    }
    // `index` alone names the item, and the dry floor changes nothing
    let args = ActionArgs {
        index: Some(index),
        ..ActionArgs::default()
    };
    let want = ActionAst::Dip {
        item_index: Some(index),
        potion: None,
    };
    assert_eq!(parse_action("dip", &args), Ok(want));
    s.step_named("dip", &args).unwrap();
    assert_eq!(bucs(&s), before);
}

/// The rows of the menu asked, by their text and first key.
fn menu(r: Reply) -> (String, Vec<(String, String)>) {
    let p = asked(r);
    match p.kind {
        PromptKind::Menu { items, .. } => {
            let row = |i: nethacked_agent::MenuItem| (i.keys, i.text);
            (p.id, items.into_iter().map(row).collect())
        }
        other => panic!("{other:?}"),
    }
}

/// The row of `items` whose text has `part`.
fn row_of(items: &[(String, String)], part: &str) -> usize {
    let at = items.iter().position(|(_, text)| text.contains(part));
    at.unwrap_or_else(|| panic!("no {part} in {items:?}"))
}

// C: pickup.c doloot, in_or_out_menu, menu_loot, query_category, query_objlist
#[test]
fn a_box_is_filled_and_emptied_through_c_menus() {
    let mut s = staged(json!({"terrain": [{"kind": "box", "unlocked": true}]}));
    let had = s.inventory().len();
    let r = s.command(Command::Loot, &[]);
    assert!(matches!(r, Reply::Done { .. }), "{r:?}");
    let (id, rows) = menu(s.command(Command::Answer, &[]));
    assert_eq!(id, "select_menu:in_or_out");
    // everything of every kind goes in, without a second menu: A and a
    let into = Answer::Menu(vec![row_of(&rows, "put something in")]);
    s.command(Command::Answer, &[into]);
    let (id, rows) = menu(s.command(Command::Answer, &[]));
    assert_eq!(id, "select_menu:loot_category");
    assert_eq!(rows[0].0, "A");
    let all = Answer::Menu(vec![0, row_of(&rows, "All types")]);
    s.command(Command::Answer, &[all]);
    assert!(s.pending_question().is_none());
    let left = s.inventory().len();
    assert!(left < had, "{left} of {had}");
    // one kind comes out: its menu lists that kind alone
    s.command(Command::Loot, &[]);
    let (_, rows) = menu(s.command(Command::Answer, &[]));
    let out = Answer::Menu(vec![row_of(&rows, "take something out")]);
    s.command(Command::Answer, &[out]);
    let (_, kinds) = menu(s.command(Command::Answer, &[]));
    // `A` alone picks nothing
    let class = Answer::Menu(vec![row_of(&kinds, "All types") + 1]);
    let (id, rows) = menu(s.command(Command::Answer, std::slice::from_ref(&class)));
    assert_eq!(id, "select_menu:loot_objlist");
    let heads = rows.iter().filter(|(keys, _)| keys.is_empty());
    let heads: Vec<_> = heads.map(|(_, text)| text.as_str()).collect();
    assert_eq!(heads, ["Weapons"]);
    s.command(Command::Answer, &[class, Answer::Menu(vec![1])]);
    assert_eq!(s.inventory().len(), left + 1);
}

// C: pickup.c use_container (stash_one), stash_ok
#[test]
fn one_thing_is_stashed_by_its_letter() {
    let mut s = staged(
        json!({"terrain": [{"kind": "box", "unlocked": true}], "items": [{"name": "apple"}]}),
    );
    let apple = s.inventory().last().unwrap().letter;
    let had = s.inventory().len();
    s.command(Command::Loot, &[]);
    let (_, rows) = menu(s.command(Command::Answer, &[]));
    s.command(
        Command::Answer,
        &[Answer::Menu(vec![row_of(&rows, "stash one item")])],
    );
    let p = asked(s.command(Command::Answer, &[]));
    assert_eq!(p.id, "getobj:stash");
    s.command(Command::Answer, &[Answer::Item(apple)]);
    assert!(s.pending_question().is_none());
    assert_eq!(s.inventory().len(), had - 1);
}

// C: pickup.c dotip, tipcontainer_gettarget, tip_ok
#[test]
fn a_box_is_tipped_into_a_sack_or_a_ration_crumbles() {
    let mut s = staged(json!({
        "terrain": [{"kind": "box", "unlocked": true}],
        "items": [{"name": "sack"}, {"name": "food ration"}],
    }));
    let letter = |s: &nethacked_agent::AgentSession, name: &str| {
        let pack = s.inventory();
        pack.iter().find(|i| i.name.contains(name)).unwrap().letter
    };
    let (sack, ration) = (letter(&s, "sack"), letter(&s, "ration"));
    s.command(Command::Tip, &[]);
    s.command(Command::Answer, &[Answer::YesNo('y')]);
    let (id, rows) = menu(s.command(Command::Answer, &[]));
    assert_eq!(id, "select_menu:tip_into");
    assert_eq!(rows[0].0, "-");
    let row = rows.iter().position(|(keys, _)| *keys == sack.to_string());
    s.command(Command::Answer, &[Answer::Menu(vec![row.unwrap()])]);
    assert!(s.pending_question().is_none());
    // no: something of the pack
    s.command(Command::Tip, &[]);
    s.command(Command::Answer, &[Answer::YesNo('n')]);
    let p = asked(s.command(Command::Answer, &[]));
    assert_eq!(p.id, "getobj:tip");
    let r = s.command(Command::Answer, &[Answer::Item(ration)]);
    assert!(
        format!("{r:?}").contains("Some crumbs spill onto the"),
        "{r:?}"
    );
    assert!(s.pending_question().is_none());
}

// C: apply.c use_grease, grease_ok, GETOBJ_ALLOWCNT aside; invent.c getobj
#[test]
fn what_to_grease_offers_the_pack_and_her_fingers() {
    let mut s = staged(json!({"items": [
        {"name": "can of grease", "spe": 5},
        {"name": "low boots"},
        {"name": "touchstone", "buc": "uncursed"},
    ]}));
    let letters: Vec<char> = s.inventory().iter().map(|i| i.letter).collect();
    let [.., can, boots, stone] = letters[..] else {
        panic!("{letters:?}");
    };
    s.command(Command::Apply, &[Answer::Item(can)]);
    let p = asked(s.command(Command::Answer, &[]));
    let PromptKind::Item { candidates, .. } = &p.kind else {
        panic!("{p:?}");
    };
    assert!(p.text.contains("grease? [-"), "{}", p.text);
    assert!(candidates.iter().any(|c| c.letter == boots));
    s.command(Command::Answer, &[Answer::Item(boots)]);
    assert!(s.pending_question().is_none());

    s.command(Command::Apply, &[Answer::Item(stone)]);
    let p = asked(s.command(Command::Answer, &[]));
    assert!(p.text.contains("rub on the stone"), "{}", p.text);
}

// C: apply.c use_royal_jelly, jelly_ok; invent.c getobj
#[test]
fn what_to_rub_the_jelly_on_offers_the_eggs() {
    let mut s = staged(json!({"items": [{"name": "lump of royal jelly"}, {"name": "egg"}]}));
    let letters: Vec<char> = s.inventory().iter().map(|i| i.letter).collect();
    let [.., jelly, egg] = letters[..] else {
        panic!("{letters:?}");
    };
    s.command(Command::Rub, &[Answer::Item(jelly)]);
    let p = asked(s.command(Command::Answer, &[]));
    let PromptKind::Item { candidates, .. } = &p.kind else {
        panic!("{p:?}");
    };
    assert!(p.text.contains("rub the royal jelly on"), "{}", p.text);
    assert_eq!(
        candidates.iter().map(|c| c.letter).collect::<Vec<_>>(),
        [egg]
    );
    s.command(Command::Answer, &[Answer::Item(egg)]);
    assert!(s.pending_question().is_none());
}

/// `#loot` beside an animal asks which way, then about its saddle.
// C: pickup.c doloot_core, loot_mon
#[test]
fn a_saddle_is_looted_by_a_direction_and_a_yes() {
    let pony = json!({"name": "pony", "dx": 1, "dy": 0, "sleeping": true});
    let mut s = staged(json!({"monsters": [pony]}));
    let hero = s.world().hero_coord();
    let actors = &s.world().arena.actors;
    let beside = |c: nethacked_types::Coord| (c.x, c.y) == (hero.x + 1, hero.y);
    let mut found = actors.iter().filter(|(_, m)| beside(m.coord));
    let mon = found.next().expect("the pony").0;
    let world = s.world_mut();
    world.put_saddle_on_mon(None, mon, &mut Vec::new());
    s.command(Command::Loot, &[]);
    let p = asked(s.command(Command::Answer, &[]));
    assert!(matches!(p.kind, PromptKind::Direction), "{p:?}");
    let before = turn(&s);
    s.command(Command::Answer, &[Answer::Direction(Direction::East)]);
    let p = asked(s.command(Command::Answer, &[]));
    assert!(matches!(p.kind, PromptKind::YesNo { .. }), "{p:?}");
    s.command(Command::Answer, &[Answer::YesNo('y')]);
    assert!(s.inventory().iter().any(|i| i.name.contains("saddle")));
    assert_eq!(turn(&s), before + 1);
}
