//! M5b S1: the engine after the gate 0 review (GR9-1, GR9-5), against C.

use nethacked_sim::{ActionAst, Buc, Coord, GameEvent, SimulationWorld};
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
    let mut w = one_hero::new(12);
    let hero = w.hero_coord();
    // a lit floor from her to it, whatever the room she stands in
    for x in hero.x + 1..=hero.x + 3 {
        let c = Coord::new_unchecked(x, hero.y);
        w.level.set_tile(c, nethacked_types::Tile::Room);
        if let Some(lit) = w.level.lit.as_mut() {
            lit[x][hero.y] = true;
        }
    }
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
// (CURSE_ITEMS is not MCF_INDIRECT; a peaceful caster never summons,
// mcastu.c:918). What it may cast is HASTE_SELF, once; a cast sets mspec_used
// (mcastu.c:184) and says "casts a spell" (mcastu.c:217).
#[test]
fn a_peaceful_caster_near_the_hero_casts_nothing_undirected() {
    for name in ["demilich", "Archon"] {
        let mut w = peaceful_caster(name);
        let hero = w.hero_coord();
        let at = Coord::new_unchecked(hero.x + 3, hero.y);
        let mon = (w.fmon().into_iter())
            .find(|&m| w.arena.actors[m].coord == at)
            .expect(name);
        // no random monsters: what comes is summoned
        w.moveloop.debug_mongen = true;
        let before = (cursed_in_pack(&w), w.arena.actors.len());
        let mut casts = 0;
        for _ in 0..6 {
            w.arena.actors[mon].mspec_used = 0;
            let events = w.step_player_action(ActionAst::Wait);
            let said = events.iter().any(
                |e| matches!(e, GameEvent::LogMessage { text } if text.contains("casts a spell")),
            );
            assert_eq!(said, w.arena.actors[mon].mspec_used != 0, "{name}");
            casts += usize::from(said);
        }
        assert_eq!(casts, 1, "{name} hastes itself, once");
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
