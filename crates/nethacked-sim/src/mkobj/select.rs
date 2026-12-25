//! The random choice of a type (C `mkobj`, `rnd_class`).

use nethacked_arena::{ItemId, ItemLocation};
use nethacked_data::items::{HELLPROBS, MKOBJPROBS, ROGUEPROBS};
use nethacked_data::{ItemKindId as K, ObjIdx};
use nethacked_types::{Coord, ItemClass};

use super::Birthplace;
use crate::events::GameEvent;
use crate::world::SimulationWorld;

/// The class a roll of `rnd(100)` falls on in one of C's `icp` tables.
pub(super) fn class_of(probs: &[(u32, ItemClass)], roll: u32) -> ItemClass {
    let mut tprob = i64::from(roll);
    for &(prob, class) in probs {
        tprob -= i64::from(prob);
        if tprob <= 0 {
            return class;
        }
    }
    unreachable!("the table's chances add up to 100")
}

impl SimulationWorld {
    /// C `mkobj(oclass, artif)`: a random object of the class, or of a random
    /// class (C `RANDOM_CLASS`), initialized. It is at `Limbo`: the caller
    /// places it. A class a pack turned off gives its first type, C's answer
    /// to its "probtype error".
    // C: mkobj.c mkobj
    pub fn mkobj(&mut self, oclass: Option<ItemClass>, artif: bool) -> ItemId {
        let place = self.birthplace();
        let class = oclass.unwrap_or_else(|| self.random_class(place));
        let idx = self.random_type(class);
        let idx = idx.unwrap_or_else(|| self.first_of_class(class));
        self.mksobj_at_index(idx, artif, place)
    }

    /// [`Self::mkobj`] at `place`; `None` if a pack turned the class off.
    pub(crate) fn mkobj_in(
        &mut self,
        oclass: Option<ItemClass>,
        artif: bool,
        place: Birthplace,
    ) -> Option<ItemId> {
        let class = oclass.unwrap_or_else(|| self.random_class(place));
        let idx = self.random_type(class)?;
        Some(self.mksobj_at_index(idx, artif, place))
    }

    /// C `mkobj(SPBOOK_no_NOVEL, artif)`: a spellbook, blank paper included,
    /// never a novel.
    // C: mkobj.c mkobj
    pub(crate) fn mkobj_no_novel(&mut self, artif: bool, place: Birthplace) -> ItemId {
        let otyp = self.rnd_spellbook();
        self.mksobj_in(otyp, true, artif, place)
    }

    /// C `rnd_class(svb.bases[SPBOOK_CLASS], SPE_BLANK_PAPER)`.
    // C: part of `mkobj` (mkobj.c)
    pub(crate) fn rnd_spellbook(&mut self) -> K {
        let first = self.first_of_class(ItemClass::Spellbook);
        let first = first.kind().unwrap_or(K::SPE_BLANK_PAPER);
        self.rnd_class(first, K::SPE_BLANK_PAPER)
    }

    /// The class of C's `mkobjprobs`, or of the Rogue level's or Gehennom's
    /// own table.
    // C: mkobj.c mkobj
    fn random_class(&mut self, place: Birthplace) -> ItemClass {
        let level = self.monster_context(place);
        let probs = match level.in_hell {
            _ if self.is_rogue_level() => ROGUEPROBS,
            true => HELLPROBS,
            _ => MKOBJPROBS,
        };
        class_of(probs, self.rnd(100))
    }

    /// The type a draw on the class's total falls on: C's types by
    /// `oc_prob`, then the pack's own. `None`, with no draw, for a class
    /// without chances.
    // C: mkobj.c mkobj
    fn random_type(&mut self, class: ItemClass) -> Option<ObjIdx> {
        let total = u32::try_from(self.oclass_prob_total(class)).unwrap_or(0);
        if total == 0 {
            return None;
        }
        let mut prob = self.rnd(total) as i32;
        let mut of_class = self.objects.indices().filter(|&idx| {
            let row = self.objects.row(idx);
            if row.class == class {
                prob -= i32::from(row.prob);
            }
            row.class == class && prob <= 0
        });
        of_class.next()
    }

    /// C `bases[class]`: the class's first type.
    ///
    /// # Panics
    ///
    /// As C's `panic("mksobj tried to make type ...")`: the class has none.
    pub(crate) fn first_of_class(&self, class: ItemClass) -> ObjIdx {
        let first = |&idx: &ObjIdx| self.objects.row(idx).class == class;
        let idx = self.objects.indices().find(first);
        idx.unwrap_or_else(|| panic!("mksobj: no object of class {class:?}"))
    }

    /// `mksobj(i, TRUE, artif)` of a row: a C type's, or a pack's own item's.
    pub(crate) fn mksobj_at_index(
        &mut self,
        idx: ObjIdx,
        artif: bool,
        place: Birthplace,
    ) -> ItemId {
        if let Some(kind) = idx.kind() {
            return self.mksobj_in(kind, true, artif, place);
        }
        let own = self.ruleset.items.iter().filter(|d| d.id.is_none());
        let nth = idx.index() - ObjIdx::COUNT;
        let def = own.clone().nth(nth).expect("a row of the pack").clone();
        self.mksobj_def(&def, true, artif, place)
    }

    /// C `rnd_class(first, last)`: a type between the two, by `oc_prob`, or
    /// evenly if none of them has any.
    // C: objnam.c rnd_class
    pub fn rnd_class(&mut self, first: K, last: K) -> K {
        let (lo, hi) = (first.obj_index().0, last.obj_index().0);
        if lo >= hi {
            return first;
        }
        let sum: i32 = (lo..=hi).map(|i| self.prob_of(i)).sum();
        let found = if sum == 0 {
            lo + self.rn2(u32::from(hi - lo) + 1) as u16
        } else {
            let mut x = self.rnd(sum as u32) as i32;
            let at = |i: &u16| {
                x -= self.prob_of(*i);
                x <= 0
            };
            (lo..=hi).find(at).unwrap_or(hi)
        };
        ObjIdx(found).kind().unwrap_or(first)
    }

    fn prob_of(&self, idx: u16) -> i32 {
        i32::from(self.oc_prob_at(ObjIdx(idx)))
    }

    /// C `mkobj_at(let, x, y, artif)`: [`Self::mkobj`] on the floor.
    // C: mkobj.c mkobj_at
    pub fn mkobj_at(&mut self, oclass: Option<ItemClass>, at: Coord, artif: bool) -> ItemId {
        let id = self.mkobj(oclass, artif);
        self.place_object(id, at);
        id
    }

    /// C `mksobj_at(otyp, x, y, init, artif)`: [`Self::mksobj`] on the floor.
    // C: mkobj.c mksobj_at
    pub fn mksobj_at(&mut self, otyp: K, at: Coord, init: bool, artif: bool) -> ItemId {
        let id = self.mksobj(otyp, init, artif);
        self.place_object(id, at);
        id
    }

    /// [`Self::place_object_with`] of an object that no shop can charge for,
    /// as while a level is made.
    pub(crate) fn place_object(&mut self, obj: ItemId, at: Coord) {
        self.place_object_with(obj, at, &mut Vec::new());
    }

    /// C `place_object(obj, x, y)`: `obj` goes on top of the pile at `at`; a
    /// crysknife that turns into a worm tooth may be charged for.
    // C: mkobj.c place_object
    pub(crate) fn place_object_with(
        &mut self,
        obj: ItemId,
        at: Coord,
        events: &mut Vec<GameEvent>,
    ) {
        self.obj_no_longer_held(obj, events);
        // not modelled: a boulder's `block_point`, which the engine's vision
        // reads off the map, and the pile's order under a boulder (M8)
        self.arena.set_location(obj, ItemLocation::Limbo);
        self.obj_timer_checks(obj); // remove_object's, off the ice
        self.arena.set_location(obj, ItemLocation::Floor(at));
        self.note_bc_place(obj, at);
        // if placed outside of shop, no_charge is no longer applicable
        if self.arena.items[obj].obj.no_charge && !self.costly_spot(at) {
            let owner = self.find_objowner(obj, at);
            if !self.costly_adjacent(owner, at) {
                self.arena.items[obj].obj.no_charge = false;
            }
        }
        self.obj_timer_checks(obj);
    }
}
