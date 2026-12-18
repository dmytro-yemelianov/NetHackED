//! The one screen: every map cell as a C glyph, colour and layer, so all
//! frontends draw the same map (C `display.c`).

use std::collections::HashSet;

use nethacked_arena::{ActorId, ActorRecord, MApType};
use nethacked_data::symbols::{map_glyph, MAP_SYMS};
use nethacked_data::{monster_color, MonsterDef, MonsterSpeciesId, ObjIdx, NO_COLOR};
use nethacked_sim::{Coord, SimulationWorld, COLNO, ROWNO};
use serde::{Deserialize, Serialize};

/// What a cell shows, top layer first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CellKind {
    /// Never seen.
    Blank,
    Hero,
    /// A monster the hero sees or senses.
    Monster,
    /// A monster the hero is warned of: the digit of its warning level
    /// (C `display_warning`).
    Warning,
    /// The top object of a pile in sight.
    Object,
    /// A seen trap in sight.
    Trap,
    /// Terrain in sight.
    Terrain,
    /// Out of sight: what the hero remembers.
    Remembered,
}

/// One map cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cell {
    pub ch: char,
    pub kind: CellKind,
    /// C colour index (`include/color.h` `CLR_*`, 0-15; 8 is `NO_COLOR`).
    pub color: u8,
    /// A tame monster in sight (C `MG_PET`): a frontend marks it (`hilite_pet`).
    #[serde(default)]
    pub pet: bool,
}

/// The map: `ROWNO` rows of `COLNO` cells.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Screen {
    pub rows: Vec<Vec<Cell>>,
}

impl Screen {
    /// The characters only, rows joined by `'\n'`.
    pub fn to_text(&self) -> String {
        let rows: Vec<String> = self
            .rows
            .iter()
            .map(|row| row.iter().map(|c| c.ch).collect())
            .collect();
        rows.join("\n")
    }
}

/// The screen of `world` as the hero perceives it now.
pub(crate) fn screen_of(world: &SimulationWorld) -> Screen {
    screen_with(world, world.compute_perception())
}

/// The screen of `world` given its `compute_perception()`, when the caller has it.
pub(crate) fn screen_with(world: &SimulationWorld, perception: Perception) -> Screen {
    let view = View::new(world, perception);
    let rows = (0..ROWNO)
        .map(|y| {
            (0..COLNO)
                .map(|x| view.glyph_at(Coord::new_unchecked(x, y)))
                .collect()
        })
        .collect();
    Screen { rows }
}

/// `SimulationWorld::compute_perception`: cells in sight, monsters sensed.
type Perception = (HashSet<Coord>, HashSet<ActorId>);

type Glyph = (char, u8);

/// One value per map cell: the screen reads it without hashing.
struct Grid<T>(Vec<T>);

impl<T: Clone> Grid<T> {
    fn filled(value: T) -> Self {
        Self(vec![value; COLNO * ROWNO])
    }

    fn of(items: impl IntoIterator<Item = (Coord, T)>, empty: T) -> Self {
        let mut grid = Self::filled(empty);
        for (c, value) in items {
            grid.0[c.y * COLNO + c.x] = value;
        }
        grid
    }

    fn at(&self, c: Coord) -> &T {
        &self.0[c.y * COLNO + c.x]
    }
}

/// What the hero perceives, gathered once per screen.
struct View<'a> {
    world: &'a SimulationWorld,
    seen: Grid<bool>,
    hero: Option<(Coord, Glyph)>,
    monsters: Grid<Option<Shown>>,
    warnings: Grid<Option<Glyph>>,
    /// C `GLYPH_INVISIBLE`: where the level remembers an unseen monster.
    unseen: Grid<bool>,
    objects: Grid<Option<Glyph>>,
    traps: Grid<Option<Glyph>>,
    memory: Grid<Option<Glyph>>,
}

impl<'a> View<'a> {
    fn new(world: &'a SimulationWorld, (seen, sensed): Perception) -> Self {
        let monsters = sensed
            .iter()
            .filter(|&&id| id != world.player_id)
            .filter_map(|&id| world.arena.actors.get(id).map(|m| (id, m)))
            .map(|(id, m)| (m.coord, Some(shown_glyph(world, id, m))));
        let objects = world.floor_object_glyphs().into_iter();
        let traps = world.level.traps.keys().map(|&c| (c, world.trap_glyph(c)));
        let memory = world.level.memory.iter().map(|(&c, &g)| (c, Some(g)));
        let warnings = world.warnings().into_iter();
        // C display_self: not drawn when the hero cannot spot herself
        let hero = world
            .arena
            .actors
            .get(world.player_id)
            .filter(|_| world.canspotself());
        Self {
            world,
            seen: Grid::of(seen.into_iter().map(|c| (c, true)), false),
            hero: hero.map(|h| (h.coord, hero_glyph(world))),
            monsters: Grid::of(monsters, None),
            warnings: Grid::of(warnings.map(|(c, n)| (c, Some(warning_glyph(n)))), None),
            unseen: Grid::of(
                world.level.remembered_unseen.iter().map(|&c| (c, true)),
                false,
            ),
            objects: Grid::of(objects.map(|(c, g)| (c, Some(g))), None),
            traps: Grid::of(traps, None),
            memory: Grid::of(memory, None),
        }
    }

    // C: display.c newsym
    fn glyph_at(&self, c: Coord) -> Cell {
        self.hero_layer(c)
            .or_else(|| self.monster_layer(c))
            .or_else(|| self.warnings.at(c).map(|g| cell(g, CellKind::Warning)))
            .or_else(|| self.unseen_layer(c))
            .or_else(|| self.sight_layer(c))
            .or_else(|| self.memory_layer(c))
            .unwrap_or(Cell {
                ch: ' ',
                kind: CellKind::Blank,
                color: NO_COLOR,
                pet: false,
            })
    }

    fn hero_layer(&self, c: Coord) -> Option<Cell> {
        let (at, glyph) = self.hero?;
        (at == c).then(|| cell(glyph, CellKind::Hero))
    }

    fn monster_layer(&self, c: Coord) -> Option<Cell> {
        self.monsters.at(c).map(|(g, pet, kind)| Cell {
            pet,
            ..cell(g, kind)
        })
    }

    /// C `map_invisible`: the `I` stays over what is in sight until the
    /// hero finds the square empty (`DEF_INVISIBLE`, no colour).
    fn unseen_layer(&self, c: Coord) -> Option<Cell> {
        (*self.unseen.at(c)).then(|| cell(('I', NO_COLOR), CellKind::Remembered))
    }

    /// In sight: the top object, else a seen trap, else the terrain.
    fn sight_layer(&self, c: Coord) -> Option<Cell> {
        if !self.seen.at(c) {
            return None;
        }
        let object = self.objects.at(c).map(|g| cell(g, CellKind::Object));
        let trap = || self.traps.at(c).map(|g| cell(g, CellKind::Trap));
        let terrain = || cell(self.world.terrain_glyph(c), CellKind::Terrain);
        Some(object.or_else(trap).unwrap_or_else(terrain))
    }

    fn memory_layer(&self, c: Coord) -> Option<Cell> {
        self.memory.at(c).map(|g| cell(g, CellKind::Remembered))
    }
}

fn cell((ch, color): Glyph, kind: CellKind) -> Cell {
    Cell {
        ch,
        kind,
        color,
        pet: false,
    }
}

/// C `def_warnsyms[level]` (drawing.c:39): '0' white, '1'-'3' red, '4'
/// magenta, '5' bright magenta.
fn warning_glyph(level: u32) -> Glyph {
    const COLORS: [u8; 6] = [15, 1, 1, 1, 5, 13]; // CLR_WHITE .. CLR_BRIGHT_MAGENTA
    let level = level.min(5) as usize;
    (char::from(b'0' + level as u8), COLORS[level])
}

/// A monster's species glyph and colour; `I` (C `DEF_INVISIBLE`) when its
/// species is unknown to the ruleset.
fn def_glyph(def: Option<&MonsterDef>) -> Glyph {
    def.map_or(('I', NO_COLOR), |d| {
        (d.glyph, d.id.map_or(NO_COLOR, monster_color))
    })
}

/// What a monster's cell shows: the glyph, whether it is tame, the kind.
type Shown = (Glyph, bool, CellKind);

/// What the hero sees of a monster: the disguise of a mimic the engine's
/// `glyph_at` still draws as one (a map symbol is terrain, an object is an
/// object), else its species, marked when tame.
// C: display.c display_monster (m_ap_type, sensed), mapglyph MG_PET
fn shown_glyph(world: &SimulationWorld, id: ActorId, m: &ActorRecord) -> Shown {
    let rules = &world.ruleset;
    let disguised = world.disguise_shown(id).and_then(|(ap, look)| match ap {
        MApType::Furniture => MAP_SYMS
            .get(look as usize)
            .map(|_| (map_glyph(look as usize), CellKind::Terrain)),
        MApType::Monster => u16::try_from(look)
            .ok()
            .and_then(|i| rules.monster_by_id(MonsterSpeciesId(i)))
            .map(|d| (def_glyph(Some(d)), CellKind::Monster)),
        MApType::Object => Some((object_disguise(world, look), CellKind::Object)),
        MApType::Nothing => None,
    });
    match disguised {
        Some((glyph, kind)) => (glyph, false, kind),
        None => (
            def_glyph(rules.monster_for_actor(m)),
            (m.is_tame || m.tameness > 0) && !world.hallucination(), // C: display.c:599
            CellKind::Monster,
        ),
    }
}

/// The class symbol and colour of the object a mimic looks like; the strange
/// object `]` (C `ILLOBJ_CLASS`, `objects[0]`, colour 0) for `otyp` 0.
fn object_disguise(world: &SimulationWorld, otyp: u32) -> Glyph {
    let idx = u16::try_from(otyp).ok().and_then(ObjIdx::from_c_otyp);
    match idx.and_then(|idx| Some((idx, world.ruleset.item_by_id(idx.kind()?)?))) {
        Some((idx, def)) => (def.class.symbol(), world.oc_color_at(idx)),
        None => (']', 0),
    }
}

/// The hero's glyph: its form's, else `@`.
fn hero_glyph(world: &SimulationWorld) -> Glyph {
    hero_form(world).map_or(('@', NO_COLOR), |d| def_glyph(Some(d)))
}

/// The hero's monster: its polymorph form, else its role's (C `u.umonnum`).
pub(crate) fn hero_form(world: &SimulationWorld) -> Option<&MonsterDef> {
    let rules = &world.ruleset;
    match &world.hero.polymorph {
        Some(form) => u16::try_from(form.monster_id)
            .ok()
            .and_then(|i| rules.monster_by_id(MonsterSpeciesId(i))),
        None => world
            .role_id
            .and_then(|r| rules.original_monster_for_role(r)),
    }
}
