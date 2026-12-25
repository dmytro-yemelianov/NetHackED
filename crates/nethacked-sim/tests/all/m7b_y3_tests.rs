//! Card Y3 of M7b: the repairs of the final review (GR31).

use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M};
use nethacked_sim::{ActionAst, Buc};

#[path = "support/asked.rs"]
mod asked;
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/walk.rs"]
mod walk;

use crate::y1_form_tests::pack_hero::{act, carry_spe, hero, index};
use walk::{at, spawn};

// C: artifact.c invoke_banish: `mtame = 0`
#[test]
fn a_tame_demon_who_withstands_the_banishing_is_a_pet_no_more() {
    let mut stayed = 0;
    for seed in 0..20 {
        let mut w = hero();
        let lord = spawn(&mut w, M::JUIBLEX, at(11, 5));
        (w.arena.actors[lord].tameness, w.arena.actors[lord].is_tame) = (10, true);
        w.role_id = Some(nethacked_data::RoleId::Priest);
        one_hero::dice(&mut w, seed);
        let bane = carry_spe(&mut w, K::ART_DEMONBANE, Buc::Uncursed, 0);
        let item = index(&w, bane);
        act(&mut w, ActionAst::Invoke(item));
        if let Some(m) = w.arena.actors.get(lord) {
            stayed += 1;
            assert!(!m.is_tame && m.tameness == 0 && !m.is_peaceful);
        }
    }
    assert!(stayed > 0, "one in two stays");
}
