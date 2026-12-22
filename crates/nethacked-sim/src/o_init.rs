//! C `o_init.c`: the per-game object state at game start (the shuffle of
//! looks) and the discoveries: which types the hero knows or has met.

use nethacked_arena::ItemId;
use nethacked_data::object_tables::{JAPANESE_ITEMS, SHUFFLE_CLASSES, SHUFFLE_TYPES};
use nethacked_data::{objclass, ItemDef, ItemKindId, ObjIdx, WandDir};
use nethacked_types::ItemClass;

use crate::actions::equipment::resolve_item_def;
use crate::attributes::Attr;
use crate::world::SimulationWorld;

/// `objects[].oc_dir` of a wand or spell (objclass.h:75).
const NODIR: u8 = 1;
const IMMEDIATE: u8 = 2;

/// C's `bases[class]` through `bases[class + 1] - 1`: the first and last object
/// of a class; `None` for a class C has no object of.
// C: o_init.c init_objects
pub(crate) fn class_range(class: ItemClass) -> Option<(ObjIdx, ObjIdx)> {
    let mut of_class = ObjIdx::all().filter(|i| objclass(*i).class == class);
    let first = of_class.next()?;
    Some((first, of_class.last().unwrap_or(first)))
}

/// The first and last object that `otyp` shares descriptions with; `otyp`
/// alone when it is in no shuffled range.
// C: o_init.c obj_shuffle_range
pub(crate) fn obj_shuffle_range(otyp: ObjIdx) -> (ObjIdx, ObjIdx) {
    use ItemKindId as K;
    let class = objclass(otyp).class;
    let range = match class {
        ItemClass::Armor => [
            (K::HELMET, K::HELM_OF_TELEPATHY),
            (K::LEATHER_GLOVES, K::GAUNTLETS_OF_DEXTERITY),
            (K::CLOAK_OF_PROTECTION, K::CLOAK_OF_DISPLACEMENT),
            (K::SPEED_BOOTS, K::LEVITATION_BOOTS),
        ]
        .into_iter()
        .map(|(lo, hi)| (lo.obj_index(), hi.obj_index()))
        .find(|(lo, hi)| (*lo..=*hi).contains(&otyp)),
        // potion of water has the only fixed description
        ItemClass::Potion => {
            class_range(class).map(|(lo, _)| (lo, ObjIdx(K::POT_WATER.obj_index().0 - 1)))
        }
        // exclude non-magic types and also unique ones
        ItemClass::Amulet | ItemClass::Scroll | ItemClass::Spellbook => class_range(class)
            .and_then(|(lo, hi)| {
                let shuffled = |i: &ObjIdx| !objclass(*i).unique && objclass(*i).magic;
                let last = (lo.0..=hi.0).map(ObjIdx).take_while(shuffled).last();
                last.map(|last| (lo, last))
            }),
        ItemClass::Ring | ItemClass::Wand | ItemClass::Venom => class_range(class),
        _ => None,
    };
    range
        .filter(|(lo, hi)| (*lo..=*hi).contains(&otyp))
        .unwrap_or((otyp, otyp))
}

/// C `Japanese_item_name(i, NULL)`: the name a Samurai gives the type.
// C: objnam.c Japanese_item_name
pub(crate) fn japanese_item_name(idx: ObjIdx) -> Option<&'static str> {
    let mut items = JAPANESE_ITEMS.iter();
    items
        .find(|(kind, _)| kind.obj_index() == idx)
        .map(|(_, name)| *name)
}

impl SimulationWorld {
    /// C `objects[otyp].oc_dir == NODIR` of this game (`wand_oc_dir`).
    pub fn wand_is_nodir(&self, def: &ItemDef) -> bool {
        self.wand_oc_dir(def) == Some(WandDir::NoDir)
    }

    /// C `objects[def.otyp].oc_dir` of this game: the wand of nothing's
    /// direction is drawn per game (o_init.c:234, `wan_nothing_dir()`), every
    /// other type has its generated one (`ItemDef.wand_dir`).
    // C: objects.h oc_dir; o_init.c:234
    pub fn wand_oc_dir(&self, def: &ItemDef) -> Option<WandDir> {
        if def.id == Some(ItemKindId::WAN_NOTHING) {
            return Some(self.wan_nothing_oc_dir());
        }
        def.wand_dir
    }

    /// C `objects[WAN_NOTHING].oc_dir` of this game.
    // C: o_init.c init_objects
    pub fn wan_nothing_oc_dir(&self) -> WandDir {
        match self.wan_nothing_dir() {
            1 => WandDir::NoDir,
            2 => WandDir::Immediate,
            _ => WandDir::Ray,
        }
    }

    /// C `init_objects` (o_init.c:151): which names are known from the start,
    /// the gem colors, the shuffle of looks and the direction of a wand of
    /// nothing. A pack item without a C id takes no part.
    ///
    /// C runs it before `mklev()` (`newgame`, allmain.c:783 and allmain.c:807);
    /// the engine's first level is made before the world exists, so the call
    /// sits just before the kit, the first point where the world can draw. M6
    /// moves it. C's `bases[]` are `class_range`; its order checks are on
    /// generated data.
    // C: o_init.c init_objects
    pub fn init_objects(&mut self) {
        for idx in ObjIdx::all() {
            self.set_oc_descr_idx_at(idx, idx);
        }
        // in C the gem class of the loop over the classes
        self.setgemprobs(None);
        self.randomize_gem_colors();
        for idx in ObjIdx::all() {
            let nameless = self.oc_descr_at(idx).is_none();
            self.set_oc_name_known_at(idx, nameless);
        }
        self.init_oclass_probs();
        self.shuffle_all();
        let dir = if self.rn2(2) != 0 { NODIR } else { IMMEDIATE };
        self.set_wan_nothing_dir(dir);
    }

    /// Some gems can have different colors.
    // C: o_init.c randomize_gem_colors
    fn randomize_gem_colors(&mut self) {
        use ItemKindId as K;
        if self.rn2(2) != 0 {
            self.copy_obj_descr(K::TURQUOISE, K::SAPPHIRE);
        }
        if self.rn2(2) != 0 {
            self.copy_obj_descr(K::AQUAMARINE, K::SAPPHIRE);
        }
        match self.rn2(4) {
            1 => self.copy_obj_descr(K::FLUORITE, K::SAPPHIRE),
            2 => self.copy_obj_descr(K::FLUORITE, K::DIAMOND),
            3 => self.copy_obj_descr(K::FLUORITE, K::EMERALD),
            _ => {}
        }
    }

    /// The macro `COPY_OBJ_DESCR`: `dst` takes the look and the color of `src`.
    // C: o_init.c randomize_gem_colors
    fn copy_obj_descr(&mut self, dst: ItemKindId, src: ItemKindId) {
        self.set_oc_descr_idx(dst, self.oc_descr_idx(src));
        self.set_oc_color(dst, self.oc_color(src));
    }

    /// Shuffles the looks of the objects `low` to `high` whose names are not
    /// known: description, toughness and color, and the material if asked.
    // C: o_init.c shuffle
    fn shuffle(&mut self, low: ObjIdx, high: ObjIdx, domaterial: bool) {
        let unknown = |w: &Self, i: u16| !w.oc_name_known_at(ObjIdx(i));
        if (low.0..=high.0).filter(|i| unknown(self, *i)).count() < 2 {
            return;
        }
        for j in low.0..=high.0 {
            if !unknown(self, j) {
                continue;
            }
            let i = loop {
                let i = j + self.rn2(u32::from(high.0 - j) + 1) as u16;
                if unknown(self, i) {
                    break i;
                }
            };
            self.swap_looks(ObjIdx(j), ObjIdx(i), domaterial);
        }
    }

    /// The exchange in `shuffle`'s loop.
    // C: o_init.c shuffle
    fn swap_looks(&mut self, j: ObjIdx, i: ObjIdx, domaterial: bool) {
        let (a, b) = (self.objects.row(j).clone(), self.objects.row(i).clone());
        for (idx, look) in [(j, b), (i, a)] {
            self.set_oc_descr_idx_at(idx, look.descr_idx);
            self.set_oc_tough_at(idx, look.tough);
            self.set_oc_color_at(idx, look.color);
            if domaterial {
                self.set_oc_material_at(idx, look.material);
            }
        }
    }

    /// Randomizes object descriptions: whole classes, then the ranges of
    /// helmets, gloves, cloaks and boots.
    // C: o_init.c shuffle_all
    fn shuffle_all(&mut self) {
        for (first, _) in SHUFFLE_CLASSES.iter().filter_map(|c| class_range(*c)) {
            let (first, last) = obj_shuffle_range(first);
            self.shuffle(first, last, true);
        }
        for otyp in SHUFFLE_TYPES {
            let (first, last) = obj_shuffle_range(*otyp);
            self.shuffle(first, last, false);
        }
    }

    /// Whether `descr` is the look the type of `id` shows in this game.
    // C: o_init.c objdescr_is
    pub fn objdescr_is(&self, id: ItemId, descr: &str) -> bool {
        self.otyp(id)
            .and_then(|kind| self.oc_descr(kind))
            .is_some_and(|look| look == descr)
    }

    /// C `Role_if(PM_x)` of an engine role: the id the character was made with.
    pub(crate) fn role_is(&self, role: nethacked_data::RoleId) -> bool {
        self.role_id == Some(role)
    }

    /// C `Role_if` of a role that has no `RoleId` yet (Priest, Samurai): the
    /// character's role name. An engine role goes by [`Self::role_is`].
    pub(crate) fn role_named(&self, role: &str) -> bool {
        self.role_name.eq_ignore_ascii_case(role)
    }

    /// The row of the type of `id` in `objects[]`.
    pub fn obj_idx(&self, id: ItemId) -> Option<ObjIdx> {
        let item = self.arena.items.get(id)?;
        self.obj_index_of(resolve_item_def(item, &self.ruleset)?)
    }

    /// C `observe_object` (o_init.c:442): the hero sees the object, so its
    /// description is known and its type encountered, but not its name.
    // C: o_init.c observe_object
    pub fn observe_object(&mut self, id: ItemId) {
        if self.hallucination() {
            return;
        }
        let Some(item) = self.arena.items.get_mut(id) else {
            return;
        };
        item.obj.dknown = true;
        if let Some(idx) = self.obj_idx(id) {
            self.discover_object_at(idx, false, true, false);
        }
    }

    /// C `discover_object` (o_init.c:454): the type becomes known and/or
    /// encountered and joins its class's discoveries once. A name that
    /// becomes known exercises Wisdom if the hero is credited.
    // C: o_init.c discover_object
    pub fn discover_object(
        &mut self,
        kind: ItemKindId,
        mark_as_known: bool,
        mark_as_encountered: bool,
        credit_hero: bool,
    ) {
        let idx = kind.obj_index();
        self.discover_object_at(idx, mark_as_known, mark_as_encountered, credit_hero);
    }

    /// [`Self::discover_object`] of the object at C index `idx`.
    // C: o_init.c discover_object
    pub fn discover_object_at(
        &mut self,
        idx: ObjIdx,
        mark_as_known: bool,
        mark_as_encountered: bool,
        credit_hero: bool,
    ) {
        let learns = !self.oc_name_known_at(idx) && mark_as_known;
        let meets = !self.oc_encountered_at(idx) && mark_as_encountered;
        let samurai = self.role_named("Samurai") && japanese_item_name(idx).is_some();
        if !(learns || meets || samurai) {
            return;
        }
        let class = self.objects.row(idx).class;
        if !self.disco(class).contains(&idx) {
            let mut disco = self.disco(class).to_vec();
            disco.push(idx);
            self.set_disco(class, disco);
        }
        if mark_as_encountered {
            self.set_oc_encountered_at(idx, true);
        }
        if learns {
            self.set_oc_name_known_at(idx, true);
            if credit_hero {
                // Wisdom has no line to say
                self.exercise(Attr::Wis, true, &mut Vec::new());
            }
            // could affect price of unpaid gems; the starting kit is known
            // before C's moveloop, the final disclosure after gameover
            // not modelled: program_state.in_moveloop (M8)
            if class == ItemClass::Gem && self.game_end().is_none() {
                self.gem_learned(i32::from(idx.0), &mut Vec::new());
            }
        }
    }

    /// C `makeknown(otyp)` (hack.h:1530): `discover_object` with every flag set.
    // C: hack.h makeknown
    pub fn makeknown(&mut self, kind: ItemKindId) {
        self.discover_object(kind, true, true, true);
    }

    /// C `undiscover_object` (o_init.c:498): a type that lost its given name
    /// leaves the discoveries unless it is known or was encountered.
    // C: o_init.c undiscover_object
    pub fn undiscover_object(&mut self, idx: ObjIdx) {
        if self.oc_name_known_at(idx) || self.oc_encountered_at(idx) {
            return;
        }
        let class = self.objects.row(idx).class;
        let mut disco = self.disco(class).to_vec();
        disco.retain(|i| *i != idx);
        self.set_disco(class, disco);
        if class == ItemClass::Gem {
            // ok, it's actually been unlearned
            self.gem_learned(i32::from(idx.0), &mut Vec::new());
        }
    }

    /// C `interesting_to_discover` (o_init.c:526): whether the discoveries
    /// list shows the type.
    // C: o_init.c interesting_to_discover
    pub fn interesting_to_discover(&self, idx: ObjIdx) -> bool {
        if self.role_named("Samurai") && japanese_item_name(idx).is_some() {
            return true;
        }
        self.oc_uname_at(idx).is_some()
            || ((self.oc_name_known_at(idx) || self.oc_encountered_at(idx))
                && self.oc_descr_at(idx).is_some())
    }
}
