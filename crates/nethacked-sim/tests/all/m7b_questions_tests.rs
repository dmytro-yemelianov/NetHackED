//! M7b X2: each question of commands and items, asked, saved, loaded and
//! answered. The answer goes to a stub of its port card, so nothing is said of
//! what follows, but for what a refusal does to an invoked artifact's `age`.

use nethacked_arena::ItemId;
use nethacked_core::{ActionAst, Reply};
use nethacked_data::Ruleset;
use nethacked_sim::question::{
    BrowseView, FloorStep, ItemsAsk, MagicAsk, PendingQuestion, QuestionKind,
};
use nethacked_sim::SimulationWorld;
use nethacked_types::Coord;

fn loaded(w: &SimulationWorld) -> SimulationWorld {
    let saved = w.to_save_json().expect("save");
    SimulationWorld::from_save_json(&saved, Ruleset::vanilla(), &w.ruleset_ref).expect("load")
}

fn world() -> (SimulationWorld, ItemId) {
    let w = SimulationWorld::new_with_seed(9);
    let item = w.arena.items_carried_by(w.player_id)[0];
    (w, item)
}

/// Asks, saves, loads and answers with `reply`; the loaded world afterwards.
fn put(ask: ItemsAsk, kind: QuestionKind, reply: Reply) -> SimulationWorld {
    let (mut w, _) = world();
    let rows = SimulationWorld::text_rows(["one".into(), "two".into()]);
    w.ask_items(ask.clone(), "Which?".into(), rows);
    let mut w = loaded(&w);
    let view = w.pending_question().expect("asked");
    assert_eq!((view.text.as_str(), view.kind), ("Which?", kind), "{ask:?}");
    w.step_player_action(ActionAst::Answer(reply));
    // the ball and `#terrain` go on to a look about the map
    let again = matches!(w.pending, Some(PendingQuestion::Items(_)));
    assert!(!again, "{ask:?} was answered");
    w
}

#[test]
fn every_question_of_items_survives_a_save_and_takes_its_answer() {
    use ItemsAsk as A;
    use QuestionKind as K;
    let (_, obj) = world();
    let dir = || Reply::Text("l".into());
    let at = Coord::new(5, 6).unwrap();
    let cases = [
        (
            A::InvokePortal {
                obj,
                dungeons: vec![0, 2],
            },
            K::Menu,
            Reply::Picks(vec![(1, 0)]),
        ),
        (A::InvokeDirection { obj }, K::Text, dir()),
        (A::InvokeUntrap { obj }, K::Text, dir()),
        (A::InvokeCharge { obj }, K::Text, Reply::Text("a".into())),
        (
            A::GenocideSpecies { how: 3, tries: 0 },
            K::Text,
            Reply::Text("newt".into()),
        ),
        (A::GenocideClass { tries: 1 }, K::Text, Reply::Quit),
        (A::ContinueEating, K::YesNo, Reply::No),
        (A::MealWarning { food: obj }, K::YesNo, Reply::Yes),
        (A::TinEat { tin: obj, way: 0 }, K::YesNo, Reply::No),
        (
            A::Floor {
                kit: None,
                step: FloorStep::BearTrap,
            },
            K::YesNoQuit,
            Reply::Quit,
        ),
        (
            A::Floor {
                kit: Some(obj),
                step: FloorStep::Thing(obj),
            },
            K::YesNoQuit,
            Reply::Yes,
        ),
        (A::FloorPick { kit: None }, K::Text, Reply::Quit),
        (A::DestroyArmor { scroll: obj }, K::Text, Reply::Quit),
        (
            A::ExplodeWhere { dam: 35 },
            K::Position,
            Reply::Position(at),
        ),
        (A::CrystalBall { obj }, K::Text, Reply::Text("$".into())),
        (A::Terrain, K::Menu, Reply::Picks(vec![(2, 0)])),
    ];
    for (ask, kind, reply) in cases {
        put(ask, kind, reply);
    }
}

#[test]
fn a_reply_of_another_kind_asks_again() {
    let (mut w, _) = world();
    w.ask_items(ItemsAsk::ContinueEating, "Continue eating?".into(), vec![]);
    w.step_player_action(ActionAst::Answer(Reply::Text("y".into())));
    assert!(matches!(w.pending, Some(PendingQuestion::Items(_))));
}

/// C `invoke_blinding_ray`: a refused direction charges for the artifact;
/// `invoke_untrap` and `invoke_charge_obj` do not.
// C: artifact.c invoke_blinding_ray, invoke_untrap, invoke_charge_obj
#[test]
fn a_refused_invoke_sets_the_artifacts_age_as_c_does() {
    let (_, obj) = world();
    let age = |ask| {
        let (mut w, _) = world();
        w.arena.items[obj].obj.age = 77;
        w.scheduler.turn = 500;
        w.ask_items(ask, "In what direction?".into(), vec![]);
        w.step_player_action(ActionAst::Answer(Reply::Quit));
        w.arena.items[obj].obj.age
    };
    assert_eq!(age(ItemsAsk::InvokeDirection { obj }), 500);
    assert_eq!(age(ItemsAsk::InvokeUntrap { obj }), 0);
    assert_eq!(age(ItemsAsk::InvokeCharge { obj }), 0);
}

/// The `#terrain` command asks C's menu.
// C: cmd.c doterrain
#[test]
fn terrain_asks_which_map_to_view() {
    let (mut w, _) = world();
    w.step_player_action(ActionAst::Terrain);
    let view = w.pending_question().expect("asked");
    assert_eq!((view.text.as_str(), view.rows.len()), ("View which?", 3));
}

/// A browse question carries what was detected to the frontends.
// C: detect.c browse_map
#[test]
fn a_browse_question_shows_the_layers_and_what_was_detected() {
    let (mut w, obj) = world();
    let at = Coord::new(5, 6).unwrap();
    let view = BrowseView {
        ter_typ: 0x2f,
        monsters: vec![(at, w.player_id)],
        objects: vec![(at, obj)],
    };
    let ask = MagicAsk::Browse { view: view.clone() };
    w.ask_magic(ask, "Move the cursor.".into(), vec![]);
    let shown = loaded(&w).pending_question().expect("asked").browse;
    assert_eq!(shown, Some(view));
}
