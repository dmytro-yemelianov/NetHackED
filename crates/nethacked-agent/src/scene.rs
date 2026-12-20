//! Translator from `SimulationWorld` to a `nethacked-scene` `Scene`.
//!
//! Only exposes what the hero sees, senses, or remembers, keeping `Scene::check`
//! and `check_pair` invariants. Creature `track` IDs are never returned to a
//! creature once lost from perception.

use std::collections::{BTreeMap, HashMap, HashSet};

use nethacked_arena::{ActorId, ItemId, ItemLocation};
use nethacked_scene::{
    AltarAlign, Axis, Cell, Creature, Feature, Hero, Hud, Level, Objects, Pos, Scene, Sense,
    Terrain, Theme, Trap, Vitals, CONTRACT,
};
use nethacked_sim::{Coord, SimulationWorld, COLNO, ROWNO};
use nethacked_types::{Alignment, BranchId, DoorState, Tile, TrapState, TrapType};

use crate::scene_look::{creature_from_actor, item_look, monster_look};
use crate::session::AgentSession;
use crate::status::status_of;

/// Stateful scene translator that assigns monotonic `seq` numbers and privacy-safe
/// creature `track` IDs across consecutive frames of one game.
#[derive(Debug, Default)]
pub struct SceneTracker {
    seq: u64,
    level_key: Option<u64>,
    next_track: u32,
    tracks: HashMap<ActorId, u32>,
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
            (vec![Cell::default(); COLNO * ROWNO], Vec::new())
        } else {
            let perception = world.compute_perception();
            let mut cells = build_cells(world, &perception.0);
            let creatures = self.build_creatures(world, &perception, hero_coord, &mut cells);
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

    /// Convenience wrapper over an [`AgentSession`].
    pub fn translate_session(
        &mut self,
        session: &AgentSession,
        messages: &[String],
        status: &[String],
    ) -> Scene {
        self.translate(session.world(), messages, status)
    }

    fn build_creatures(
        &mut self,
        world: &SimulationWorld,
        (seen, spotted): &(HashSet<Coord>, HashSet<ActorId>),
        hero_coord: Coord,
        cells: &mut [Cell],
    ) -> Vec<Creature> {
        let mut by_pos: BTreeMap<(usize, usize), (ActorId, Creature)> = BTreeMap::new();
        for &id in spotted {
            if id == world.player_id {
                continue;
            }
            let Some(m) = world.arena.actors.get(id).filter(|m| !m.is_dead) else {
                continue;
            };
            if m.coord == hero_coord {
                continue;
            }
            if let Some(c) = creature_from_actor(world, id, m, seen.contains(&m.coord), cells) {
                by_pos.entry((m.coord.y, m.coord.x)).or_insert((id, c));
            }
        }
        let mut next_tracks = HashMap::new();
        let mut out = Vec::with_capacity(by_pos.len());
        let mut occupied: HashSet<Coord> = HashSet::with_capacity(by_pos.len());
        for (_, (id, mut c)) in by_pos {
            let track = self.tracks.get(&id).copied().unwrap_or_else(|| {
                self.next_track = self.next_track.wrapping_add(1).max(1);
                self.next_track
            });
            next_tracks.insert(id, track);
            c.track = Some(track);
            occupied.insert(Coord::new_unchecked(c.at.x as usize, c.at.y as usize));
            out.push(c);
        }
        self.tracks = next_tracks;
        push_warnings_and_unseen(world, hero_coord, &mut occupied, &mut out);
        out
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

fn build_hero(world: &SimulationWorld, hero_coord: Coord) -> Hero {
    let engulfed = world.plight.uswallow.then(|| {
        world
            .plight
            .ustuck
            .and_then(|id| world.arena.actors.get(id))
            .map(|m| monster_look(world, m))
    });
    Hero {
        at: pos(hero_coord),
        engulfed: engulfed.flatten(),
        underwater: false,
        blind: world.blind(),
        hallucinating: world.hallucination(),
        levitating: world.levitation(),
        riding: false,
    }
}

fn build_hud(world: &SimulationWorld, messages: &[String], status: &[String]) -> Hud {
    let st = status_of(world);
    Hud {
        messages: messages.to_vec(),
        status: status.to_vec(),
        vitals: Some(Vitals {
            hp: st.hp,
            hp_max: st.hpmax,
            pw: st.pw,
            pw_max: st.pwmax,
            ac: st.ac,
            xl: st.xl as i32,
            depth: world.depth as i32,
            gold: st.gold,
        }),
    }
}

fn build_cells(world: &SimulationWorld, seen: &HashSet<Coord>) -> Vec<Cell> {
    let tops = floor_tops(world);
    let mut cells = Vec::with_capacity(COLNO * ROWNO);
    for y in 0..ROWNO {
        for x in 0..COLNO {
            let c = Coord::new_unchecked(x, y);
            cells.push(build_cell(world, c, seen.contains(&c), tops.get(&c)));
        }
    }
    cells
}

fn build_cell(
    world: &SimulationWorld,
    c: Coord,
    is_seen: bool,
    top: Option<&(u64, ItemId, bool)>,
) -> Cell {
    let trap = revealed_trap(world, c);
    if !is_seen && !world.level.memory.contains_key(&c) {
        return Cell {
            trap,
            ..Cell::default()
        };
    }
    let (terrain, feature) = tile_view(world, c);
    let trap = trap.or_else(|| {
        matches!(world.level.get_tile(c), Tile::Pit { filled: false }).then_some(Trap::Pit)
    });
    let objects = is_seen
        .then_some(top)
        .flatten()
        .map(|&(_, id, pile)| Objects {
            top: item_look(world, &world.arena.items[id]),
            pile,
        });
    Cell {
        terrain: Some(terrain),
        seen: is_seen,
        lit: world.level.lit_at(c),
        feature: feature.filter(|_| terrain.takes_feature()),
        trap,
        objects,
        engraving: world.level.engravings.contains_key(&c),
        gas: false,
    }
}

fn floor_tops(world: &SimulationWorld) -> HashMap<Coord, (u64, ItemId, bool)> {
    let mut tops: HashMap<Coord, (u64, ItemId, bool)> = HashMap::new();
    for (id, item) in &world.arena.items {
        if let ItemLocation::Floor(c) = item.location {
            match tops.get_mut(&c) {
                Some(entry) => {
                    entry.2 = true;
                    if item.link >= entry.0 {
                        entry.0 = item.link;
                        entry.1 = id;
                    }
                }
                None => {
                    tops.insert(c, (item.link, id, false));
                }
            }
        }
    }
    tops
}

fn tile_view(world: &SimulationWorld, c: Coord) -> (Terrain, Option<Feature>) {
    let floor = |f| (Terrain::Floor, Some(f));
    match world.level.get_tile(c) {
        Tile::Stone => (Terrain::Rock, None),
        Tile::Wall { .. } | Tile::SecretDoor { .. } => (Terrain::Wall, None),
        Tile::Corr => (Terrain::Corridor, None),
        Tile::Room | Tile::Pit { .. } => (Terrain::Floor, None),
        Tile::Door { state, .. } => (door_terrain(*state, || door_axis(world, c)), None),
        Tile::Stairs { up } => floor(Feature::Stairs {
            up: *up,
            branch: false,
        }),
        Tile::BranchStairs { up, .. } => floor(Feature::Stairs {
            up: *up,
            branch: true,
        }),
        Tile::Altar { align } => floor(Feature::Altar {
            align: altar_align(*align),
        }),
        Tile::HighAltar { .. } => floor(Feature::Altar {
            align: AltarAlign::Other,
        }),
        Tile::Drawbridge { open } => (
            Terrain::Drawbridge {
                open: *open,
                wall: door_axis(world, c),
            },
            None,
        ),
        Tile::Moat | Tile::Pool { frozen: false } => (Terrain::Pool, None),
        Tile::Pool { frozen: true } => (Terrain::Ice, None),
        Tile::Lava => (Terrain::Lava, None),
    }
}

fn door_terrain(state: DoorState, wall: impl FnOnce() -> Axis) -> Terrain {
    match state {
        DoorState::Open => Terrain::Door {
            open: true,
            wall: wall(),
        },
        DoorState::Closed | DoorState::Locked => Terrain::Door {
            open: false,
            wall: wall(),
        },
        DoorState::Broken | DoorState::NoDoor => Terrain::Doorway,
    }
}

fn door_axis(world: &SimulationWorld, c: Coord) -> Axis {
    if let Some(sq) = world.level.sq.get(&c) {
        return if sq.horizontal {
            Axis::EastWest
        } else {
            Axis::NorthSouth
        };
    }
    let horiz = |x: Option<usize>| {
        x.and_then(|x| Coord::new(x, c.y))
            .is_some_and(|n| matches!(world.level.get_tile(n), Tile::Wall { horizontal: true }))
    };
    if horiz(c.x.checked_sub(1)) || horiz(c.x.checked_add(1)) {
        Axis::EastWest
    } else {
        Axis::NorthSouth
    }
}

fn altar_align(align: Alignment) -> AltarAlign {
    match align {
        Alignment::Unaligned => AltarAlign::Unaligned,
        Alignment::Chaotic => AltarAlign::Chaotic,
        Alignment::Neutral => AltarAlign::Neutral,
        Alignment::Lawful => AltarAlign::Lawful,
    }
}

fn revealed_trap(world: &SimulationWorld, c: Coord) -> Option<Trap> {
    let trap = world.level.traps.get(&c)?;
    (trap.state == TrapState::Revealed).then(|| trap_kind(trap.trap_type))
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
    }
}

fn theme_of(branch: BranchId) -> Theme {
    match branch {
        BranchId::GnomishMines => Theme::Mines,
        BranchId::Gehennom | BranchId::VladsTower | BranchId::WizardsTower => Theme::Gehennom,
        BranchId::Sokoban => Theme::Sokoban,
        BranchId::FortLudios => Theme::Knox,
        _ => Theme::Main,
    }
}

fn level_key(branch: BranchId, depth: usize) -> u64 {
    let code: u64 = match branch {
        BranchId::DungeonsOfDoom => 1,
        BranchId::GnomishMines => 2,
        BranchId::Sokoban => 3,
        BranchId::Gehennom => 4,
        BranchId::AstralPlane => 5,
        BranchId::Quest => 6,
        BranchId::WizardsTower => 7,
        BranchId::VladsTower => 8,
        BranchId::FortLudios => 9,
        BranchId::RogueLevel => 10,
    };
    (code << 32) | (depth as u64 & 0xffff_ffff)
}

pub(crate) fn pos(c: Coord) -> Pos {
    Pos::new(c.x as u16, c.y as u16)
}
