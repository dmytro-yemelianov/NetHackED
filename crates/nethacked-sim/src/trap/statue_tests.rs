//! Statues that come to life, against C trap.c, and the saddle of a dead
//! steed.

use nethacked_arena::{ActorId, ActorSex, Eshk, ItemId, ItemLocation, SavedMonsterTraits};
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, Prop, RoleId};
use nethacked_dungeon::room::{rtype::SHOPBASE, ROOMOFFSET};
use nethacked_types::{Coord, TrapType, CORPSTAT_FEMALE, CORPSTAT_HISTORIC};

use super::roll_tests::{c, hall, lay};
use super::statue::{Animate, NotAnimated};
use super::tests::{monster, said};
use crate::mkobj::CorpstatFlags;
use crate::world::SimulationWorld;

const EAST: (usize, usize) = (21, 10);

fn statue(w: &mut SimulationWorld, m: M, spe: i8) -> ItemId {
    let (ptr, at) = (w.species_index(m), c(EAST.0, EAST.1));
    let flags = CorpstatFlags { init: false, spe };
    w.mkcorpstat(K::STATUE, None, ptr, Some(at), flags)
}

/// A statue of a monster that was `m`, with what it was.
fn petrified(w: &mut SimulationWorld, m: M, was: impl Fn(&mut SimulationWorld, ActorId)) -> ItemId {
    let mon = monster(w, m, c(25, 15));
    was(w, mon);
    let saved = SavedMonsterTraits::from_actor(&w.arena.actors[mon], 1);
    w.mongone(mon, &mut Vec::new());
    let id = statue(w, m, 0);
    w.arena.items[id].saved_monster_traits = Some(Box::new(saved));
    id
}

fn animate(
    w: &mut SimulationWorld,
    id: ItemId,
    cause: Animate,
) -> (Result<ActorId, NotAnimated>, Vec<String>) {
    let mut events = Vec::new();
    let ret = w.animate_statue(id, c(EAST.0, EAST.1), cause, &mut events);
    assert_eq!(ret.is_err(), w.arena.items.get(id).is_some());
    (ret, said(&events).into_iter().map(String::from).collect())
}

fn species(w: &SimulationWorld, mon: ActorId) -> M {
    w.mdat(mon).and_then(|d| d.id).unwrap()
}

// C: trap.c:813-852 animate_statue
#[test]
fn the_hero_reads_how_a_statue_comes_to_life() {
    use Animate::{Normal, Shatter, Spell};
    for (m, cause, blind, line) in [
        (M::NEWT, Normal, 0, "You find a newt posing as a statue."),
        (
            M::NEWT,
            Normal,
            50,
            "You find something posing as a statue.",
        ),
        (
            M::NEWT,
            Shatter,
            0,
            "Instead of shattering, the statue of a newt suddenly comes to life!",
        ),
        (
            M::NEWT,
            Shatter,
            50,
            "Instead of shattering, a statue suddenly disappears!",
        ),
        (
            M::GNOME_ZOMBIE,
            Spell,
            0,
            "The statue of a gnome zombie moves!",
        ),
        (
            M::CLAY_GOLEM,
            Spell,
            0,
            "The statue of a clay golem turns into flesh!",
        ),
        (M::NEWT, Spell, 50, "The statue of a newt disappears!"),
    ] {
        let mut w = hall();
        w.hero.afflictions.transient.blinded = blind;
        let id = statue(&mut w, m, 0);
        let (mon, lines) = animate(&mut w, id, cause);
        assert_eq!(lines, [line]);
        let made = species(&w, mon.unwrap());
        let golem = m == M::CLAY_GOLEM;
        assert_eq!(made, if golem { M::FLESH_GOLEM } else { m });
        let marked = w.level.remembered_unseen.contains(&c(EAST.0, EAST.1));
        assert_eq!(marked, blind != 0 && cause == Normal);
    }
    let mut w = hall();
    w.hero.afflictions.transient.hallucinating = 50;
    let id = statue(&mut w, M::NEWT, 0);
    let (_, lines) = animate(&mut w, id, Normal);
    assert!(lines[0].ends_with(" suddenly seems more animated."));
}

// C: trap.c:736-800 animate_statue; read.c:3112 cant_revive
#[test]
fn a_statue_of_who_may_not_live_gives_another() {
    for (m, becomes) in [
        (M::ALIGNED_CLERIC, M::HUMAN_ZOMBIE),
        (M::LONG_WORM_TAIL, M::LONG_WORM),
    ] {
        let mut w = hall();
        let id = statue(&mut w, m, 0);
        let mon = animate(&mut w, id, Animate::Normal).0.unwrap();
        assert_eq!(species(&w, mon), becomes);
    }
    // a unique one, and the guard of another role's quest
    for m in [M::MEDUSA, M::STUDENT] {
        for protected in [false, true] {
            let mut w = hall();
            let p = w.hero_props.get_mut(Prop::ProtFromShapeChangers);
            p.intrinsic = u32::from(protected) << 26;
            let id = statue(&mut w, m, 0);
            let mon = animate(&mut w, id, Animate::Normal).0.unwrap();
            let shape = if protected { M::DOPPELGANGER } else { m };
            assert_eq!(species(&w, mon), shape);
            assert_eq!(w.arena.actors[mon].mon.cham.is_some(), !protected);
        }
    }
}

// C: trap.c:757-812, 880-886 animate_statue
#[test]
fn who_was_petrified_comes_back_with_its_name_and_goods() {
    for cause in [Animate::Shatter, Animate::Spell] {
        let mut w = hall();
        let id = petrified(&mut w, M::DWARF, |w, mon| {
            w.set_mtame(mon, 20);
            w.arena.actors[mon].is_peaceful = true;
            w.arena.actors[mon].max_hp = 33;
        });
        w.arena.items[id].obj.oname = Some("Gimli".into());
        let axe = w.mksobj(K::AXE, false, false);
        w.arena.set_location(axe, ItemLocation::InContainer(id));
        let mon = animate(&mut w, id, cause).0.unwrap();
        let m = &w.arena.actors[mon];
        assert_eq!((m.max_hp, m.hp), (33, 33));
        assert_eq!(m.mon.mgivenname.as_deref(), Some("Gimli"));
        // a trap always releases a hostile monster
        assert!(cause == Animate::Spell || m.tameness == 0 && !m.is_peaceful);
        assert_eq!(w.minvent(mon), [axe]);
    }
    let mut w = hall();
    let id = statue(&mut w, M::DWARF, CORPSTAT_FEMALE);
    let mon = animate(&mut w, id, Animate::Normal).0.unwrap();
    assert_eq!(w.arena.actors[mon].sex, Some(ActorSex::Female));
}

// C: trap.c:802-808 animate_statue, 906-932 activate_statue_trap
#[test]
fn a_statue_trap_goes_on_past_a_unique_one_that_fails() {
    let at = c(EAST.0, EAST.1);
    let mut w = hall();
    let newt = statue(&mut w, M::NEWT, 0);
    let dead = |w: &mut SimulationWorld, mon: ActorId| w.arena.actors[mon].max_hp = 0;
    let medusa = petrified(&mut w, M::MEDUSA, dead);
    let saved = &mut w.arena.items[medusa].saved_monster_traits;
    saved.as_mut().unwrap().actor.max_hp = 0;
    w.level
        .traps
        .insert(at, nethacked_types::TrapRecord::new(TrapType::Statue, at));
    let mut events = Vec::new();
    let mon = w.activate_statue_trap(Some(at), at, false, &mut events);
    assert_eq!(species(&w, mon.unwrap()), M::NEWT);
    assert_eq!(said(&events), ["You find a newt posing as a statue."]);
    assert_eq!(w.arena.items_at_floor(at), [medusa]);
    assert!(w.arena.items.get(newt).is_none() && w.trap_at(at).is_none());
    // one that is not unique ends the search
    let mut w = hall();
    statue(&mut w, M::NEWT, 0);
    let jackal = petrified(&mut w, M::JACKAL, dead);
    let saved = &mut w.arena.items[jackal].saved_monster_traits;
    saved.as_mut().unwrap().actor.max_hp = 0;
    let mon = w.activate_statue_trap(None, at, false, &mut Vec::new());
    assert!(mon.is_none() && w.arena.items_at_floor(at).len() == 2);
}

// C: trap.c:867-878 animate_statue
#[test]
fn an_archeologist_feels_for_a_historic_statue() {
    let gone = "that the historic statue is now gone.";
    for (monsters, how, record) in [(false, "guilty", -1), (true, "regret", 0)] {
        let mut w = hall();
        w.role_id = Some(RoleId::Archaeologist);
        w.attack.mon_moving = monsters;
        w.alignment_record = 5;
        let id = statue(&mut w, M::NEWT, CORPSTAT_HISTORIC);
        let (_, lines) = animate(&mut w, id, Animate::Shatter);
        assert_eq!(lines[1], format!("You feel {how} {gone}"));
        assert_eq!(w.alignment_record, 5 + record);
    }
}

// C: trap.c:389 mk_trap_statue
#[test]
fn a_statue_trap_is_made_with_its_statue() {
    let mut w = hall();
    let at: Coord = c(40, 10);
    assert!(w.maketrap(at, TrapType::Statue, &mut Vec::new()));
    let pile = w.arena.items_at_floor(at);
    assert_eq!(pile.len(), 1);
    assert_eq!(w.otyp(pile[0]), Some(K::STATUE));
    assert!(w.corpsenm(pile[0]).is_some());
    let mut others = w.arena.actors.iter().filter(|(id, _)| *id != w.player_id);
    assert!(others.all(|(_, m)| m.is_dead), "the model is gone");
}

// C: trap.c:936-967 keep_saddle_with_steedcorpse
#[test]
fn the_saddle_lies_by_the_corpse_of_the_steed() {
    let mut w = hall();
    let mon = monster(&mut w, M::PONY, c(25, 15));
    let mid = w.arena.actors[mon].mon.m_id;
    let saved = SavedMonsterTraits::from_actor(&w.arena.actors[mon], 1);
    let corpse = lay(&mut w, K::CORPSE, c(30, 10));
    w.arena.items[corpse].saved_monster_traits = Some(Box::new(saved));
    let saddle = lay(&mut w, K::SADDLE, c(20, 10));
    let pile = [lay(&mut w, K::DART, c(30, 10)), corpse];
    assert!(!w.keep_saddle_with_steedcorpse(mid + 1, &pile, saddle));
    assert!(w.keep_saddle_with_steedcorpse(mid, &pile, saddle));
    assert_eq!(w.arena.items_at_floor(c(30, 10))[0], saddle);
    // a corpse in a sack is found, but it has no place
    let sack = lay(&mut w, K::SACK, c(31, 10));
    w.arena
        .set_location(corpse, ItemLocation::InContainer(sack));
    assert!(w.keep_saddle_with_steedcorpse(mid, &[sack], saddle));
    assert_eq!(w.arena.items_at_floor(c(30, 10))[0], saddle);
}

// C: trap.c:856-866 animate_statue: she pays for a statue she breaks, not for
// one that a monster breaks or that was a trap
#[test]
fn the_shop_charges_for_a_statue_that_the_hero_wakes() {
    for (cause, monsters, no_charge, pays) in [
        (Animate::Shatter, false, false, true),
        (Animate::Shatter, true, false, false),
        (Animate::Shatter, false, true, false),
        (Animate::Normal, false, false, false),
    ] {
        let mut w = hall();
        let shk = monster(&mut w, M::SHOPKEEPER, c(70, 5));
        let mut eshk = Eshk::neweshk(w.arena.actors[shk].mon.m_id);
        eshk.shoproom = ROOMOFFSET as i8;
        eshk.shoplevel = w.u_uz();
        w.level.flags.has_shop = true;
        let m = &mut w.arena.actors[shk];
        (m.mon.isshk, m.is_peaceful) = (true, true);
        m.mon.eshk = Some(eshk);
        let rooms = w.level.rooms.clone();
        w.level.sq.clear();
        w.level.set_rooms(rooms);
        w.level.rooms[0].rtype = SHOPBASE;
        w.level.rooms[0].resident = Some(shk);
        w.move_update(false);
        w.attack.mon_moving = monsters;
        let id = statue(&mut w, M::NEWT, 0);
        w.arena.items[id].obj.no_charge = no_charge;
        let (_, lines) = animate(&mut w, id, cause);
        let owes = lines.iter().any(|l| l.starts_with("You owe "));
        assert_eq!(owes, pays, "{cause:?} {monsters} {no_charge}: {lines:?}");
    }
}
