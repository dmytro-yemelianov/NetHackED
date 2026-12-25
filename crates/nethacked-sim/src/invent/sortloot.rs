//! The order of the objects in a menu (C `sortloot`, invent.c:618).

use std::cmp::Reverse;

use nethacked_arena::ItemId;
use nethacked_data::ItemKindId as K;
use nethacked_i18n::objnam::{self, ObjKind};
use nethacked_types::{Buc, ItemClass};

use super::show::invletter_value;
use crate::world::SimulationWorld;

/// What a menu goes by inside a class of objects (C `SORTLOOT_*`, with the
/// option `sortpack` on: `SORTLOOT_PACK` is always set).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortLoot {
    /// `SORTLOOT_INVLET`: by inventory letter.
    Invlet,
    /// `SORTLOOT_LOOT`: by group, by how much the hero knows of the type, by
    /// name, then the better one first.
    Loot,
}

/// What `sortloot_cmp` compares after the names; the smaller comes first.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Quality {
    bucx: Reverse<u8>,
    greased: Reverse<bool>,
    erosion: u8,
    erodeproof: Reverse<bool>,
    spe: Reverse<i32>,
}

impl SimulationWorld {
    /// The objects `ids` in the order of a menu. Equal ones keep their order.
    /// Sorting two or more observes each, unless the hero is blind. Not
    /// modelled: `SORTLOOT_INUSE` (the agent's see-worn list), the options
    /// `sortloot` and `sortpack` (M8).
    // C: invent.c sortloot, sortloot_cmp
    pub fn sortloot(&mut self, ids: &[ItemId], by: SortLoot) -> Vec<ItemId> {
        let mut sorted = ids.to_vec();
        if sorted.len() < 2 {
            return sorted;
        }
        ids.iter().for_each(|&id| self.loot_observe(id));
        match by {
            SortLoot::Invlet => sorted.sort_by_key(|&id| {
                let class = self.loot_class(id).map(|c| c.orderclass);
                (class, invletter_value(self.inv_letter(id)))
            }),
            SortLoot::Loot => sorted.sort_by_cached_key(|&id| {
                let class = self.loot_class(id);
                (class, self.loot_xname(id), self.loot_quality(id))
            }),
        }
        sorted
    }

    /// `loot_classify`'s first step: the hero who can see observes the
    /// object, as `xname` would, sooner.
    // C: invent.c loot_classify
    fn loot_observe(&mut self, id: ItemId) {
        if !self.blind() {
            self.observe_object(id);
        }
    }

    fn loot_class(&self, id: ItemId) -> Option<crate::discoveries::LootClass> {
        let seen = self.arena.items.get(id).is_some_and(|i| i.obj.dknown);
        let mut class = self.loot_classify(self.obj_idx(id)?, seen);
        if self.is_art(Some(id), "ART_SNICKERSNEE") {
            class.subclass = 6; // C is_pole
        }
        Some(class)
    }

    /// The name to sort by, without case: one of the stack, without what
    /// `xname` puts in front of it ("diluted", "holy", "moist", a glob's
    /// size) and without the name the hero gave it.
    // C: invent.c loot_xname
    fn loot_xname(&mut self, id: ItemId) -> String {
        let mut view = self.cxname_view(id);
        let (spe, owt) = (view.spe, view.owt);
        let towel = self.otyp(id) == Some(K::TOWEL);
        let glob = view.typ.kind == ObjKind::Glob;
        view.diluted = false;
        if view.typ.kind == ObjKind::Water {
            view.buc = Buc::Uncursed;
        }
        if towel {
            view.spe = 0;
        }
        if glob {
            view.owt = 20; // a fresh glob: all have the same size in the name
        }
        if !view.artifact {
            view.oname = None;
        }
        let suffix = match () {
            () if towel && spe >= 3 => "x", // wet before moist before dry
            () if towel && spe > 0 => "y",
            () if towel => "z",
            () if !glob => "",
            () if owt <= 100 => "a",
            () if owt <= 300 => "b",
            () if owt <= 500 => "c",
            () => "d",
        };
        let name = objnam::cxname_singular(&view, self.locale);
        format!("{name}{suffix}").to_lowercase()
    }

    // C: invent.c sortloot_cmp
    fn loot_quality(&self, id: ItemId) -> Quality {
        let view = self.obj_view_unobserved(id);
        let bucx = match view.buc {
            _ if !view.bknown => 0,
            Buc::Cursed => 1,
            Buc::Uncursed => 2,
            Buc::Blessed => 3,
        };
        let shows_spe = view.typ.uses_known && view.typ.class != ItemClass::Food;
        let spe = match view.known {
            _ if !shows_spe => 0,
            true => view.spe,
            false => -1000,
        };
        Quality {
            bucx: Reverse(bucx),
            greased: Reverse(view.greased),
            erosion: self.greatest_erosion(id),
            erodeproof: Reverse(view.rknown && view.erodeproof),
            spe: Reverse(spe),
        }
    }
}
