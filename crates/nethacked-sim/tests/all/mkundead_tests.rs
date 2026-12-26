//! Card R1: the swarms of undead of a cursed Bell of Opening and of the Book of the Dead.

#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/made.rs"]
mod support_made;
#[path = "support/walk.rs"]
mod walk;

use nethacked_arena::{ActorId, CorpseSpecies, ItemId};
use nethacked_core::ActionAst;
use nethacked_data::ItemKindId as K;
use nethacked_sim::mon_types::MmFlags;
use nethacked_sim::{Buc, GameEvent, SimulationWorld};
use nethacked_types::{BranchId, Coord};
use rand::SeedableRng;

use walk::{at, drop_at, give, room, HERO};

const HERE: Coord = Coord::new_unchecked(HERO.0, HERO.1);

/// The hero alone in a room of level 5 of Gehennom.
fn world(seed: u64) -> SimulationWorld {
    let mut w = room();
    w.rng = rand_chacha::ChaCha8Rng::seed_from_u64(seed);
    w.moveloop.debug_mongen = false; // else makemon makes nobody
    let hero = w.player_id;
    let hero = &mut w.arena.actors[hero];
    (hero.hp, hero.max_hp) = (200, 200);
    (w.current_branch, w.depth) = (BranchId::Gehennom, 5);
    w.vibrating_square = Some(at(6, 6));
    w
}

fn others(w: &SimulationWorld) -> Vec<ActorId> {
    let mons = w.fmon().into_iter();
    mons.filter(|&m| m != w.player_id).collect()
}

fn act(w: &mut SimulationWorld, action: ActionAst) -> Vec<String> {
    let line = |e: GameEvent| match e {
        GameEvent::LogMessage { text } => Some(text),
        _ => None,
    };
    let events = w.step_player_action(action);
    events.into_iter().filter_map(line).collect()
}

fn carried(w: &mut SimulationWorld, kind: K, buc: Buc) -> ItemId {
    let hero = w.player_id;
    let id = give(w, hero, kind);
    w.arena.items[id].buc = buc;
    id
}

// C: apply.c use_bell, mkroom.c mkundead
#[test]
fn a_cursed_bell_calls_the_undead_and_an_uncursed_one_does_not() {
    for seed in 0..20 {
        for (buc, spe) in [(Buc::Cursed, 3), (Buc::Uncursed, 3), (Buc::Cursed, 0)] {
            let mut w = world(seed);
            let bell = carried(&mut w, K::BELL_OF_OPENING, buc);
            w.arena.items[bell].enchantment = spe;
            act(&mut w, ActionAst::Apply(0));
            let swarm = buc == Buc::Cursed && spe > 0;
            assert_eq!(w.level.flags.graveyard, swarm, "{seed} {buc:?} {spe}");
            let undead = others(&w).into_iter();
            // a spent cursed bell may still bring a nymph
            let undead = undead.filter(|m| !w.arena.actors[*m].name.contains("nymph"));
            assert_eq!(undead.count() > 0, swarm, "{seed} {buc:?} {spe}");
        }
    }
}

// C: spell.c deadbook, its raise_dead
#[test]
fn a_cursed_book_raises_the_dead_with_an_adversary_at_times() {
    let mut liches = 0;
    for seed in 0..40 {
        let mut w = world(seed);
        carried(&mut w, K::SPE_BOOK_OF_THE_DEAD, Buc::Cursed);
        let said = act(&mut w, ActionAst::Read(0));
        assert!(said.iter().any(|s| s == "You raised the dead!"), "{said:?}");
        assert!(w.level.flags.graveyard && !others(&w).is_empty());
        let lich = |m: &ActorId| w.arena.actors[*m].name == "master lich";
        for m in others(&w).into_iter().filter(lich) {
            assert!(!w.arena.actors[m].is_peaceful);
            liches += 1;
        }
    }
    assert!((5..25).contains(&liches), "{liches} of 40");
}

// C: spell.c deadbook, a relic not prepared at the invocation position
#[test]
fn the_dead_rise_at_the_vibrating_square_when_a_relic_is_amiss() {
    let amiss = "You have a feeling that something is amiss...";
    for (bell, rise) in [(Buc::Uncursed, true), (Buc::Cursed, false)] {
        let mut w = world(7);
        support_made::stand_at_invocation(&mut w);
        w.vibrating_square = Some(HERE);
        w.scheduler.turn = 77;
        let book = carried(&mut w, K::SPE_BOOK_OF_THE_DEAD, Buc::Uncursed);
        carried(&mut w, K::CANDELABRUM_OF_INVOCATION, Buc::Uncursed);
        let bell = carried(&mut w, K::BELL_OF_OPENING, bell);
        w.arena.items[bell].obj.age = 76; // rung just now
        let bag = w.arena.items_carried_by(w.player_id);
        let book = bag.iter().position(|&i| i == book).expect("the book");
        let said = act(&mut w, ActionAst::Read(book));
        assert_eq!(said.iter().any(|s| s == amiss), rise, "{said:?}");
        assert_eq!(!others(&w).is_empty(), rise);
    }
}

// C: mkroom.c mkundead, `!revive(otmp, FALSE)`
#[test]
fn mkundead_revives_the_corpses_where_it_would_put_its_own() {
    for revive in [true, false] {
        let mut w = world(3);
        let around: Vec<Coord> = (-1..=1)
            .flat_map(|dx| (-1..=1).map(move |dy| (dx, dy)))
            .filter(|&d| d != (0, 0))
            .map(|(dx, dy)| at((HERO.0 as i32 + dx) as _, (HERO.1 as i32 + dy) as _))
            .collect();
        for &c in &around {
            newt_corpse(&mut w, c);
        }
        w.mkundead(HERE, revive, MmFlags::NO_MINVENT, &mut Vec::new());
        let mons = others(&w);
        let newts = mons
            .iter()
            .filter(|m| w.arena.actors[**m].name == "newt")
            .count();
        assert_eq!(newts, if revive { mons.len() } else { 0 });
        let left = around.iter().map(|&c| w.arena.items_at_floor(c).len());
        assert_eq!(left.sum::<usize>(), around.len() - newts);
        assert!(!mons.is_empty());
    }
}

fn newt_corpse(w: &mut SimulationWorld, c: Coord) {
    let id = drop_at(w, c, K::CORPSE);
    w.arena.items[id].corpse_species = Some(CorpseSpecies::Vanilla("NEWT".into()));
}
