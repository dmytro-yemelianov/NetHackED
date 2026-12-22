//! Q1: what the terrain, the traps and the buried things of M6a are asked
//! for by the code that was there before them.

#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/walk.rs"]
mod walk;

use nethacked_arena::ItemLocation;
use nethacked_core::engraving::{Engraving, EngravingMedium};
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, Prop, WornMask};
use nethacked_sim::mon_types::MmFlags;
use nethacked_sim::monmove::flags::ALLOW_DIG;
use nethacked_sim::sight::UTrapType;
use nethacked_sim::{ActionAst, GameEvent, SimulationWorld};
use nethacked_types::{BranchId, Buc, Direction, Tile, TrapType};
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;
use walk::{at, drop_at, give, grant, room, spawn, HERO};

const SINK: Tile = Tile::Sink {
    pudding: false,
    dishwasher: false,
    ring: false,
};

fn lines(events: &[GameEvent]) -> Vec<String> {
    let said = events.iter().filter_map(|e| match e {
        GameEvent::LogMessage { text } => Some(text.clone()),
        _ => None,
    });
    said.collect()
}

fn act(w: &mut SimulationWorld, action: ActionAst) -> Vec<String> {
    lines(&w.step_player_action(action))
}

fn held(kind: UTrapType) -> SimulationWorld {
    let mut w = room();
    (w.plight.utrap, w.plight.utraptype) = (5, kind);
    w
}

/// do_wear.c select_off: a trap or the floor keeps the boots on.
#[test]
fn what_holds_her_feet_keeps_her_boots() {
    let bear = "The bear trap prevents you from pulling your foot out.";
    let floor = "You are stuck in the floor, and cannot pull your feet out.";
    for (kind, want) in [(UTrapType::BearTrap, bear), (UTrapType::InFloor, floor)] {
        let mut w = held(kind);
        let hero = w.player_id;
        let boots = give(&mut w, hero, K::LOW_BOOTS);
        w.setworn(Some(boots), WornMask::W_ARMF);
        assert_eq!(act(&mut w, ActionAst::TakeOff(0))[0], want);
        assert_eq!(w.worn().slot(WornMask::W_ARMF), Some(boots));
    }
}

/// do_wear.c canwearobj: and keeps new ones off.
#[test]
fn what_holds_her_feet_keeps_boots_off() {
    for (kind, want) in [
        (UTrapType::BearTrap, "Your foot is trapped!"),
        (UTrapType::InFloor, "Your feet are stuck in the floor!"),
        (UTrapType::Lava, "Your feet are stuck in the floor!"),
        (
            UTrapType::BuriedBall,
            "Your leg is attached to the buried ball!",
        ),
    ] {
        let mut w = held(kind);
        let hero = w.player_id;
        give(&mut w, hero, K::LOW_BOOTS);
        assert_eq!(act(&mut w, ActionAst::Wear(0))[0], want);
        assert_eq!(w.worn().slot(WornMask::W_ARMF), None);
    }
}

/// mthrowu.c:803: a missile that ends at a sink.
#[test]
fn a_missile_ends_at_a_sink() {
    let mut w = room();
    let from = at(HERO.0 + 2, HERO.1 + 2);
    w.level.set_tile(at(HERO.0 + 4, HERO.1 + 2), SINK);
    let orc = spawn(&mut w, M::HILL_ORC, from);
    let dart = give(&mut w, orc, K::DART);
    let mut events = Vec::new();
    w.m_throw(orc, from, 1, 0, 8, dart, &mut events);
    assert_eq!(lines(&events), ["The dart drops onto the sink."]);
    let lies = ItemLocation::Floor(at(HERO.0 + 4, HERO.1 + 2));
    assert_eq!(w.arena.items[dart].location, lies);
}

/// mon.c LEVEL_SPECIFIC_NOCORPSE: of the undead of a graveyard one in
/// three leaves a corpse.
#[test]
fn a_graveyards_undead_leave_few_corpses() {
    let corpses = |graveyard: bool| {
        (0..60)
            .filter(|&seed| {
                let mut w = room();
                w.level.flags.graveyard = graveyard;
                w.rng = ChaCha8Rng::seed_from_u64(seed);
                let mon = spawn(&mut w, M::HUMAN_MUMMY, at(HERO.0 + 1, HERO.1));
                w.xkilled(mon, 0, &mut Vec::new());
                let mut left = w.arena.items.values();
                left.any(|i| w.otyp_of(i) == Some(K::CORPSE))
            })
            .count()
    };
    let (yard, other) = (corpses(true), corpses(false));
    assert!(yard > 0 && yard * 2 < other, "{yard} of {other}");
}

/// mon.c mfndpos: a tree takes an axe, rock takes a pick.
#[test]
fn a_dwarf_fells_a_tree_with_an_axe_only() {
    let tree = at(HERO.0 + 3, HERO.1 + 3);
    let from = at(HERO.0 + 4, HERO.1 + 3);
    for (tool, goes) in [(K::AXE, true), (K::PICK_AXE, false)] {
        let mut w = room();
        let grown = Tile::Tree {
            looted: false,
            swarm: false,
        };
        w.level.set_tile(tree, grown);
        let dwarf = spawn(&mut w, M::DWARF, from);
        give(&mut w, dwarf, tool);
        let to = w.mfndpos(dwarf, ALLOW_DIG);
        assert_eq!(to.iter().any(|s| s.at == tree), goes, "{tool:?}");
    }
}

/// mon.c:2215: only a swimmer enters a wall of water.
#[test]
fn a_flier_does_not_enter_a_wall_of_water() {
    let wall = at(HERO.0 + 3, HERO.1 + 3);
    for (species, goes) in [(M::RAVEN, false), (M::GIANT_EEL, true)] {
        let mut w = room();
        w.level.set_tile(wall, Tile::Water);
        let mon = spawn(&mut w, species, at(HERO.0 + 4, HERO.1 + 3));
        let to = w.mfndpos(mon, 0);
        assert_eq!(to.iter().any(|s| s.at == wall), goes, "{species:?}");
    }
}

/// dothrow.c:1656: "action, reaction": a throw sends a hero in the air the
/// other way.
#[test]
fn a_throw_sends_a_levitating_hero_back() {
    let after = |afloat: bool| {
        let mut w = room();
        w.moveloop.debug_mongen = true;
        if afloat {
            grant(&mut w, Prop::Levitation);
        }
        let hero = w.player_id;
        give(&mut w, hero, K::ROCK);
        let said = act(
            &mut w,
            ActionAst::Throw {
                item: 0,
                count: None,
                shotlimit: None,
                dir: Some(Direction::East),
            },
        );
        (w.hero_coord(), said)
    };
    assert_eq!(after(false).0, at(HERO.0, HERO.1));
    let (now, said) = after(true);
    assert!(now.x < HERO.0 && now.y == HERO.1, "{now:?} {said:?}");
}

/// zap.c bhit, boomhit: what she throws falls onto a sink.
#[test]
fn a_thrown_thing_falls_onto_a_sink() {
    for (kind, dir) in [
        (K::DAGGER, Direction::East),
        (K::BOOMERANG, Direction::East),
    ] {
        let mut w = room();
        w.moveloop.debug_mongen = true;
        let sink = at(HERO.0 + 1, HERO.1);
        w.level.set_tile(sink, SINK);
        let hero = w.player_id;
        let thing = give(&mut w, hero, kind);
        let action = ActionAst::Throw {
            item: 0,
            count: None,
            shotlimit: None,
            dir: Some(dir),
        };
        let said = act(&mut w, action);
        assert_eq!(w.arena.items[thing].location, ItemLocation::Floor(sink));
        let klonk = said.iter().any(|l| l == "Klonk!");
        assert_eq!(klonk, kind == K::BOOMERANG, "{said:?}");
    }
}

/// hack.c maybe_smudge_engr, monmove.c onscary (`sengr_at`): the text of a
/// headstone does not wear and guards nobody.
#[test]
fn a_headstone_is_no_elbereth() {
    let scares = |medium: EngravingMedium| {
        let mut w = room();
        let here = w.hero_coord();
        w.level
            .set_engraving(here, Engraving::new("Elbereth", medium));
        let orc = spawn(&mut w, M::HILL_ORC, at(HERO.0 + 1, HERO.1));
        w.onscary(here, orc)
    };
    assert!(scares(EngravingMedium::Burned));
    assert!(!scares(EngravingMedium::Headstone));
}

/// shk.c find_oid: what is buried is found too.
#[test]
fn a_buried_object_is_found_by_its_id() {
    let mut w = room();
    let c = at(HERO.0 + 1, HERO.1);
    let dagger = drop_at(&mut w, c, K::DAGGER);
    w.arena.items[dagger].obj.o_id = 4242;
    w.arena.items[dagger].location = ItemLocation::Buried(c);
    assert_eq!(w.find_oid(4242), Some(dagger));
}

/// potion.c peffect_levitation: `spoteffects` over a sink.
#[test]
fn a_quaffed_levitation_over_a_sink_drops_her() {
    let mut w = room();
    let here = w.hero_coord();
    w.level.set_tile(here, SINK);
    let hero = w.player_id;
    let potion = give(&mut w, hero, K::POT_LEVITATION);
    w.arena.items[potion].buc = Buc::Uncursed;
    let said = act(&mut w, ActionAst::Quaff(Some(0)));
    assert!(
        said.iter().any(|l| l == "You crash to the floor!"),
        "{said:?}"
    );
}

/// makemon.c makemon: in Sokoban whoever has a mind knows pits and holes.
#[test]
fn those_born_in_sokoban_know_its_holes() {
    let mut w = room();
    let (pit, hole) = (TrapType::Pit, TrapType::Hole);
    let knows = |w: &SimulationWorld, m, t: TrapType| w.mon_knows_traps(m, t as i32);
    let c = at(HERO.0 + 2, HERO.1);
    let kind = Some(M::HILL_ORC.index());
    w.moveloop.debug_mongen = false;
    w.current_branch = BranchId::Sokoban;
    let orc = w
        .makemon(kind, Some(c), MmFlags(0), &mut Vec::new())
        .expect("room");
    assert!(knows(&w, orc, pit) && knows(&w, orc, hole));
}

/// do.c canletgo: a cursed loadstone stays, and she learns of the curse.
#[test]
fn a_cursed_loadstone_is_not_thrown() {
    let mut w = room();
    let hero = w.player_id;
    let stone = give(&mut w, hero, K::LOADSTONE);
    w.arena.items[stone].buc = Buc::Cursed;
    let action = ActionAst::Throw {
        item: 0,
        count: None,
        shotlimit: None,
        dir: Some(Direction::East),
    };
    let said = act(&mut w, action);
    let line = "For some reason, you cannot throw the stone!";
    assert!(said.iter().any(|l| l == line), "{said:?}");
    assert_eq!(w.arena.items[stone].location, ItemLocation::CarriedBy(hero));
    assert!(w.arena.items[stone].obj.bknown);
}
