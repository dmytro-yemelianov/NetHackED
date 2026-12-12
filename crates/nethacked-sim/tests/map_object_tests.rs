//! Pointing at an object from afar (C `pager.c` `object_from_map` and
//! `look_at_object`, `do_name.c` `namefloorobj`): what the hero is told is
//! what the map shows. C's lines and draws are quoted from recordings with the
//! oracle kit (`scripts/oracle`) of a hero at (10, 5) on a lit floor.

use nethacked_arena::{ItemId, ItemLocation};
use nethacked_data::ItemKindId as K;
use nethacked_sim::oracle::Draw;
use nethacked_sim::{ActionAst, Buc, Coord, SimulationWorld, Tile};

#[path = "support/pack_hero.rs"]
#[allow(dead_code)]
mod pack_hero;
use pack_hero::{act, hero, new_object};

fn at(x: usize, y: usize) -> Coord {
    Coord::new_unchecked(x, y)
}

/// The hero of `pack_hero`, at (10, 5), with `quantity` unseen objects of
/// `kind` on the floor five columns east.
fn afar(kind: K, quantity: u32) -> (SimulationWorld, ItemId) {
    let mut w = hero();
    for (x, y) in (8..=16).flat_map(|x| (3..=7).map(move |y| (x, y))) {
        w.level.set_tile(at(x, y), Tile::Room);
    }
    let id = new_object(&mut w, kind, ItemLocation::Floor(FAR), Buc::Uncursed, 0);
    w.arena.items[id].obj.dknown = false;
    w.arena.items[id].quantity = quantity;
    w.update_memory();
    (w, id)
}

const FAR: Coord = Coord { x: 15, y: 5 };

fn call_floor(w: &mut SimulationWorld, at: Coord) -> Vec<String> {
    let name = "x".into();
    act(w, ActionAst::CallFloor { name, at: Some(at) })
}

fn rnd2(result: i64) -> Draw {
    Draw {
        func: "rnd".into(),
        args: vec![2],
        result,
        site: "next_ident mkobj.c:521".into(),
    }
}

/// C draws the number of a made-up object for the look of the cursor and
/// again for the choice: `rng rnd(2)=1 @next_ident mkobj.c:521`, `msg a
/// potion`, `cmd key .`, `rng rnd(2)=2 @next_ident mkobj.c:521`, `msg You
/// don't know that potion well enough to name it.`
#[test]
fn an_unseen_stack_is_one_made_up_object() {
    for (kind, quantity, word) in [
        (K::POT_BOOZE, 3, "potion"),
        (K::RUBY, 2, "gem"),
        (K::WORTHLESS_GREEN_GLASS, 2, "gem"),
        (K::SPE_SLEEP, 2, "spellbook"),
    ] {
        let (mut w, id) = afar(kind, quantity);
        // the question would cost the draws of its answer: there is none
        w.attach_tape(Vec::new());
        assert_eq!(w.namefloorobj_prompt(Some(FAR)), None);

        w.attach_tape(vec![rnd2(1), rnd2(2)]);
        let line = format!("You don't know that {word} well enough to name it.");
        assert_eq!(call_floor(&mut w, FAR), [line]);
        assert_eq!(w.tape_left(), 0, "{word}");

        w.attach_tape(vec![rnd2(1)]);
        assert_eq!(w.look_at_object(FAR), Some(format!("a {word}")));
        assert_eq!(w.tape_left(), 0, "{word}");
        assert!(!w.arena.items[id].obj.dknown && w.oc_uname(kind).is_none());
    }
}

/// The map tells the type of everything else: the object is the real one.
#[test]
fn any_other_unseen_stack_is_itself() {
    for (kind, look, line) in [
        (
            K::SCR_FIRE,
            "some scrolls",
            "You don't know those scrolls well enough to name them.",
        ),
        (
            K::DART,
            "some darts",
            "Those darts can't be assigned a type name.",
        ),
        (
            K::LUCKSTONE,
            "some stones",
            "You don't know those stones well enough to name them.",
        ),
    ] {
        let (mut w, _) = afar(kind, 2);
        w.attach_tape(Vec::new());
        assert_eq!(w.look_at_object(FAR).as_deref(), Some(look));
        assert_eq!(call_floor(&mut w, FAR), [line]);
    }
}

/// Once seen up close the stack is itself from afar too, and can be called.
#[test]
fn a_seen_stack_is_itself_again() {
    let (mut w, id) = afar(K::POT_BOOZE, 3);
    w.observe_object(id);
    w.update_memory();
    w.attach_tape(Vec::new());
    let look = w.look_at_object(FAR).unwrap();
    assert!(
        look.starts_with("3 ") && look.ends_with(" potions"),
        "{look}"
    );
    assert!(w.namefloorobj_prompt(Some(FAR)).is_some());
    assert!(call_floor(&mut w, FAR).is_empty());
    assert_eq!(w.oc_uname(K::POT_BOOZE), Some("x"));
}
