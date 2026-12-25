//! Card Y3 of M7a: what the final review found in the hero's steps, blows,
//! levels and spells (GR29-1 to GR29-8).

use nethacked_core::inventory::EncumbranceTier;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M};

use nethacked_sim::{ActionAst, Buc, GameEvent, SimulationWorld};
use nethacked_types::{Coord, Direction};

#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[allow(dead_code)]
#[path = "support/walk.rs"]
mod walk;

use crate::y1_form_tests::in_form;
use crate::y1_form_tests::pack_hero::{carry_spe, hero, lines};

const EAST: Coord = Coord::new_unchecked(11, 5);

/// The squares her blows and kicks of `events` went to.
fn swings(events: &[GameEvent]) -> Vec<(usize, usize)> {
    let swing = |e: &GameEvent| match e {
        GameEvent::BlowSwung { at, .. } | GameEvent::KickSwung { at } => Some((at.x, at.y)),
        _ => None,
    };
    events.iter().filter_map(swing).collect()
}

/// She carries just enough to be `tier`, with `hp` hit points.
fn loaded(w: &mut SimulationWorld, tier: EncumbranceTier, hp: (u32, u32)) {
    let ball = carry_spe(w, K::HEAVY_IRON_BALL, Buc::Uncursed, 0);
    while w.hero_encumbrance() < tier {
        w.arena.items[ball].weight += 10;
    }
    assert_eq!(w.hero_encumbrance(), tier);
    let you = &mut w.arena.actors[w.player_id];
    (you.hp, you.max_hp) = hp;
}

// C: hack.c carrying_too_much, wtcap > SLT_ENCUMBER
#[test]
fn a_wounded_hero_who_is_stressed_has_no_stamina() {
    use EncumbranceTier::{Burdened, Stressed};
    let (own, troll) = (hero(), in_form(M::TROLL, (40, 40)));
    for (base, tier, hp, stops) in [
        (&own, Stressed, (9, 20), true),
        (&own, Stressed, (10, 20), false),
        (&own, Stressed, (9, 9), false),
        (&own, Burdened, (9, 20), false),
        (&troll, Stressed, (4, 40), true),
        (&troll, Stressed, (5, 40), false),
    ] {
        for action in [
            ActionAst::Move(Direction::East),
            ActionAst::MeleeAttack(EAST),
        ] {
            let mut w = base.clone();
            loaded(&mut w, tier, hp);
            let events = w.step_player_action(action);
            let said = lines(&events);
            let tired = said
                .iter()
                .any(|l| l == "You don't have enough stamina to move.");
            assert_eq!(tired, stops, "{tier:?} {hp:?} {said:?}");
            let moved = w.hero_coord() == EAST || !swings(&events).is_empty();
            assert_eq!(moved, !stops, "{tier:?} {hp:?} {said:?}");
        }
    }
}
