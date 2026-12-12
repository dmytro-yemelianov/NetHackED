//! Map memory: what the hero has seen of the current level.
//!
//! A seen cell remembers its top object, else a seen trap, else its terrain
//! (C `display.c` `_map_location`). Monsters are not remembered. The memory
//! lives on the level, so it leaves and returns with it.

use std::collections::HashMap;

use nethacked_arena::{ItemLocation, ItemRecord};
use nethacked_data::symbols::cmap::*;
use nethacked_data::{map_glyph, monster_color, ItemKindId as K, NO_COLOR};
use nethacked_types::{Coord, DoorState, ItemClass, Tile, TrapState, TrapType};

use crate::actions::equipment::resolve_item_def;
use crate::SimulationWorld;

/// C `CLR_GRAY` (color.h), the colour of every generic object (objects.h
/// `GENERIC`).
const CLR_GRAY: u8 = 7;

impl SimulationWorld {
    /// The glyph and C colour the hero remembers at `c`, if it has seen `c`.
    pub fn remembered_glyph(&self, c: Coord) -> Option<(char, u8)> {
        self.level.memory.get(&c).copied()
    }

    /// Remember every cell the hero sees now.
    // C: display.c _map_location
    pub fn update_memory(&mut self) {
        let (seen, _) = self.compute_perception();
        let objects = self.floor_object_glyphs();
        for c in seen {
            let glyph = objects
                .get(&c)
                .copied()
                .or_else(|| self.trap_glyph(c))
                .unwrap_or_else(|| self.terrain_glyph(c));
            self.level.memory.insert(c, glyph);
        }
    }

    /// The class symbol and colour of the top object of every floor pile.
    // C: display.c map_object
    pub fn floor_object_glyphs(&self) -> HashMap<Coord, (char, u8)> {
        // the top one of a pile: the highest chain number, the later slot
        // among equals
        let mut tops: HashMap<Coord, (u64, &ItemRecord)> = HashMap::new();
        for item in self.arena.items.values() {
            if let ItemLocation::Floor(c) = item.location {
                if tops.get(&c).is_none_or(|(link, _)| item.link >= *link) {
                    tops.insert(c, (item.link, item));
                }
            }
        }
        tops.into_iter()
            .map(|(c, (_, item))| (c, self.object_glyph(item)))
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
            return (item.class.symbol(), color);
        }
        let def = match &item.definition {
            Some(identity) => self.ruleset.item_for_definition(identity),
            None => self.ruleset.item(&item.name),
        };
        let color = def
            .and_then(|d| d.id)
            .map_or(NO_COLOR, |id| self.oc_color(id));
        (item.class.symbol(), color)
    }

    /// The class symbol and colour of an object in a list, which the hero has
    /// seen if `dknown`: the generic object's while its look would give away
    /// what she does not know. Not modelled: a statue's monster letter and a
    /// hallucinated glyph; and the map (`map_object`) has no generic objects.
    // C: display.h obj_to_glyph
    pub(crate) fn obj_to_glyph(&self, item: &ItemRecord, dknown: bool) -> (char, u8) {
        if !dknown && self.obj_is_generic(item) {
            return (item.class.symbol(), CLR_GRAY);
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

    /// The symbol and colour of a seen trap at `c`.
    // C: display.c map_trap
    pub fn trap_glyph(&self, c: Coord) -> Option<(char, u8)> {
        self.seen_trap_sym(c).map(map_glyph)
    }

    /// The C map symbol (`cmap::S_*`) of a seen trap at `c`.
    pub fn seen_trap_sym(&self, c: Coord) -> Option<usize> {
        let trap = self.level.traps.get(&c)?;
        (trap.state == TrapState::Revealed).then(|| trap_sym(trap.trap_type))
    }

    /// The symbol and colour of the terrain at `c`.
    pub fn terrain_glyph(&self, c: Coord) -> (char, u8) {
        map_glyph(self.terrain_sym(c))
    }

    /// The C map symbol (`cmap::S_*`) of the terrain at `c`.
    // C: display.c back_to_glyph
    pub fn terrain_sym(&self, c: Coord) -> usize {
        let horizontal = self.in_horizontal_wall(c);
        match self.level.get_tile(c) {
            Tile::Stone => S_stone,
            Tile::Wall { horizontal: true } => S_hwall,
            Tile::Wall { horizontal: false } => S_vwall,
            Tile::Room | Tile::Pit { filled: true } => S_room,
            Tile::Corr => S_corr,
            Tile::Door { state, .. } => door_sym(*state, horizontal),
            Tile::SecretDoor { .. } if horizontal => S_hwall,
            Tile::SecretDoor { .. } => S_vwall,
            Tile::Stairs { up: true } => S_upstair,
            Tile::Stairs { up: false } => S_dnstair,
            Tile::BranchStairs { up: true, .. } => S_brupstair,
            Tile::BranchStairs { up: false, .. } => S_brdnstair,
            Tile::Pit { filled: false } => S_pit,
            Tile::Altar { .. } | Tile::HighAltar { .. } => S_altar,
            Tile::Drawbridge { open: true } => S_vodbridge,
            Tile::Drawbridge { open: false } => S_vcdbridge,
            Tile::Moat | Tile::Pool { frozen: false } => S_pool,
            Tile::Pool { frozen: true } => S_ice,
            Tile::Lava => S_lava,
        }
    }

    /// C `rm.horizontal` of a door: its west or east neighbour is a horizontal wall.
    fn in_horizontal_wall(&self, c: Coord) -> bool {
        let wall = |x: Option<usize>| {
            x.and_then(|x| Coord::new(x, c.y))
                .is_some_and(|n| matches!(self.level.get_tile(n), Tile::Wall { horizontal: true }))
        };
        wall(c.x.checked_sub(1)) || wall(c.x.checked_add(1))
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
    nethacked_data::symbols::MAP_SYMS[trap_sym(kind)].explain
}

/// C `trap_to_defsym`.
fn trap_sym(kind: TrapType) -> usize {
    match kind {
        TrapType::Arrow => S_arrow_trap,
        TrapType::Dart => S_dart_trap,
        TrapType::RockFall => S_falling_rock_trap,
        TrapType::Pit => S_pit,
        TrapType::SpikedPit => S_spiked_pit,
        TrapType::Teleport => S_teleportation_trap,
        TrapType::Fire => S_fire_trap,
        TrapType::LevelTeleport => S_level_teleporter,
        TrapType::Polymorph => S_polymorph_trap,
        TrapType::AntiMagic => S_anti_magic_trap,
        TrapType::SleepingGas => S_sleeping_gas_trap,
        TrapType::Rust => S_rust_trap,
        TrapType::Web => S_web,
    }
}
