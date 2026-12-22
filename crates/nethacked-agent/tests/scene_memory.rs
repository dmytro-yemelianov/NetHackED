//! M5c Y7 (GR17-2 to GR17-5): what the scene tells of a square out of sight, of a mimic and of
//! a long worm. C: display.c _map_location, display_monster, map_object, newsym, unmap_object.

use nethacked_agent::scene::SceneTracker;
use nethacked_agent::AgentSession;
use nethacked_arena::ItemLocation;
use nethacked_core::engraving::{Engraving, EngravingMedium};
use nethacked_data::symbols::cmap;
use nethacked_scene::{AltarAlign, Axis, Cell, Feature, Pos, Scene, Sense, Terrain, Trap};
use nethacked_sim::{ActionAst, SimulationWorld};
use nethacked_types::{Coord, DoorState, Tile, TrapRecord, TrapState, TrapType};
use serde_json::{json, Value};

/// A lit floor round the hero with `what` staged on it, and the square `dx` east of her.
fn staged(what: Value, dx: usize) -> (AgentSession, Coord) {
    let mut s = AgentSession::new(4).unwrap();
    s.set_dev(true);
    s.stage(&what.to_string()).unwrap();
    let h = s.world().hero_coord();
    (s, Coord::new_unchecked(h.x + dx, h.y))
}

fn mimic(disguise: &str) -> (AgentSession, Coord) {
    let m = json!({"name": "giant mimic", "dx": 2, "dy": 0, "disguise": disguise});
    staged(json!({"monsters": [m]}), 2)
}

fn scene(s: &AgentSession) -> Scene {
    let scene = SceneTracker::new().translate_session(s, &[], &[]);
    assert_eq!(scene.check(), Ok(()));
    scene
}

fn cell(s: &AgentSession, at: Coord) -> Cell {
    let at = Pos::new(at.x as u16, at.y as u16);
    scene(s).cell(at).unwrap().clone()
}

fn blind(w: &mut SimulationWorld, turns: u32) {
    w.hero.afflictions.transient.blinded = turns;
    w.vision_recalc();
    w.update_memory();
}

fn door(state: DoorState) -> Tile {
    let trapped = false;
    Tile::Door { state, trapped }
}

fn unseen(cell: &Cell) -> Cell {
    Cell {
        seen: false,
        ..cell.clone()
    }
}

/// GR17-2. A square out of sight stays as she saw it, whatever is done to the level.
#[test]
fn what_changes_out_of_sight_is_not_told() {
    let trap = |trap_type, coord| TrapRecord {
        id: 0,
        trap_type,
        state: TrapState::Revealed,
        coord,
    };
    let befores = [
        door(DoorState::Closed),
        door(DoorState::Open),
        Tile::Wall { horizontal: false },
        Tile::Room,
        Tile::Pit { filled: false },
    ];
    let afters = [
        door(DoorState::Broken),
        door(DoorState::Closed),
        Tile::Corr,
        Tile::Pit { filled: false },
        Tile::Room,
    ];
    for (before, after) in befores.into_iter().zip(afters) {
        let (mut s, at) = staged(json!({}), 2);
        let w = s.world_mut();
        w.level.set_tile(at, before.clone());
        w.level.traps.insert(at, trap(TrapType::Web, at));
        let words = Engraving::new("Elbereth", EngravingMedium::Burned);
        w.level.set_engraving(at, words);
        w.vision_recalc();
        w.update_memory();
        let was = cell(&s, at);
        assert!(
            was.seen && was.lit && was.engraving && was.trap == Some(Trap::Web),
            "{before:?}"
        );

        let w = s.world_mut();
        blind(w, 100);
        w.level.set_tile(at, after.clone());
        w.level.traps.remove(&at);
        w.level.remove_engraving(at);
        w.level.is_dark = true;
        w.level.lit = None;
        w.update_memory();
        assert_eq!(cell(&s, at), unseen(&was), "{before:?}");
        let save = s.world().to_save_json().unwrap();
        *s.world_mut() = serde_json::from_str(&save).unwrap();
        assert_eq!(cell(&s, at), unseen(&was), "{before:?} saved");

        let w = s.world_mut();
        w.level.is_dark = false;
        blind(w, 0);
        let now = cell(&s, at);
        assert!(now.seen && now != was, "{after:?}: {now:?}");
    }
}

/// GR17-3. C display_monster writes the furniture a mimic poses as over the real ground.
#[test]
fn a_mimic_that_poses_as_furniture_is_that_furniture() {
    let wall = Axis::NorthSouth;
    let stairs = Feature::Stairs {
        up: false,
        branch: false,
    };
    let lawful = Feature::Altar {
        align: AltarAlign::Lawful,
    };
    let looks = [
        (cmap::S_vcdoor, Terrain::Door { open: false, wall }, None),
        (cmap::S_dnstair, Terrain::Floor, Some(stairs)),
        (cmap::S_altar, Terrain::Floor, Some(lawful)),
        (cmap::S_sink, Terrain::Floor, Some(Feature::Sink)),
    ];
    for (sym, terrain, feature) in looks {
        let (mut s, at) = mimic("sink");
        let w = s.world_mut();
        let id = w.actor_at(at).unwrap();
        w.arena.actors[id].mon.mappearance = sym as u32;
        w.arena.actors[id].mon.mcorpsenm = Some(4); // align.h AM_LAWFUL
        if sym == cmap::S_vcdoor {
            w.level.set_tile(at, door(DoorState::NoDoor));
        }
        w.update_memory();
        let shown = cell(&s, at);
        assert!(shown.seen);
        assert_eq!((shown.terrain, shown.feature), (Some(terrain), feature));
        let here = Pos::new(at.x as u16, at.y as u16);
        assert!(scene(&s).creature_at(here).is_none());

        // out of sight, there or gone, it stays what it showed
        let w = s.world_mut();
        blind(w, 100);
        assert_eq!(cell(&s, at), unseen(&shown));
        s.world_mut().arena.actors.remove(id);
        assert_eq!(cell(&s, at), unseen(&shown));
        blind(s.world_mut(), 0);
        let now = cell(&s, at);
        assert_ne!((now.terrain, now.feature), (Some(terrain), feature));
    }
}

/// GR17-3 and GR17-4: an object that a mimic poses as, and one that lies there.
#[test]
fn an_object_out_of_sight_is_remembered() {
    let (mimic, at) = mimic("dagger");
    let two = json!({"items": [{"name": "arrow"}, {"name": "dagger"}]});
    let (mut real, there) = staged(two, 2);
    let w = real.world_mut();
    for (name, link) in [("arrow", 1_000_000), ("dagger", 1_000_001)] {
        let mut items = w.arena.items.iter_mut();
        let (_, item) = items.find(|(_, i)| i.name == name).unwrap();
        (item.location, item.link) = (ItemLocation::Floor(there), link);
    }
    w.update_memory();
    assert_eq!(at, there);
    for (mut s, pile) in [(mimic, false), (real, true)] {
        let shown = cell(&s, at);
        let objects = shown.objects.clone().expect("a dagger");
        assert_eq!(objects.top.key, "obj:weapon:dagger");
        assert_eq!(objects.pile, pile);
        let w = s.world_mut();
        blind(w, 100);
        // taken away while she does not see it
        for id in w.arena.items_at_floor(at) {
            w.arena.items.remove(id);
        }
        if let Some(id) = w.actor_at(at) {
            w.arena.actors.remove(id);
        }
        w.update_memory();
        assert_eq!(cell(&s, at), unseen(&shown));
        blind(s.world_mut(), 0);
        let now = cell(&s, at);
        assert!(now.seen && now.objects.is_none());
    }
}

/// C unmap_object and map_object: `F` at a square forgets the object she remembers there, and a
/// boulder she feels is known on ground she never saw.
#[test]
fn a_blind_hero_fights_what_she_remembers() {
    let boulder = json!({"items": [{"name": "boulder"}]});
    for felt in [false, true] {
        let (mut s, at) = staged(boulder.clone(), 1);
        let w = s.world_mut();
        let mut items = w.arena.items.iter_mut();
        let (id, item) = items.find(|(_, i)| i.name == "boulder").unwrap();
        item.location = ItemLocation::Floor(at);
        w.update_memory();
        blind(w, 100);
        if felt {
            w.level.memory.remove(&at);
            w.level.last_seen.remove(&at);
            assert_eq!(cell(&s, at), Cell::default());
        } else {
            w.arena.items.remove(id);
            assert_eq!(cell(&s, at).objects.unwrap().top.key, "obj:rock:boulder");
        }
        let _ = s.step(ActionAst::MeleeAttack(at));
        let now = cell(&s, at);
        assert_eq!(now.objects.is_some(), felt);
        assert_eq!(now.terrain, (!felt).then_some(Terrain::Floor));
    }
}

/// GR17-5. C newsym: a segment in sight is a `PM_LONG_WORM_TAIL`.
#[test]
fn a_long_worm_has_its_tail() {
    let worm = json!({"name": "long worm", "dx": 2, "dy": 0, "tail": [[3, 0], [4, 0]]});
    let (mut s, head) = staged(json!({"monsters": [worm]}), 2);
    let tails = |s: &AgentSession| {
        let all = scene(s).creatures;
        let tails = all.into_iter().filter_map(|c| {
            let look = c.look.filter(|l| l.key == "mon:long worm tail")?;
            assert!(look.known() && c.track.is_none() && c.sense == Sense::Seen);
            Some((usize::from(c.at.x), usize::from(c.at.y)))
        });
        tails.collect::<Vec<_>>()
    };
    let want = [(head.x + 1, head.y), (head.x + 2, head.y)];
    assert_eq!(tails(&s), want);
    // C: `mon_visible`, or no tail
    let w = s.world_mut();
    let id = w.actor_at(head).unwrap();
    w.arena.actors[id].mon.minvis = true;
    assert!(tails(&s).is_empty());
    let w = s.world_mut();
    w.arena.actors[id].mon.minvis = false;
    blind(w, 100);
    assert!(tails(&s).is_empty());
}
