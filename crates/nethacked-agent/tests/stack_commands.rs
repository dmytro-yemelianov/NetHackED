//! M4 A2: the menus of `,`, the count of `d` and `#adjust`, against the trace
//! `object-menus` and C's `pickup.c`, `invent.c`.

use nethacked_agent::{
    AgentSession, Answer, Command, MenuItem, MenuMode, Prompt, PromptKind, Reply,
};
use nethacked_arena::{CorpseSpecies, ItemId, ItemLocation};
use nethacked_data::{ItemKindId as K, Prop};
use nethacked_i18n::Messages;
use nethacked_sim::oracle::{self, TraceEvent};
use nethacked_sim::{ActionAst, Buc, SimulationWorld, WornMask};
use nethacked_types::{Alignment, DoorState, Locale, Tile};

#[path = "support/object_menus.rs"]
mod object_menus;
use object_menus::{
    ask, counted, hero, lay, new_object, of_prompt, packed, pick, said, shown, stage, Shown,
};
#[allow(dead_code)]
#[path = "../../nethacked-sim/tests/all/support/one_hero.rs"]
mod one_hero;

fn session(w: SimulationWorld) -> AgentSession {
    AgentSession::new_with_world(w).unwrap()
}

fn carry(w: &mut SimulationWorld, count: u32, kind: K) -> ItemId {
    let at = ItemLocation::CarriedBy(w.player_id);
    let id = new_object(w, kind, at, Buc::Uncursed, 0);
    w.arena.items[id].quantity = count;
    id
}

fn items(p: &Prompt) -> &[MenuItem] {
    match &p.kind {
        PromptKind::Menu { items, .. } => items,
        other => panic!("expected a menu, got {other:?}"),
    }
}

fn texts(p: &Prompt) -> Vec<&str> {
    items(p).iter().map(|i| i.text.as_str()).collect()
}

fn keys(p: &Prompt) -> Vec<&str> {
    items(p).iter().map(|i| i.keys.as_str()).collect()
}

/// The turn, the hero's energy and the state of the game's draws.
fn clock(w: &SimulationWorld) -> (u64, u32, String) {
    let rng = serde_json::to_string(&w.rng).unwrap();
    (w.scheduler.turn, w.scheduler.hero_energy, rng)
}

/// `cmd` with `answers` does what `action` does in a twin of the world.
fn assert_reaches(s: &mut AgentSession, cmd: Command, answers: &[Answer], action: ActionAst) {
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
fn a_pile_is_asked_about_and_one_object_is_not() {
    let mut s = session(stage());
    let before = clock(s.world());
    let p = ask(s.command(Command::Pickup, &[]));
    assert_eq!(p.id, "select_menu:pickup");
    assert_eq!(p.text, "Pick up what?");
    // closed without a pick: nothing is said and no time passes
    for answer in [Answer::Menu(vec![]), Answer::Cancel] {
        assert!(said(s.command(Command::Pickup, &[answer])).is_empty());
    }
    assert_eq!(clock(s.world()), before);

    let mut w = hero();
    lay(&mut w, 3, K::DAGGER, 0);
    let mut s = session(w);
    let one = ActionAst::PickUpSome {
        picks: vec![(0, 3)],
    };
    assert_reaches(&mut s, Command::Pickup, &[], one);
    // an empty floor: the engine's line
    let line = Messages::nothing_to_pickup(Locale::En);
    assert_eq!(said(s.command(Command::Pickup, &[])), [line]);
}

/// With no object here, C says what the thing is that the hero stands on.
// C: hack.c pickup_checks
#[test]
fn an_empty_square_says_what_cannot_be_picked_up() {
    let altar = "Moving the altar would be a very bad idea.";
    let stairs = "The stairs are solidly affixed.";
    let nothing = "There is nothing here to pick up.";
    let align = Alignment::Lawful;
    let door = |state| Tile::Door {
        state,
        trapped: false,
    };
    for (tile, line) in [
        (Tile::Stairs { up: false }, stairs),
        (Tile::Stairs { up: true }, stairs),
        (Tile::Altar { align }, altar),
        (Tile::HighAltar { align }, altar),
        (door(DoorState::Open), "It won't come off the hinges."),
        (door(DoorState::Broken), nothing),
        (door(DoorState::NoDoor), nothing),
        (Tile::Room, nothing),
    ] {
        let mut w = hero();
        w.level.set_tile(w.hero_coord(), tile.clone());
        let mut s = session(w.clone());
        let before = clock(s.world());
        assert_eq!(said(s.command(Command::Pickup, &[])), [line], "{tile:?}");
        assert_eq!(clock(s.world()), before, "{tile:?}: no time");
        // an object there is picked up
        lay(&mut w, 1, K::DAGGER, 0);
        let taken = said(session(w).command(Command::Pickup, &[]));
        assert_eq!(taken.len(), 1, "{tile:?}: {taken:?}");
        assert!(taken[0].ends_with(" - a dagger."), "{tile:?}: {taken:?}");
        // a hero who floats is told of the stairs, not that she cannot reach
        let mut w = hero();
        w.level.set_tile(w.hero_coord(), tile.clone());
        w.set_itimeout(Prop::Levitation, 50);
        assert_eq!(said(session(w).command(Command::Pickup, &[])), [line]);
    }
}

/// What C lists, in its order and under its headings: the trace's pile was
/// put down in another one.
#[test]
fn the_menu_order_is_c_s() {
    let mut s = session(stage());
    let p = ask(s.command(Command::Pickup, &[]));
    assert_eq!([of_prompt(&p)], shown(",", 0)[..]);
    // gold is the first row, so it has its own letter; the window letters
    // the rest, and the class symbols pick by class
    assert_eq!(keys(&p)[..6], ["", "$", "", "a)", "b)", "c)"]);
    let PromptKind::Menu { items, mode } = &p.kind else {
        unreachable!()
    };
    assert_eq!(*mode, MenuMode::Any);
    for i in items {
        assert_eq!(i.heading, i.keys.is_empty(), "{i:?}");
        assert_eq!(i.auto, !i.heading && i.keys != "$", "{i:?}");
    }
}

#[test]
fn a_count_before_comma_lists_big_enough_stacks() {
    let mut s = session(stage());
    let p = ask(counted(&mut s, 2, Command::Pickup, &[]));
    let want = shown(",", 1);
    assert_eq!(of_prompt(&p), want[0]);
    let PromptKind::Menu { mode, .. } = &p.kind else {
        unreachable!()
    };
    assert_eq!(*mode, MenuMode::One);
    // one pick: a class symbol works while it stands for one row
    assert_eq!(keys(&p)[3..5], ["a", "b"]);
    assert_eq!(keys(&p)[6], "c%");
    let daggers = pick(&p, "b");
    let lines = said(s.command(Command::Pickup, &[daggers]));
    assert_eq!(lines, ["a - 2 daggers."]);
    assert_eq!(want[1], Shown::Msg(lines[0].clone()));

    let p = ask(counted(&mut s, 5, Command::Pickup, &[]));
    assert_eq!([of_prompt(&p)], shown(",", 2)[..]);
    s.command(Command::Pickup, &[Answer::Cancel]);
    // one stack is big enough: that many of it, without asking
    let lines = said(counted(&mut s, 9, Command::Pickup, &[]));
    assert_eq!(shown(",", 3), [Shown::Msg(lines[0].clone())]);
    assert_eq!(lines, ["$ - 9 gold pieces."]);
    // none is: nothing is said and no time passes
    let before = clock(s.world());
    assert!(said(counted(&mut s, 99, Command::Pickup, &[])).is_empty());
    assert_eq!(clock(s.world()), before);
}

#[test]
fn picks_with_counts_split_the_stacks() {
    let mut w = hero();
    let food = lay(&mut w, 5, K::FOOD_RATION, 0);
    let daggers = lay(&mut w, 4, K::DAGGER, 0);
    let mut s = session(w.clone());
    let p = ask(s.command(Command::Pickup, &[]));
    assert_eq!(
        texts(&p),
        ["Weapons", "4 daggers", "Comestibles", "5 food rations"]
    );
    // the answer counts the rows of the menu, the action the pile from the
    // top, where the daggers lie
    let picks = |rows: &[(usize, u32)]| [Answer::MenuCounts(rows.to_vec())];
    let some = |picks: &[(usize, u32)]| ActionAst::PickUpSome {
        picks: picks.to_vec(),
    };
    let reach = |rows: &[(usize, u32)], want: &[(usize, u32)]| {
        let mut s = session(w.clone());
        assert_reaches(&mut s, Command::Pickup, &picks(rows), some(want));
        s
    };
    let s = reach(&[(3, 2), (1, 3)], &[(0, 3), (1, 2)]);
    let left = |id: ItemId| s.world().arena.items[id].quantity;
    assert_eq!((left(daggers), left(food)), (1, 3));
    // a count of more than there are, and none, take the whole stack
    reach(&[(1, 9), (3, 0)], &[(0, 4), (1, 5)]);
    // a heading is no choice
    let mut s = session(w.clone());
    assert!(said(s.command(Command::Pickup, &picks(&[(0, 1), (2, 1)]))).is_empty());
}

#[test]
fn the_whole_pile_comes_in_menu_order() {
    let mut s = session(stage());
    let p = ask(counted(&mut s, 2, Command::Pickup, &[]));
    let daggers = pick(&p, "b");
    s.command(Command::Pickup, &[daggers]);
    counted(&mut s, 9, Command::Pickup, &[]);
    let want = shown(",", 4);
    let p = ask(s.command(Command::Pickup, &[]));
    assert_eq!(of_prompt(&p), want[0]);
    let all = pick(&p, "$abcdefghijklmnopqrst");
    let lines = said(s.command(Command::Pickup, &[all]));
    let msgs: Vec<Shown> = lines.into_iter().map(Shown::Msg).collect();
    assert_eq!(msgs, want[1..]);
}

#[test]
fn a_blind_hero_who_would_feel_a_cockatrice_gets_no_menu() {
    let mut w = hero();
    let corpse = lay(&mut w, 1, K::CORPSE, 0);
    w.arena.items[corpse].corpse_species = Some(CorpseSpecies::Vanilla("COCKATRICE".into()));
    lay(&mut w, 2, K::DAGGER, 0);
    let mut s = session(w.clone());
    ask(s.command(Command::Pickup, &[]));
    w.hero.afflictions.transient.blinded = 50;
    let mut s = session(w.clone());
    let turn = w.scheduler.turn;
    // the look turns her to stone (feel_cockatrice): it runs on a copy
    let here = session(w.clone()).look_here();
    assert_eq!(said(s.command(Command::Pickup, &[])), here);
    assert_eq!(s.world().scheduler.turn, turn);
    // with gloves she may feel around
    let gloves = carry(&mut w, 1, K::LEATHER_GLOVES);
    w.setworn(Some(gloves), WornMask::W_ARMG);
    ask(session(w).command(Command::Pickup, &[]));
}

#[test]
fn unknown_curse_states_have_their_own_row() {
    let mut w = hero();
    let armor = carry(&mut w, 1, K::LEATHER_ARMOR);
    let helmet = carry(&mut w, 1, K::HELMET);
    let sword = carry(&mut w, 1, K::LONG_SWORD);
    w.setworn(Some(armor), WornMask::W_ARM);
    w.setworn(Some(helmet), WornMask::W_ARMH);
    w.set_uwep(Some(sword));
    w.arena.items[helmet].buc = Buc::Cursed;
    w.arena.items[sword].buc = Buc::Blessed;
    w.arena.items[sword].obj.bknown = true;
    let mut s = session(w.clone());
    let p = ask(s.command(Command::TakeOffAll, &[]));
    let want = [
        "All worn and wielded types",
        "Weapons",
        "Armor",
        "",
        "Items known to be Blessed",
        "Items of unknown Bless/Curse status",
    ];
    assert_eq!(texts(&p), want);
    assert_eq!(keys(&p), ["a", "b)", "c[", "", "B", "X"]);
    let p = ask(s.command(Command::TakeOffAll, &[pick(&p, "X")]));
    assert_eq!(texts(&p)[0], "Armor");
    assert_eq!(items(&p).len(), 3);
    // one class with one state is not asked about
    w.set_uwep(None);
    let p = ask(session(w).command(Command::TakeOffAll, &[]));
    assert_eq!(p.text, "What do you want to take off?");
}

#[test]
fn a_dropped_count_splits() {
    let mut w = hero();
    let daggers = carry(&mut w, 3, K::DAGGER);
    w.arena.items[daggers].obj.invlet = 'a';
    let reach = |answer: Answer, action: ActionAst| {
        let mut s = session(w.clone());
        assert_reaches(&mut s, Command::Drop, &[answer], action);
    };
    reach(
        Answer::ItemCount('a', 2),
        ActionAst::DropCount { item: 0, count: 2 },
    );
    reach(Answer::ItemCount('a', 3), ActionAst::Drop(0));
    reach(Answer::Item('a'), ActionAst::Drop(0));
    let p = ask(session(w.clone()).command(Command::Drop, &[Answer::ItemCount('a', 4)]));
    assert!(
        p.text.ends_with("What do you want to drop? [a or ?*]"),
        "{}",
        p.text
    );
    assert_ne!(p.text, "What do you want to drop? [a or ?*]");
}

/// The questions of `stack-merge`, whose changes `adjust_tests.rs` replays.
#[test]
fn adjust_asks_what_the_trace_asks() {
    let trace = oracle::load("stack-merge");
    let asks = trace.events.iter().filter_map(|e| match e {
        TraceEvent::Ask(a) if a.contains("adjust") || a.contains("used letters") => Some(a),
        _ => None,
    });
    let mut w = hero();
    let daggers = carry(&mut w, 3, K::DAGGER);
    w.arena.items[daggers].obj.invlet = 'a';
    let mut s = session(w);
    let mut got = Vec::new();
    for answers in [
        [Answer::ItemCount('a', 1), Answer::YesNo('b')],
        [Answer::Item('b'), Answer::YesNo('c')],
    ] {
        for asked in 0..answers.len() {
            got.push(ask(s.command(Command::Adjust, &answers[..asked])).text);
        }
        s.command(Command::Adjust, &answers);
    }
    assert!(asks.eq(&got), "{got:?}");
}

/// A troll's corpse does not merge with another, so a part of the stack is not
/// offered the letter it came from.
// C: invent.c doorganize_core, mergable:4443
#[test]
fn a_part_of_the_trolls_corpses_is_not_offered_their_letter() {
    for (species, letters) in [("TROLL", "c-zA-Z"), ("NEWT", "ac-zA-Z")] {
        let mut w = hero();
        for (kind, letter) in [(K::CORPSE, 'a'), (K::ARROW, 'b')] {
            let id = carry(&mut w, 2, kind);
            w.arena.items[id].obj.invlet = letter;
            if kind == K::CORPSE {
                let species = CorpseSpecies::Vanilla(species.into());
                w.arena.items[id].corpse_species = Some(species);
            }
        }
        let got = ask(session(w).command(Command::Adjust, &[Answer::ItemCount('a', 1)]));
        let want = format!("Split 1 to what [{letters}] (? see used letters)?");
        assert_eq!(got.text, want, "{species}");
    }
}

/// The prompt, or the last lines, as the trace shows them one by one.
fn lines_of(reply: Reply) -> Vec<Shown> {
    match reply {
        // the line before the question stands in front of it, as on C's screen
        Reply::Ask(p) => match p.text.split_once("  ") {
            Some((line, text)) if !matches!(p.kind, PromptKind::Menu { .. }) => {
                vec![Shown::Msg(line.into()), Shown::Ask(text.into())]
            }
            _ => vec![of_prompt(&p)],
        },
        reply => said(reply).into_iter().map(Shown::Msg).collect(),
    }
}

#[test]
fn adjust_asks_five_times() {
    let w = packed();
    let want = shown("#", 0);
    let mut s = session(w.clone());
    let mut answers = Vec::new();
    let mut got = lines_of(s.command(Command::Adjust, &[]));
    answers.push(Answer::ItemCount('a', 1));
    for key in ['1', '-', '@', '!', '5'] {
        got.extend(lines_of(s.command(Command::Adjust, &answers)));
        answers.push(Answer::YesNo(key));
    }
    let gave_up = ActionAst::Adjust {
        from: 'a',
        to: '\x1b',
        count: Some(1),
    };
    let mut twin = s.world().clone();
    let events = twin.step_player_action(gave_up);
    let last = s.command(Command::Adjust, &answers);
    assert!(matches!(&last, Reply::Done { events: e, .. } if *e == events));
    got.extend(lines_of(last));
    assert_eq!(got, want);
    // the pack is whole again, and the split took an object's number as in C
    assert_eq!(s.world().invent().len(), w.invent().len());
    assert_ne!(s.world().rng, w.rng);
}

#[test]
fn adjust_lists_the_used_letters() {
    let mut s = session(packed());
    let mut answers = Vec::new();
    let mut got = lines_of(s.command(Command::Adjust, &answers));
    let next = [
        Answer::Item('b'),
        Answer::YesNo('?'),
        Answer::Menu(vec![]), // closed without a pick: asked again
        Answer::YesNo('1'),
        Answer::YesNo('?'),
    ];
    let mut list = None;
    for answer in next {
        answers.push(answer);
        let reply = s.command(Command::Adjust, &answers);
        if let Reply::Ask(p) = &reply {
            list = Some(p.clone());
        }
        got.extend(lines_of(reply));
    }
    answers.push(pick(&list.unwrap(), "c"));
    got.extend(lines_of(s.command(Command::Adjust, &answers)));
    assert_eq!(got, shown("#", 1));

    // an escape in the list ends the command; a list takes a try
    let mut s = session(packed());
    let escape = [Answer::Item('b'), Answer::YesNo('*'), Answer::Cancel];
    let never = [Messages::never_mind(Locale::En)];
    assert_eq!(said(s.command(Command::Adjust, &escape)), never);
    let mut answers = vec![Answer::Item('b')];
    for _ in 0..4 {
        answers.extend([Answer::YesNo('?'), Answer::Menu(vec![])]);
    }
    answers.push(Answer::YesNo('1'));
    assert_eq!(said(s.command(Command::Adjust, &answers)), never);
    // a split leaves its own stack out of the list
    let answers = [Answer::ItemCount('b', 2), Answer::YesNo('?')];
    let p = ask(s.command(Command::Adjust, &answers));
    assert!(!texts(&p).contains(&"7 arrows"), "{p:?}");
}

/// A count on a stack that stays whole: the question is that of the stack, the
/// list of the letters in use has it, and no draw is made. A weld is known
/// before the question.
// C: invent.c getobj (split_otmp), splittable, doorganize_core
#[test]
fn a_count_on_a_stack_that_stays_whole_adjusts_all_of_it() {
    for (kind, count, welded, line) in [
        (K::LOADSTONE, 2, false, "Moving: z - 2 gray stones."),
        (
            K::DAGGER,
            3,
            true,
            "Moving: z - 3 cursed daggers (wielded).",
        ),
    ] {
        let mut w = hero();
        let stack = carry(&mut w, count, kind);
        let arrows = carry(&mut w, 2, K::ARROW);
        w.arena.items[stack].buc = Buc::Cursed;
        w.arena.items[stack].obj.invlet = 'a';
        w.arena.items[arrows].obj.invlet = 'b';
        if welded {
            w.set_uwep(Some(stack));
        }
        let mut s = session(w);
        let before = clock(s.world());
        let one = Answer::ItemCount('a', 1);
        let p = ask(s.command(Command::Adjust, &[one.clone()]));
        let question = "Adjust letter to what [ac-zA-Z] (? see used letters)?";
        assert_eq!(p.text, question);
        assert_eq!(s.world().arena.items[stack].obj.bknown, welded);
        let list = [one.clone(), Answer::YesNo('?')];
        let p = ask(s.command(Command::Adjust, &list));
        let letters: Vec<&str> = keys(&p).into_iter().filter(|k| !k.is_empty()).collect();
        assert_eq!(letters.len(), 2, "both stacks: {p:?}");
        let moved = said(s.command(Command::Adjust, &[one, Answer::YesNo('z')]));
        assert_eq!(moved, [line]);
        assert_eq!(clock(s.world()), before, "no split, no draw");
    }
}

/// C sorts the pack by letter before it collects the letters and the
/// candidates: `$`, `a` to `z`, `A` to `Z`, and `#` last.
// C: invent.c getobj, invletter_value
#[test]
fn the_letters_of_a_prompt_come_in_c_s_order() {
    let mut w = hero();
    w.player_gold = 5;
    for letter in ('a'..='z').chain('A'..='Z').chain(['#']) {
        let id = carry(&mut w, 1, K::DAGGER);
        w.arena.items[id].obj.invlet = letter;
    }
    let mut s = session(w);
    let name = pick(&ask(s.command(Command::Call, &[])), "i");
    for (cmd, before, text) in [
        (Command::Drop, vec![], "drop? [$a-zA-Z# or ?*]"),
        (Command::Adjust, vec![], "adjust? [a-zA-Z# or ?*]"),
        (Command::Call, vec![name], "name? [a-zA-Z# or ?*]"),
    ] {
        let p = ask(s.command(cmd, &before));
        assert_eq!(p.text, format!("What do you want to {text}"));
        let PromptKind::Item {
            candidates, all, ..
        } = p.kind
        else {
            panic!("no item prompt")
        };
        let order: String = all.iter().map(|c| c.letter).collect();
        let letters = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ#";
        assert_eq!(order, format!("${letters}"));
        let order: String = candidates.iter().map(|c| c.letter).collect();
        assert_eq!(order.trim_start_matches('$'), letters);
        // the order is of the list; the index is the item's
        let pack = s.inventory();
        for c in all.iter().filter_map(|c| Some((c.letter, c.index?))) {
            assert_eq!(pack[c.1].letter, c.0);
        }
    }
}

#[test]
fn adjust_leaves_gold_alone_until_it_is_misplaced() {
    let never_asks = |w: &SimulationWorld, line: &str| {
        assert_eq!(
            said(session(w.clone()).command(Command::Adjust, &[])),
            [line]
        );
    };
    let mut w = hero();
    never_asks(&w, "You aren't carrying anything to adjust.");
    w.player_gold = 9;
    never_asks(&w, "You aren't carrying anything adjustable.");
    let dagger = carry(&mut w, 1, K::DAGGER);
    w.arena.items[dagger].obj.invlet = 'a';
    let mut s = session(w.clone());
    let p = ask(s.command(Command::Adjust, &[]));
    assert_eq!(p.text, "What do you want to adjust? [a or ?*]");
    let refused = said(s.command(Command::Adjust, &[Answer::Item('$')]));
    assert_eq!(refused, ["You cannot adjust gold."]);
    // gold in another slot goes to its own without a second question
    w.player_gold = 0;
    let gold = carry(&mut w, 9, K::GOLD_PIECE);
    w.arena.items[gold].obj.invlet = 'b';
    let mut s = session(w);
    let p = ask(s.command(Command::Adjust, &[]));
    assert_eq!(p.text, "What do you want to adjust? [ab or ?*]");
    let home = ActionAst::Adjust {
        from: 'b',
        to: '$',
        count: None,
    };
    assert_reaches(&mut s, Command::Adjust, &[Answer::Item('b')], home);
}

#[test]
fn a_welded_weapon_is_offered_until_its_curse_is_known() {
    let mut w = hero();
    let sword = carry(&mut w, 2, K::DAGGER);
    let item = &mut w.arena.items[sword];
    (item.obj.invlet, item.buc) = ('a', Buc::Cursed);
    w.set_uwep(Some(sword));
    assert!(w.welded(Some(sword)));
    let throw = |w: &SimulationWorld| ask(session(w.clone()).command(Command::Throw, &[])).text;
    assert_eq!(throw(&w), "What do you want to throw? [a or ?*]");
    w.arena.items[sword].obj.bknown = true;
    assert_eq!(throw(&w), "What do you want to throw? [*]");
}

#[test]
fn apply_suggests_what_the_hero_knows_to_be_of_use() {
    let mut w = hero();
    let kinds = [K::POT_OIL, K::POT_BOOZE, K::TOUCHSTONE, K::FLINT];
    for (kind, letter) in kinds.into_iter().zip('a'..) {
        let id = carry(&mut w, 1, kind);
        w.arena.items[id].obj.invlet = letter;
    }
    let apply = |w: &SimulationWorld| ask(session(w.clone()).command(Command::Apply, &[])).text;
    // the two gray stones look alike, the potions are not suggested
    assert_eq!(apply(&w), "What do you want to use or apply? [cd or ?*]");
    w.set_oc_name_known(K::POT_OIL, true);
    assert_eq!(apply(&w), "What do you want to use or apply? [acd or ?*]");
    w.set_oc_name_known(K::TOUCHSTONE, true);
    assert_eq!(apply(&w), "What do you want to use or apply? [ac or ?*]");
}
