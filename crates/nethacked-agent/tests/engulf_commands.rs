//! E2: `,` and `:` of a hero inside an engulfer, at the session (C hack.c
//! `pickup_checks`, pickup.c `pickup`, `query_objlist`, invent.c
//! `look_here`).

use nethacked_agent::{AgentSession, Command, PromptKind};
use nethacked_arena::{ActorId, ItemId, ItemLocation};
use nethacked_data::{create_monster_record, ItemKindId as K, MonsterSpeciesId as M, WornMask};
use nethacked_sim::{Buc, SimulationWorld};

#[path = "support/object_menus.rs"]
#[allow(dead_code)]
mod object_menus;
use object_menus::{ask, hero, new_object, said};
#[allow(dead_code)]
#[path = "../../nethacked-sim/tests/all/support/one_hero.rs"]
mod one_hero;

/// The hero just engulfed by a new `species`.
fn inside(species: M) -> (SimulationWorld, ActorId) {
    let mut w = hero();
    let rec = create_monster_record(species, w.hero_coord(), &mut nethacked_sim::default_rng());
    let mon = w.arena.spawn_actor(rec);
    w.set_ustuck(Some(mon));
    w.plight.uswallow = true;
    w.plight.uswldtim = 20;
    w.vision_recalc();
    (w, mon)
}

fn give(w: &mut SimulationWorld, mon: ActorId, kind: K) -> ItemId {
    new_object(w, kind, ItemLocation::CarriedBy(mon), Buc::Uncursed, 0)
}

fn session(w: SimulationWorld) -> AgentSession {
    AgentSession::new_with_world(w).unwrap()
}

#[test]
fn an_empty_engulfer_offers_its_tongue() {
    let (w, _) = inside(M::PURPLE_WORM);
    let lines = said(session(w).command(Command::Pickup, &[]));
    let tongue = [
        "You pick up the purple worm's tongue.",
        "But it's kind of slimy, so you drop it.",
    ];
    assert_eq!(lines, tongue);
}

/// What the engulfer carries is the pile; one object comes without a menu,
/// one it wears does not (pickup.c:968-970).
#[test]
fn the_pile_of_a_swallowed_hero_is_what_her_engulfer_carries() {
    let (mut w, fog) = inside(M::FOG_CLOUD);
    let dagger = give(&mut w, fog, K::DAGGER);
    let mut s = session(w);
    s.command(Command::Pickup, &[]);
    let pid = s.world().player_id;
    assert_eq!(
        s.world().arena.items[dagger].location,
        ItemLocation::CarriedBy(pid)
    );

    let (mut w, fog) = inside(M::FOG_CLOUD);
    let amulet = give(&mut w, fog, K::AMULET_OF_ESP);
    w.arena.items[amulet].obj.owornmask = WornMask::W_AMUL.bits();
    let p = ask(session(w).command(Command::Pickup, &[]));
    assert!(matches!(p.kind, PromptKind::Menu { .. }), "{p:?}");
}

#[test]
fn a_look_inside_lists_what_the_engulfer_carries() {
    let (w, _) = inside(M::FOG_CLOUD);
    let lines = session(w).look_here();
    let around = "You look around to see what is lying in the fog cloud's interior.";
    assert_eq!(lines, [around, "You see no objects here."]);

    let (mut w, worm) = inside(M::PURPLE_WORM);
    give(&mut w, worm, K::DAGGER);
    let lines = session(w).look_here();
    let around = "You look around to see what is lying in the purple worm's stomach.";
    assert_eq!(
        lines[..2],
        [around, "Contents of the purple worm's stomach:"]
    );
    assert_eq!(lines[3], "Swallowed Creatures");
}
