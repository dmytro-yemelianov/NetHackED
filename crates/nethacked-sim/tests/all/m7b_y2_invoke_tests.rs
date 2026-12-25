//! Card Y2 of M7b: the powers of Demonbane, Sunsword, Grimtooth and the Master
//! Key of Thievery (GR30-10 to GR30-13), where no trace goes.

use nethacked_arena::ItemId;
use nethacked_core::Reply;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M};
use nethacked_sim::{ActionAst, Buc, SimulationWorld};
use nethacked_types::{BranchId, Coord, DoorState, Tile, TrapType};

#[path = "support/asked.rs"]
mod asked;
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/walk.rs"]
mod walk;

use crate::y1_form_tests::pack_hero::{act, carry_spe, hero, index};
use asked::{answer, clock};
use walk::{at, drop_at, set_trap, spawn};

/// Where [`hero`] stands; her floor goes from (8,3) to (12,7).
const HERE: Coord = Coord::new_unchecked(10, 5);

// C: artifact.c invoke_banish; dungeon.c ledger_to_dnum
#[test]
fn a_banished_demon_always_goes_to_a_level_there_is() {
    let mut castle = 0;
    for seed in 0..80 {
        let mut w = hero();
        spawn(&mut w, M::IMP, at(11, 5));
        w.role_id = Some(nethacked_data::RoleId::Priest);
        one_hero::dice(&mut w, seed);
        let bane = carry_spe(&mut w, K::ART_DEMONBANE, Buc::Uncursed, 0);
        let item = index(&w, bane);
        act(&mut w, ActionAst::Invoke(item));
        let gone = &w.migrating[0];
        assert!(gone.muy > 0, "seed {seed}: {:?}", (gone.mux, gone.muy));
        castle += usize::from(gone.mux == BranchId::DungeonsOfDoom);
    }
    assert!(castle > 0, "rn2 gives 0 now and then");
}

// C: artifact.c invoke_fling_poison, invoke_blinding_ray: ECMD_CANCEL
#[test]
fn an_escape_at_the_direction_of_a_power_takes_no_time() {
    for kind in [K::ART_SUNSWORD, K::ART_GRIMTOOTH] {
        for reply in [Reply::Quit, Reply::Text("?".into())] {
            let mut w = hero();
            let sword = carry_spe(&mut w, kind, Buc::Uncursed, 0);
            (w.player_pw, w.player_max_pw) = (100, 100);
            let (item, before) = (index(&w, sword), clock(&w));
            act(&mut w, ActionAst::Invoke(item));
            assert!(w.pending.is_some(), "{kind:?}");
            let said = answer(&mut w, reply);
            assert!(said.contains(&"Never mind.".into()), "{said:?}");
            assert_eq!(clock(&w), before);
            assert_eq!(w.arena.items[sword].obj.age, before.0 as i64);
        }
    }
}

/// `dir`.
fn with_the_key(w: &mut SimulationWorld, dir: &str) -> (ItemId, (u64, u32)) {
    w.role_id = Some(nethacked_data::RoleId::Rogue);
    let key = carry_spe(w, K::ART_MASTER_KEY_OF_THIEVERY, Buc::Cursed, 0);
    let (item, before) = (index(w, key), clock(w));
    act(w, ActionAst::Invoke(item));
    act(w, ActionAst::Answer(Reply::Text(dir.into())));
    (key, before)
}

// C: trap.c untrap: `force` lasts over its questions
#[test]
fn an_invoked_key_never_slips() {
    for seed in 0..25 {
        let mut w = hero();
        one_hero::dice(&mut w, seed);
        let door = Tile::Door {
            state: DoorState::Locked,
            trapped: true,
        };
        w.level.set_tile(at(11, 5), door);
        with_the_key(&mut w, "l");
        let said = answer(&mut w, Reply::Yes);
        assert_eq!(said.first().map(String::as_str), Some("You disarm it!"));

        let mut w = hero();
        one_hero::dice(&mut w, seed);
        for _ in 0..2 {
            let chest = drop_at(&mut w, HERE, K::CHEST);
            w.arena.items[chest].trapped = true;
        }
        with_the_key(&mut w, ".");
        answer(&mut w, Reply::No); // not the first of them
        let said = answer(&mut w, Reply::Yes);
        assert!(said[0].starts_with("You find a trap on"), "{said:?}");
        let said = answer(&mut w, Reply::Yes);
        assert_eq!(said.first().map(String::as_str), Some("You disarm it!"));
    }
}

// C: artifact.c invoke_untrap: "don't charge for changing their mind"
#[test]
fn she_who_changes_her_mind_is_not_charged_for_the_key() {
    let charged = |scene: fn(&mut SimulationWorld), replies: &[Reply]| {
        let mut w = hero();
        scene(&mut w);
        let (key, before) = with_the_key(&mut w, ".");
        for reply in replies {
            assert!(w.arena.items[key].obj.age > 0, "a question waits");
            answer(&mut w, reply.clone());
        }
        assert!(w.pending.is_none());
        (w.arena.items[key].obj.age > 0, clock(&w) != before)
    };
    let boxes = |w: &mut SimulationWorld| {
        drop_at(w, HERE, K::CHEST);
        drop_at(w, HERE, K::LARGE_BOX);
    };
    let board = |w: &mut SimulationWorld| {
        set_trap(w, HERE, TrapType::SqueakyBoard);
        w.level.traps.get_mut(&HERE).unwrap().tseen = true;
    };
    let hole = |w: &mut SimulationWorld| {
        drop_at(w, HERE, K::CHEST);
        set_trap(w, HERE, TrapType::Magic);
        w.level.traps.get_mut(&HERE).unwrap().tseen = true;
    };
    let (yes, no, quit) = (Reply::Yes, Reply::No, Reply::Quit);
    assert_eq!(charged(boxes, &[quit.clone()]), (false, false));
    assert_eq!(charged(boxes, &[no.clone(), no.clone()]), (false, false));
    assert_eq!(charged(boxes, &[no, yes.clone()]), (true, true));
    assert_eq!(charged(board, &[quit.clone()]), (false, false));
    assert_eq!(charged(hole, &[quit]), (false, false));
    assert_eq!(charged(hole, &[yes]), (false, false)); // "cannot disable"
}
