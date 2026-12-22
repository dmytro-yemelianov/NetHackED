//! The priest's robe (C priest.c `priestini`), by tape.

use nethacked_arena::{Epri, ItemLocation};
use nethacked_data::{create_item_record, create_monster_record};
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, ObjIdx};
use nethacked_types::{Buc, ItemClass};

use crate::oracle::Draw;
use crate::world::SimulationWorld;
use crate::WornMask;

/// The state of the robe of a priest of the hero's god or of another's, `buc` before, after
/// his goodies: C's draws are two spellbooks and `rn2(2)`, which is `blessing`.
fn robe_after(coaligned: bool, buc: Buc, blessing: i64) -> Buc {
    let mut w = SimulationWorld::new_with_seed(5);
    let at = w.hero_coord();
    let priest = create_monster_record(M::ALIGNED_CLERIC, at, &mut w.rng.clone());
    let priest = w.arena.spawn_actor(priest);
    let mut epri = Epri::newepri(0);
    let god = crate::peace::alignment_type(w.hero_alignment()).signum();
    epri.shralign = if coaligned { god } else { (god + 2) % 3 - 1 } as i8;
    let m = &mut w.arena.actors[priest];
    (m.mon.epri, m.mon.ispriest) = (Some(epri), true);
    assert_eq!(w.p_coaligned(&w.arena.actors[priest]), coaligned);
    let robe = create_item_record(K::ROBE, ItemLocation::CarriedBy(priest), buc);
    let robe = w.arena.spawn_item(robe);
    w.arena.items[robe].obj.owornmask = WornMask::W_ARMC.bits();

    // SPBOOK_no_NOVEL: `rnd_class` over the spellbooks up to blank paper
    let books = ObjIdx::all().filter(|&i| w.objects.row(i).class == ItemClass::Spellbook);
    let books = books.take_while(|&i| i != K::SPE_NOVEL.obj_index());
    let sum = books.map(|i| i64::from(w.oc_prob_at(i))).sum();
    let book = [("rnd", sum, 1), ("rnd", 2, 1), ("rn2", 17, 1)];
    let draws = [&[("rn2", 3, 0)], &book[..], &book, &[("rn2", 2, blessing)]].concat();
    let draw = |(func, arg, result): (&str, i64, i64)| Draw {
        func: func.into(),
        args: vec![arg],
        result,
        site: String::new(),
    };
    w.attach_tape(draws.into_iter().map(draw).collect());
    w.priest_goodies(priest, &mut Vec::new());
    assert_eq!(w.tape_left(), 0);
    w.arena.items[robe].buc
}

// C: priest.c priestini
#[test]
fn a_priests_robe_is_uncursed_by_the_heros_god_and_cursed_by_another() {
    for before in [Buc::Cursed, Buc::Uncursed, Buc::Blessed] {
        assert_eq!(robe_after(true, before, 0), before);
        assert_eq!(robe_after(false, before, 0), before);
        assert_eq!(robe_after(false, before, 1), Buc::Cursed);
    }
    assert_eq!(robe_after(true, Buc::Cursed, 1), Buc::Uncursed);
    assert_eq!(robe_after(true, Buc::Blessed, 1), Buc::Blessed);
}
