//! `#dip` into a potion by the action API, where no trace goes: her hands,
//! what other armor covers, and the lines in Ukrainian. The traces `dip-*`
//! and `potion-*` (tests/oracle/magic/Q1.tsv) replay the rest.

use nethacked_data::ItemKindId as K;
use nethacked_sim::{ActionAst, Buc, SimulationWorld, WornMask};
use nethacked_types::Locale;

#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[allow(dead_code)]
#[path = "support/pack_hero.rs"]
mod pack_hero;

use pack_hero::{act, carry_spe, hero, index};

fn dip(w: &mut SimulationWorld, item_index: Option<usize>, potion: usize) -> Vec<String> {
    let potion = Some(potion);
    act(w, ActionAst::Dip { item_index, potion })
}

// C: potion.c potion_dip (hands_obj)
#[test]
fn a_hand_does_not_fit_into_a_bottle() {
    let mut w = hero();
    let potion = carry_spe(&mut w, K::POT_OIL, Buc::Uncursed, 0);
    let at = index(&w, potion);
    let said = dip(&mut w, None, at);
    let line = "You can't fit your hand into the mouth of the bottle!";
    assert_eq!(said, [line]);
    assert_eq!(w.scheduler.turn, 1, "it takes no time");
    w.set_locale(Locale::Uk);
    let said = dip(&mut w, None, at);
    assert_eq!(said, ["У горлечко пляшки не пролазить ваша рука!"]);
    assert!(w.arena.items.contains_key(potion));
}

// C: do_wear.c inaccessible_equipment
#[test]
fn a_covered_suit_is_not_dipped() {
    let mut w = hero();
    let mail = carry_spe(&mut w, K::RING_MAIL, Buc::Uncursed, 0);
    let cloak = carry_spe(&mut w, K::LEATHER_CLOAK, Buc::Uncursed, 0);
    let potion = carry_spe(&mut w, K::POT_WATER, Buc::Blessed, 0);
    w.setworn(Some(mail), WornMask::W_ARM);
    w.setworn(Some(cloak), WornMask::W_ARMC);
    let (suit, over, into) = (index(&w, mail), index(&w, cloak), index(&w, potion));
    let said = dip(&mut w, Some(suit), into);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(
        said[0].starts_with("You need to take off your "),
        "{said:?}"
    );
    assert!(said[0].contains(" to dip your "), "{said:?}");
    assert_eq!(w.arena.items[mail].buc, Buc::Uncursed);
    assert!(w.arena.items.contains_key(potion));
    dip(&mut w, Some(over), into);
    assert_eq!(w.arena.items[cloak].buc, Buc::Blessed);
    assert!(!w.arena.items.contains_key(potion));
}
