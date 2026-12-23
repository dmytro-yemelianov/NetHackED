//! What the hero sees of a square now, in the form in which she remembers it
//! (`DungeonLevel::last_seen`). It draws nothing.

use std::collections::HashMap;

use nethacked_arena::{ActorId, ActorSex, ItemId, ItemLocation};
use nethacked_data::symbols::cmap::*;
use nethacked_data::{ItemKindId as K, ObjIdx};
use nethacked_dungeon::{LastSeen, Posed, SeenGround, SeenObject, SeenShape, SeenState};
use nethacked_types::{Coord, ItemClass, ItemDefinition, Tile, TrapType};

use super::{door_sym, posed_as};
use crate::SimulationWorld;

impl SimulationWorld {
    /// What the hero sees at `c`, a square in sight: `pile` is its top object and whether
    /// more lies under it, `pose` the mimic there that shows its disguise.
    // C: display.c _map_location, display_monster
    pub fn sight_of(
        &self,
        c: Coord,
        pile: Option<(ItemId, bool)>,
        pose: Option<ActorId>,
    ) -> LastSeen {
        let mut saw = LastSeen {
            ground: Some(self.ground_at(c)),
            trap: self.known_trap(c),
            object: pile.map(|(id, more)| self.seen_object(id, more)),
        };
        let Some(mon) = pose else {
            return saw;
        };
        match posed_as(&self.arena.actors[mon].mon) {
            Some(Posed::Furniture(sym)) => {
                saw.object = None;
                saw.ground = Some(SeenGround {
                    sym,
                    altar: (sym as usize == S_altar).then(|| self.mimic_altar(mon)),
                    lit: self.level.lit_at(c),
                    engraving: false,
                });
            }
            Some(Posed::Object { otyp, corpsenm }) => {
                saw.object = Some(self.seen_pose(otyp, corpsenm));
            }
            None => {}
        }
        saw
    }

    /// The top object of every floor pile (C `vobj_at`), the highest chain number, the later
    /// slot among equals; and whether more lies under it.
    pub fn floor_piles(&self) -> HashMap<Coord, (ItemId, bool)> {
        let mut tops: HashMap<Coord, (u64, ItemId, bool)> = HashMap::new();
        for (id, item) in &self.arena.items {
            if let ItemLocation::Floor(c) = item.location {
                let top = tops.get(&c);
                let (link, first) = match top {
                    Some(&(link, first, _)) if link > item.link => (link, first),
                    _ => (item.link, id),
                };
                let more = top.is_some();
                tops.insert(c, (link, first, more));
            }
        }
        let tops = tops.into_iter();
        tops.map(|(c, (_, id, more))| (c, (id, more))).collect()
    }

    /// The kind of a trap at `c` that the hero knows of (C `tseen`).
    pub fn known_trap(&self, c: Coord) -> Option<TrapType> {
        let trap = self.level.traps.get(&c)?;
        (trap.tseen).then_some(trap.trap_type)
    }

    /// The map shows the object `id` at `at`, and the hero remembers it.
    // C: display.c map_object
    pub(crate) fn map_object(&mut self, at: Coord, id: ItemId) {
        let glyph = self.map_glyph_of(id).0;
        let here = self.arena.items_at_floor(at);
        let pile = here.len() > 1 && here[0] == id; // display.h obj_is_piletop
        let object = self.seen_object(id, pile);
        self.level.remember(at, glyph, None);
        self.level.last_seen.entry(at).or_default().object = Some(object);
    }

    /// What `unmap_object` leaves of the square: a trap the hero knows of, or the ground if
    /// she has seen the square. No object.
    // C: display.c unmap_object
    pub(crate) fn unmap_last_seen(&mut self, at: Coord) {
        let (trap, ground) = (self.known_trap(at), self.ground_at(at));
        let saw = self.level.last_seen.entry(at).or_default();
        saw.object = None;
        saw.trap = trap;
        if trap.is_none() {
            saw.ground = Some(ground);
        }
    }

    /// The ground at `c` as it is.
    // C: display.c back_to_glyph
    pub(crate) fn ground_at(&self, c: Coord) -> SeenGround {
        let altar = match self.level.get_tile(c) {
            Tile::Altar { align } => Some((*align, false)),
            Tile::HighAltar { align } => Some((*align, true)),
            _ => None,
        };
        SeenGround {
            sym: self.ground_sym(c) as u32,
            altar,
            lit: self.level.lit_at(c),
            engraving: self.level.engravings.contains_key(&c),
        }
    }

    /// `terrain_sym`, with the doors and bridges by C's `rm.horizontal` where the level has
    /// it.
    fn ground_sym(&self, c: Coord) -> usize {
        let in_wall = || match self.level.sq.get(&c) {
            Some(sq) => sq.horizontal,
            None => self.in_horizontal_wall(c),
        };
        match self.level.get_tile(c) {
            Tile::Door { state, .. } => door_sym(*state, in_wall()),
            Tile::Drawbridge { open: true } if in_wall() => S_hodbridge,
            Tile::Drawbridge { open: false } if in_wall() => S_hcdbridge,
            _ => self.terrain_sym(c),
        }
    }

    /// What the look of `id` tells; `pile`: more lies under it.
    // C: display.h obj_to_glyph
    pub fn seen_object(&self, id: ItemId, pile: bool) -> SeenObject {
        let item = &self.arena.items[id];
        let statue = K::STATUE.c_name();
        let shape = match &item.definition {
            _ if item.is_corpse() => SeenShape::Corpse,
            Some(ItemDefinition::Vanilla(sym)) if sym == statue => {
                let traits = item.saved_monster_traits.as_ref();
                SeenShape::Statue {
                    female: traits.is_some_and(|t| t.actor.sex == Some(ActorSex::Female)),
                }
            }
            _ => SeenShape::Object,
        };
        let body = shape != SeenShape::Object;
        SeenObject {
            definition: item.definition.clone(),
            name: item.name.clone(),
            class: item.class,
            shape,
            corpsenm: body.then(|| self.corpsenm_of(item)).flatten(),
            generic: !item.obj.dknown && self.obj_is_generic(item),
            state: self.seen_state(id),
            pile,
        }
    }

    /// The object a mimic poses as: the strange object for an `otyp` that is none.
    // not modelled: the generic look of a potion far away (F138, M7)
    // C: display.c display_monster (M_AP_OBJECT)
    fn seen_pose(&self, otyp: u32, corpsenm: Option<i32>) -> SeenObject {
        let idx = u16::try_from(otyp).ok().and_then(ObjIdx::from_c_otyp);
        let kind = idx.and_then(ObjIdx::kind);
        let species = |n: i32| {
            let mut all = self.ruleset.monsters.iter();
            all.position(|d| d.id.is_some_and(|id| i32::from(id.0) == n))
        };
        SeenObject {
            definition: kind.map(|k| ItemDefinition::Vanilla(k.c_name().to_owned())),
            name: "strange object".to_owned(),
            class: kind.map_or(ItemClass::Illegal, |k| {
                self.objects.row(k.obj_index()).class
            }),
            shape: match kind {
                Some(K::CORPSE) => SeenShape::Corpse,
                Some(K::STATUE) => SeenShape::Statue { female: false },
                _ => SeenShape::Object,
            },
            corpsenm: corpsenm.and_then(species),
            generic: false,
            state: SeenState::default(),
            pile: false,
        }
    }
}
