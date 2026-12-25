//! The rows of gate 1's review (GR19): what C does where a done port left it
//! out. The lines and the draws are C's.

use nethacked_arena::{ActorId, ItemId, ItemLocation};
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, Prop, WornMask};
use nethacked_i18n::Locale;
use nethacked_types::{BranchId, Buc, Coord, Tile, TrapType};
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

use super::pit_tests::turns_into;
use super::tests::{monster, said, tape, world};
use crate::actions::stairs::Arrival;
use crate::dig::check::DigBy;
use crate::end::EndHow;
use crate::events::GameEvent;
use crate::mon_types::MTrap;
use crate::mtrap::mintrapflags::{FORCETRAP, NO_TRAP_FLAGS};
use crate::oracle::Draw;
use crate::question::TeleportAfter;
use crate::world::SimulationWorld;

fn put(w: &mut SimulationWorld, kind: K, to: ItemLocation) -> ItemId {
    let id = w.mksobj(kind, false, false);
    w.arena.items[id].buc = Buc::Uncursed;
    w.arena.set_location(id, to);
    id
}

fn count(events: &[GameEvent], line: &str) -> usize {
    said(events).iter().filter(|l| **l == line).count()
}

// GR19-1. C: trap.c:1797 trapeffect_fire_trap, zap.c:5997 destroy_items
#[test]
fn fire_that_kills_a_monster_still_draws_for_its_things() {
    let (mut w, east) = world();
    w.maketrap(east, TrapType::Fire, &mut Vec::new());
    let golem = monster(&mut w, M::PAPER_GOLEM, east); // no corpse, no draws
    let draw = |func: &str, args: &[i64], result| Draw {
        func: func.into(),
        args: args.into(),
        result,
        site: "test trap.c:0".into(),
    };
    // the damage; burnarmor hits the body; destroy_items
    let draws = [
        draw("d", &[2, 4], 4),
        draw("rn2", &[5], 1),
        draw("rn2", &[5], 0),
    ];
    w.attach_tape(draws.into());
    let done = w.mintrap(golem, FORCETRAP, &mut Vec::new());
    assert_eq!((done, w.tape_left()), (MTrap::Killed, 0));
}

// GR19-2. C: dig.c:791 digactualhole, spoteffects(FALSE)
#[test]
fn who_falls_through_her_own_hole_looks_once() {
    let (mut w, _) = world();
    let mut e = Vec::new();
    let above = w.hero_coord();
    w.goto_level_below(&mut e);
    let floor: Vec<Coord> = (1..80)
        .flat_map(|x| (0..21).map(move |y| Coord::new_unchecked(x, y)))
        .filter(|c| w.level.get_tile(*c) != &Tile::Stone)
        .collect();
    w.level.traps.clear();
    for c in floor {
        for id in w.arena.items_at_floor(c) {
            w.arena.items.remove(id);
        }
        put(&mut w, K::DAGGER, ItemLocation::Floor(c));
    }
    w.goto_level_by(BranchId::DungeonsOfDoom, 1, Arrival::default(), &mut e);
    w.arena.actors[w.player_id].coord = above;
    let mut e = Vec::new();
    w.digactualhole(above, DigBy::You, TrapType::Hole, &mut e);
    assert_eq!(w.depth, 2);
    assert_eq!(count(&e, "You see here a dagger."), 1, "{:?}", said(&e));
}

/// A blow after a blow at a newt east of her, until one takes it over
/// `typ`, set beyond it, off the level.
fn knocked_off(typ: TrapType, blow: impl Fn(&mut SimulationWorld, ActorId, &mut Vec<GameEvent>)) {
    let gone = (0..400).any(|seed| {
        let (mut w, east) = world();
        w.rng = ChaCha8Rng::seed_from_u64(seed);
        let beyond = Coord::new_unchecked(east.x + 1, east.y);
        w.level.set_tile(beyond, Tile::Room);
        w.maketrap(beyond, typ, &mut Vec::new());
        let newt = monster(&mut w, M::NEWT, east);
        let m = &mut w.arena.actors[newt];
        (m.hp, m.max_hp, m.is_peaceful) = (100, 201, false); // below half
        blow(&mut w, newt, &mut Vec::new());
        let gone = !w.arena.actors.contains_key(newt);
        assert_eq!(gone, w.migrating.len() == 1);
        gone
    });
    assert!(gone, "{typ:?}");
}

// GR19-3. C: dothrow.c mhurtle, uhitm.c mhitm_knockback, mhitm.c mattackm
// ("defender was knocked into a level teleport trap")
#[test]
fn a_blow_may_knock_a_monster_off_the_level() {
    for typ in [TrapType::LevelTeleport, TrapType::Hole] {
        knocked_off(typ, |w, newt, e| {
            let mace = put(w, K::MACE, ItemLocation::CarriedBy(w.player_id));
            w.worn.uwep = Some(mace);
            let at = w.arena.actors[newt].coord;
            w.do_attack((newt, at), true, e);
        });
        knocked_off(typ, |w, newt, e| {
            let here = w.hero_coord();
            let west = Coord::new_unchecked(here.x - 1, here.y);
            w.level.set_tile(west, Tile::Room);
            w.arena.actors[w.player_id].coord = west;
            let giant = monster(w, M::HILL_GIANT, here);
            let at = w.arena.actors[newt].coord;
            w.m_move_aggress(giant, at, e);
        });
    }
}

// GR19-4. C: mhitu.c:305 expels, spoteffects(TRUE)
#[test]
fn a_hero_let_out_meets_what_is_there() {
    let let_out = |set: fn(&mut SimulationWorld, Coord)| {
        let (mut w, _) = world();
        let here = w.hero_coord();
        set(&mut w, here);
        let cloud = monster(
            &mut w,
            M::FOG_CLOUD,
            Coord::new_unchecked(here.x + 1, here.y),
        );
        w.arena.actors[cloud].coord = here;
        w.set_ustuck(Some(cloud));
        w.plight.uswallow = true;
        let mut e = Vec::new();
        w.expels(cloud, None, true, &mut e);
        assert!(!w.plight.uswallow);
        said(&e).join("\n")
    };
    let trap = let_out(|w, c| _ = w.maketrap(c, TrapType::SqueakyBoard, &mut Vec::new()));
    assert!(trap.contains("A board beneath you squeaks"), "{trap}");
    let thing = let_out(|w, c| _ = put(w, K::DAGGER, ItemLocation::Floor(c)));
    assert!(thing.ends_with("You see here a dagger."), "{thing}");
    let water = let_out(|w, c| w.level.set_tile(c, Tile::Pool));
    assert!(
        water.contains("You fall into the pool of water!"),
        "{water}"
    );
}

// GR19-6. C: teleport.c:1185 level_tele, In_sokoban(&u.uz)
#[test]
fn nobody_leaves_a_solved_sokoban_by_teleport() {
    let (mut w, _) = world();
    (w.current_branch, w.depth) = (BranchId::Sokoban, 3);
    assert!(!w.sokoban_rules());
    tape(&mut w, &[]);
    let mut e = Vec::new();
    assert!(!w.level_tele(TeleportAfter::Nothing, &mut e));
    assert_eq!(said(&e), ["You feel very disoriented for a moment."]);
}

// GR19-7. C: do.c:1796 goto_level, selftouch("Falling, you")
#[test]
fn who_falls_down_the_stairs_falls_on_the_corpse_she_wields() {
    let (mut w, _) = world();
    w.worn.uarmg = None;
    let hers = ItemLocation::CarriedBy(w.player_id);
    let corpse = put(&mut w, K::CORPSE, hers);
    let (mndx, place) = (w.species_index(M::COCKATRICE), w.birthplace());
    w.set_corpsenm(corpse, mndx, place);
    w.worn.uwep = Some(corpse);
    w.hero_props.get_mut(Prop::Fumbling).intrinsic = 1 << 26;
    let mut e = Vec::new();
    w.goto_level_by(
        BranchId::DungeonsOfDoom,
        2,
        Arrival {
            at_stairs: true,
            ..Arrival::default()
        },
        &mut e,
    );
    assert_eq!(count(&e, "You fall down the stairs."), 1, "{:?}", said(&e));
    assert_eq!(count(&e, "Falling, you touch the cockatrice corpse."), 1);
    assert_eq!(w.game_end().map(|end| end.how), Some(EndHow::Stoning));
}

// GR19-8. C: teleport.c goodpos: Swimming || Amphibious, not Breathless
#[test]
fn water_is_a_good_place_for_who_can_breathe_there() {
    let (mut w, east) = world();
    w.level.set_tile(east, Tile::Pool);
    assert!(!w.teleok(east, false, &mut Vec::new()));
    let hers = ItemLocation::CarriedBy(w.player_id);
    let amulet = put(&mut w, K::AMULET_OF_MAGICAL_BREATHING, hers);
    w.setworn(Some(amulet), WornMask::W_AMUL);
    assert!(w.teleok(east, false, &mut Vec::new()));
    w.setworn(None, WornMask::W_AMUL);
    turns_into(&mut w, M::HUMAN_ZOMBIE); // breathless, not amphibious
    assert!(!w.teleok(east, false, &mut Vec::new()));
    w.hero_props.get_mut(Prop::Swimming).extrinsic = WornMask::W_ARMF.bits();
    assert!(w.teleok(east, false, &mut Vec::new()));
}

// GR19-9. C: trap.c trapeffect_sqky_board, trapnote
#[test]
fn a_board_squeaks_a_note_in_the_players_language() {
    let (mut w, east) = world();
    w.set_locale(Locale::Uk);
    let here = w.hero_coord();
    for at in [here, east] {
        w.maketrap(at, TrapType::SqueakyBoard, &mut Vec::new());
    }
    let orc = monster(&mut w, M::HILL_ORC, east);
    let mut e = Vec::new();
    w.dotrap(here, NO_TRAP_FLAGS, &mut e);
    w.mintrap(orc, FORCETRAP, &mut e);
    w.hero.afflictions.transient.blinded = 100; // now she hears it
    w.mintrap(orc, FORCETRAP, &mut e);
    let lines = said(&e);
    let notes = lines.iter().filter(|l| l.contains("(нота ")).count();
    assert_eq!(notes, 3, "{lines:?}");
    let latin = |l: &&str| l.contains(|c: char| c.is_ascii_alphabetic());
    assert!(!lines.iter().any(latin), "{lines:?}");
}

// GR19-10. C: teleport.c rloc_to_core, mtmp->mtrapped && !mtmp->wormno
#[test]
fn a_trapped_long_worm_is_not_tried_again() {
    for typ in [None, Some(TrapType::BearTrap)] {
        let (mut w, east) = world();
        let worm = monster(&mut w, M::LONG_WORM, east);
        w.arena.actors[worm].mon.mtrapped = true;
        assert_ne!(w.arena.actors[worm].mon.wormno, 0);
        let here = w.hero_coord();
        let to = Coord::new_unchecked(here.x, here.y + 1);
        w.level.set_tile(to, Tile::Room);
        if let Some(typ) = typ {
            w.maketrap(to, typ, &mut Vec::new());
        }
        let mut e = Vec::new();
        w.rloc_to(worm, to, &mut e);
        assert_eq!(w.arena.actors[worm].coord, to);
        assert!(w.arena.actors[worm].mon.mtrapped, "{typ:?}");
    }
}

// GR19-11. C: do.c dodown, u_rooted
#[test]
fn a_rooted_hero_does_not_go_down() {
    let (mut w, _) = world();
    let here = w.hero_coord();
    w.level.set_tile(here, Tile::Stairs { up: false });
    turns_into(&mut w, M::BROWN_MOLD);
    let (depth, energy) = (w.depth, w.scheduler.hero_energy);
    let e = w.handle_descend();
    assert_eq!(said(&e), ["You are rooted to the ground."]);
    assert_eq!(w.depth, depth);
    assert_ne!(w.scheduler.hero_energy, energy);
}

// GR19-12. C: mon.c minliquid_core, water_damage_chain(mtmp->minvent)
#[test]
fn a_monster_that_drowns_has_its_pack_wet() {
    let (mut w, east) = world();
    let orc = monster(&mut w, M::HILL_ORC, east);
    let scroll = put(&mut w, K::SCR_FIRE, ItemLocation::CarriedBy(orc));
    w.level.set_tile(east, Tile::Pool);
    w.rng = ChaCha8Rng::seed_from_u64(1);
    assert!(w.minliquid(orc, true, &mut Vec::new()));
    assert_eq!(w.otyp(scroll), Some(K::SCR_BLANK_PAPER));
}
