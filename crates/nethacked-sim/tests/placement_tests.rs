//! GR2-2: where a new monster goes (C teleport.c `enexto_core`,
//! `collect_coords`, `goodpos`), by the two djinni traces and by the sheet.

use std::collections::BTreeSet;

use nethacked_core::engraving::{Engraving, EngravingMedium};
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M};
use nethacked_sim::mon_types::MmFlags;
use nethacked_sim::oracle::{self, Draw, Trace, TraceEvent};
use nethacked_sim::{ActionAst, SimulationWorld};
use nethacked_types::{Alignment, BranchId, Buc, Coord, DoorState, Tile};
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

#[path = "support/pack.rs"]
mod pack;
use pack::{act, floor, hero, HERE};

// ---- all that the replay of `wish-djinni-*` leaves out ----

/// M5: the turn that C's `dorub` takes to wield the lamp, with this line; its
/// draws come before `dorub`'s first.
const WIELDED: &str = "You now wield a lamp.";
/// M5a C3: what he comes with; and then the draws for his moves.
const MAKING: [&str; 7] = [
    "m_initweap",
    "m_initinv",
    "rnd_defensive_item",
    "rnd_misc_item",
    "next_ident",
    "blessorcurse",
    "mcalcmove",
];
/// For good: the farlook that names the square, from this key on.
const FARLOOK: &str = "key ;";

// ---- nothing else ----

/// The C function that made the draw.
fn caller(d: &Draw) -> &str {
    d.site.split(' ').next().unwrap_or_default()
}

/// The hero of the trace with her lamp, its draws, C's lines and the square
/// of the djinni.
fn djinni_trace(name: &str) -> (SimulationWorld, usize, Vec<Draw>, Vec<String>, Coord) {
    let t: Trace = oracle::load(name);
    let is_farlook = |e: &TraceEvent| matches!(e, TraceEvent::Cmd(key) if key == FARLOOK);
    let at = t.events.iter().position(is_farlook).unwrap();
    let (rub, farlook) = t.events.split_at(at);
    let (mut draws, mut said) = (Vec::new(), Vec::new());
    for event in rub {
        match event {
            TraceEvent::Msg(line) if line != WIELDED => said.push(line.clone()),
            TraceEvent::Rng(d) => draws.push(d.clone()),
            _ => {}
        }
    }
    let first = draws.iter().position(|d: &Draw| caller(d) == "dorub");
    let tape = draws.split_off(first.unwrap()).into_iter();
    let mut comes_with = false;
    let mut left_out = |d: &Draw| {
        comes_with |= caller(d) == "m_initweap"; // his own number comes before
        (comes_with || caller(d) == "mcalcmove") && MAKING.contains(&caller(d))
    };
    let draws = tape.filter(|d| !left_out(d)).collect();
    let square = farlook.iter().find_map(|e| match e {
        TraceEvent::Msg(line) => line.split_once("djinni <")?.1.strip_suffix('>'),
        _ => None,
    });
    let (x, y) = square.unwrap().split_once(',').unwrap();
    let square = Coord::new_unchecked(x.parse().unwrap(), y.parse().unwrap());
    let (mut w, lamp) = with_lamp(Buc::Blessed);
    oracle::hero_from_header(&mut w, &t);
    (w, lamp, draws, said, square)
}

/// The hero alone on a lit floor with a magic lamp of that curse state, and
/// its number in the pack.
fn with_lamp(buc: Buc) -> (SimulationWorld, usize) {
    let mut w = hero();
    let lamp = pack::carry(&mut w, K::MAGIC_LAMP, 1);
    let item = &mut w.arena.items[lamp];
    (item.buc, item.enchantment) = (buc, 1);
    let index = w.invent().iter().position(|id| *id == lamp).unwrap();
    (w, index)
}

fn djinni(w: &SimulationWorld) -> Option<Coord> {
    let mut actors = w.arena.actors.values();
    actors.find(|a| a.name == "djinni").map(|a| a.coord)
}

// C: makemon.c makemon
// C: teleport.c enexto_core, collect_coords, goodpos_onscary
#[test]
fn the_djinni_comes_where_c_puts_him() {
    for name in ["wish-djinni-open", "wish-djinni-scared"] {
        let (mut w, lamp, draws, said, square) = djinni_trace(name);
        if name == "wish-djinni-scared" {
            w.level = nethacked_dungeon::DungeonLevel::new_solid(Tile::Stone);
            for c in block(3) {
                w.level.set_tile(c, Tile::Room);
                if c != HERE {
                    floor(&mut w, K::SCR_SCARE_MONSTER, 1, c);
                }
            }
        }
        w.attach_tape(draws);
        assert_eq!(act(&mut w, ActionAst::Rub(lamp)), said, "{name}");
        assert_eq!(w.tape_left(), 0, "{name}: C draws Rust did not make");
        assert_eq!(djinni(&w), Some(square), "{name}");
    }
}

/// The squares within `radius` of the hero.
fn block(radius: usize) -> Vec<Coord> {
    let (cols, rows) = (
        HERE.x - radius..=HERE.x + radius,
        HERE.y - radius..=HERE.y + radius,
    );
    let row = move |y| cols.clone().map(move |x| Coord::new_unchecked(x, y));
    rows.flat_map(row).collect()
}

/// What she reads, and where the djinni is, when he leaves a lamp on a level
/// of rock but for her square and `floor`.
fn rub(floor: &[Coord], seed: u64) -> (Vec<String>, Option<Coord>) {
    let (mut w, lamp) = with_lamp(Buc::Cursed); // four in five stay to fight
    w.level = nethacked_dungeon::DungeonLevel::new_solid(Tile::Stone);
    for c in floor.iter().chain([&HERE]) {
        w.level.set_tile(*c, Tile::Room);
    }
    w.rng = ChaCha8Rng::seed_from_u64(seed);
    loop {
        // a random monster of an earlier turn may stand on the place
        w.arena.actors.retain(|id, _| id == w.player_id);
        let said = act(&mut w, ActionAst::Rub(lamp));
        if !["You see a puff of smoke.", "Nothing happens."].contains(&said[0].as_str()) {
            return (said, djinni(&w));
        }
    }
}

// C: makemon.c makemon, the hero's square
// C: teleport.c enexto_core, the rest of the map
#[test]
fn a_djinni_finds_the_only_place_on_the_map() {
    let corner = Coord::new_unchecked(79, 20);
    for place in [Coord::new_unchecked(14, 5), corner] {
        let mut found = 0;
        for seed in 0..20 {
            let (said, at) = rub(&[place], seed);
            assert_eq!(
                said[..2],
                ["In a cloud of smoke, it emerges!", "It speaks."]
            );
            assert!(at.is_none_or(|at| at == place), "{at:?}");
            found += usize::from(at.is_some());
        }
        assert!(found > 10, "{found}");
    }
    let (said, at) = rub(&[], 0);
    assert_eq!((said, at), (vec!["It turns out to be empty.".into()], None));
}

// C: teleport.c collect_coords, each ring by chance and the near one first
#[test]
fn a_djinni_comes_on_any_side() {
    let came = (0..80).filter_map(|seed| rub(&block(3), seed).1);
    let came: BTreeSet<Coord> = came.collect();
    let ring: BTreeSet<Coord> = block(1).into_iter().filter(|c| *c != HERE).collect();
    assert_eq!(came, ring);
}

/// One square that may be good, next to the hero in solid rock.
const PLACE: Coord = Coord::new_unchecked(11, 5);

/// Whether a new `species` can be put at [`PLACE`], which `set` makes; with
/// `GP_CHECKSCARY` and without it.
fn good(species: M, set: impl Fn(&mut SimulationWorld)) -> (bool, bool) {
    let mut w = hero();
    w.level = nethacked_dungeon::DungeonLevel::new_solid(Tile::Stone);
    set(&mut w);
    let rules = w.ruleset.clone();
    let mdat = rules.monster_by_id(species).unwrap();
    let mut at = |flags| match w.enexto_core(HERE, Some(mdat), flags) {
        Some(at) => {
            assert_eq!(at, PLACE, "{species:?}");
            true
        }
        None => false,
    };
    (at(MmFlags::GP_CHECKSCARY), at(MmFlags::NONE))
}

const YES: (bool, bool) = (true, true);
const NO: (bool, bool) = (false, false);
const SCARED: (bool, bool) = (false, true);

// C: teleport.c goodpos
#[test]
fn a_place_is_good_for_the_monsters_that_can_stand_there() {
    let closed = Tile::Door {
        state: DoorState::Closed,
        trapped: false,
    };
    let altar = Tile::Altar {
        align: Alignment::Neutral,
    };
    for (tile, goods, bads) in [
        (Tile::Room, &[M::JACKAL, M::DJINNI][..], &[][..]),
        (
            Tile::Moat,
            &[M::DJINNI, M::GIANT_EEL, M::FLOATING_EYE, M::YELLOW_LIGHT],
            &[M::JACKAL],
        ),
        (
            Tile::Lava,
            &[M::DJINNI, M::SALAMANDER, M::FIRE_ELEMENTAL],
            &[M::JACKAL, M::FLOATING_EYE],
        ),
        (Tile::Pool { frozen: true }, &[M::JACKAL], &[]),
        (
            closed,
            &[M::ACID_BLOB, M::YELLOW_LIGHT],
            &[M::JACKAL, M::DJINNI],
        ),
        (altar.clone(), &[M::JACKAL, M::DJINNI], &[]),
    ] {
        let set = |w: &mut SimulationWorld| w.level.set_tile(PLACE, tile.clone());
        for species in goods {
            assert_eq!(good(*species, set), YES, "{species:?} on {tile:?}");
        }
        for species in bads {
            assert_eq!(good(*species, set), NO, "{species:?} on {tile:?}");
        }
    }
    let set = |w: &mut SimulationWorld| w.level.set_tile(PLACE, altar.clone());
    assert_eq!(good(M::VAMPIRE_LEADER, set), SCARED);
    let set = |w: &mut SimulationWorld| {
        w.level.set_tile(PLACE, Tile::Room);
        floor(w, K::BOULDER, 1, PLACE);
    };
    assert_eq!((good(M::JACKAL, set), good(M::STONE_GIANT, set)), (NO, YES));
    // a ghost stands in the rock itself
    let mut w = hero();
    w.level = nethacked_dungeon::DungeonLevel::new_solid(Tile::Stone);
    let rules = w.ruleset.clone();
    let ghost = rules.monster_by_id(M::GHOST).unwrap();
    assert!(block(1).contains(&w.enexto(HERE, ghost).unwrap()));
}

// C: teleport.c goodpos, rn2(13) for an eel out of the water
#[test]
fn an_eel_is_seldom_put_on_land() {
    let mut w = hero();
    w.level = nethacked_dungeon::DungeonLevel::new_solid(Tile::Stone);
    w.level.set_tile(PLACE, Tile::Room);
    let rules = w.ruleset.clone();
    let eel = rules.monster_by_id(M::GIANT_EEL).unwrap();
    let flags = MmFlags::GP_CHECKSCARY;
    let on_land = (0..260).filter(|_| w.enexto_core(HERE, Some(eel), flags).is_some());
    let on_land = on_land.count();
    assert!((8..40).contains(&on_land), "one in 13: {on_land}");
}

// C: teleport.c goodpos_onscary
#[test]
fn a_scroll_or_elbereth_scares_a_new_monster() {
    let scroll = |w: &mut SimulationWorld| {
        w.level.set_tile(PLACE, Tile::Room);
        floor(w, K::SCR_SCARE_MONSTER, 1, PLACE);
    };
    let engraved = |text: &'static str, branch: BranchId| {
        move |w: &mut SimulationWorld| {
            w.level.set_tile(PLACE, Tile::Room);
            let engraving = Engraving::new(text, EngravingMedium::Burned);
            w.level.engravings.insert(PLACE, engraving);
            w.current_branch = branch;
        }
    };
    let elbereth = engraved("elbereth", BranchId::DungeonsOfDoom);
    for (species, by_scroll, by_text) in [
        (M::JACKAL, SCARED, SCARED),
        (M::DJINNI, SCARED, SCARED),
        (M::MINOTAUR, SCARED, YES),
        (M::BROWN_MOLD, SCARED, YES), // no eyes
        (M::SHOPKEEPER, YES, YES),
        (M::ALEAX, YES, YES),
        (M::DEATH, YES, YES),
    ] {
        assert_eq!(good(species, scroll), by_scroll, "{species:?}");
        assert_eq!(good(species, elbereth), by_text, "{species:?}");
    }
    for (text, branch, scares) in [
        ("Elbereth!", BranchId::DungeonsOfDoom, YES),
        ("Elbereth", BranchId::VladsTower, SCARED),
        ("Elbereth", BranchId::Gehennom, YES),
        ("Elbereth", BranchId::WizardsTower, YES),
        ("Elbereth", BranchId::AstralPlane, YES),
    ] {
        let set = engraved(text, branch);
        assert_eq!(good(M::JACKAL, set), scares, "{text} in {branch:?}");
    }
}
