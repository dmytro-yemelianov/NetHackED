//! Q2: the markers M5b left, each ported where C calls it (C trap.c
//! `minstapetrify`, mon.c `vamp_stone`, dothrow.c `thitmonst`).

#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/walk.rs"]
mod walk;

use nethacked_arena::{ActorId, ActorSpecies, CorpseSpecies, ItemId, ItemLocation};
use nethacked_data::{create_item_record, ItemKindId as K, MonsterSpeciesId as M, WornMask};
use nethacked_sim::{ActionAst, Buc, GameEvent, SimulationWorld};
use nethacked_types::Direction;

use walk::{room, spawn};

fn lines(events: &[GameEvent]) -> Vec<String> {
    events
        .iter()
        .filter_map(|e| match e {
            GameEvent::LogMessage { text } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

/// The lit room of `walk`, the hero inside `species`, which has just
/// engulfed her.
fn inside(species: M) -> (SimulationWorld, ActorId) {
    let mut w = room();
    w.vision_recalc();
    let here = w.hero_coord();
    let mon = spawn(&mut w, species, here);
    w.set_ustuck(Some(mon));
    w.plight.uswallow = true;
    w.plight.uswldtim = 20;
    let hero = &mut w.arena.actors[w.player_id];
    (hero.hp, hero.max_hp) = (200, 200);
    (w, mon)
}

/// A cockatrice corpse in the hero's pack.
fn cockatrice_corpse(w: &mut SimulationWorld) -> ItemId {
    let at = ItemLocation::CarriedBy(w.player_id);
    let mut rec = create_item_record(K::CORPSE, at, Buc::Uncursed);
    rec.corpse_species = Some(CorpseSpecies::Vanilla("COCKATRICE".into()));
    w.arena.spawn_item(rec)
}

// C: dothrow.c:2283-2291 thitmonst; trap.c:3858 minstapetrify
#[test]
fn a_cockatrice_corpse_thrown_inside_an_animal_turns_it_to_stone() {
    let (mut w, worm) = inside(M::PURPLE_WORM);
    let at = ItemLocation::CarriedBy(w.player_id);
    let gloves = w
        .arena
        .spawn_item(create_item_record(K::LEATHER_GLOVES, at, Buc::Uncursed));
    w.setworn(Some(gloves), WornMask::W_ARMG);
    let corpse = cockatrice_corpse(&mut w);
    let item = w
        .arena
        .items_carried_by(w.player_id)
        .iter()
        .position(|c| *c == corpse);
    let events = w.step_player_action(ActionAst::Throw {
        item: item.unwrap(),
        dir: Some(Direction::East),
        count: None,
        shotlimit: None,
    });
    let said = lines(&events);
    assert!(
        w.arena.actors.get(worm).is_none_or(|m| m.hp == 0),
        "{said:?}"
    );
    assert!(!w.plight.uswallow, "{said:?}");
    // Don't leave a cockatrice corpse available in a statue
    assert!(w.arena.items.get(corpse).is_none(), "{said:?}");
    let here = w.arena.items_at_floor(w.hero_coord());
    let statue = here.iter().any(|&id| w.otyp(id) == Some(K::STATUE));
    assert!(statue, "{said:?}");
}

// C: mon.c:3766 vamp_stone, from trap.c minstapetrify
#[test]
fn a_shifted_vampire_rises_rather_than_turn_to_stone() {
    let mut w = room();
    w.vision_recalc();
    let at = walk::at(w.hero_coord().x + 2, w.hero_coord().y);
    let bat = spawn(&mut w, M::VAMPIRE_BAT, at);
    w.arena.actors[bat].mon.cham = Some(ActorSpecies::Vanilla("VAMPIRE".into()));
    let mut events = Vec::new();
    w.minstapetrify(bat, false, &mut events);
    let said = lines(&events);
    assert_eq!(said[0], "The lapidifying vampire bat drops to the floor!");
    assert_eq!(
        said.last().unwrap(),
        "A vampire rises from the floor with renewed agility!"
    );
    let m = &w.arena.actors[bat];
    assert_eq!(m.species, Some(ActorSpecies::Vanilla("VAMPIRE".into())));
    assert!(m.hp == m.max_hp && m.max_hp >= 10 && m.mon.cham.is_none());
}
