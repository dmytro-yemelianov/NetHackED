//! Card R1 of M7b: what a role changes elsewhere, where no trace of the card goes.

use nethacked_arena::ItemId;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, RoleId, WornMask};
use nethacked_sim::{ActionAst, GameEvent, SimulationWorld};
use nethacked_types::{Alignment, Skill};

#[path = "support/aim.rs"]
mod aim;
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/walk.rs"]
mod walk;

use walk::{at, room, spawn, HERO};

fn room_of(role: RoleId) -> SimulationWorld {
    let mut w = room();
    w.role_id = Some(role);
    w
}

/// The lines of one blow of the hero at `species` beside her, which `prepare` changes first.
fn blow(
    w: &mut SimulationWorld,
    species: M,
    prepare: impl Fn(&mut nethacked_arena::ActorRecord),
    ac: i32,
) -> Vec<String> {
    let mon = spawn(w, species, at(HERO.0 + 1, HERO.1));
    let m = &mut w.arena.actors[mon];
    (m.hp, m.max_hp) = (100, 100);
    prepare(m);
    w.progress.uhitinc = 0;
    aim::aim_at(w, mon, ac);
    let c = w.arena.actors[mon].coord;
    let events = w.step_player_action(ActionAst::MeleeAttack(c));
    let lines = events.into_iter().filter_map(|e| match e {
        GameEvent::LogMessage { text } => Some(text),
        _ => None,
    });
    lines.collect()
}

// C: uhitm.c check_caitiff, which find_roll_to_hit calls
#[test]
fn a_knight_strikes_one_who_flees_and_is_a_caitiff() {
    let struck = |role, flees| {
        let mut w = room_of(role);
        let hero = w.player_id;
        w.arena.actors[hero].alignment = Alignment::Lawful;
        let lines = blow(&mut w, M::NEWT, |m| m.is_fleeing = flees, -60);
        lines[0].clone()
    };
    assert_eq!(struck(RoleId::Knight, true), "You caitiff!");
    assert_eq!(struck(RoleId::Knight, false), "You miss the newt.");
    assert_eq!(struck(RoleId::Healer, true), "You miss the newt.");
}

// C: uhitm.c find_roll_to_hit (`role_roll_penalty`), missum
#[test]
fn a_suit_makes_a_monk_miss() {
    let first = |role, seed| {
        let mut w = room_of(role);
        one_hero::dice(&mut w, seed);
        let hero = w.player_id;
        let suit = walk::give(&mut w, hero, K::LEATHER_ARMOR);
        w.setworn(Some(suit), WornMask::W_ARM);
        blow(&mut w, M::NEWT, |_| (), 12)[0].clone()
    };
    let mut hits = 0;
    for seed in 0..10 {
        // what hits another misses her for the suit; the rest misses her anyway
        let (healer, monk) = (first(RoleId::Healer, seed), first(RoleId::Monk, seed));
        let hit = healer.starts_with("You hit");
        match hit {
            true => assert_eq!(monk, "Your armor is rather cumbersome...", "{seed}"),
            false => assert_eq!(monk, "You miss the newt.", "{seed}"),
        }
        hits += u32::from(hit);
    }
    assert!((1..10).contains(&hits), "{hits} of 10");
}

// C: objnam.c xname, simple_typename (Japanese_item_name)
#[test]
fn a_samurai_has_her_own_names_of_things() {
    let names = |role| {
        let mut w = room_of(role);
        let id = w.mksobj(K::SHORT_SWORD, false, false);
        let of_type = w.simple_typename(K::SHORT_SWORD.obj_index());
        (w.xname_observe(id), of_type)
    };
    assert_eq!(
        names(RoleId::Samurai),
        ("wakizashi".into(), "wakizashi".into())
    );
    assert_eq!(
        names(RoleId::Knight),
        ("short sword".into(), "short sword".into())
    );
}

// C: mkobj.c mksobj_init
#[test]
fn the_first_splint_mail_of_a_samurai_is_lacquered() {
    let mail = |role, turn| {
        let mut w = room_of(role);
        w.scheduler.turn = turn;
        let id: ItemId = w.mksobj(K::SPLINT_MAIL, true, false);
        let mail = &w.arena.items[id];
        (mail.proofed, mail.obj.rknown)
    };
    assert_eq!(mail(RoleId::Samurai, 1), (true, true));
    assert_eq!(mail(RoleId::Samurai, 2), (false, false));
    assert_eq!(mail(RoleId::Knight, 1), (false, false));
}

// C: role.c role_init
#[test]
fn light_is_a_clerical_spell_of_a_priest() {
    let school = |role, book| room_of(role).spell_skilltype(book);
    assert_eq!(
        school(RoleId::Priest, K::SPE_LIGHT),
        Some(Skill::ClericSpell)
    );
    assert_eq!(
        school(RoleId::Wizard, K::SPE_LIGHT),
        Some(Skill::DivinationSpell)
    );
    assert_eq!(school(RoleId::Priest, K::SPE_DIG), Some(Skill::MatterSpell));
}
