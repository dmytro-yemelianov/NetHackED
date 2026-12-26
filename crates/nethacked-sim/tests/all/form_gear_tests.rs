//! Card Y2 of M7c: what another form wears, throws, picks up and walks
//! through, and what it eats.

use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, WornMask};
use nethacked_sim::{ActionAst, Buc, Direction, SimulationWorld};
use nethacked_types::{DoorState, RingHand, Tile};

#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/walk.rs"]
mod walk;

use crate::y1_form_tests::in_form;
use crate::y1_form_tests::pack_hero::{act, carry_spe, index, lines};
use walk::{at, drop_at, spawn};

fn form(pm: M) -> SimulationWorld {
    in_form(pm, (38, 40))
}

/// What she is told when she puts `kind` on, and whether it took a turn.
fn puts_on(pm: M, kind: K, by_p: bool) -> (Vec<String>, bool) {
    let mut w = form(pm);
    let obj = carry_spe(&mut w, kind, Buc::Uncursed, 0);
    let item = index(&w, obj);
    let hand = Some(RingHand::Left);
    let action = match by_p {
        true => ActionAst::PutOn { item, hand },
        false => ActionAst::Wear(item),
    };
    let said = act(&mut w, action);
    let on = w.worn().owornmask(obj) != WornMask(0);
    (said, on)
}

// C: do_wear.c dowear, canwearobj, accessory_or_armor_on
#[test]
fn a_form_wears_only_what_fits_it() {
    let refused = [
        (M::JACKAL, K::LEATHER_ARMOR, false, "Don't even bother."),
        (
            M::JACKAL,
            K::LEATHER_ARMOR,
            true,
            "You can't wear any armor in your current form.",
        ),
        (
            M::TROLL,
            K::LEATHER_ARMOR,
            false,
            "The suit will not fit on your body.",
        ),
        (
            M::TROLL,
            K::ORCISH_CLOAK,
            false,
            "The cloak will not fit on your body.",
        ),
        (
            M::MINOTAUR,
            K::DWARVISH_IRON_HELM,
            false,
            "The helm won't fit over your horns.",
        ),
        (
            M::FOREST_CENTAUR,
            K::HIGH_BOOTS,
            false,
            "You have too many hooves to wear boots.",
        ),
        (
            M::ACID_BLOB,
            K::RIN_ADORNMENT,
            true,
            "You cannot make the ring stick to your body.",
        ),
        (
            M::ACID_BLOB,
            K::BLINDFOLD,
            true,
            "You have no head to wear a blindfold on.",
        ),
    ];
    for (pm, kind, by_p, line) in refused {
        assert_eq!(puts_on(pm, kind, by_p), (vec![line.into()], false));
    }
    // a hat goes over horns, and a hobbit's body takes elven mail
    assert!(puts_on(M::MINOTAUR, K::FEDORA, false).1);
    assert!(puts_on(M::HOBBIT, K::ELVEN_MITHRIL_COAT, false).1);
}

// C: dothrow.c ok_to_throw, throw_obj
#[test]
fn a_form_throws_what_it_can_hold() {
    let throws = |pm: M, kind: K| {
        let mut w = form(pm);
        let obj = carry_spe(&mut w, kind, Buc::Uncursed, 0);
        let throw = ActionAst::Throw {
            item: index(&w, obj),
            count: None,
            shotlimit: None,
            dir: Some(Direction::East),
        };
        act(&mut w, throw)
    };
    let line = "You are physically incapable of throwing or shooting anything.";
    assert_eq!(throws(M::LICHEN, K::DAGGER), [line]);
}

// C: pickup.c pickup, lift_object
#[test]
fn a_form_without_a_grasp_only_looks_and_a_giant_lifts_a_boulder() {
    let picks = |pm: M, kind: K| {
        let mut w = form(pm);
        let here = w.hero_coord();
        let obj = drop_at(&mut w, here, kind);
        let turn = w.scheduler.turn;
        let said = act(&mut w, ActionAst::PickUp);
        let mine = w.arena.items_carried_by(w.player_id).contains(&obj);
        (said, mine, w.scheduler.turn - turn)
    };
    let (said, mine, turns) = picks(M::LICHEN, K::DAGGER);
    assert!(said.iter().any(|l| l.contains("here")), "{said:?}");
    assert_eq!((mine, turns), (false, 0));
    assert!(picks(M::HILL_GIANT, K::BOULDER).1);
    // C: hack.c inv_weight, where a giant's boulder weighs nothing
    let mut w = form(M::HILL_GIANT);
    let load = w.hero_carried_weight();
    carry_spe(&mut w, K::BOULDER, Buc::Uncursed, 0);
    assert_eq!(w.hero_carried_weight(), load);
    assert!(!picks(M::TROLL, K::BOULDER).1);
}

/// She steps east into a closed door, with `load` in her pack.
fn at_a_door(pm: M, dir: Direction, state: DoorState, load: Option<K>) -> (Vec<String>, bool) {
    let mut w = form(pm);
    let from = w.hero_coord();
    let (dx, dy) = dir.delta();
    let to = at(
        from.x.checked_add_signed(dx).unwrap(),
        from.y.checked_add_signed(dy).unwrap(),
    );
    w.level.set_tile(
        to,
        Tile::Door {
            state,
            trapped: false,
        },
    );
    if let Some(kind) = load {
        carry_spe(&mut w, kind, Buc::Uncursed, 0);
    }
    let said = act(&mut w, ActionAst::Move(dir));
    (said, w.hero_coord() == to)
}

// C: hack.c test_move
#[test]
fn a_form_goes_under_or_through_a_closed_door() {
    let east = Direction::East;
    let (said, in_door) = at_a_door(M::FOG_CLOUD, east, DoorState::Closed, None);
    assert_eq!(said[0], "You ooze under the door.");
    assert!(in_door);
    // the purse does not go under either
    let mut w = form(M::FOG_CLOUD);
    let from = w.hero_coord();
    let door = Tile::Door {
        state: DoorState::Closed,
        trapped: false,
    };
    w.level.set_tile(at(from.x + 1, from.y), door);
    w.player_gold = 1;
    act(&mut w, ActionAst::Move(east));
    assert_eq!(w.hero_coord(), from);
    let load = Some(K::LONG_SWORD);
    let (said, in_door) = at_a_door(M::ACID_BLOB, east, DoorState::Closed, load);
    let squeeze = "You try to ooze under the door, but can't squeeze your possessions through.";
    assert_eq!((said[0].as_str(), in_door), (squeeze, false));
    assert!(at_a_door(M::XORN, east, DoorState::Closed, load).1);
    // no diagonal into a doorway but for one that passes walls
    let askew = Direction::SouthEast;
    assert!(at_a_door(M::XORN, askew, DoorState::Open, None).1);
    assert!(!at_a_door(M::TROLL, askew, DoorState::Open, None).1);
}

// C: eat.c gethungry
#[test]
fn a_form_that_eats_nothing_does_not_hunger() {
    let hunger = |pm: M| {
        let mut w = form(pm);
        let before = w.player_nutrition;
        for _ in 0..5 {
            act(&mut w, ActionAst::Wait);
        }
        before - w.player_nutrition
    };
    assert_eq!(hunger(M::TROLL), 5, "it eats");
    assert_eq!(hunger(M::FOG_CLOUD), 0, "it does not");
}

// C: monmove.c monflee, distfleeck
#[test]
fn a_gremlin_flees_the_light_of_sunsword() {
    let mut w = form(M::TROLL);
    let gremlin = spawn(&mut w, M::GREMLIN, at(12, 5));
    let sword = carry_spe(&mut w, K::ART_SUNSWORD, Buc::Uncursed, 0);
    w.arena.items[sword].obj.lamplit = true;
    w.setworn(Some(sword), WornMask::W_WEP);
    w.attach_raw(vec![1; 64]);
    let mut events = Vec::new();
    w.monflee(gremlin, 5, false, true, &mut events);
    let said = lines(&events);
    assert!(
        said[0].contains("flees from the painful light of Sunsword"),
        "{said:?}"
    );
}
