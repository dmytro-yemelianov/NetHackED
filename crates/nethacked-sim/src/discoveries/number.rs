//! The number of a discoveries row (C `o_init.c`: the menu identifier of
//! `rename_disco`, `any.a_int = dis`, an index of `disco[]`). It tells the
//! class and the order in which the hero met the type, never the type.

use nethacked_data::object_tables::UNIQ_OBJS;
use nethacked_data::ObjIdx;
use nethacked_types::ItemClass;

use super::disco_classes;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `bases[class]` of the class: its first type's `otyp`.
    fn disco_base(&self, class: ItemClass) -> usize {
        usize::from(self.first_of_class(class).c_otyp())
    }

    /// The unique items of `class` that the lists show without a filed
    /// discovery, in table order: they follow the filed ones.
    fn unfiled_relics(&self, class: ItemClass) -> Vec<ObjIdx> {
        let listed = self.disco(class);
        let relics = UNIQ_OBJS.iter().map(|kind| kind.obj_index());
        let of_class = |idx: &ObjIdx| self.objects.row(*idx).class == class;
        relics
            .filter(of_class)
            .filter(|idx| !listed.contains(idx))
            .collect()
    }

    /// The number of the type `idx` in the lists: C's `disco[]` index,
    /// `bases[class]` plus the place of the type among the class's
    /// discoveries.
    // C: o_init.c discover_object (`svd.disco[dindx] = oindx`)
    pub fn disco_number(&self, idx: ObjIdx) -> usize {
        let class = self.objects.row(idx).class;
        let listed = self.disco(class);
        let place = listed.iter().position(|i| *i == idx).unwrap_or_else(|| {
            let unfiled = self.unfiled_relics(class);
            listed.len() + unfiled.iter().position(|i| *i == idx).unwrap_or(0)
        });
        self.disco_base(class) + place
    }

    /// The type that a row `number` of a list stands for; `None` for a
    /// number no list gave. The one place that turns a number into a type.
    // C: o_init.c rename_disco (`dis = pick->item.a_int`)
    pub fn disco_object(&self, number: usize) -> Option<ObjIdx> {
        disco_classes().find_map(|class| {
            let place = number.checked_sub(self.disco_base(class))?;
            let mut known = self.disco(class).to_vec();
            known.extend(self.unfiled_relics(class));
            known.get(place).copied()
        })
    }
}
