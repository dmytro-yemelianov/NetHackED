//! What the hero sees up close as she walks (C `display.c`
//! `see_nearby_objects`, called by `dungeon.c` `u_on_newpos`, and the part of
//! `map_object` that observes): the top object of every near pile.

use nethacked_arena::{ItemId, ItemLocation};
use nethacked_core::Reply;
use nethacked_data::{ItemKindId as K, RoleId};
use nethacked_sim::{ActionAst, Buc, Coord, Direction, SimulationWorld, Tile};

#[path = "support/pack_hero.rs"]
mod pack_hero;
use pack_hero::{act, carry_spe, hero, index, new_object};
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

fn at(x: usize, y: usize) -> Coord {
    Coord::new_unchecked(x, y)
}

/// The hero of `pack_hero`, at (10, 5), on a floor that goes on to the east.
fn walker() -> SimulationWorld {
    let mut w = hero();
    for (x, y) in (8..=24).flat_map(|x| (3..=7).map(move |y| (x, y))) {
        w.level.set_tile(at(x, y), Tile::Room);
    }
    w
}

/// An object on the floor that nobody has looked at.
fn lay(w: &mut SimulationWorld, kind: K, c: Coord) -> ItemId {
    let id = new_object(w, kind, ItemLocation::Floor(c), Buc::Uncursed, 0);
    w.arena.items[id].obj.dknown = false;
    id
}

fn east(w: &mut SimulationWorld, steps: usize) {
    for _ in 0..steps {
        let from = w.hero_coord();
        act(w, ActionAst::Move(Direction::East));
        assert_eq!(w.hero_coord(), at(from.x + 1, from.y), "she steps");
    }
}

fn seen(w: &SimulationWorld, id: ItemId) -> bool {
    w.arena.items[id].obj.dknown
}

fn call_floor(w: &mut SimulationWorld, c: Coord, name: &str) -> Vec<String> {
    let name = name.into();
    act(w, ActionAst::CallFloor { name, at: Some(c) })
}

#[test]
fn what_she_walks_past_can_be_called_from_afar() {
    let mut w = walker();
    let ring = lay(&mut w, K::RIN_ADORNMENT, at(11, 6));
    w.update_memory();
    assert!(!seen(&w, ring), "she has not moved: the map shows it only");
    east(&mut w, 5);
    assert!(seen(&w, ring) && w.oc_encountered(K::RIN_ADORNMENT));
    let asks = w.namefloorobj_prompt(Some(at(11, 6))).unwrap();
    assert!(
        asks.starts_with("Call a") && asks.ends_with(" ring:"),
        "{asks}"
    );
    assert!(call_floor(&mut w, at(11, 6), "x").is_empty());
    assert_eq!(w.oc_uname(K::RIN_ADORNMENT), Some("x"));
}

#[test]
fn the_top_of_a_pile_is_seen_and_nothing_under_it() {
    let mut w = walker();
    let under = [
        K::RIN_HUNGER,
        K::RIN_CONFLICT,
        K::WAN_COLD,
        K::WAN_FIRE,
        K::SCR_FIRE,
    ]
    .map(|kind| lay(&mut w, kind, at(11, 5)));
    let top = lay(&mut w, K::WAN_SLEEP, at(11, 5));
    east(&mut w, 1);
    assert!(seen(&w, top));
    assert!(under.iter().all(|id| !seen(&w, *id)), "only the top one");
    assert!(w
        .namefloorobj_prompt(None)
        .is_some_and(|p| p.ends_with(" wand:")));
}

/// C's knight's jump with the corners cut: `distu <= 6`.
#[test]
fn only_what_is_near_is_seen() {
    let mut w = walker();
    // from (11, 5), where she steps to
    let near = [at(13, 5), at(13, 6), at(12, 3), at(9, 4)];
    let far = [at(14, 5), at(13, 7), at(13, 3), at(9, 3)];
    let near = near.map(|c| lay(&mut w, K::WAN_SLEEP, c));
    let far = far.map(|c| lay(&mut w, K::WAN_SLEEP, c));
    east(&mut w, 1);
    assert_eq!(near.map(|id| seen(&w, id)), [true; 4]);
    assert_eq!(far.map(|id| seen(&w, id)), [false; 4]);
}

/// `\` tells a type she only knows of (`*`) from one she has met.
#[test]
fn a_known_weapon_she_passes_loses_its_star() {
    let mut w = walker();
    w.knows_role(RoleId::Valkyrie);
    lay(&mut w, K::KATANA, at(12, 6));
    let katana = |w: &mut SimulationWorld| {
        let lines = w.dodiscovered();
        let line = lines.iter().find(|l| l.text().contains("katana"));
        line.unwrap().text().to_string()
    };
    assert_eq!(katana(&mut w), "* katana (samurai sword)");
    east(&mut w, 1);
    assert_eq!(katana(&mut w), "  katana (samurai sword)");
}

/// C's `cansee` is still that of the square she leaves (`vision_recalc` comes
/// after `u_on_newpos`): in the dark, what a step brings next to her is seen
/// by the step after it. A potion the map shows as "some potion" is seen at
/// once, as the map is drawn (`map_object`).
#[test]
fn in_the_dark_she_sees_an_object_one_step_later() {
    let mut w = walker();
    w.level.is_dark = true;
    w.level.lit = None; // no grid of light: the whole level is dark
    let sword = lay(&mut w, K::KATANA, at(12, 6));
    let potion = lay(&mut w, K::POT_BOOZE, at(12, 4));
    east(&mut w, 1);
    assert_eq!((seen(&w, sword), seen(&w, potion)), (false, true));
    east(&mut w, 1);
    assert!(seen(&w, sword));
}

#[test]
fn a_blind_or_hallucinating_hero_sees_nothing_up_close() {
    for blind in [true, false] {
        let mut w = walker();
        let ids = [K::RIN_ADORNMENT, K::POT_BOOZE].map(|kind| lay(&mut w, kind, at(11, 6)));
        let transient = &mut w.hero.afflictions.transient;
        if blind {
            transient.blinded = 50;
        } else {
            transient.hallucinating = 50;
        }
        east(&mut w, 2);
        assert_eq!(ids.map(|id| seen(&w, id)), [false; 2], "blind: {blind}");
        // her senses come back: only a move makes her look again, but for the
        // potion that the map shows
        let transient = &mut w.hero.afflictions.transient;
        (transient.blinded, transient.hallucinating) = (0, 0);
        let potion = w.arena.items_at_floor(at(11, 6))[0];
        act(&mut w, ActionAst::Search);
        assert_eq!(ids.map(|id| seen(&w, id)), [false, potion == ids[1]]);
        east(&mut w, 1);
        assert!(seen(&w, potion));
    }
}

/// The map shows a potion, a gem or a spellbook she has not seen as its class
/// alone; near her it becomes what it is (`map_object`), from afar it does not.
#[test]
fn the_map_shows_an_unseen_potion_as_some_potion() {
    let kinds = [K::POT_BOOZE, K::RUBY, K::WORTHLESS_RED_GLASS, K::SPE_SLEEP];
    for kind in kinds {
        let mut w = walker();
        let (far, near) = (lay(&mut w, kind, at(14, 5)), lay(&mut w, kind, at(12, 5)));
        w.update_memory();
        let gray = 7; // CLR_GRAY, objects.h GENERIC
        assert_eq!((seen(&w, far), seen(&w, near)), (false, true));
        let color = w.oc_color(kind);
        let shown = |w: &SimulationWorld, x| w.remembered_glyph(at(x, 5)).unwrap().1;
        assert_eq!((shown(&w, 14), shown(&w, 12)), (gray, color), "{kind:?}");
        // two steps bring her near the other one
        east(&mut w, 2);
        assert!(seen(&w, far));
        assert_eq!(shown(&w, 14), color);
    }
    // the types C shows at once: a stone, the book of the dead, a novel
    for kind in [K::LUCKSTONE, K::SPE_NOVEL, K::SPE_BOOK_OF_THE_DEAD] {
        let mut w = walker();
        let id = lay(&mut w, kind, at(12, 5));
        w.update_memory();
        assert!(!seen(&w, id), "{kind:?}");
        east(&mut w, 1);
        assert!(seen(&w, id), "{kind:?}");
    }
}

/// A teleport within the level looks from the old square too (`teleds`): what
/// lies at the landing place is seen when she moves on.
#[test]
fn a_teleport_shows_the_potions_there_and_a_step_the_rest() {
    let mut w = walker();
    let scroll = carry_spe(&mut w, K::SCR_TELEPORTATION, Buc::Blessed, 0);
    let from = w.hero_coord();
    w.level.rooms = SimulationWorld::new_with_seed(5).level.rooms;
    let rooms: Vec<Coord> = w.level.rooms.iter().map(|r| r.center()).collect();
    // the hero sees along the whole floor now (S1): cut it where C's eight
    // squares of the old test ended, so that no landing place is in her sight
    for (x, y) in (19..=24).flat_map(|x| (3..=7).map(move |y| (x, y))) {
        w.level.set_tile(at(x, y), Tile::Stone);
    }
    let next_to = |c: Coord| at(c.x, c.y + 1);
    let mut laid = Vec::new();
    for &c in &rooms {
        w.level.set_tile(c, Tile::Room);
        for c in [next_to(c), at(c.x + 1, c.y)] {
            w.level.set_tile(c, Tile::Room);
        }
        let ring = lay(&mut w, K::RIN_ADORNMENT, next_to(c));
        let potion = lay(&mut w, K::POT_BOOZE, at(c.x + 1, c.y));
        laid.push((c, ring, potion));
    }
    let item = index(&w, scroll);
    act(&mut w, ActionAst::Read(item));
    // a blessed scroll asks for the place
    let far = |c: &&Coord| c.chebyshev_distance(from) > 8;
    let goal = *rooms.iter().find(far).expect("a far room");
    act(&mut w, ActionAst::Answer(Reply::Position(goal)));
    let to = w.hero_coord();
    assert!(
        to.chebyshev_distance(from) > 8,
        "out of her old sight: {to:?}"
    );
    let (_, ring, potion) = *laid.iter().find(|(c, ..)| *c == to).unwrap();
    assert_eq!((seen(&w, ring), seen(&w, potion)), (false, true));
    act(&mut w, ActionAst::Move(Direction::East));
    assert!(seen(&w, ring));
}

/// Changing places with a pet is a step; a peaceful monster who refuses puts
/// the hero back on her square, and she looks round there (`domove_core`'s
/// last `u_on_newpos`).
#[test]
fn a_swap_is_a_step_and_so_is_a_refused_one() {
    let mut w = walker();
    let kitten = w.spawn_monster_by_name("kitten", at(11, 5)).unwrap();
    w.arena.actors.get_mut(kitten).unwrap().is_tame = true;
    let ring = lay(&mut w, K::RIN_ADORNMENT, at(13, 5));
    east(&mut w, 1);
    assert!(seen(&w, ring));

    let mut refused = 0;
    for seed_draws in 0..20 {
        let mut w = walker();
        (0..seed_draws).for_each(|_| {
            w.rn2(7);
        });
        let keeper = w.spawn_monster_by_name("shopkeeper", at(11, 5)).unwrap();
        w.arena.actors.get_mut(keeper).unwrap().is_peaceful = true;
        w.arena.actors.get_mut(keeper).unwrap().mon.isshk = true; // mundisplaceable
        let ring = lay(&mut w, K::RIN_ADORNMENT, at(9, 5));
        let said = act(&mut w, ActionAst::Move(Direction::East));
        assert_eq!(w.hero_coord(), at(10, 5));
        let swap = said.iter().any(|l| l.contains("doesn't want to swap"));
        assert_eq!(seen(&w, ring), swap, "{said:?}");
        refused += usize::from(swap);
    }
    assert!(refused > 0);
}
