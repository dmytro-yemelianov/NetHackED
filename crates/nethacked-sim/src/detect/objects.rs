//! What detection asks of objects, and how it puts them on the map
//! (C `detect.c` `o_in`, `o_material`, `clear_stale_map`).

use nethacked_arena::{ActorId, ItemId, ItemLocation};
use nethacked_data::{ItemKindId as K, Material};
use nethacked_dungeon::Posed;
use nethacked_types::{Coord, ItemClass, COLNO, ROWNO};

use crate::memory::is_near;
use crate::question::BrowseView;
use crate::uhitm::Shown;
use crate::world::SimulationWorld;

/// What a detection put on the map.
#[derive(Debug, Default)]
pub(super) struct Mapping {
    pub(super) view: BrowseView,
    /// Something shows on the hero's square.
    pub(super) here: bool,
}

/// What `check_map_spot` looks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Stale {
    /// C `ALL_CLASSES`.
    All,
    Class(ItemClass),
    /// Coins, and with them all that is of gold.
    Golden,
}

impl SimulationWorld {
    /// The monsters that detection finds, each with its square; the steed is
    /// where the hero is. A guard who has gone is at no square.
    // C: part of detect.c gold_detect (DEADMONSTER, isgd)
    pub(super) fn detectable_monsters(&self) -> Vec<(ActorId, Coord)> {
        let mut found = Vec::new();
        for mon in self.fmon().into_iter().filter(|m| !self.deadmonster(*m)) {
            found.extend(self.get_mon_location(mon).map(|at| (mon, at)));
        }
        found
    }

    /// Where the hero's magic finds `mon`: the steed is where she is, and a
    /// monster that is between levels is nowhere.
    // mburied is never set: dig.c bury_monst is under #if 0
    // C: zap.c get_mon_location
    pub(crate) fn get_mon_location(&self, mon: ActorId) -> Option<Coord> {
        if mon == self.player_id || self.usteed() == Some(mon) {
            return Some(self.hero_coord());
        }
        Some(self.arena.actors[mon].coord).filter(|at| at.x > 0)
    }

    /// C `fobj`, each object with its square.
    pub(super) fn floor_objects(&self) -> Vec<(ItemId, Coord)> {
        let place = |id: ItemId| match self.arena.items[id].location {
            ItemLocation::Floor(at) => Some((id, at)),
            _ => None,
        };
        self.floor_chain().into_iter().filter_map(place).collect()
    }

    /// C `Has_contents(obj) && !SchroedingersBox(obj)`.
    // C: obj.h SchroedingersBox
    fn has_real_contents(&self, obj: ItemId) -> bool {
        let cat = self.otyp(obj) == Some(K::LARGE_BOX) && self.arena.items[obj].enchantment == 1;
        self.has_contents(obj) && !cat
    }

    /// `obj`, or the first object in it, of the class.
    // C: detect.c o_in
    pub(crate) fn o_in(&self, obj: ItemId, oclass: ItemClass) -> Option<ItemId> {
        if self.oclass(obj) == Some(oclass) {
            return Some(obj);
        }
        if !self.has_real_contents(obj) {
            return None;
        }
        let inside = self.arena.items_in_container(obj);
        inside.into_iter().find_map(|otmp| self.o_in(otmp, oclass))
    }

    /// `obj`, or the first object in it, of the material.
    // C: detect.c o_material
    pub(crate) fn o_material(&self, obj: ItemId, material: Material) -> Option<ItemId> {
        if self.material_of(obj) == Some(material) {
            return Some(obj);
        }
        if !self.has_contents(obj) {
            return None;
        }
        let inside = self.arena.items_in_container(obj);
        let mut inside = inside.into_iter();
        inside.find_map(|otmp| self.o_material(otmp, material))
    }

    /// The class and the material of the object the map shows at `at`.
    // C: part of detect.c check_map_spot (glyph_is_object)
    fn shown_object(&self, at: Coord) -> Option<(ItemClass, Option<Material>)> {
        let u = &self.plight;
        if u.uswallow || (u.uinwater && !self.cansee(at)) {
            return None;
        }
        if at == self.hero_coord() && self.canspotself() {
            return None;
        }
        if self.cansee(at) && self.shown_region(at).is_some() {
            return None;
        }
        let seen = self
            .level
            .last_seen
            .get(&at)
            .and_then(|saw| saw.object.clone());
        let look = match self.glyph_at(at) {
            Shown::Posed(Posed::Object { otyp, corpsenm }) => self.seen_pose(otyp, corpsenm),
            Shown::Object(id) if seen.is_none() => {
                return Some((self.oclass(id)?, self.material_of(id)));
            }
            Shown::Object(_) | Shown::Cmap(_) => seen?,
            _ => return None,
        };
        let def = look.definition.as_ref();
        let def = def.and_then(|d| self.ruleset.item_for_definition(d));
        Some((look.class, def.map(|def| self.def_material(def))))
    }

    /// Whether the map shows an object at `at` which is not there.
    // C: detect.c check_map_spot
    fn check_map_spot(&self, at: Coord, want: Stale) -> bool {
        let Some((class, material)) = self.shown_object(at) else {
            return false;
        };
        let mon = self.m_at(at).filter(|m| *m != self.player_id);
        let pack = mon.map(|m| self.minvent(m)).unwrap_or_default();
        let mut there = self.arena.items_at_floor(at);
        there.extend(pack);
        match want {
            Stale::All => there.is_empty(),
            Stale::Golden if material == Some(Material::Gold) => {
                let gold = |obj: &ItemId| self.o_material(*obj, Material::Gold).is_some();
                !there.iter().any(gold)
            }
            Stale::Golden => self.stale_class(class, ItemClass::Coin, &there),
            Stale::Class(oclass) => self.stale_class(class, oclass, &there),
        }
    }

    fn stale_class(&self, shown: ItemClass, oclass: ItemClass, there: &[ItemId]) -> bool {
        shown == oclass && !there.iter().any(|obj| self.o_in(*obj, oclass).is_some())
    }

    /// The map forgets the objects that are gone; whether there were any.
    // C: detect.c clear_stale_map
    pub(super) fn clear_stale_map(&mut self, want: Stale) -> bool {
        let mut change_made = false;
        for x in 1..COLNO {
            for y in 0..ROWNO {
                let at = Coord::new_unchecked(x, y);
                if self.check_map_spot(at, want) {
                    self.unmap_object(at);
                    change_made = true;
                }
            }
        }
        change_made
    }

    /// C `map_object(obj, 1)` of a detected object: a potion she sees next to
    /// her is no longer "some potion".
    // C: display.c map_object
    pub(super) fn map_found(&mut self, at: Coord, obj: ItemId, map: &mut Mapping) {
        let (here, generic) = (self.hero_coord(), self.map_glyph_of(obj).1);
        if generic && self.cansee(at) && !self.hallucination() && is_near(here, at) {
            self.observe_object(obj);
        }
        if self.level.flags.hero_memory {
            self.level.remembered_unseen.remove(&at);
            self.map_object(at, obj);
        }
        map.view.objects.retain(|(c, _)| *c != at);
        map.view.objects.push((at, obj));
        map.here |= at == here;
    }

    /// C `map_object` of an object that is none: a coin for a monster's gold,
    /// what a mimic plays, what a false detection shows.
    // not modelled: `quan`, and the map while she looks about, which has no
    // object to show (display, M8)
    // C: display.c map_object
    pub(super) fn map_fake_object(
        &mut self,
        at: Coord,
        otyp: u32,
        corpsenm: Option<i32>,
        map: &mut Mapping,
    ) {
        self.remember_fake_object(at, otyp, corpsenm);
        map.view.objects.retain(|(c, _)| *c != at);
        map.here |= at == self.hero_coord();
    }

    /// The memory's part of [`Self::map_fake_object`].
    // C: display.c map_object
    pub(crate) fn remember_fake_object(&mut self, at: Coord, otyp: u32, corpsenm: Option<i32>) {
        if !self.level.flags.hero_memory {
            return;
        }
        let glyph = self.otyp_glyph(otyp);
        let object = self.seen_pose(otyp, corpsenm);
        self.level.remembered_unseen.remove(&at);
        let posed = Posed::Object { otyp, corpsenm };
        self.level.remember(at, glyph, Some(posed));
        self.level.last_seen.entry(at).or_default().object = Some(object);
    }

    /// The gold a monster carries, as one coin of the map.
    // C: part of detect.c gold_detect, object_detect
    pub(super) fn map_monsters_gold(&mut self, at: Coord, map: &mut Mapping) {
        self.rnd(10); // gold.quan: usually more than 1
        let gold = u32::from(K::GOLD_PIECE.obj_index().c_otyp());
        self.map_fake_object(at, gold, None, map);
    }
}
