//! Map memory: what the hero has seen of the current level.
//!
//! A seen cell remembers its top object, else a seen trap, else its terrain
//! (C `display.c` `_map_location`). Monsters are not remembered, but what a
//! mimic in sight poses as is (`display_monster`). The memory
//! lives on the level, so it leaves and returns with it.
//!
//! What the hero sees up close, on the map or as she walks past it, she has
//! observed (`map_object`, `see_nearby_objects`).

mod last_seen;
mod seen_state;
mod symset;

use std::collections::{HashMap, HashSet};

use nethacked_arena::{ActorId, ItemId, ItemRecord, MApType, MonState};
use nethacked_data::symbols::{cmap::*, MAP_SYMS};
use nethacked_data::{monster_color, ItemKindId as K, MonsterSpeciesId, ObjIdx, NO_COLOR};
use nethacked_dungeon::Posed;
use nethacked_types::{Coord, DbUnder, DoorState, ItemClass, Tile, TrapType};

use crate::actions::equipment::resolve_item_def;
use crate::SimulationWorld;

/// C `CLR_GRAY` (color.h), the colour of every generic object (objects.h
/// `GENERIC`).
pub const CLR_GRAY: u8 = 7;

/// Whether what lies at `at` is seen up close from `here`: a small square
/// with rounded corners, wider for one whose C `u.xray_range` (`xray`) is.
// C: `r` and `neardist` of display.c see_nearby_objects and map_object and of
// objnam.c distant_name
pub(crate) fn is_near(here: Coord, at: Coord, xray: i32) -> bool {
    let r = xray.max(2).unsigned_abs() as usize;
    let neardist = r * r * 2 - r;
    let (dx, dy) = (at.x.abs_diff(here.x), at.y.abs_diff(here.y));
    dx * dx + dy * dy <= neardist
}

/// The glyph of what `m` poses as: a corpse's and a statue's tell the species, a tengu's when
/// it has none.
// C: display.c display_monster; display.h obj_to_glyph
pub(crate) fn posed_as(m: &MonState) -> Option<Posed> {
    let otyp = m.mappearance;
    match m.m_ap_type {
        MApType::Furniture => Some(Posed::Furniture(otyp)),
        MApType::Object => {
            let of = |kind: K| otyp == u32::from(kind.obj_index().c_otyp());
            let body = of(K::CORPSE) || of(K::STATUE);
            let corpsenm = body.then(|| m.mcorpsenm.unwrap_or(MonsterSpeciesId::TENGU.0.into()));
            Some(Posed::Object { otyp, corpsenm })
        }
        MApType::Monster | MApType::Nothing => None,
    }
}

impl SimulationWorld {
    /// The glyph and C colour the hero remembers at `c`, if it has seen `c`.
    pub fn remembered_glyph(&self, c: Coord) -> Option<(char, u8)> {
        self.level.memory.get(&c).copied()
    }

    /// Remember every cell the hero sees now; where she sees a mimic, what
    /// it poses as. A monster drawn as itself has been seen (`meverseen`).
    // C: display.c _map_location, display_monster
    pub fn update_memory(&mut self) {
        let (seen, spotted) = self.compute_perception();
        let mut disguises = HashMap::new();
        // a monster shown in sight wipes the 'I' there (C newsym)
        for id in spotted {
            if id != self.player_id {
                self.shows_up(id); // display_monster: one drawn as itself is seen
            }
            let at = self.arena.actors[id].coord;
            if seen.contains(&at) {
                self.level.remembered_unseen.remove(&at);
                disguises.extend(self.disguise_in_sight(id).map(|shown| (at, (id, shown))));
            }
        }
        self.specify_near_generics(&seen);
        let piles = self.floor_piles();
        let recalculated = self.sees_from_vision();
        for c in seen {
            if self.shown_region(c).is_some() {
                continue; // a cloud is drawn, not what is under it
            }
            if !(recalculated && self.vision.cansee.contains(c)) {
                self.see_side(c);
            }
            let (pile, disguise) = (piles.get(&c).copied(), disguises.get(&c));
            let saw = self.sight_of(c, pile, disguise.map(|(mon, _)| *mon));
            self.level.last_seen.insert(c, saw);
            if let Some(&(_, (glyph, posed))) = disguise {
                self.level.remember(c, glyph, posed);
                continue;
            }
            let glyph = pile
                .map(|(id, _)| self.map_glyph_of(id).0)
                .or_else(|| self.trap_glyph(c))
                .unwrap_or_else(|| self.terrain_glyph(c));
            self.level.remember(c, glyph, None);
        }
        // she feels her own square when she does not see it (C newsym)
        let here = self.hero_coord();
        if !self.cansee(here) && !self.plight.uswallow && !self.plight.uinwater {
            self.feel_location(here, &mut Vec::new());
        }
    }

    /// What a mimic in sight leaves in the hero's memory: its disguise, also
    /// while she senses what it is; nothing where she only detects it (C
    /// `DETECTED`).
    // not modelled: while she hallucinates, a random object (M8, as for the
    // objects she remembers)
    // C: display.c display_monster (`PHYSICALLY_SEEN`)
    fn disguise_in_sight(&self, mon: ActorId) -> Option<((char, u8), Option<Posed>)> {
        let m = &self.arena.actors[mon];
        let see_it = self.canseemon(m) || self.tp_sensemon(m) || self.match_warn_of_mon(m);
        let glyph = see_it.then(|| self.disguise_glyph(mon)).flatten()?;
        Some((glyph, posed_as(&m.mon)))
    }

    /// What a mimic posed as at `at`, which the map still shows out of sight, whether it is
    /// there or has left. In sight C draws what lies there.
    // C: display.c display_monster, the hero's memory of a mimic
    pub(crate) fn remembered_pose(&self, at: Coord) -> Option<Posed> {
        let posed = self.level.posed.get(&at).copied()?;
        (!self.cansee(at)).then_some(posed)
    }

    /// The symbol and colour of what a mimic poses as on the map: a map
    /// symbol, or an object (the strange object `]`, `objects[0]` of colour
    /// 0, for `otyp` 0). `None` for a monster that poses as none, or as a
    /// monster (`disguise_monster_glyph` has that one).
    // not modelled: the generic look of a potion far away and the colour of
    // a corpse's species (display.c map_object, obj_to_glyph)
    // C: display.c display_monster
    pub fn disguise_glyph(&self, mon: ActorId) -> Option<(char, u8)> {
        let m = &self.arena.actors[mon].mon;
        let look = m.mappearance;
        match m.m_ap_type {
            MApType::Furniture => MAP_SYMS
                .get(look as usize)
                .map(|_| self.disguise_cmap(mon, look as usize)),
            MApType::Object => Some(self.otyp_glyph(look)),
            MApType::Monster | MApType::Nothing => None,
        }
    }

    /// The symbol and colour of an object of the type `otyp`, the strange
    /// object's for a number that is none.
    // C: display.h obj_to_glyph
    pub(crate) fn otyp_glyph(&self, otyp: u32) -> (char, u8) {
        let idx = u16::try_from(otyp).ok().and_then(ObjIdx::from_c_otyp);
        match idx.filter(|idx| idx.kind().is_some()) {
            Some(idx) => {
                let class = self.objects.row(idx).class;
                (self.class_symbol(class), self.oc_color_at(idx))
            }
            None => (self.class_symbol(ItemClass::Illegal), 0),
        }
    }

    /// The symbol and colour of the furniture `sym` a mimic poses as.
    #[allow(non_upper_case_globals)] // C's names of the symbols
    fn disguise_cmap(&self, mon: ActorId, sym: usize) -> (char, u8) {
        let glyph = self.cmap_glyph(sym);
        match sym {
            S_altar => (glyph.0, symset::altar_color(self.mimic_altar(mon))),
            _ => glyph,
        }
    }

    /// The symbol and colour of the monster a mimic poses as (`M_AP_MONSTER`:
    /// `monnum_to_glyph(mappearance)`): `None` for a monster that poses as
    /// no monster, or as a species the ruleset does not have. Not part of
    /// `disguise_glyph`: C shows it with `show_glyph`, and what the hero
    /// remembers of the square is not it.
    // C: display.c display_monster
    pub fn disguise_monster_glyph(&self, mon: ActorId) -> Option<(char, u8)> {
        let m = &self.arena.actors[mon].mon;
        if m.m_ap_type != MApType::Monster {
            return None;
        }
        let species = u16::try_from(m.mappearance).ok()?;
        let def = self.ruleset.monster_by_id(MonsterSpeciesId(species))?;
        Some((def.glyph, def.id.map_or(NO_COLOR, monster_color)))
    }

    /// The class symbol and colour of the top object of every floor pile.
    // C: display.c map_object
    pub fn floor_object_glyphs(&self) -> HashMap<Coord, (char, u8)> {
        let tops = self.floor_piles().into_iter();
        tops.map(|(c, (id, _))| (c, self.map_glyph_of(id).0))
            .collect()
    }

    /// The class symbol and colour of an object, by this game's looks. A corpse
    /// has the colour of its species; a statue has its type's.
    // C: display.h corpse_to_glyph; display.c reset_glyphmap
    pub(crate) fn object_glyph(&self, item: &ItemRecord) -> (char, u8) {
        if let Some(mndx) = self.corpsenm_of(item).filter(|_| item.is_corpse()) {
            let species = self.ruleset.monsters[mndx].id;
            // C mons[].mcolor; a pack's monster has none
            let color = species.map_or(NO_COLOR, monster_color);
            return (self.class_symbol(item.class), color);
        }
        let def = match &item.definition {
            Some(identity) => self.ruleset.item_for_definition(identity),
            None => self.ruleset.item(&item.name),
        };
        let color = def
            .and_then(|d| d.id)
            .map_or(NO_COLOR, |id| self.oc_color(id));
        (self.class_symbol(item.class), color)
    }

    /// The class symbol and colour of an object that the hero has seen if
    /// `dknown`: the generic object's while its look would give away what she
    /// does not know. Not modelled: a statue's monster letter and a
    /// hallucinated glyph.
    // C: display.h obj_to_glyph
    pub(crate) fn obj_to_glyph(&self, item: &ItemRecord, dknown: bool) -> (char, u8) {
        if !dknown && self.obj_is_generic(item) {
            return (self.class_symbol(item.class), CLR_GRAY);
        }
        self.object_glyph(item)
    }

    /// Whether an object looks like any other of its class until it is seen: a
    /// potion, a gem but for the gray stones and rocks, a spellbook but for
    /// the novel and the Book of the Dead. The caller has `dknown`.
    // C: display.h obj_is_generic
    fn obj_is_generic(&self, item: &ItemRecord) -> bool {
        // C's markers (objects.h): FIRST_REAL_GEM to LAST_GLASS_GEM, and
        // FIRST_SPELL to LAST_SPELL
        let hidden = [
            (K::DILITHIUM_CRYSTAL, K::WORTHLESS_VIOLET_GLASS),
            (K::SPE_DIG, K::SPE_BLANK_PAPER),
        ];
        let def = resolve_item_def(item, &self.ruleset);
        let otyp = def.and_then(|d| d.id).map(|id| id.obj_index());
        let within = |(first, last): (K, K)| {
            otyp.is_some_and(|o| (first.obj_index()..=last.obj_index()).contains(&o))
        };
        item.class == ItemClass::Potion || hidden.into_iter().any(within)
    }

    /// The symbol and colour the map has for the object `id` (C `map_object`),
    /// and whether it is only "some potion".
    // C: display.h glyph_is_generic_object of its obj_to_glyph
    pub fn map_glyph_of(&self, id: ItemId) -> ((char, u8), bool) {
        let item = &self.arena.items[id];
        let glyph = self.obj_to_glyph(item, item.obj.dknown);
        (glyph, !item.obj.dknown && self.obj_is_generic(item))
    }

    /// The top object of each pile near `here` whose look the hero has not
    /// seen, in C's order: rows, then columns.
    pub(crate) fn unseen_objects_near(&self, here: Coord) -> Vec<(Coord, ItemId)> {
        let unseen = |id: ItemId| !self.arena.items[id].obj.dknown;
        let tops = self.floor_piles().into_iter().map(|(c, (id, _))| (c, id));
        let mut near: Vec<_> = tops
            .filter(|(c, id)| is_near(here, *c, self.plight.xray_range) && unseen(*id))
            .collect();
        near.sort_by_key(|(c, _)| (c.y, c.x));
        near
    }

    /// The hero marks the top object of nearby piles as seen up close, and the
    /// map shows what it showed as generic. `cansee` are the squares she saw
    /// last. Its caller asks whether she sees at all.
    // C: display.c see_nearby_objects
    pub(crate) fn see_nearby_objects(&mut self, cansee: &HashSet<Coord>) {
        for (c, id) in self.unseen_objects_near(self.hero_coord()) {
            if !cansee.contains(&c) {
                continue;
            }
            let (glyph, generic) = self.map_glyph_of(id);
            self.observe_object(id);
            if generic && self.remembered_glyph(c) == Some(glyph) {
                self.map_object(c, id); // C newsym_force
            }
        }
    }

    /// Drawing the map observes a generic object that is near and in sight:
    /// it becomes a specific one. Any other object waits for her next move
    /// ([`Self::see_nearby_objects`]).
    // C: part of `map_object` (display.c)
    fn specify_near_generics(&mut self, cansee: &HashSet<Coord>) {
        if !self.observes() {
            return; // blind, C's `cansee` is false
        }
        for (c, id) in self.unseen_objects_near(self.hero_coord()) {
            if cansee.contains(&c) && self.map_glyph_of(id).1 {
                self.observe_object(id);
            }
        }
    }

    /// The symbol and colour of a seen trap at `c`.
    // C: display.c map_trap
    pub fn trap_glyph(&self, c: Coord) -> Option<(char, u8)> {
        self.seen_trap_sym(c).map(|sym| self.cmap_glyph(sym))
    }

    /// The C map symbol (`cmap::S_*`) of a seen trap at `c`.
    pub fn seen_trap_sym(&self, c: Coord) -> Option<usize> {
        let trap = self.level.traps.get(&c)?;
        (trap.tseen).then(|| trap_sym(trap.trap_type))
    }

    /// The symbol and colour of the terrain at `c`, a square in sight, with
    /// the side the hero sees now.
    pub fn terrain_glyph_in_sight(&self, c: Coord) -> (char, u8) {
        self.ground_glyph(self.terrain_sym_from(c, self.sides_with_view(c)), c)
    }

    /// The symbol and colour of the terrain at `c`, from the sides that the
    /// hero has seen of it.
    pub fn terrain_glyph(&self, c: Coord) -> (char, u8) {
        self.ground_glyph(self.terrain_sym(c), c)
    }

    /// The C map symbol (`cmap::S_*`) of the terrain at `c`.
    // C: display.c back_to_glyph
    pub fn terrain_sym(&self, c: Coord) -> usize {
        self.terrain_sym_from(c, self.level.seenv(c))
    }

    /// [`Self::terrain_sym`] of a square seen from the sides `seenv`.
    // C: display.c back_to_glyph
    pub(crate) fn terrain_sym_from(&self, c: Coord, seenv: u8) -> usize {
        let horizontal = self.rm_horizontal(c);
        match self.level.get_tile(c) {
            Tile::Stone | Tile::SecretCorr => match self.level.flags.arboreal {
                true => S_tree,
                false => S_stone,
            },
            Tile::Wall { .. } | Tile::SecretDoor { .. } => self.wall_sym(c, seenv),
            Tile::Room => S_room,
            Tile::Corr => S_corr,
            Tile::Door { state, .. } => door_sym(*state, horizontal),
            Tile::Stairs { up: true } => S_upstair,
            Tile::Stairs { up: false } => S_dnstair,
            Tile::BranchStairs { up: true, .. } => S_brupstair,
            Tile::BranchStairs { up: false, .. } => S_brdnstair,
            Tile::Altar { .. } => S_altar,
            Tile::DrawbridgeWall if horizontal => S_hcdbridge,
            Tile::DrawbridgeWall => S_vcdbridge,
            Tile::Drawbridge { open: true, .. } if horizontal => S_hodbridge,
            Tile::Drawbridge { open: true, .. } => S_vodbridge,
            // a raised bridge shows what it spans
            Tile::Drawbridge { under, .. } => match under {
                DbUnder::Moat => S_pool,
                DbUnder::Lava => S_lava,
                DbUnder::Ice => S_ice,
                DbUnder::Floor => S_room,
            },
            tile => water_or_furniture_sym(tile),
        }
    }

    /// [`Self::rm_horizontal`] of a level that was not made with it: a door's west or east
    /// neighbour is a horizontal wall.
    pub(crate) fn in_horizontal_wall(&self, c: Coord) -> bool {
        let wall = |x: Option<usize>| {
            x.and_then(|x| Coord::new(x, c.y))
                .is_some_and(|n| *self.level.get_tile(n) == Tile::HWALL)
        };
        wall(c.x.checked_sub(1)) || wall(c.x.checked_add(1))
    }
}

/// The rest of C `back_to_glyph`: liquids, furniture and the open sky.
// C: display.c back_to_glyph
fn water_or_furniture_sym(tile: &Tile) -> usize {
    match tile {
        Tile::Moat | Tile::Pool => S_pool,
        Tile::Water => S_water,
        Tile::Ice { .. } => S_ice,
        Tile::Lava => S_lava,
        Tile::LavaWall => S_lavawall,
        Tile::IronBars => S_bars,
        Tile::Tree { .. } => S_tree,
        Tile::Ladder { up: true } => S_upladder,
        Tile::Ladder { up: false } => S_dnladder,
        Tile::Fountain { .. } => S_fountain,
        Tile::Throne { .. } => S_throne,
        Tile::Sink { .. } => S_sink,
        Tile::Grave { .. } => S_grave,
        Tile::Air => S_air,
        Tile::Cloud => S_cloud,
        _ => S_stone,
    }
}

/// C `back_to_glyph` door cases: a door in a horizontal wall opens to `|`.
fn door_sym(state: DoorState, horizontal: bool) -> usize {
    match (state, horizontal) {
        (DoorState::Broken | DoorState::NoDoor, _) => S_ndoor,
        (DoorState::Open, true) => S_hodoor,
        (DoorState::Open, false) => S_vodoor,
        (DoorState::Closed | DoorState::Locked, true) => S_hcdoor,
        (DoorState::Closed | DoorState::Locked, false) => S_vcdoor,
    }
}

/// C `trapname(ttyp, FALSE)`: the trap's `defsyms[]` explanation.
pub(crate) fn trapname(kind: TrapType) -> &'static str {
    ttypname(kind.ttyp())
}

/// C `defsyms[trap_to_defsym(ttyp)].explanation`, with the types of a trapped
/// door and chest, which no square of the map has.
pub(crate) fn ttypname(ttyp: i32) -> &'static str {
    nethacked_data::symbols::MAP_SYMS[S_arrow_trap + ttyp as usize - 1].explain
}

/// C `trap_to_defsym` (rm.h).
fn trap_sym(kind: TrapType) -> usize {
    S_arrow_trap + kind.ttyp() as usize - 1
}
