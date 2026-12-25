//! A2: the weapon commands at the command API, against C: `w` and `Q` with
//! their stack questions, `t` with getobj's count, `f` with its quiver
//! question and fire-assist, `,` with the engine's lift question, `#enhance`'s menu
//! and the dumplog's skills, and the thrown hits and misses paired with C's
//! lines.
//!
//! C reference: `wield.c dowield` (wield.c:353-445), `doquiver_core`
//! (wield.c:511-679), `ready_ok`; `invent.c getobj` (invent.c:1936-2067);
//! `dothrow.c dothrow`, `throw_ok`, `dofire` (dothrow.c:467-585),
//! `ok_to_throw`; `pickup.c lift_object` (pickup.c:1774); `weapon.c
//! enhance_weapon_skill`, `add_skills_to_menu`, `show_skills`; `windows.c
//! dump_add_menu`; `u_init.c Valkyrie[]`, `Skill_V[]`.

use nethacked_agent::messages::{messages_for, step_messages};
use nethacked_agent::{AgentSession, Answer, Command, MenuItem, Prompt, PromptKind, Reply};
use nethacked_arena::{ItemId, ItemLocation};
use nethacked_core::Reply as EngineReply;
use nethacked_data::{ItemKindId as I, RoleId};
use nethacked_i18n::{
    objnam::{ObjView, Whose},
    Messages,
};
use nethacked_sim::question::QuestionKind;
use nethacked_sim::{
    ActionAst, CharacterConfig, Coord, Direction, EndHow, GameEvent, Gender, Killer, RaceId,
    SimulationWorld, Tile,
};
use nethacked_types::{Alignment, Buc, Locale, Skill, SkillLevel};

const EAST: Direction = Direction::East;

/// C's Valkyrie (`u_init.c Valkyrie[]`): a +1 spear wielded (a), a dagger
/// as the alternate weapon (b), a +3 small shield (c), a food ration (d);
/// then `n` daggers in one stack (e) when `n > 0`.
fn valkyrie(n: u32) -> SimulationWorld {
    let config = CharacterConfig {
        name: "Hero".into(),
        role: RoleId::Valkyrie,
        race: RaceId::Human,
        gender: Gender::Female,
        alignment: Alignment::Neutral,
        pettype: Default::default(),
    };
    let mut w = SimulationWorld::new_with_character(8, config);
    w.set_locale(Locale::En);
    if n > 0 {
        stack(&mut w, I::DAGGER, n);
    }
    w
}

/// `n` of `kind`, carried as one stack.
fn stack(w: &mut SimulationWorld, kind: I, n: u32) -> ItemId {
    let loc = ItemLocation::CarriedBy(w.player_id);
    let mut item = w
        .ruleset
        .create_item_record_by_id(kind, loc, Buc::Uncursed)
        .unwrap();
    item.quantity = n;
    w.arena.spawn_item(item)
}

fn id(w: &SimulationWorld, index: usize) -> ItemId {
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

fn yn(p: &Prompt, id: &str, text: &str) {
    assert_eq!(p.id, id);
    assert_eq!(p.text, text);
    let ynq = PromptKind::YesNo {
        choices: "ynq".into(),
    };
    assert_eq!(p.kind, ynq);
}

/// `count` typed first, then `cmd` with `answers`, steps like `actions` in
/// turn on a twin world: the same events and state.
fn assert_steps(
    w: SimulationWorld,
    count: u8,
    cmd: Command,
    answers: &[Answer],
    actions: &[ActionAst],
) {
    let mut s = session(w);
    let mut twin = s.world().clone();
    let expected: Vec<GameEvent> = actions
        .iter()
        .flat_map(|a| twin.step_player_action(a.clone()))
        .collect();
    if count > 0 {
        s.command(Command::Count(count), &[]);
    }
    match s.command(cmd, answers) {
        Reply::Done { events, .. } => assert_eq!(events, expected, "{actions:?}"),
        other => panic!("expected Done for {actions:?}, got {other:?}"),
    }
    let json = |w: &SimulationWorld| serde_json::to_value(w).unwrap();
    assert_eq!(json(s.world()), json(&twin), "{actions:?}");
}

#[test]
fn throw_limits_by_the_count_prefix_never_by_getobjs_count() {
    let w = valkyrie(5);
    let mut s = session(w.clone());
    let p = ask(s.command(Command::Throw, &[]));
    assert_eq!(p.id, "getobj:throw");
    assert!(
        p.text.starts_with("What do you want to throw? ["),
        "{}",
        p.text
    );
    let p = ask(s.command(Command::Throw, &[Answer::Item('e')]));
    assert_eq!(
        (p.id.as_str(), p.text.as_str()),
        ("getdir:throw", "In what direction?")
    );
    // C dothrow: `3t` limits the volley to 3 (ok_to_throw's shotlimit).
    let throw = |shotlimit| ActionAst::Throw {
        item: 4,
        count: None,
        shotlimit,
        dir: Some(EAST),
    };
    let answers = [Answer::Item('e'), Answer::Direction(EAST)];
    assert_steps(w.clone(), 3, Command::Throw, &answers, &[throw(Some(3))]);
    // invent.c:2028-2047: a count above one is refused and asked again.
    let mut s = session(w.clone());
    let p = ask(s.command(Command::Throw, &[Answer::ItemCount('e', 2)]));
    assert!(
        p.text
            .starts_with("You can only throw one at a time.  What do you want to throw?"),
        "{}",
        p.text
    );
    let p = ask(s.command(Command::Throw, &[Answer::ItemCount('e', 9)]));
    let only = "You only have 5 and can only throw one at a time.  What do you want to throw?";
    assert!(p.text.starts_with(only), "{}", p.text);
    // A count of one only splits one off (invent.c:2075-2084); shotlimit
    // comes from the count prefix alone (dothrow.c:299), so it is never
    // `Some(1)`.
    let part = ActionAst::Throw {
        item: 4,
        count: Some(1),
        shotlimit: None,
        dir: Some(EAST),
    };
    let answers = [Answer::ItemCount('e', 1), Answer::Direction(EAST)];
    assert_steps(w.clone(), 0, Command::Throw, &answers, &[part]);
}

#[test]
fn a_counted_throw_splits_the_part_off_and_a_cancel_puts_it_back() {
    // An Expert Valkyrie's volley of the whole stack may be 3 (dothrow.c
    // :177-184); `2t` with a count of one throws the one split off, so C
    // says "You %s %d %s." (dothrow.c:245) with 1 whatever the roll.
    let mut w = valkyrie(5);
    w.hero
        .skills
        .skills
        .insert(Skill::Dagger, SkillLevel::Expert);
    let daggers = id(&w, 4);
    let mut s = session(w.clone());
    s.command(Command::Count(2), &[]);
    let answers = [Answer::ItemCount('e', 1), Answer::Direction(EAST)];
    let Reply::Done { messages, .. } = s.command(Command::Throw, &answers) else {
        panic!("expected the throw of the part");
    };
    assert_eq!(
        messages.first().map(String::as_str),
        Some("You throw 1 dagger.")
    );
    assert_eq!(s.world().arena.items[daggers].quantity, 4);
    assert_eq!(
        s.world().arena.items_carried_by(s.world().player_id).len(),
        5
    );
    // The direction cancelled: throw_obj's unsplit_stack (dothrow.c:278-292)
    // puts the part back into its stack; nothing is said, no time passes.
    let cancel = [Answer::ItemCount('e', 1), Answer::Cancel];
    let back = ActionAst::Throw {
        item: 4,
        count: Some(1),
        shotlimit: None,
        dir: None,
    };
    assert_steps(w.clone(), 0, Command::Throw, &cancel, &[back]);
    let mut s = session(w.clone());
    assert!(told(s.command(Command::Throw, &cancel)).is_empty());
    assert_eq!(
        s.world().arena.items_carried_by(s.world().player_id),
        w.arena.items_carried_by(w.player_id)
    );
    assert_eq!(s.world().arena.items[daggers].quantity, 5);
}

#[test]
fn item_counts_follow_getobj() {
    let w = valkyrie(5);
    let mut s = session(w.clone());
    // invent.c:1941: a command without GETOBJ_ALLOWCNT.
    let p = ask(s.command(Command::Eat, &[Answer::ItemCount('d', 1)]));
    assert!(
        p.text
            .starts_with("No count allowed with this command.  What do you want to eat?"),
        "{}",
        p.text
    );
    // invent.c:2064, with C's two spaces.
    let p = ask(s.command(Command::Wield, &[Answer::ItemCount('e', 9)]));
    let many = "You don't have that many!  You have only 5.  What do you want to wield?";
    assert!(p.text.starts_with(many), "{}", p.text);
    // A part of the stack is wielded; the whole stack is no count.
    let count = |count| ActionAst::WieldCount { item: 4, count };
    assert_steps(
        w.clone(),
        0,
        Command::Wield,
        &[Answer::ItemCount('e', 2)],
        &[count(2)],
    );
    let whole = [Answer::ItemCount('e', 5)];
    assert_steps(w.clone(), 0, Command::Wield, &whole, &[ActionAst::Wield(4)]);
    let part = [Answer::ItemCount('e', 3)];
    let quiver = ActionAst::QuiverCount {
        item: id(&w, 4),
        count: 3,
    };
    assert_steps(w, 0, Command::Quiver, &part, &[quiver]);
}

#[test]
fn wield_asks_before_the_quivered_stack() {
    let mut w = valkyrie(5);
    w.set_uquiver(Some(id(&w, 4)));
    let mut s = session(w.clone());
    let e = Answer::Item('e');
    let (y, n, q) = (Answer::YesNo('y'), Answer::YesNo('n'), Answer::YesNo('q'));
    let p = ask(s.command(Command::Wield, &[e.clone()]));
    yn(
        &p,
        "yn_function:wield",
        "You have 5 daggers readied.  Wield one?",
    );
    let p = ask(s.command(Command::Wield, &[e.clone(), n.clone()]));
    yn(&p, "yn_function:wield", "Wield all of them instead?");
    let stays = told(s.command(Command::Wield, &[e.clone(), n.clone(), n.clone()]));
    assert_eq!(stays, ["Your daggers remain readied."]);
    assert!(told(s.command(Command::Wield, &[e.clone(), q])).is_empty());
    let one = ActionAst::WieldCount { item: 4, count: 1 };
    assert_steps(
        w.clone(),
        0,
        Command::Wield,
        &[e.clone(), y.clone()],
        &[one],
    );
    let all = [e, n, y];
    assert_steps(w, 0, Command::Wield, &all, &[ActionAst::Wield(4)]);

    // One quivered dagger: "that" and "it".
    let mut w = valkyrie(1);
    w.set_uquiver(Some(id(&w, 4)));
    let mut s = session(w);
    let p = ask(s.command(Command::Wield, &[Answer::Item('e')]));
    yn(
        &p,
        "yn_function:wield",
        "You have that readied.  Wield it instead?",
    );
    let stays = told(s.command(Command::Wield, &[Answer::Item('e'), Answer::Cancel]));
    assert_eq!(stays, ["Your dagger remains readied."]);
}

#[test]
fn quiver_asks_before_the_wielded_and_alternate_weapons() {
    let mut w = valkyrie(5);
    w.set_uwep(Some(id(&w, 4)));
    let mut s = session(w.clone());
    let e = Answer::Item('e');
    let (y, n) = (Answer::YesNo('y'), Answer::YesNo('n'));
    let p = ask(s.command(Command::Quiver, &[e.clone()]));
    yn(
        &p,
        "yn_function:quiver",
        "You are wielding 5 daggers.  Ready 4 of them?",
    );
    let p = ask(s.command(Command::Quiver, &[e.clone(), n.clone()]));
    yn(&p, "yn_function:quiver", "Ready all of them instead?");
    let stays = told(s.command(Command::Quiver, &[e.clone(), n.clone(), n.clone()]));
    assert_eq!(stays, ["Your daggers remain wielded."]);
    // C splits quan - 1 off the wielded stack into the quiver.
    let four = ActionAst::QuiverCount {
        item: id(&w, 4),
        count: 4,
    };
    assert_steps(
        w.clone(),
        0,
        Command::Quiver,
        &[e.clone(), y.clone()],
        &[four],
    );
    let all = ActionAst::Quiver(id(&w, 4));
    assert_steps(w, 0, Command::Quiver, &[e, n.clone(), y.clone()], &[all]);

    // The Valkyrie's alternate dagger (b).
    let w = valkyrie(0);
    let mut s = session(w.clone());
    let b = Answer::Item('b');
    let p = ask(s.command(Command::Quiver, &[b.clone()]));
    yn(
        &p,
        "yn_function:quiver",
        "That is your alternate weapon.  Ready it instead?",
    );
    let stays = told(s.command(Command::Quiver, &[b.clone(), n]));
    assert_eq!(stays, ["Your dagger remains as secondary weapon."]);
    let ready = ActionAst::Quiver(id(&w, 1));
    assert_steps(w, 0, Command::Quiver, &[b, y], &[ready]);
}

#[test]
fn fire_with_nothing_quivered_asks_what_to_fire() {
    let w = valkyrie(5);
    let mut s = session(w.clone());
    let p = ask(s.command(Command::Fire, &[]));
    assert_eq!(p.id, "getobj:fire");
    let head = "You have no ammunition readied.  What do you want to fire? [";
    assert!(p.text.starts_with(head), "{}", p.text);
    let p = ask(s.command(Command::Fire, &[Answer::Item('e')]));
    assert_eq!(p.id, "getdir:fire");
    // C doquiver_core("fire") readies the daggers, then throw_obj: one `f`.
    let answers = [Answer::Item('e'), Answer::Direction(EAST)];
    let steps = [refill(id(&w, 4), Some(EAST))];
    assert_steps(w.clone(), 0, Command::Fire, &answers, &steps);
    // `-` readies nothing and asks no direction (doquiver_core's ECMD_OK).
    match s.command(Command::Fire, &[Answer::Item('-')]) {
        Reply::Refused { message } => {
            assert_eq!(message, "You already have no ammunition readied!")
        }
        other => panic!("expected Refused, got {other:?}"),
    }
}

/// `f`'s refill of the whole carried stack `item`, then the throw toward
/// `dir` (`None`: cancelled).
fn refill(item: ItemId, dir: Option<Direction>) -> ActionAst {
    ActionAst::FireRefill {
        item,
        count: 0,
        shotlimit: None,
        dir,
    }
}

#[test]
fn fire_refills_the_quiver_as_dofire_does() {
    // C dofire -> doquiver_core("fire") prints the pick with the prefix
    // "You ready:" before readying it, so without "(at the ready)"
    // (wield.c:656-662), before throw_obj asks the direction.
    let w = valkyrie(5);
    let p = ask(session(w.clone()).command(Command::Fire, &[Answer::Item('e')]));
    assert_eq!(p.text, "You ready: e - 5 +0 daggers.  In what direction?");

    // Readying the wielded daggers unwields them, "You are now %s."
    // (wield.c:672) with empty_handed()'s "bare handed" (wield.c:163),
    // which takes time; the throw is the same
    // `f`, which returns ECMD_TIME once (dothrow.c:582-585): one move.
    let mut w = valkyrie(5);
    w.set_uwep(Some(id(&w, 4)));
    let mut s = session(w.clone());
    let turn = s.world().scheduler.turn;
    let (e, n, y) = (Answer::Item('e'), Answer::YesNo('n'), Answer::YesNo('y'));
    let p = ask(s.command(Command::Fire, &[e.clone(), n.clone(), y.clone()]));
    let said = "You ready: e - 5 +0 daggers.  You are now bare handed.  ";
    assert_eq!(p.text, format!("{said}In what direction?"));
    let answers = [e, n, y, Answer::Direction(EAST)];
    let Reply::Done { messages, .. } = s.command(Command::Fire, &answers) else {
        panic!("expected the refill and the throw");
    };
    assert_eq!(
        messages[..2],
        ["You ready: e - 5 +0 daggers.", "You are now bare handed."]
    );
    assert_eq!(s.world().uwep(), None);
    assert_eq!(s.world().scheduler.turn, turn + 1, "one move");
}

#[test]
fn fire_assist_wields_the_launcher_and_a_count_limits_the_volley() {
    let mut w = valkyrie(0);
    stack(&mut w, I::BOW, 1);
    let arrows = stack(&mut w, I::ARROW, 10);
    w.set_uquiver(Some(arrows));
    // C dofire: x (something is wielded), w the bow, then f.
    let plan = w.fireassist(EAST).expect("a carried launcher");
    assert_eq!(
        plan,
        [ActionAst::Swap, ActionAst::Wield(4), ActionAst::Fire(EAST)]
    );
    let me = [Answer::Direction(EAST)];
    assert_steps(w.clone(), 0, Command::Fire, &me, &plan);
    let mut s = session(w.clone());
    s.command(Command::Fire, &me);
    assert_eq!(s.world().uwep(), Some(id(&w, 4)), "the bow is wielded");

    // `2f` with the daggers quivered: at most 2 (ok_to_throw's shotlimit).
    let mut w = valkyrie(5);
    w.set_uquiver(Some(id(&w, 4)));
    let throw = ActionAst::Throw {
        item: 4,
        count: None,
        shotlimit: Some(2),
        dir: Some(EAST),
    };
    assert_steps(w, 2, Command::Fire, &me, &[throw]);
}

// C: dothrow.c dofire
#[test]
fn fire_applies_a_wielded_whip_or_polearm() {
    for kind in [I::BULLWHIP, I::HALBERD] {
        let mut w = valkyrie(0);
        let held = stack(&mut w, kind, 1);
        w.setworn(Some(held), nethacked_data::WornMask::W_WEP);
        let step = ActionAst::Fire(Direction::None);
        assert_steps(w, 0, Command::Fire, &[], &[step]);
    }
}

/// A Barbarian orc with an orcish bow and 20 quivered orcish arrows: her
/// race's bonus (dothrow.c:204-207) makes a volley of `rnd(2)`.
fn orc_archer(seed: u64) -> (SimulationWorld, ItemId) {
    let config = CharacterConfig {
        name: "Hero".into(),
        role: RoleId::Barbarian,
        race: RaceId::Orc,
        gender: Gender::Male,
        alignment: Alignment::Chaotic,
        pettype: Default::default(),
    };
    let mut w = SimulationWorld::new_with_character(seed, config);
    w.set_locale(Locale::En);
    stack(&mut w, I::ORCISH_BOW, 1);
    let arrows = stack(&mut w, I::ORCISH_ARROW, 20);
    w.set_uquiver(Some(arrows));
    (w, arrows)
}

#[test]
fn a_count_prefix_limits_the_volley_after_fire_assist() {
    // C dofire queues itself again after fire-assist's x and w
    // (dothrow.c:569-577); rhack runs it without parse (cmd.c:3642), so its
    // ok_to_throw reads the same command_count (dothrow.c:299), which caps
    // the volley and says so (dothrow.c:236-247).
    for seed in 1..=11 {
        let (w, arrows) = orc_archer(seed);
        assert!(w.fireassist(EAST).is_some(), "seed {seed}: bow wielded");
        let mut s = session(w);
        s.command(Command::Count(1), &[]);
        let Reply::Done { messages, .. } = s.command(Command::Fire, &[Answer::Direction(EAST)])
        else {
            panic!("seed {seed}: expected Done");
        };
        let one = messages.iter().any(|m| m == "You shoot 1 orcish arrow.");
        assert!(one, "seed {seed}: {messages:?}");
        assert_eq!(s.world().arena.items[arrows].quantity, 19, "seed {seed}");
    }
}

/// The lines `actions` print in turn on a copy of `w`, as C prints them
/// before a prompt.
fn said_by(w: &SimulationWorld, actions: &[ActionAst]) -> String {
    let mut twin = w.clone();
    let lines = actions.iter().flat_map(|a| {
        let events = twin.step_player_action(a.clone());
        step_messages(&events, twin.player_id, Locale::En)
    });
    lines.map(|l| format!("{l}  ")).collect()
}

#[test]
fn fire_readies_and_assists_before_it_asks_the_direction() {
    // C dofire: doquiver_core("fire") readies the pick at once
    // (dothrow.c:550); throw_obj's getdir cancel cancels the throw only
    // (dothrow.c:98-101), so the quiver stays filled.
    let w = valkyrie(5);
    let dagger = id(&w, 4);
    let ready = [refill(dagger, None)];
    let mut s = session(w.clone());
    let p = ask(s.command(Command::Fire, &[Answer::Item('e')]));
    assert_eq!(p.id, "getdir:fire");
    assert_eq!(p.text, format!("{}In what direction?", said_by(&w, &ready)));
    assert_eq!(s.world().uquiver(), None, "an Ask changes nothing");
    let cancel = [Answer::Item('e'), Answer::Cancel];
    assert_steps(w.clone(), 0, Command::Fire, &cancel, &ready);
    let mut s = session(w);
    s.command(Command::Fire, &cancel);
    assert_eq!(s.world().uquiver(), Some(dagger));
    let p = ask(s.command(Command::Fire, &[]));
    assert_eq!(p.id, "getdir:fire", "the next f fires the readied daggers");

    // Fire-assist's x and w run first too (dothrow.c:572-577), and C prints
    // their lines before the queued f asks; a cancel keeps them.
    let mut w = valkyrie(0);
    stack(&mut w, I::BOW, 1);
    let arrows = stack(&mut w, I::ARROW, 10);
    w.set_uquiver(Some(arrows));
    let assist = [ActionAst::Swap, ActionAst::Wield(4)];
    let p = ask(session(w.clone()).command(Command::Fire, &[]));
    assert_eq!(
        p.text,
        format!("{}In what direction?", said_by(&w, &assist))
    );
    assert_steps(w.clone(), 0, Command::Fire, &[Answer::Cancel], &assist);

    // A welded spear stops the swap; rhack clears the queue (wield.c:472-474
    // returns ECMD_FAIL), so no direction is asked.
    let spear = id(&w, 0);
    w.arena.items[spear].buc = Buc::Cursed;
    assert!(w.welded(Some(spear)));
    assert_steps(w, 0, Command::Fire, &[], &[ActionAst::Swap]);
}

/// A Valkyrie with Str 10 and Con 10 (C `weight_cap` 550) carrying 700,
/// and a rock of 450 at her feet: the lift strains her.
fn straining_lift() -> SimulationWorld {
    let mut w = valkyrie(0);
    let here = w.hero_coord();
    w.level.set_tile(here, Tile::Room);
    w.progress.attr_base[0] = 10; // C A_STR
    w.progress.attr_base[4] = 10; // C A_CON
    w.progress.attr_max = w.progress.attr_base;
    let rock = |w: &mut SimulationWorld, weight, at| {
        let mut item = w
            .ruleset
            .create_item_record_by_id(I::ROCK, at, Buc::Uncursed)
            .unwrap();
        item.weight = weight;
        item.obj.bknown = false;
        w.arena.spawn_item(item);
    };
    let carried = 700 - w.hero_carried_weight();
    let pack = ItemLocation::CarriedBy(w.player_id);
    rock(&mut w, carried, pack);
    rock(&mut w, 450, ItemLocation::Floor(here));
    w
}

#[test]
fn pickup_asks_before_a_straining_lift() {
    // the engine asks: `,` leads to its question, and the answer ends it
    let w = straining_lift();
    let want = "You have much trouble lifting a rock.  Continue?";
    for (reply, left) in [(EngineReply::No, 1), (EngineReply::Yes, 0)] {
        let mut s = session(w.clone());
        let turn = w.scheduler.turn;
        s.command(Command::Pickup, &[]);
        let question = s.world().pending_question().unwrap();
        assert_eq!(question.text, want);
        assert_eq!(question.kind, QuestionKind::YesNoQuit);
        assert_eq!(s.world().scheduler.turn, turn);
        s.step(ActionAst::Answer(reply)).unwrap();
        assert!(s.world().pending_question().is_none());
        let floor = s.world().arena.items_at_floor(w.hero_coord());
        assert_eq!(floor.len(), left);
        assert!(s.world().scheduler.turn > turn);
    }
    // No question: `,` picks up at once.
    let mut w = valkyrie(0);
    let here: Coord = w.hero_coord();
    let loc = ItemLocation::Floor(here);
    let rock = w
        .ruleset
        .create_item_record_by_id(I::ROCK, loc, Buc::Uncursed);
    w.arena.spawn_item(rock.unwrap());
    assert_steps(w, 0, Command::Pickup, &[], &[ActionAst::PickUp]);
}

/// A Valkyrie whose dagger practice is `practice` with `slots` skill slots.
fn practised(practice: u16, slots: u8) -> SimulationWorld {
    let mut w = valkyrie(0);
    w.hero.skills.advance.insert(Skill::Dagger, practice);
    w.hero.skills.available_slots = slots;
    w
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

#[test]
fn enhance_menu_picks_a_skill_to_advance() {
    // practice_needed_to_advance(P_BASIC) is 2 * 2 * 20 = 80; Basic to
    // Skilled takes slots_required = P_SKILL = 2 slots.
    let w = practised(80, 2);
    assert_eq!(w.hero.skills.level(Skill::Dagger), SkillLevel::Basic);
    let mut s = session(w.clone());
    let p = ask(s.command(Command::Enhance, &[]));
    assert_eq!(
        (p.id.as_str(), p.text.as_str()),
        ("select_menu:enhance", "Pick a skill to advance:")
    );
    let rows = menu(&p);
    let row = |text: &str, key: &str| (text.to_string(), key.to_string());
    assert_eq!(rows[0], row("Fighting Skills", ""));
    assert_eq!(rows[1], row("      bare handed combat [Unskilled]", ""));
    let dagger = rows
        .iter()
        .position(|r| r.1 == "a")
        .expect("a lettered row");
    assert_eq!(rows[dagger], row("  dagger             [Basic]", "a"));
    assert_eq!(rows[dagger - 1], row("Weapon Skills", ""));
    assert_eq!(rows.iter().filter(|r| !r.1.is_empty()).count(), 1);
    // A pick is the engine's Enhance (skill_advance and its lines).
    let pick = [Answer::Menu(vec![dagger])];
    assert_steps(
        w,
        0,
        Command::Enhance,
        &pick,
        &[ActionAst::Enhance(Skill::Dagger)],
    );
    assert!(told(s.command(Command::Enhance, &[Answer::Cancel])).is_empty());
}

/// C `add_skills_to_menu`: only the three range names are headings
/// (`add_menu_heading`); skill rows are plain `add_menu` lines (GR1-22).
#[test]
fn enhance_marks_only_the_range_names_as_headings() {
    let mut s = session(practised(80, 2));
    let p = ask(s.command(Command::Enhance, &[]));
    let PromptKind::Menu { items, .. } = p.kind else {
        panic!("expected a menu");
    };
    let headings: Vec<&str> = items
        .iter()
        .filter(|i| i.heading)
        .map(|i| i.text.as_str())
        .collect();
    assert_eq!(
        headings,
        ["Fighting Skills", "Weapon Skills", "Spellcasting Skills"]
    );
}

#[test]
fn enhance_without_a_slot_shows_the_legend() {
    let w = practised(80, 0);
    let mut s = session(w);
    let p = ask(s.command(Command::Enhance, &[]));
    assert_eq!(p.text, "Current skills:");
    let PromptKind::Page { lines } = p.kind else {
        panic!("expected a page");
    };
    let legend = "(Skill flagged by \"*\" may be enhanced when you're more experienced.)";
    assert_eq!(lines[..3], [legend, "", "Fighting Skills"]);
    assert!(lines.contains(&"   *  dagger             [Basic]".to_string()));
    assert!(lines.contains(&"      spear              [Basic]".to_string()));
    assert!(told(s.command(Command::Enhance, &[Answer::Menu(vec![])])).is_empty());

    // Nothing could advance: no letter's room, no legend.
    let mut s = session(valkyrie(0));
    let p = ask(s.command(Command::Enhance, &[]));
    let PromptKind::Page { lines } = p.kind else {
        panic!("expected a page");
    };
    assert_eq!(lines[0], "Fighting Skills");
    assert!(lines.contains(&"  dagger             [Basic]".to_string()));
}

/// C `end.c dump_everything` -> `show_skills` (end.c:602): "Skills:", each
/// range's heading and its unrestricted skills, as the dump window writes a
/// menu line (" %s"), then a blank line.
#[test]
fn dumplog_lists_the_valkyries_skills() {
    let mut w = practised(80, 2);
    w.end_game(EndHow::Died, Killer::an("jackal"));
    let mut s = session(w);
    let mut answers = Vec::new();
    let summary = loop {
        match s.command(Command::Disclose, &answers) {
            Reply::Ask(p) if matches!(p.kind, PromptKind::YesNo { .. }) => {
                answers.push(Answer::YesNo('n'))
            }
            Reply::Ask(_) => answers.push(Answer::Cancel),
            Reply::Ended(summary) => break summary,
            other => panic!("unexpected reply {other:?}"),
        }
        assert!(answers.len() < 30, "the disclosure never ended");
    };
    let start = summary.dumplog.find("Skills:\n").expect("a skills section");
    let section: Vec<&str> = summary.dumplog[start..].lines().take(25).collect();
    let want = [
        "Skills:",
        " Fighting Skills",
        "   bare handed combat [Unskilled]",
        "   two weapon combat  [Unskilled]",
        "   riding             [Unskilled]",
        " Weapon Skills",
        "   dagger             [Basic]",
        "   axe                [Unskilled]",
        "   pick-axe           [Unskilled]",
        "   short sword        [Unskilled]",
        "   broadsword         [Unskilled]",
        "   long sword         [Unskilled]",
        "   two-handed sword   [Unskilled]",
        "   saber              [Unskilled]",
        "   hammer             [Unskilled]",
        "   quarterstaff       [Unskilled]",
        "   polearms           [Unskilled]",
        "   spear              [Basic]",
        "   trident            [Unskilled]",
        "   lance              [Unskilled]",
        "   sling              [Unskilled]",
        " Spellcasting Skills",
        "   attack spells      [Unskilled]",
        "   escape spells      [Unskilled]",
        "",
    ];
    // Not selectable: no "*" even for the dagger that could advance.
    assert_eq!(section, want);
}

#[test]
fn thrown_hits_and_misses_print_cs_lines_once() {
    let w = valkyrie(0);
    let (en, p) = (Locale::En, w.player_id);
    let arrow = &ObjView::plain("arrow", 1);
    let log = |text: String| GameEvent::LogMessage { text };
    let miss = GameEvent::AttackMissed {
        attacker: p,
        target: p,
    };
    let hit = |lethal| GameEvent::AttackLanded {
        attacker: p,
        target: p,
        damage: 3,
        lethal,
    };
    // C tmiss says its line before the miss; thitmonst's hit line after.
    let missed = Messages::missile_misses(arrow, Some(2), "the jackal", en);
    assert_eq!(
        messages_for(&[log(missed.clone()), miss.clone()], en),
        [missed]
    );
    let missed = Messages::missile_misses_unseen(arrow, Whose::default(), Some(2), en);
    assert_eq!(missed, "The 2nd arrow misses.");
    assert_eq!(
        messages_for(&[log(missed.clone()), miss.clone()], en),
        [missed]
    );
    let hits = Messages::missile_hits(arrow, None, "the jackal", ".", en);
    assert_eq!(messages_for(&[hit(false), log(hits.clone())], en), [hits]);
    for (destroy, who) in [(false, "the jackal"), (true, "it")] {
        let killed = Messages::you_kill(destroy, who, en);
        let events = [hit(true), log(killed.clone())];
        assert_eq!(messages_for(&events, en), [killed]);
    }
    // A proper name has no "The" (GR1-1): still one line, hit or miss.
    let mut sting = ObjView::plain("long sword", 1);
    (sting.artifact, sting.identified) = (true, true);
    sting.oname = Some("Sting".into());
    let missed = Messages::missile_misses(&sting, None, "the jackal", en);
    assert!(missed.starts_with("Sting "), "{missed}");
    assert_eq!(messages_for(&[log(missed.clone()), miss], en), [missed]);
    let hits = Messages::missile_hits(&sting, None, "the jackal", ".", en);
    assert!(hits.starts_with("Sting "), "{hits}");
    assert_eq!(messages_for(&[hit(false), log(hits.clone())], en), [hits]);
}

#[test]
fn quivercount_takes_its_token_in_text() {
    use nethacked_agent::commands::{parse_action, ActionArgs};
    let w = valkyrie(5);
    let item = id(&w, 4);
    let token = serde_json::to_string(&item).unwrap();
    let args = ActionArgs {
        text: Some(format!("2 {token}")),
        ..ActionArgs::default()
    };
    let action = parse_action("quivercount", &args).unwrap();
    assert_eq!(action, ActionAst::QuiverCount { item, count: 2 });
    let args = ActionArgs {
        text: Some("2 {\"bad\":1}".into()),
        ..ActionArgs::default()
    };
    assert!(parse_action("quivercount", &args).is_err());
}
