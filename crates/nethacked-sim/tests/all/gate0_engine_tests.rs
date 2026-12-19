//! M5b S1: the engine after the gate 0 review (GR9-1, GR9-5), against C.

use nethacked_sim::{ActionAst, Buc, Coord, SimulationWorld};
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

fn cursed_in_pack(w: &SimulationWorld) -> usize {
    let pack = w.arena.items_carried_by(w.player_id);
    pack.iter()
        .filter(|&&id| w.arena.items[id].buc == Buc::Cursed)
        .count()
}

/// An awake peaceful `name` three squares east of the hero.
fn peaceful_caster(name: &str) -> SimulationWorld {
    let mut w = one_hero::new(11);
    let hero = w.hero_coord();
    let at = Coord::new_unchecked(hero.x + 3, hero.y);
    let mon = w.spawn_monster_by_name(name, at).expect(name);
    let m = &mut w.arena.actors[mon];
    assert_eq!(m.coord, at, "{name} stands where the test wants it");
    (m.is_peaceful, m.is_tame, m.mon.msleeping) = (true, false, false);
    w
}

// C: monmove.c:894-905 dochug calls castmu(mtmp, a, FALSE, FALSE) for a
// monster that will not attack her; mcastu.c:157-164 castmu returns
// M_ATTK_MISS without casting when the spell is not undirected or is useless
// (CURSE_ITEMS is not MCF_INDIRECT; a peaceful caster never summons). Until
// C1 ports the undirected spells, that call casts nothing.
#[test]
fn a_peaceful_caster_near_the_hero_casts_nothing_undirected() {
    for name in ["demilich", "Archon"] {
        let mut w = peaceful_caster(name);
        let before = (cursed_in_pack(&w), w.arena.actors.len());
        w.take_entered_stubs();
        let mut casts = 0;
        for _ in 0..6 {
            w.step_player_action(ActionAst::Wait);
            casts += w
                .take_entered_stubs()
                .iter()
                .filter(|s| **s == "castmu")
                .count();
        }
        assert!(casts > 0, "{name} reaches the undirected castmu");
        let after = (cursed_in_pack(&w), w.arena.actors.len());
        assert_eq!(after, before, "{name}: nothing cursed, nothing summoned");
    }
}

// C: allmain.c:210-216 moveloop_core sets svc.context.mon_moving around the
// monsters' movemon loop and clears it after: it is off between commands.
#[test]
fn mon_moving_is_off_when_the_monsters_have_moved() {
    let mut w = peaceful_caster("jackal");
    w.attack.mon_moving = true;
    w.step_player_action(ActionAst::Wait);
    assert!(!w.attack.mon_moving);
}
