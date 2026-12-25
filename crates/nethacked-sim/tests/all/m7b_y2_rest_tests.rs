//! Card Y2 of M7b: the small rests of M7b: a towel that wipes an engraving, a
//! mimic that is healed, a form that explodes at nothing and a hider that
//! chain lightning strikes. No trace goes there.

use nethacked_arena::MApType;
use nethacked_core::EngravingMedium;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M};
use nethacked_sim::spell::{Spell, KEEN};
use nethacked_sim::ActionAst;
use nethacked_sim::Buc;
use nethacked_types::{Direction, Locale};

#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/walk.rs"]
mod walk;

use crate::y1_form_tests::in_form;
use crate::y1_form_tests::pack_hero::{act, carry_spe, hero, index};
use walk::{at, spawn};

// C: engrave.c doengrave_sfx_item; weapon.c dry_a_towel
#[test]
fn a_wet_towel_that_wipes_out_a_message_dries() {
    let mut w = hero();
    let medium = EngravingMedium::Dust;
    let text = "x".into();
    act(&mut w, ActionAst::Engrave { text, medium });
    let towel = carry_spe(&mut w, K::TOWEL, Buc::Uncursed, 3);
    let wipe = |w: &mut _| {
        let item_index = index(w, towel);
        let text = "y".into();
        act(w, ActionAst::EngraveWith { item_index, text })
    };
    let said = wipe(&mut w);
    let place = |line: &str| said.iter().position(|l| l.contains(line));
    let (dries, wiped) = (place("dries"), place("You wipe out the message here."));
    assert!(dries.is_some() && dries < wiped, "{said:?}");
    assert_eq!(w.arena.items[towel].enchantment, 2);
}

// C: zap.c bhitm; mon.c mimic_hit_msg
#[test]
fn a_healed_mimic_is_a_more_vivid_thing() {
    for (locale, line) in [
        (
            Locale::En,
            "The boulder seems a more vivid gray than before.",
        ),
        (Locale::Uk, "сірого кольору, ніж раніше."),
    ] {
        let mut w = hero();
        w.set_locale(locale);
        let mimic = spawn(&mut w, M::GIANT_MIMIC, at(11, 5));
        let m = &mut w.arena.actors[mimic].mon;
        m.m_ap_type = MApType::Object;
        m.mappearance = u32::from(K::BOULDER.obj_index().c_otyp());
        knows(&mut w, K::SPE_HEALING, 1);
        let said = cast(&mut w, Direction::East);
        assert!(said.iter().any(|l| l.contains(line)), "{said:?}");
    }
}

/// She has the energy for `sp_id`, and cannot fail to cast it.
fn knows(w: &mut nethacked_sim::SimulationWorld, sp_id: K, sp_lev: u32) {
    let sp_know = KEEN;
    w.spells.spl_book = vec![Spell {
        sp_id,
        sp_lev,
        sp_know,
    }];
    (w.player_pw, w.player_max_pw) = (100, 100);
    w.role_id = Some(nethacked_data::RoleId::Wizard);
    w.wiz_level_change(30);
    one_hero::dice(w, 3);
}

fn cast(w: &mut nethacked_sim::SimulationWorld, dir: Direction) -> Vec<String> {
    let spell_index = 0;
    act(w, ActionAst::Cast { spell_index, dir })
}

// C: hack.c domove_fight_empty; uhitm.c explum
#[test]
fn a_sphere_that_attacks_thin_air_explodes_for_real() {
    let mut w = in_form(M::FREEZING_SPHERE, (30, 40));
    let near = spawn(&mut w, M::HILL_ORC, at(9, 5));
    (w.arena.actors[near].hp, w.arena.actors[near].max_hp) = (200, 200);
    let said = act(&mut w, ActionAst::MeleeAttack(at(11, 5)));
    assert!(w.arena.actors[near].hp < 200, "{said:?}");
    assert!(!w.hero.upolyd());
}

// C: spell.c cast_chain_lightning; mon.c wakeup
#[test]
fn chain_lightning_drives_a_hider_out() {
    let mut w = hero();
    let hider = spawn(&mut w, M::GIANT_BEETLE, at(11, 5));
    let m = &mut w.arena.actors[hider];
    (m.hp, m.max_hp, m.mon.mundetected) = (200, 200, true);
    m.mon.msleeping = true;
    knows(&mut w, K::SPE_CHAIN_LIGHTNING, 2);
    let said = cast(&mut w, Direction::None);
    let m = &w.arena.actors[hider];
    assert!(m.hp < 200 && !m.mon.mundetected, "{said:?}");
}
