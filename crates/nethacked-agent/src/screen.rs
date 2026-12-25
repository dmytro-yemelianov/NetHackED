//! The one screen: every map cell as a C glyph, colour and layer, so all
//! frontends draw the same map (C `display.c`).

use std::collections::HashSet;

use nethacked_arena::{ActorId, ActorRecord, MApType};
use nethacked_data::{monster_color, MonsterDef, MonsterSpeciesId, NO_COLOR};
use nethacked_sim::question::BrowseView;
use nethacked_sim::{Coord, SimulationWorld, COLNO, ROWNO};
use serde::{Deserialize, Serialize};

mod browse;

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
    /// Terrain in sight, or a cloud of gas over it.
    Terrain,
    /// Out of sight: what the hero remembers.
    Remembered,
    /// The inside of the engulfer that holds the hero (C `swallow_to_glyph`).
    Swallow,
    /// One square of a ray in flight (C `zapdir_to_glyph`); only in a
    /// [`crate::effects::ScreenEffect`], never in the map.
    Zap,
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
    let mut screen = match browsed(world) {
        Some(view) => browse::screen(world, &view, perception),
        None => swallowed(world).unwrap_or_else(|| perceived(world, perception)),
    };
    if on_rogue_level(world) {
        let cells = screen.rows.iter_mut().flatten();
        cells.for_each(|c| c.color = NO_COLOR);
    }
    screen
}

/// What a detection or `#terrain` shows while she looks about.
fn browsed(world: &SimulationWorld) -> Option<BrowseView> {
    world.pending.as_ref()?;
    world.pending_question()?.browse
}

/// Whether the hero is on the Rogue level, which C draws with no colour: the
/// default symbol set there is `nocolor`. The engine's glyphs and memory keep
/// their colours; only what is shown loses them.
// C: symbols.c init_rogue_symbols, display.c reset_glyphmap
pub(crate) fn on_rogue_level(world: &SimulationWorld) -> bool {
    world.level_by_name("rogue") == Some((world.current_branch, world.depth))
}

fn perceived(world: &SimulationWorld, perception: Perception) -> Screen {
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
        let tail = world
            .ruleset
            .monster_by_id(MonsterSpeciesId::LONG_WORM_TAIL);
        let tail = def_glyph(tail);
        let tails = worm_tails(world, &sensed, &seen).into_iter();
        let tails = tails.map(|(c, tame)| (c, Some((tail, tame, CellKind::Monster))));
        let monsters = monsters.chain(tails);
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
        self.cloud_layer(c)
            .or_else(|| self.hero_layer(c))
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

    /// A cloud of gas in sight hides even the hero in it.
    fn cloud_layer(&self, c: Coord) -> Option<Cell> {
        let region = self.seen.at(c).then(|| self.world.shown_region(c))??;
        Some(cell(self.world.show_region(region), CellKind::Terrain))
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
        let terrain = || cell(self.world.terrain_glyph_in_sight(c), CellKind::Terrain);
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

/// The squares of the tails of the long worms the hero spots, where she sees
/// them, each as C's `PM_LONG_WORM_TAIL` (`display_monster` with `worm_tail`;
/// `newsym` shows a tail only where `cansee` and the worm is visible, not one
/// that is only sensed), and whether the worm is tame.
// C: display.c newsym, display_monster
pub(crate) fn worm_tails(
    world: &SimulationWorld,
    sensed: &HashSet<ActorId>,
    seen: &HashSet<Coord>,
) -> Vec<(Coord, bool)> {
    let mut out = Vec::new();
    for &id in sensed.iter().filter(|&&id| id != world.player_id) {
        let Some(m) = world.arena.actors.get(id).filter(|m| m.mon.wormno != 0) else {
            continue;
        };
        if !world.canseemon(m) {
            continue;
        }
        let tame = (m.is_tame || m.tameness > 0) && !world.hallucination();
        let segments = &world.worms.segments[usize::from(m.mon.wormno)];
        for &c in segments
            .iter()
            .skip(1)
            .filter(|c| c.x != 0 && seen.contains(c))
        {
            out.push((c, tame));
        }
    }
    out
}

/// The screen of a hero inside an engulfer: everything else is cleared and
/// the engulfer's stomach is drawn round her, in its colour; `None` when she
/// is not swallowed.
// C: display.c swallowed
fn swallowed(world: &SimulationWorld) -> Option<Screen> {
    use nethacked_data::symbols::{cmap, MAP_SYMS};
    let holder = world.plight.ustuck.filter(|_| world.plight.uswallow)?;
    let rules = &world.ruleset;
    let color = rules
        .monster_for_actor(world.arena.actors.get(holder)?)
        .and_then(|d| d.id)
        .map_or(NO_COLOR, monster_color);
    let blank = Cell {
        ch: ' ',
        kind: CellKind::Blank,
        color: NO_COLOR,
        pet: false,
    };
    let mut rows = vec![vec![blank; COLNO]; ROWNO];
    let at = world.hero_coord();
    let stomach = [
        (0, 0, cmap::S_sw_tl),
        (1, 0, cmap::S_sw_tc),
        (2, 0, cmap::S_sw_tr),
        (0, 1, cmap::S_sw_ml),
        (2, 1, cmap::S_sw_mr),
        (0, 2, cmap::S_sw_bl),
        (1, 2, cmap::S_sw_bc),
        (2, 2, cmap::S_sw_br),
    ];
    for (i, j, sym) in stomach {
        let (Some(x), Some(y)) = ((at.x + i).checked_sub(1), (at.y + j).checked_sub(1)) else {
            continue;
        };
        // C isok(): column 0 is off the map
        if x != 0 && x < COLNO && y < ROWNO {
            rows[y][x] = cell((MAP_SYMS[sym].symbol, color), CellKind::Swallow);
        }
    }
    if world.canspotself() {
        rows[at.y][at.x] = cell(hero_glyph(world), CellKind::Hero);
    }
    Some(Screen { rows })
}

/// What a monster's cell shows: the glyph, whether it is tame, the kind.
type Shown = (Glyph, bool, CellKind);

/// What the hero sees of a monster: the disguise of a mimic the engine's
/// `glyph_at` still draws as one (a map symbol is terrain, an object is an
/// object), else its species, marked when tame.
// C: display.c display_monster (m_ap_type, sensed), mapglyph MG_PET
fn shown_glyph(world: &SimulationWorld, id: ActorId, m: &ActorRecord) -> Shown {
    let rules = &world.ruleset;
    let disguised = world.disguise_shown(id).and_then(|(ap, _)| match ap {
        MApType::Furniture => world.disguise_glyph(id).map(|g| (g, CellKind::Terrain)),
        MApType::Monster => world
            .disguise_monster_glyph(id)
            .map(|g| (g, CellKind::Monster)),
        MApType::Object => world.disguise_glyph(id).map(|g| (g, CellKind::Object)),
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

/// The hero's glyph: its form's, else `@`.
fn hero_glyph(world: &SimulationWorld) -> Glyph {
    hero_form(world).map_or(('@', NO_COLOR), |d| def_glyph(Some(d)))
}

/// The hero's monster: its polymorph form, else its role's (C `u.umonnum`).
pub(crate) fn hero_form(world: &SimulationWorld) -> Option<&MonsterDef> {
    let rules = &world.ruleset;
    if world.hero.upolyd() {
        u16::try_from(world.hero.umonnum)
            .ok()
            .and_then(|i| rules.monster_by_id(MonsterSpeciesId(i)))
    } else {
        world
            .role_id
            .and_then(|r| rules.original_monster_for_role(r))
    }
}
