//! M4's seams for wave 2 (card X2): the hero's list in C's order, the
//! pending question and the weld check's knowledge.
use nethacked_arena::ItemLocation;
use nethacked_core::Reply;
use nethacked_data::{create_item_record, ItemKindId as K};
use nethacked_sim::question::{
    CallQuestion, ClimbQuestion, IdentifyQuestion, LiftQuestion, PendingQuestion, QuestionKind,
    QuestionRow, WishGiver, WishQuestion,
};
use nethacked_sim::{ActionAst, Buc, Direction, GameEvent, SimulationWorld};
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

fn world() -> SimulationWorld {
    one_hero::new(9)
}

#[test]
fn invent_without_letters_is_the_arena_order() {
    let mut sim = world();
    let arena_order = sim.arena.items_carried_by(sim.player_id);
    assert!(arena_order.len() > 2);
    let letters = |sim: &SimulationWorld| -> String {
        arena_order.iter().map(|id| sim.inv_letter(*id)).collect()
    };
    // the kit has its own letters, from a on (C assigninvlet)
    let first = sim.arena.items[arena_order[0]].obj.invlet;
    assert_eq!(first, 'a');
    let kit = letters(&sim);
    assert!(kit.starts_with("abc"));
    // an object put in the pack by hand has none: it shows its position's
    for id in &arena_order {
        sim.arena.items[*id].obj.invlet = '\0';
    }
    assert_eq!(sim.invent(), arena_order);
    assert_eq!(letters(&sim), kit);
}

#[test]
fn invent_sorts_lowercase_before_uppercase_and_gold_first() {
    let mut sim = world();
    let at = ItemLocation::CarriedBy(sim.player_id);
    let mut ids = sim.arena.items_carried_by(sim.player_id);
    while ids.len() < 6 {
        let id = sim
            .arena
            .spawn_item(create_item_record(K::DAGGER, at.clone(), Buc::Uncursed));
        ids.push(id);
    }
    for id in &ids {
        sim.arena.items[*id].obj.invlet = '\0';
    }
    // C inv_rank: the letter's code with bit 040 flipped.
    for (id, letter) in ids.iter().zip(['B', 'a', 'Z', '$', 'c']) {
        sim.arena.items[*id].obj.invlet = letter;
    }
    let bare = &ids[5..];
    let letters = |sim: &SimulationWorld| -> Vec<char> {
        let order = sim.invent();
        order
            .iter()
            .map(|id| sim.arena.items[*id].obj.invlet)
            .collect()
    };
    // a letterless object, which C does not have, goes last
    let mut want = vec!['$', 'a', 'c', 'B', 'Z'];
    want.extend(bare.iter().map(|_| '\0'));
    assert_eq!(letters(&sim), want);
    // and the letterless keep their arena order
    let order = sim.invent();
    let tail: Vec<_> = order
        .iter()
        .filter(|id| bare.contains(id))
        .copied()
        .collect();
    assert_eq!(tail, bare);
}

#[test]
fn an_action_index_is_an_index_into_invent() {
    let mut sim = world();
    let ids = sim.arena.items_carried_by(sim.player_id);
    // the first arena object gets the last letter
    sim.arena.items[ids[0]].obj.invlet = 'z';
    for (i, id) in ids.iter().enumerate().skip(1) {
        sim.arena.items[*id].obj.invlet = (b'a' + i as u8) as char;
    }
    let first = sim.invent()[0];
    assert_ne!(first, ids[0]);
    sim.step_player_action(ActionAst::Drop(0));
    assert_eq!(
        sim.arena.items[first].location,
        nethacked_arena::ItemLocation::Floor(sim.hero_coord())
    );
    assert_eq!(
        sim.arena.items[ids[0]].location,
        nethacked_arena::ItemLocation::CarriedBy(sim.player_id)
    );
}

fn ask(sim: &mut SimulationWorld) {
    sim.pending = Some(PendingQuestion::Call(CallQuestion {
        otyp: K::POT_HEALING.obj_index(),
        prompt: "Call a type:".into(),
        spent: 0,
        rest: None,
    }));
}

fn clock(sim: &SimulationWorld) -> (u64, u32, nethacked_types::Coord, usize) {
    (
        sim.scheduler.turn,
        sim.scheduler.hero_energy,
        sim.hero_coord(),
        sim.arena.actors.len(),
    )
}

#[test]
fn a_pending_question_stops_other_actions_and_time() {
    let mut sim = world();
    // a hostile next to the hero would act on any turn that passes
    ask(&mut sim);
    let view = sim.pending_question().unwrap();
    assert_eq!(view.text, "Call a type:");
    assert_eq!(view.kind, QuestionKind::Text);
    let before = clock(&sim);
    let rng = sim.rng.clone();
    let monsters: Vec<_> = sim.arena.actors.iter().map(|(_, a)| a.coord).collect();
    for action in [
        ActionAst::Wait,
        ActionAst::Search,
        ActionAst::Drop(0),
        ActionAst::Move(Direction::East),
        ActionAst::Descend,
    ] {
        let events = sim.step_player_action(action.clone());
        // the question is shown again
        assert_eq!(
            events,
            vec![GameEvent::LogMessage {
                text: "Call a type:".into()
            }],
            "{action:?}"
        );
        assert_eq!(clock(&sim), before, "{action:?}");
    }
    assert_eq!(rng, sim.rng, "no draw");
    let now: Vec<_> = sim.arena.actors.iter().map(|(_, a)| a.coord).collect();
    assert_eq!(monsters, now, "the monsters did not move");
    // the answer is let through; the command that asked had spent no time
    let events = sim.step_player_action(ActionAst::Answer(Reply::Text("x".into())));
    assert!(events.is_empty());
    assert_eq!(clock(&sim), before);
    assert!(sim.pending.is_none());
    assert_eq!(sim.oc_uname(K::POT_HEALING), Some("x"));
}

#[test]
fn an_answer_with_no_question_takes_no_time() {
    let mut sim = world();
    assert!(sim.pending_question().is_none());
    let before = clock(&sim);
    let rng = sim.rng.clone();
    for reply in [Reply::Yes, Reply::No, Reply::Quit, Reply::Text("a".into())] {
        let events = sim.step_player_action(ActionAst::Answer(reply));
        assert!(events.is_empty());
        assert_eq!(clock(&sim), before);
    }
    assert_eq!(rng, sim.rng);
}

#[test]
fn pending_question_round_trips_through_save() {
    let mut sim = world();
    let pack = sim.arena.items_carried_by(sim.player_id);
    let rows: Vec<_> = pack
        .iter()
        .map(|id| QuestionRow {
            item: *id,
            letter: sim.inv_letter(*id),
            text: sim.arena.items[*id].name.clone(),
        })
        .collect();
    for pending in [
        PendingQuestion::Lift(LiftQuestion {
            item: pack[0],
            count: 3,
            prompt: "Continue?".into(),
            rest: vec![(pack[1], 0)],
            loot: None,
            grapple: None,
        }),
        PendingQuestion::Identify(IdentifyQuestion {
            remaining: 2,
            rows,
            prompt: "What would you like to identify first?".into(),
            next: true,
            tries: 2,
            spent: 12,
            throne: Some(nethacked_types::Coord::new_unchecked(3, 4)),
        }),
        PendingQuestion::Wish(WishQuestion {
            tries: 4,
            prompt: "For what do you wish?".into(),
            giver: WishGiver::Wand(pack[0]),
        }),
        PendingQuestion::Call(CallQuestion {
            otyp: K::WAN_SLEEP.obj_index(),
            prompt: "Call it:".into(),
            spent: 12,
            rest: None,
        }),
        PendingQuestion::Climb(ClimbQuestion {
            prompt: "Still climb?".into(),
            potion: Some(true),
            spent: 12,
        }),
    ] {
        sim.pending = Some(pending);
        let json = serde_json::to_string(&sim).unwrap();
        let back: SimulationWorld = serde_json::from_str(&json).unwrap();
        assert_eq!(back.pending, sim.pending);
        assert_eq!(back.pending_question(), sim.pending_question());
    }
    // a save from before the field has no question, and C's starting counts
    let mut value = serde_json::to_value(world()).unwrap();
    for key in ["pending", "lastinvnr", "pickup_encumbrance", "discosort"] {
        value.as_object_mut().unwrap().remove(key);
    }
    let old: SimulationWorld = serde_json::from_value(value).unwrap();
    assert!(old.pending.is_none());
    assert_eq!(
        (old.lastinvnr, old.pickup_encumbrance, old.discosort),
        (51, 0, 'o')
    );
    // the menu's kinds
    sim.pending = Some(PendingQuestion::Identify(IdentifyQuestion {
        remaining: 1,
        rows: Vec::new(),
        prompt: "?".into(),
        next: false,
        tries: 0,
        spent: 0,
        throne: None,
    }));
    assert_eq!(sim.pending_question().unwrap().kind, QuestionKind::Menu);
    sim.pending = Some(PendingQuestion::Lift(LiftQuestion {
        item: pack[0],
        count: 1,
        prompt: "?".into(),
        rest: Vec::new(),
        loot: None,
        grapple: None,
    }));
    assert_eq!(
        sim.pending_question().unwrap().kind,
        QuestionKind::YesNoQuit
    );
}

fn carry(sim: &mut SimulationWorld, kind: K, buc: Buc) -> nethacked_arena::ItemId {
    let at = ItemLocation::CarriedBy(sim.player_id);
    sim.arena.spawn_item(create_item_record(kind, at, buc))
}

fn said(events: &[GameEvent]) -> Vec<String> {
    events
        .iter()
        .filter_map(|e| match e {
            GameEvent::LogMessage { text } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn taking_off_gloves_under_a_welded_weapon_learns_the_curse() {
    // C do_wear.c:2731-2735: welded(uwep) refuses, and uwep's bknown is set
    let mut sim = world();
    let gloves = carry(&mut sim, K::LEATHER_GLOVES, Buc::Uncursed);
    let weapon = carry(&mut sim, K::DAGGER, Buc::Cursed);
    sim.setworn(Some(gloves), nethacked_data::WornMask::W_ARMG);
    sim.set_uwep(Some(weapon));
    sim.arena.items[weapon].obj.bknown = false;
    let index = sim.invent().iter().position(|id| *id == gloves).unwrap();
    let events = sim.step_player_action(ActionAst::TakeOff(index));
    assert_eq!(
        said(&events)[0],
        "You are unable to take off your gloves while wielding that weapon."
    );
    assert!(sim.arena.items[weapon].obj.bknown, "the curse is learned");
    assert_eq!(
        sim.worn().slot(nethacked_data::WornMask::W_ARMG),
        Some(gloves)
    );

    // an uncursed weapon does not weld: nothing is learned, the gloves come off
    let mut sim = world();
    let gloves = carry(&mut sim, K::LEATHER_GLOVES, Buc::Uncursed);
    let weapon = carry(&mut sim, K::DAGGER, Buc::Uncursed);
    sim.setworn(Some(gloves), nethacked_data::WornMask::W_ARMG);
    sim.set_uwep(Some(weapon));
    sim.arena.items[weapon].obj.bknown = false;
    let index = sim.invent().iter().position(|id| *id == gloves).unwrap();
    sim.step_player_action(ActionAst::TakeOff(index));
    assert!(!sim.arena.items[weapon].obj.bknown);
}
