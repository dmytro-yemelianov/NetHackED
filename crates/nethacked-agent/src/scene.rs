//! Translator from `SimulationWorld` to a `nethacked-scene` `Scene`.
//!
//! Only exposes what the hero sees, senses, or remembers, keeping `Scene::check`
//! and `check_pair` invariants. Creature `track` IDs are never returned to a
//! creature once lost from perception.
//!
//! A square in sight is what the engine's `sight_of` says now; one out of sight is what it said
//! when she last saw it (`level.last_seen`), never the level as it is.

use std::collections::{BTreeMap, HashMap, HashSet};

use nethacked_arena::{ActorId, MApType};
use nethacked_data::symbols::cmap;
use nethacked_data::MonsterSpeciesId;
use nethacked_dungeon::{LastSeen, SeenGround};
use nethacked_scene::{
    AltarAlign, Axis, Cell, Creature, Feature, Level, Objects, Pos, Scene, Sense, Terrain, Theme,
    Trap, CONTRACT,
};
use nethacked_sim::{Coord, SimulationWorld, COLNO, ROWNO};
use nethacked_types::{Alignment, BranchId, TrapType};

use crate::scene_detect::{detected_cells, detection};
use crate::scene_effects::{effects_of, Sight};
use crate::scene_hero::{boots, build_hero, build_hud};
use crate::scene_look::{creature_from_actor, def_look, seen_look};
use crate::screen::worm_tails;
use crate::session::AgentSession;

/// Stateful scene translator that assigns monotonic `seq` numbers and privacy-safe
/// creature `track` IDs across consecutive frames of one game.
#[derive(Debug, Default)]
pub struct SceneTracker {
    seq: u64,
    level_key: Option<u64>,
    next_track: u32,
    tracks: HashMap<ActorId, u32>,
    /// Where each creature in sight stood in the last scene.
    stood: HashMap<ActorId, Coord>,
    /// The last step whose effects were given.
    drawn: u64,
}

impl SceneTracker {
    pub fn new() -> Self {
        Self::default()
    }

    /// Translate `world` into a [`Scene`] with the supplied HUD lines.
    pub fn translate(
        &mut self,
        world: &SimulationWorld,
        messages: &[String],
        status: &[String],
    ) -> Scene {
        self.seq = self.seq.saturating_add(1);
        let key = level_key(world.current_branch, world.depth);
        if self.level_key != Some(key) {
            self.level_key = Some(key);
            self.tracks.clear();
            self.stood.clear();
        }
        let level = Level {
            key,
            width: COLNO as u16,
            height: ROWNO as u16,
            theme: theme_of(world.current_branch),
        };
        let hero_coord = world.hero_coord();
        let hero = build_hero(world, hero_coord);
        let (cells, creatures) = if world.plight.uswallow {
            self.tracks.clear();
            self.stood.clear();
            (vec![Cell::default(); COLNO * ROWNO], Vec::new())
        } else {
            let perception = world.compute_perception();
            let mut cells = build_cells(world, &perception);
            let view = detection(world);
            if let Some(view) = &view {
                detected_cells(world, view, &mut cells);
            }
            let found = view.as_ref().map_or(&[][..], |view| &view.monsters);
            let creatures = self.build_creatures(world, &perception, hero_coord, found);
            (cells, creatures)
        };
        Scene {
            contract: CONTRACT,
            seq: self.seq,
            turn: world.scheduler.turn,
            level,
            cells,
            hero,
            creatures,
            effects: Vec::new(),
            hud: build_hud(world, messages, status),
        }
    }

    /// [`Self::translate`] of a session, with what its last step drew for a moment
    /// (`scene_effects.rs`): each step's effects are given once.
    pub fn translate_session(
        &mut self,
        session: &AgentSession,
        messages: &[String],
        status: &[String],
    ) -> Scene {
        let before = self.stood.clone();
        let level = self.level_key;
        let world = session.world();
        let mut scene = self.translate(world, messages, status);
        if self.drawn != session.steps() {
            self.drawn = session.steps();
            // What played on a level she left has no place on this one.
            if level.is_none() || level == self.level_key {
                let sight = Sight {
                    hero: (world.player_id, world.hero_coord()),
                    before: &before,
                    now: &self.stood,
                    tracks: &self.tracks,
                    sees: &|c| scene.cell(pos(c)).is_some_and(|c| c.seen),
                    boots: boots(world),
                    look: &|o| seen_look(world, o),
                };
                scene.effects = effects_of(&session.last_events, &sight);
            }
        }
        scene
    }

    fn build_creatures(
        &mut self,
        world: &SimulationWorld,
        (seen, spotted): &(HashSet<Coord>, HashSet<ActorId>),
        hero_coord: Coord,
        found: &[(Coord, ActorId)],
    ) -> Vec<Creature> {
        let mut by_pos: BTreeMap<(usize, usize), (ActorId, Creature)> = BTreeMap::new();
        // By id: a square two share must show the same one every frame.
        let mut ids: Vec<ActorId> = spotted.iter().copied().collect();
        ids.sort_unstable();
        for id in ids {
            if id == world.player_id {
                continue;
            }
            let Some(m) = world.arena.actors.get(id).filter(|m| !m.is_dead) else {
                continue;
            };
            if m.coord == hero_coord {
                continue;
            }
            if let Some(c) = creature_from_actor(world, id, m) {
                by_pos.entry((m.coord.y, m.coord.x)).or_insert((id, c));
            }
        }
        // a detected monster shows over whatever else is on its square
        for &(at, id) in found {
            let m = world.arena.actors.get(id).filter(|_| at != hero_coord);
            if let Some(mut c) = m.and_then(|m| creature_from_actor(world, id, m)) {
                c.at = pos(at);
                by_pos.insert((at.y, at.x), (id, c));
            }
        }
        let mut next_tracks = HashMap::new();
        self.stood.clear();
        let mut out = Vec::with_capacity(by_pos.len());
        let mut occupied: HashSet<Coord> = HashSet::with_capacity(by_pos.len());
        for (_, (id, mut c)) in by_pos {
            let track = self.tracks.get(&id).copied().unwrap_or_else(|| {
                self.next_track = self.next_track.wrapping_add(1).max(1);
                self.next_track
            });
            next_tracks.insert(id, track);
            self.stood
                .insert(id, Coord::new_unchecked(c.at.x as usize, c.at.y as usize));
            c.track = Some(track);
            occupied.insert(Coord::new_unchecked(c.at.x as usize, c.at.y as usize));
            out.push(c);
        }
        self.tracks = next_tracks;
        push_worm_tails(world, (seen, spotted), hero_coord, &mut occupied, &mut out);
        push_warnings_and_unseen(world, hero_coord, &mut occupied, &mut out);
        out
    }
}

/// The tail of each long worm in sight. A segment has no track: nothing tells it from the next.
// C: display.c display_monster (worm_tail)
fn push_worm_tails(
    world: &SimulationWorld,
    (seen, spotted): (&HashSet<Coord>, &HashSet<ActorId>),
    hero_coord: Coord,
    occupied: &mut HashSet<Coord>,
    out: &mut Vec<Creature>,
) {
    let tail = world
        .ruleset
        .monster_by_id(MonsterSpeciesId::LONG_WORM_TAIL);
    let look = def_look(tail, "long worm tail");
    let mut tails = worm_tails(world, spotted, seen);
    tails.sort_by_key(|(c, _)| (c.y, c.x));
    for (at, pet) in tails {
        if at != hero_coord && occupied.insert(at) {
            out.push(Creature {
                at: pos(at),
                sense: Sense::Seen,
                look: Some(look.clone()),
                pet,
                ridden: false,
                track: None,
            });
        }
    }
}

fn push_warnings_and_unseen(
    world: &SimulationWorld,
    hero_coord: Coord,
    occupied: &mut HashSet<Coord>,
    out: &mut Vec<Creature>,
) {
    let mut warnings = world.warnings();
    warnings.sort_by_key(|(c, _)| (c.y, c.x));
    for (at, level) in warnings {
        if at != hero_coord && occupied.insert(at) {
            out.push(Creature {
                at: pos(at),
                sense: Sense::Warning {
                    level: level.min(5) as u8,
                },
                look: None,
                pet: false,
                ridden: false,
                track: None,
            });
        }
    }
    for &at in &world.level.remembered_unseen {
        if at != hero_coord && occupied.insert(at) {
            out.push(Creature {
                at: pos(at),
                sense: Sense::Unseen,
                look: None,
                pet: false,
                ridden: false,
                track: None,
            });
        }
    }
}

fn build_cells(
    world: &SimulationWorld,
    (seen, spotted): &(HashSet<Coord>, HashSet<ActorId>),
) -> Vec<Cell> {
    let piles = world.floor_piles();
    let poses: HashMap<Coord, ActorId> = spotted
        .iter()
        .filter(|&&id| id != world.player_id)
        .filter(|&&id| {
            let shown = world.disguise_shown(id);
            matches!(shown, Some((MApType::Furniture | MApType::Object, _)))
        })
        .map(|&id| (world.arena.actors[id].coord, id))
        .collect();
    let mut cells = Vec::with_capacity(COLNO * ROWNO);
    for y in 0..ROWNO {
        for x in 0..COLNO {
            let c = Coord::new_unchecked(x, y);
            cells.push(if seen.contains(&c) {
                let now = world.sight_of(c, piles.get(&c).copied(), poses.get(&c).copied());
                let gas = world.shown_region(c).is_some();
                let mut cell = build_cell(world, &now, true);
                // the box she looks into has its lid up (C `gc.current_container`)
                let top = piles.get(&c).map(|pile| pile.0);
                if let (true, Some(objects)) =
                    (top.is_some() && top == world.looted(), &mut cell.objects)
                {
                    objects.top.state.open = true;
                }
                Cell { gas, ..cell }
            } else {
                let mut memory = world.level.last_seen.get(&c).cloned().unwrap_or_default();
                // a trap she knows of without having seen its square
                memory.trap = memory.trap.or_else(|| world.known_trap(c));
                build_cell(world, &memory, false)
            });
        }
    }
    cells
}

fn build_cell(world: &SimulationWorld, saw: &LastSeen, seen: bool) -> Cell {
    let objects = saw.object.as_ref().map(|o| Objects {
        top: seen_look(world, o),
        pile: o.pile,
    });
    let trap = saw.trap.map(trap_kind);
    let Some(ground) = saw.ground else {
        return Cell {
            trap,
            objects,
            ..Cell::default()
        };
    };
    let (terrain, feature) = ground_view(&ground);
    Cell {
        terrain: Some(terrain),
        seen,
        lit: ground.lit,
        feature,
        trap,
        objects,
        engraving: ground.engraving,
        gas: false,
    }
}

/// The ground and the furniture of a map symbol, by the names the contract cites
/// (defsym.h:90-152).
#[allow(non_upper_case_globals)] // C's names of the symbols
fn ground_view(ground: &SeenGround) -> (Terrain, Option<Feature>) {
    use cmap::*;
    use Axis::{EastWest, NorthSouth};
    let door = |open, wall| Terrain::Door { open, wall };
    let bridge = |open, wall| Terrain::Drawbridge { open, wall };
    let terrain = match ground.sym as usize {
        S_stone => Terrain::Rock,
        S_vwall..=S_trwall => Terrain::Wall,
        S_ndoor => Terrain::Doorway,
        S_vodoor => door(true, NorthSouth),
        S_hodoor => door(true, EastWest),
        S_vcdoor => door(false, NorthSouth),
        S_hcdoor => door(false, EastWest),
        S_bars => Terrain::Bars,
        S_tree => Terrain::Tree,
        S_corr | S_litcorr | S_engrcorr => Terrain::Corridor,
        S_pool => Terrain::Pool,
        S_ice => Terrain::Ice,
        S_lava => Terrain::Lava,
        S_lavawall => Terrain::LavaWall,
        S_vodbridge => bridge(true, NorthSouth),
        S_hodbridge => bridge(true, EastWest),
        S_vcdbridge => bridge(false, NorthSouth),
        S_hcdbridge => bridge(false, EastWest),
        S_air => Terrain::Air,
        S_cloud => Terrain::Cloud,
        S_water => Terrain::Water,
        _ => return (Terrain::Floor, furniture(ground)),
    };
    (terrain, None)
}

/// What stands on the floor.
#[allow(non_upper_case_globals)] // C's names of the symbols
fn furniture(ground: &SeenGround) -> Option<Feature> {
    use cmap::*;
    let stairs = |up, branch| Feature::Stairs { up, branch };
    let ladder = |up, branch| Feature::Ladder { up, branch };
    Some(match ground.sym as usize {
        S_upstair => stairs(true, false),
        S_dnstair => stairs(false, false),
        S_brupstair => stairs(true, true),
        S_brdnstair => stairs(false, true),
        S_upladder => ladder(true, false),
        S_dnladder => ladder(false, false),
        S_brupladder => ladder(true, true),
        S_brdnladder => ladder(false, true),
        S_altar => Feature::Altar {
            align: match ground.altar {
                Some((_, true)) => AltarAlign::Other,
                Some((god, false)) => altar_align(god),
                None => AltarAlign::Unaligned,
            },
        },
        S_grave => Feature::Grave,
        S_throne => Feature::Throne,
        S_sink => Feature::Sink,
        S_fountain => Feature::Fountain,
        _ => return None,
    })
}

fn altar_align(align: Alignment) -> AltarAlign {
    match align {
        Alignment::Unaligned => AltarAlign::Unaligned,
        Alignment::Chaotic => AltarAlign::Chaotic,
        Alignment::Neutral => AltarAlign::Neutral,
        Alignment::Lawful => AltarAlign::Lawful,
    }
}

fn trap_kind(kind: TrapType) -> Trap {
    match kind {
        TrapType::Arrow => Trap::ArrowTrap,
        TrapType::Dart => Trap::DartTrap,
        TrapType::RockFall => Trap::FallingRockTrap,
        TrapType::Pit => Trap::Pit,
        TrapType::SpikedPit => Trap::SpikedPit,
        TrapType::Teleport => Trap::TeleportationTrap,
        TrapType::Fire => Trap::FireTrap,
        TrapType::LevelTeleport => Trap::LevelTeleporter,
        TrapType::Polymorph => Trap::PolymorphTrap,
        TrapType::AntiMagic => Trap::AntiMagicTrap,
        TrapType::SleepingGas => Trap::SleepingGasTrap,
        TrapType::Rust => Trap::RustTrap,
        TrapType::Web => Trap::Web,
        TrapType::SqueakyBoard => Trap::SqueakyBoard,
        TrapType::BearTrap => Trap::BearTrap,
        TrapType::Landmine => Trap::LandMine,
        TrapType::RollingBoulder => Trap::RollingBoulderTrap,
        TrapType::Hole => Trap::Hole,
        TrapType::TrapDoor => Trap::TrapDoor,
        TrapType::MagicPortal => Trap::MagicPortal,
        TrapType::Statue => Trap::StatueTrap,
        TrapType::Magic => Trap::MagicTrap,
        TrapType::VibratingSquare => Trap::VibratingSquare,
    }
}

fn theme_of(branch: BranchId) -> Theme {
    match branch {
        BranchId::GnomishMines => Theme::Mines,
        BranchId::Gehennom | BranchId::VladsTower => Theme::Gehennom,
        BranchId::Sokoban => Theme::Sokoban,
        BranchId::FortLudios => Theme::Knox,
        _ => Theme::Main,
    }
}

fn level_key(branch: BranchId, depth: usize) -> u64 {
    ((branch as u64) << 32) | (depth as u64 & 0xffff_ffff)
}

pub(crate) fn pos(c: Coord) -> Pos {
    Pos::new(c.x as u16, c.y as u16)
}
