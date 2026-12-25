//! The per-game state of C's mutable `objects[]` and `disco[]` (o_init.c,
//! objclass.h): what shuffling, naming and discovering change. The rows are
//! indexed by C's `objects[]` index ([`ObjIdx`], 463 rows), then one row for
//! each pack item that has no C id (open owner question B).
//!
//! A new world starts with C's descriptions in place, every type's name
//! known, nothing encountered and the generated probabilities; `init_objects`
//! (I1) turns C's knowledge on. Product code reads and writes a type's state
//! only through the accessors below, never from `ItemDef` or the generated row.

use nethacked_data::artifacts::canonical_artifact_id;
use nethacked_data::{
    objclass, ItemDef, ItemKindId, Material, ObjIdx, Ruleset, NO_COLOR as NO_COLOUR,
};
use nethacked_types::ItemClass;
use serde::{Deserialize, Serialize};

use crate::world::SimulationWorld;

/// Number of object classes (`ItemClass` variants).
pub const CLASS_COUNT: usize = 17;

/// One `objects[]` row's mutable fields.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ObjRow {
    /// `oc_class`.
    pub class: ItemClass,
    /// `oc_name_known`.
    pub name_known: bool,
    /// `oc_encountered`.
    pub encountered: bool,
    /// `oc_uname`: the name the hero gave the type.
    pub uname: Option<String>,
    /// `oc_descr_idx`: the row whose description this type shows.
    pub descr_idx: ObjIdx,
    /// `oc_color`, a C colour index.
    pub color: u8,
    /// `oc_material`.
    pub material: Material,
    /// `oc_tough`.
    pub tough: bool,
    /// `oc_prob`.
    pub prob: i16,
}

/// C's `objects[]` rows and `disco[]` of one game.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ObjClasses {
    rows: Vec<ObjRow>,
    /// `svd.disco[]`: each class's discoveries in the order they were made.
    disco: Vec<Vec<ObjIdx>>,
    /// `go.oclass_prob_totals[]`, by class.
    prob_totals: Vec<i32>,
    /// `objects[WAN_NOTHING].oc_dir`.
    wan_nothing_dir: u8,
}

impl ObjClasses {
    /// The state of a new world: C's generated rows, then the ruleset's pack
    /// items. A row's probability is the weight the ruleset gives its item,
    /// and 0 when the ruleset leaves the item out; its class is the item's.
    /// An artifact is no `objects[]` row: it leaves its base type's alone.
    pub fn new(ruleset: &Ruleset) -> Self {
        let mut rows: Vec<ObjRow> = ObjIdx::all()
            .map(|idx| {
                let c = objclass(idx);
                ObjRow {
                    class: c.class,
                    name_known: true,
                    encountered: false,
                    uname: None,
                    descr_idx: idx,
                    color: c.color,
                    material: c.material,
                    tough: c.tough,
                    prob: 0,
                }
            })
            .collect();
        for def in &ruleset.items {
            match def.id {
                Some(kind) if canonical_artifact_id(kind).is_some() => {}
                Some(kind) => {
                    let row = &mut rows[kind.obj_index().index()];
                    (row.class, row.prob) = (def.class, weight(def));
                }
                None => {
                    let idx = ObjIdx(rows.len() as u16);
                    rows.push(ObjRow {
                        class: def.class,
                        name_known: true,
                        encountered: false,
                        uname: None,
                        descr_idx: idx,
                        color: NO_COLOUR,
                        material: Material::NoMaterial,
                        tough: false,
                        prob: weight(def),
                    });
                }
            }
        }
        let mut classes = Self {
            rows,
            disco: vec![Vec::new(); CLASS_COUNT],
            prob_totals: vec![0; CLASS_COUNT],
            wan_nothing_dir: objclass(ItemKindId::WAN_NOTHING.obj_index()).dir,
        };
        for class in 0..CLASS_COUNT {
            classes.prob_totals[class] = classes
                .rows
                .iter()
                .filter(|r| r.class as usize == class)
                .map(|r| i32::from(r.prob))
                .sum();
        }
        classes
    }

    /// Number of rows: C's objects, then the pack items.
    pub fn len(&self) -> usize {
        self.rows.len()
    }

    /// Always false: C's rows are there.
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    /// The row at `idx`.
    pub fn row(&self, idx: ObjIdx) -> &ObjRow {
        &self.rows[idx.index()]
    }

    /// The row at `idx`, to change.
    pub fn row_mut(&mut self, idx: ObjIdx) -> &mut ObjRow {
        &mut self.rows[idx.index()]
    }

    /// Every row's index, C's objects first.
    pub fn indices(&self) -> impl Iterator<Item = ObjIdx> {
        (0..self.rows.len() as u16).map(ObjIdx)
    }
}

/// The weight the ruleset gives an item (`room_item_definition`'s rule): an
/// omitted legacy weight is C's `oc_prob`.
pub(crate) fn weight(def: &ItemDef) -> i16 {
    let w = if def.generation_weight_missing && def.generation_weight == 0 {
        def.id
            .map_or(0, |id| objclass(id.obj_index()).prob.max(0) as u32)
    } else {
        def.generation_weight
    };
    w.min(i16::MAX as u32) as i16
}

/// One getter and setter pair for each field of [`ObjRow`] that is `Copy`:
/// by item kind and by C index.
macro_rules! row_accessors {
    ($(($get:ident, $get_at:ident, $set:ident, $set_at:ident, $field:ident, $ty:ty, $doc:literal)),* $(,)?) => {
        impl SimulationWorld {
            $(
                #[doc = concat!("C `", $doc, "` of the type of `kind`.")]
                pub fn $get(&self, kind: ItemKindId) -> $ty {
                    self.objects.row(kind.obj_index()).$field
                }
                #[doc = concat!("C `", $doc, "` of the object at C index `idx`.")]
                pub fn $get_at(&self, idx: ObjIdx) -> $ty {
                    self.objects.row(idx).$field
                }
                #[doc = concat!("Sets C `", $doc, "` of the type of `kind`.")]
                pub fn $set(&mut self, kind: ItemKindId, value: $ty) {
                    self.objects.row_mut(kind.obj_index()).$field = value;
                }
                #[doc = concat!("Sets C `", $doc, "` of the object at C index `idx`.")]
                pub fn $set_at(&mut self, idx: ObjIdx, value: $ty) {
                    self.objects.row_mut(idx).$field = value;
                }
            )*
        }
    };
}

row_accessors! {
    (oc_name_known, oc_name_known_at, set_oc_name_known, set_oc_name_known_at, name_known, bool, "oc_name_known"),
    (oc_encountered, oc_encountered_at, set_oc_encountered, set_oc_encountered_at, encountered, bool, "oc_encountered"),
    (oc_color, oc_color_at, set_oc_color, set_oc_color_at, color, u8, "oc_color"),
    (oc_material, oc_material_at, set_oc_material, set_oc_material_at, material, Material, "oc_material"),
    (oc_tough, oc_tough_at, set_oc_tough, set_oc_tough_at, tough, bool, "oc_tough"),
    (oc_prob, oc_prob_at, set_oc_prob, set_oc_prob_at, prob, i16, "oc_prob"),
    (oc_descr_idx, oc_descr_idx_at, set_oc_descr_idx, set_oc_descr_idx_at, descr_idx, ObjIdx, "oc_descr_idx"),
}

impl SimulationWorld {
    /// C `objects[otyp].oc_magic`: a type that is magical of itself.
    pub(crate) fn oc_magic(&self, kind: ItemKindId) -> bool {
        self.ruleset.item_by_id(kind).is_some_and(|d| d.oc_magic)
    }

    /// C `OBJ_DESCR(objects[..])` of the type of `kind`: the look it shows, after
    /// o_init's shuffle; `None` when it has none.
    pub fn oc_descr(&self, kind: ItemKindId) -> Option<&'static str> {
        self.oc_descr_at(kind.obj_index())
    }

    /// C `OBJ_DESCR` of the object at C index `idx`. A pack item has none.
    pub fn oc_descr_at(&self, idx: ObjIdx) -> Option<&'static str> {
        let shown = self.objects.row(idx).descr_idx;
        (shown.index() < ObjIdx::COUNT)
            .then(|| objclass(shown).descr)
            .flatten()
    }

    /// C `oc_uname` of the type of `kind`: the name the hero gave it.
    pub fn oc_uname(&self, kind: ItemKindId) -> Option<&str> {
        self.oc_uname_at(kind.obj_index())
    }

    /// C `oc_uname` of the object at C index `idx`.
    pub fn oc_uname_at(&self, idx: ObjIdx) -> Option<&str> {
        self.objects.row(idx).uname.as_deref()
    }

    /// Sets C `oc_uname` of the type of `kind`.
    pub fn set_oc_uname(&mut self, kind: ItemKindId, name: Option<String>) {
        self.set_oc_uname_at(kind.obj_index(), name);
    }

    /// Sets C `oc_uname` of the object at C index `idx`.
    pub fn set_oc_uname_at(&mut self, idx: ObjIdx, name: Option<String>) {
        self.objects.row_mut(idx).uname = name;
    }

    /// C `go.oclass_prob_totals[class]`.
    pub fn oclass_prob_total(&self, class: ItemClass) -> i32 {
        self.objects.prob_totals[class as usize]
    }

    /// Sets C `go.oclass_prob_totals[class]`.
    pub fn set_oclass_prob_total(&mut self, class: ItemClass, total: i32) {
        self.objects.prob_totals[class as usize] = total;
    }

    /// C `objects[WAN_NOTHING].oc_dir` (`init_objects` draws it).
    pub fn wan_nothing_dir(&self) -> u8 {
        self.objects.wan_nothing_dir
    }

    /// Sets C `objects[WAN_NOTHING].oc_dir`.
    pub fn set_wan_nothing_dir(&mut self, dir: u8) {
        self.objects.wan_nothing_dir = dir;
    }

    /// C `svd.disco[]` of `class`: its discoveries, in the order they were made.
    pub fn disco(&self, class: ItemClass) -> &[ObjIdx] {
        &self.objects.disco[class as usize]
    }

    /// Sets C `svd.disco[]` of `class`.
    pub fn set_disco(&mut self, class: ItemClass, discoveries: Vec<ObjIdx>) {
        self.objects.disco[class as usize] = discoveries;
    }

    /// Every type known and encountered, for tests of mechanics only (a test
    /// of naming, identification or generation never calls it).
    pub fn discover_all(&mut self) {
        for idx in self.objects.indices().collect::<Vec<_>>() {
            let row = self.objects.row_mut(idx);
            row.name_known = true;
            row.encountered = true;
        }
    }

    /// C `set_bknown` (mkobj.c:1864): the object's blessed-or-cursed state is
    /// known or not. C's `update_inventory` is display only.
    // C: mkobj.c set_bknown
    pub fn set_bknown(&mut self, id: nethacked_arena::ItemId, on: bool) {
        if let Some(item) = self.arena.items.get_mut(id) {
            item.obj.bknown = on;
        }
    }

    /// C `greatest_erosion` (obj.h): the larger of `oeroded` (the record's
    /// `erosion`) and `oeroded2`.
    // C: obj.h greatest_erosion
    pub fn greatest_erosion(&self, id: nethacked_arena::ItemId) -> u8 {
        self.arena
            .items
            .get(id)
            .map_or(0, |i| i.erosion.max(i.obj.oeroded2))
    }

    /// C `objects[].oc_material` of a definition's type, per game; a pack item
    /// without a C id has `NoMaterial`.
    pub(crate) fn def_material(&self, def: &ItemDef) -> Material {
        def.id
            .map_or(Material::NoMaterial, |id| self.oc_material(id))
    }

    /// The item definition's C index: its C id's, or its row among the pack
    /// items (C's objects, then the pack in the ruleset's order).
    pub fn obj_index_of(&self, def: &ItemDef) -> Option<ObjIdx> {
        if let Some(id) = def.id {
            return Some(id.obj_index());
        }
        let pos = self
            .ruleset
            .items
            .iter()
            .filter(|d| d.id.is_none())
            .position(|d| d.name == def.name)?;
        // a pack item the game did not start with has no class row
        let idx = ObjIdx((ObjIdx::COUNT + pos) as u16);
        (idx.index() < self.objects.len()).then_some(idx)
    }
}
