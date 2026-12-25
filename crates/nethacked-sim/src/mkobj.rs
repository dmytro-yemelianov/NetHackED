//! Object generation (C `mkobj.c`): `mksobj` makes one object of a type, with
//! its number, its knowledge bits and, when asked, its random state.
//!
//! An object is born at [`ItemLocation::Limbo`] (C `OBJ_FREE`); its caller
//! places it. A container's contents are arena items of their own, located
//! `InContainer`. The record's `weight` is the object's own weight, without
//! its contents (`EntityArena::calculate_total_weight` adds them, and
//! [`SimulationWorld::weight`] is C's `owt`).

pub(crate) mod buc;
mod cancel;
mod contents;
mod corpstat;
pub use corpstat::CorpstatFlags;
mod erosion;
mod glob;
mod hatch;
mod init;
pub(crate) mod kinds;
pub(crate) mod probs;
mod remains;
mod select;
mod shrink;
pub(crate) mod species;
mod weight;

pub(crate) use weight::msize;

use std::sync::Arc;

use nethacked_arena::{CorpseSpecies, ItemId, ItemLocation, ItemRecord, ObjState};
use nethacked_data::items::create_item_record;
use nethacked_data::object_tables::DKNOWNS;
use nethacked_data::{objclass_of, ItemDef, ItemKindId as K, Material};
use nethacked_types::generated::grammar::SIR_TERRY_NOVELS;
use nethacked_types::ONAME_RANDOM;
use nethacked_types::{BranchId, Buc, ItemClass};

use crate::actions::equipment::resolve_item_def;
use crate::world::SimulationWorld;

/// C `MAX_OIL_IN_FLASK` (obj.h:384).
const MAX_OIL_IN_FLASK: i64 = 400;

/// Where an object is made: C's `u.uz`, which already names the level being
/// made, and `gi.in_mklev`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Birthplace {
    pub(crate) branch: BranchId,
    pub(crate) depth: usize,
    pub(crate) in_mklev: bool,
}

impl SimulationWorld {
    /// The hero's level, and C's `gi.in_mklev` ([`SimulationWorld::in_mklev`]).
    pub(crate) fn birthplace(&self) -> Birthplace {
        Birthplace {
            branch: self.current_branch,
            depth: self.depth,
            in_mklev: self.in_mklev,
        }
    }

    /// C `mksobj(otyp, init, artif)`: an object of type `otyp`, with its
    /// random state when `init`; `artif` allows an artifact. It is at
    /// `Limbo`: the caller places it.
    pub fn mksobj(&mut self, otyp: K, init: bool, artif: bool) -> ItemId {
        let place = self.birthplace();
        self.mksobj_in(otyp, init, artif, place)
    }

    /// [`Self::mksobj`] of a pack's own item, which has no C id: the handler
    /// of its class runs.
    pub fn mksobj_pack(&mut self, def: &ItemDef, init: bool, artif: bool) -> ItemId {
        let place = self.birthplace();
        self.mksobj_def(def, init, artif, place)
    }

    /// [`Self::mksobj`] of a ruleset item, C's or a pack's, at `place`.
    pub(crate) fn mksobj_def(
        &mut self,
        def: &ItemDef,
        init: bool,
        artif: bool,
        place: Birthplace,
    ) -> ItemId {
        let rules = Arc::clone(&self.ruleset);
        let rec = rules.create_item_record(&def.name, ItemLocation::Limbo, Buc::Uncursed);
        let rec = rec.expect("a ruleset item has a record");
        self.make_object(rec, init, artif, place)
    }

    /// [`Self::mksobj`] at `place`.
    pub(crate) fn mksobj_in(
        &mut self,
        otyp: K,
        init: bool,
        artif: bool,
        place: Birthplace,
    ) -> ItemId {
        let rec = self.plain_record(otyp);
        self.make_object(rec, init, artif, place)
    }

    /// The plain record of a type, for an object at `Limbo`. A ruleset that
    /// leaves the type out gets C's own record of it.
    pub(crate) fn plain_record(&self, otyp: K) -> ItemRecord {
        let (loc, buc) = (ItemLocation::Limbo, Buc::Uncursed);
        self.ruleset
            .create_item_record_by_id(otyp, loc.clone(), buc)
            .unwrap_or_else(|| create_item_record(otyp, loc, buc))
    }

    /// The body of C `mksobj` over the type's plain record.
    // C: mkobj.c mksobj
    fn make_object(
        &mut self,
        mut rec: ItemRecord,
        init: bool,
        artif: bool,
        place: Birthplace,
    ) -> ItemId {
        rec.enchantment = 0;
        rec.quantity = 1;
        if rec.is_corpse() {
            rec.corpse_species = Some(CorpseSpecies::Unspecified); // NON_PM
        }
        // C: artifact.c artifact_exists gives an artifact the age 0
        let christened = rec.artifact_id.is_some();
        rec.obj = ObjState {
            age: if christened {
                0
            } else {
                self.scheduler.turn.max(1) as i64
            },
            o_id: self.next_ident(),
            ..ObjState::default()
        };
        let id = self.arena.spawn_item(rec);
        if christened {
            self.artifact_origin(id, ONAME_RANDOM, &mut Vec::new());
        }
        self.unknow_object(id);
        if init {
            self.mksobj_init(id, artif, place);
        }
        self.mksobj_tail(id, place);
        // C: a unique type may have an artifact entry; mk_artifact() finds no
        // eligible one for it and changes nothing.
        let unique = self.otyp(id).is_some_and(|o| objclass_of(o).unique);
        if unique && self.arena.items[id].artifact_id.is_none() {
            self.mk_artifact(id, false);
        }
        self.set_own_weight(id);
        id
    }

    /// What C does whether or not `init` is set: species, timers and the
    /// fields that share `corpsenm`.
    // C: mkobj.c mksobj
    fn mksobj_tail(&mut self, id: ItemId, place: Birthplace) {
        match self.otyp(id) {
            Some(K::CORPSE) => {
                if self.corpsenm(id).is_none() {
                    let m = self.rndmonnum(place);
                    let m = self.undead_to_corpse(m);
                    let m = if self.mv_no_corpse(m) || self.is_gone(m) {
                        self.role_monster().unwrap_or(m)
                    } else {
                        m
                    };
                    self.put_corpsenm(id, Some(m));
                }
                self.set_corpsenm_gender(id, place);
            }
            Some(K::STATUE | K::FIGURINE) => self.set_corpsenm_gender(id, place),
            Some(K::EGG) => {
                let m = self.corpsenm(id);
                self.set_corpsenm(id, m, place);
            }
            // C clears next_boulder and fromsink, which share the corpsenm of a
            // boulder and a potion (here that is None), and leashmon (0 as made).
            Some(K::POT_OIL) => self.arena.items[id].obj.age = MAX_OIL_IN_FLASK,
            Some(K::SPE_NOVEL) => {
                let title = self.noveltitle(None).1;
                self.oname(id, title);
            }
            _ => {}
        }
    }

    /// The corpse, statue or figurine case of C `mksobj`: a species if it has
    /// none, its gender in `spe`, then `set_corpsenm`.
    // C: mkobj.c mksobj
    fn set_corpsenm_gender(&mut self, id: ItemId, place: Birthplace) {
        let m = match self.corpsenm(id) {
            Some(m) => m,
            None => self.rndmonnum(place),
        };
        self.arena.items[id].enchantment = self.corpstat_gender(m);
        self.set_corpsenm(id, Some(m), place);
    }

    /// C `next_ident`: the number of the next object or monster; the one
    /// after it is 1 or 2 higher.
    // C: mkobj.c next_ident
    pub fn next_ident(&mut self) -> u32 {
        let res = self.ident;
        self.ident = self.ident.wrapping_add(self.rnd(2));
        if self.ident == 0 {
            self.ident = self.rnd(2) + 1; // id 1 is reserved
        }
        res
    }

    /// C `nextoid(oldobj, newobj)`: a number for a part split off an object
    /// whose `oid_price_adjustment` is `olddif`, that keeps its price
    /// (`newobj` is not in the arena yet). `next_ident` draws once.
    // C: mkobj.c nextoid
    pub(crate) fn nextoid(&mut self, olddif: bool, newobj: &ItemRecord) -> u32 {
        let mut oid = self.ident.wrapping_sub(1);
        for _ in 0..=256 {
            oid = oid.wrapping_add(1);
            if oid == 0 {
                oid = 1;
            }
            if self.oid_price_adjustment(newobj, oid) == olddif {
                break;
            }
        }
        self.ident = oid;
        self.next_ident();
        oid
    }

    /// C `oid_price_adjustment(obj, oid)`: whether an unidentified object
    /// with this number costs a third more.
    // C: shk.c oid_price_adjustment
    pub(crate) fn oid_price_adjustment(&self, obj: &ItemRecord, oid: u32) -> bool {
        let otyp = resolve_item_def(obj, &self.ruleset).and_then(|d| d.id);
        let named = otyp.is_none_or(|o| self.oc_name_known(o));
        let glass = otyp.is_some_and(|o| self.oc_material(o) == Material::Glass);
        let identified = obj.obj.dknown && named;
        let glass = obj.class == ItemClass::Gem && glass;
        !identified && !glass && oid.is_multiple_of(4)
    }

    /// C `clear_dknown`: whether the object's look is known without seeing
    /// it (armor, food and the like) or not.
    // C: mkobj.c clear_dknown
    pub fn clear_dknown(&mut self, id: ItemId) {
        let otyp = self.otyp(id);
        let item = &mut self.arena.items[id];
        let shields = K::ELVEN_SHIELD.obj_index()..=K::ORCISH_SHIELD.obj_index();
        let unseen = DKNOWNS.contains(&item.class)
            || otyp
                .is_some_and(|o| shields.contains(&o.obj_index()) || o == K::SHIELD_OF_REFLECTION)
            || kinds::oc_merge(item.class, otyp);
        item.obj.dknown = !unseen || kinds::is_pudding(otyp);
    }

    /// C `unknow_object`: what the hero knows of a new object, or of one she
    /// lost sight of.
    // C: mkobj.c unknow_object
    pub fn unknow_object(&mut self, id: ItemId) {
        self.clear_dknown(id);
        let uses_known = self.uses_known(id);
        let item = &mut self.arena.items[id];
        item.trap_known = false;
        let obj = &mut item.obj;
        (obj.bknown, obj.rknown) = (false, false);
        (obj.cknown, obj.lknown) = (false, false);
        obj.known = !uses_known;
    }

    /// C `objects[otmp->otyp].oc_uses_known`. A pack's item has none: every
    /// C weapon, armor and wand has it.
    pub(crate) fn uses_known(&self, id: ItemId) -> bool {
        let item = &self.arena.items[id];
        self.otyp(id).map_or(
            matches!(
                item.class,
                ItemClass::Weapon | ItemClass::Armor | ItemClass::Wand
            ),
            |o| objclass_of(o).uses_known,
        )
    }

    /// C `noveltitle(&novidx)`: a novel's number and title; a draw either
    /// way, kept when `novidx` names no title.
    // C: do_name.c noveltitle
    pub fn noveltitle(&mut self, novidx: Option<usize>) -> (usize, &'static str) {
        let j = self.rn2(SIR_TERRY_NOVELS.len() as u32) as usize;
        let j = novidx.filter(|&n| n < SIR_TERRY_NOVELS.len()).unwrap_or(j);
        (j, SIR_TERRY_NOVELS[j])
    }
}
