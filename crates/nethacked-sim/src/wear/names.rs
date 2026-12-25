//! What do_wear.c asks of an object: its kind and armor category (C
//! `objects[otyp]`, `is_suit` ..), the simple garment names of its messages
//! (objnam.c `suit_simple_name` ..) and its names as the hero sees it
//! (`xname`, `doname`; the one implementation is `nethacked_i18n::objnam`).
//! These forms take `&self`: they give the text C gives after it observed
//! the object, and store nothing (`xname_observe`, `doname_observe` do).

use nethacked_arena::ItemId;
use nethacked_core::ac::ArmorSlot;
use nethacked_data::{item_skill_id, ItemKindId as K, Material, ObjIdx, Prop, WornMask};
use nethacked_i18n::grammar::{an, the};
use nethacked_i18n::{objnam, WornPhrase};
use nethacked_types::{ItemClass, Locale, Skill};

use crate::actions::equipment::resolve_item_def;
use crate::trap::parts::Part;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `obj->oclass`.
    pub(crate) fn oclass(&self, id: ItemId) -> Option<ItemClass> {
        self.arena.items.get(id).map(|i| i.class)
    }

    /// C `objects[otyp].oc_armcat` of an armor object (`is_suit` and the
    /// rest).
    pub(crate) fn armcat(&self, id: ItemId) -> Option<ArmorSlot> {
        let item = self.arena.items.get(id)?;
        if item.class != ItemClass::Armor {
            return None;
        }
        Some(resolve_item_def(item, &self.ruleset)?.armor.as_ref()?.slot)
    }

    /// C `objects[otyp].oc_delay`.
    pub(crate) fn oc_delay(&self, id: ItemId) -> u32 {
        let item = self.arena.items.get(id);
        item.and_then(|i| resolve_item_def(i, &self.ruleset))
            .map_or(0, |d| d.oc_delay)
    }

    /// C `objects[otyp].oc_oprop`.
    pub(crate) fn oc_oprop(&self, id: ItemId) -> Option<Prop> {
        let item = self.arena.items.get(id)?;
        resolve_item_def(item, &self.ruleset)?.oprop
    }

    /// C `oldprop` of the `_on`/`_off` functions: what else confers the
    /// object's `oc_oprop`, `u.uprops[..].extrinsic & ~slot`.
    pub(crate) fn oldprop(&self, id: ItemId, slot: WornMask) -> u32 {
        self.oc_oprop(id)
            .map_or(0, |p| self.uprop(p).extrinsic & !slot.bits())
    }

    /// C `objects[otyp].oc_material`.
    pub(crate) fn material(&self, id: ItemId) -> Material {
        let item = self.arena.items.get(id);
        item.and_then(|i| resolve_item_def(i, &self.ruleset))
            .map_or(Material::NoMaterial, |d| self.def_material(d))
    }

    /// C `is_sword(otmp)`: a weapon of the short sword .. saber skills.
    pub(crate) fn is_sword(&self, id: Option<ItemId>) -> bool {
        let Some(id) = id else { return false };
        let skill = self.otyp(id).and_then(item_skill_id);
        self.oclass(id) == Some(ItemClass::Weapon)
            && skill.is_some_and(|(s, neg)| !neg && (Skill::ShortSword..=Skill::Saber).contains(&s))
    }

    /// C `c_sword` or `c_weapon` for the wielded weapon.
    pub(crate) fn sword_or_weapon(&self) -> &'static str {
        if self.is_sword(self.worn.uwep) {
            "sword"
        } else {
            "weapon"
        }
    }

    /// C `c_sword`, `c_axe` (a battle-axe) or `c_weapon`.
    pub(crate) fn sword_axe_or_weapon(&self) -> &'static str {
        if self.is_sword(self.worn.uwep) {
            "sword"
        } else if self.worn.uwep.and_then(|w| self.otyp(w)) == Some(K::BATTLE_AXE) {
            "axe"
        } else {
            "weapon"
        }
    }

    /// C `obj->dknown` once the hero named `id`: the look is seen unless the
    /// hero is blind.
    fn seen(&self, id: Option<ItemId>) -> bool {
        let dknown = id.and_then(|i| self.arena.items.get(i));
        dknown.is_some_and(|i| i.obj.dknown) || self.observes()
    }

    /// C `suit_simple_name(suit)`.
    pub(crate) fn suit_simple_name(&self, id: ItemId) -> &'static str {
        self.obj_idx(id).map_or("suit", |idx| self.suit_name(idx))
    }

    // C: objnam.c suit_simple_name
    fn suit_name(&self, idx: ObjIdx) -> &'static str {
        let otyp = idx.kind();
        let dragon = |range: std::ops::RangeInclusive<K>| otyp.is_some_and(|k| range.contains(&k));
        if dragon(K::GRAY_DRAGON_SCALE_MAIL..=K::YELLOW_DRAGON_SCALE_MAIL) {
            return "dragon mail";
        }
        if dragon(K::GRAY_DRAGON_SCALES..=K::YELLOW_DRAGON_SCALES) {
            return "dragon scales";
        }
        let name = self.type_view(idx).actual.unwrap_or_default();
        if name.len() > 5 && name.ends_with(" mail") {
            "mail"
        } else if name.len() > 7 && name.ends_with(" jacket") {
            "jacket"
        } else {
            "suit"
        }
    }

    /// C `cloak_simple_name(cloak)`: "apron" for an alchemy smock whose
    /// type or look is not known.
    pub(crate) fn cloak_simple_name(&self, id: Option<ItemId>) -> &'static str {
        let idx = id.and_then(|id| self.obj_idx(id));
        idx.map_or("cloak", |idx| self.cloak_name(idx, self.seen(id)))
    }

    // C: objnam.c cloak_simple_name
    fn cloak_name(&self, idx: ObjIdx, dknown: bool) -> &'static str {
        match idx.kind() {
            Some(K::ROBE) => "robe",
            Some(K::MUMMY_WRAPPING) => "wrapping",
            Some(K::ALCHEMY_SMOCK) if dknown && self.oc_name_known(K::ALCHEMY_SMOCK) => "smock",
            Some(K::ALCHEMY_SMOCK) => "apron",
            _ => "cloak",
        }
    }

    /// C `helm_simple_name(helmet)`: "helm" for a hard helmet, else "hat".
    pub(crate) fn helm_simple_name(&self, id: ItemId) -> &'static str {
        helm_name(self.material(id))
    }

    /// C `gloves_simple_name(gloves)`: "gauntlets" when the known name, or
    /// else the look, says so.
    pub(crate) fn gloves_simple_name(&self, id: Option<ItemId>) -> &'static str {
        let idx = id.and_then(|id| self.obj_idx(id));
        idx.map_or("gloves", |idx| self.gloves_name(idx, self.seen(id)))
    }

    // C: objnam.c gloves_simple_name
    fn gloves_name(&self, idx: ObjIdx, dknown: bool) -> &'static str {
        if !dknown {
            return "gloves";
        }
        let typ = self.type_view(idx);
        let name = if typ.name_known {
            typ.actual
        } else {
            typ.descr
        };
        match name.is_some_and(|n| n.contains("gauntlets")) {
            true => "gauntlets",
            false => "gloves",
        }
    }

    /// C `boots_simple_name(boots)`: "shoes" when the look says so, or the
    /// known name.
    // C: objnam.c boots_simple_name
    fn boots_simple_name(&self, idx: ObjIdx, dknown: bool) -> &'static str {
        let typ = self.type_view(idx);
        let shoes = |n: Option<String>| n.is_some_and(|n| n.contains("shoes"));
        if dknown && (shoes(typ.descr) || (typ.name_known && shoes(typ.actual))) {
            "shoes"
        } else {
            "boots"
        }
    }

    /// The simple name of a worn armor of category `slot` (C `armoroff`'s
    /// `what`).
    pub(crate) fn armor_simple_name(&self, id: ItemId) -> &'static str {
        self.armor_name(id, self.seen(Some(id)))
    }

    /// C `armor_simple_name(armor)`, for an object whose `dknown` is given.
    pub(crate) fn armor_name(&self, id: ItemId, dknown: bool) -> &'static str {
        let idx = self.obj_idx(id);
        idx.map_or("shirt", |idx| self.armor_type_name(idx, dknown))
    }

    /// [`Self::armor_name`] of an object of type `idx`.
    // C: objnam.c armor_simple_name, shirt_simple_name
    pub(crate) fn armor_type_name(&self, idx: ObjIdx, dknown: bool) -> &'static str {
        let armor = self.def_at(idx).and_then(|d| d.armor.as_ref());
        match armor.map(|a| a.slot) {
            Some(ArmorSlot::Suit) => self.suit_name(idx),
            Some(ArmorSlot::Shield) => shield_simple_name(idx.kind(), dknown),
            Some(ArmorSlot::Helmet) => helm_name(self.oc_material_at(idx)),
            Some(ArmorSlot::Gloves) => self.gloves_name(idx, dknown),
            Some(ArmorSlot::Boots) => self.boots_simple_name(idx, dknown),
            Some(ArmorSlot::Cloak) => self.cloak_name(idx, dknown),
            Some(ArmorSlot::Shirt) | None => "shirt",
        }
    }

    /// C `xname(obj)`: the object's name as the hero knows it.
    pub fn xname(&self, id: ItemId) -> String {
        objnam::xname(&self.obj_view(id), self.locale)
    }

    /// The object with the article `on_msg` gives it: "a helmet", or
    /// "the" for an artifact the hero calls by its name.
    // C: do_wear.c on_msg
    pub(crate) fn an_xname(&self, id: ItemId) -> String {
        let view = self.obj_view(id);
        let name = objnam::xname(&view, self.locale);
        match self.locale {
            Locale::En if objnam::obj_is_pname(&view) => the(&name),
            Locale::En => an(&name),
            Locale::Uk => name,
        }
    }

    /// C `the(xname(obj))`.
    pub(crate) fn the_xname(&self, id: ItemId) -> String {
        match self.locale {
            Locale::En => the(&self.xname(id)),
            Locale::Uk => self.xname(id),
        }
    }

    /// C `the(xname(obj))` of an object the hero may see now for the first
    /// time.
    // C: objnam.c xname
    pub(crate) fn the_xname_observe(&mut self, id: ItemId) -> String {
        let name = self.xname_observe(id);
        match self.locale {
            Locale::En => the(&name),
            Locale::Uk => name,
        }
    }

    /// C `doname(obj)`: the whole name, with what the hero knows of its
    /// blessing, enchantment and state, and the phrase of its slot.
    // not modelled: the `currency()` draw of an unpaid price, which a name
    // made behind `&self` cannot make: the clients' lists (M8)
    pub fn doname(&self, id: ItemId) -> String {
        objnam::doname(&self.obj_view(id), self.locale)
    }

    /// `doname`'s phrase for the slot `id` fills: a ring's hand; armor
    /// "(being doffed)", "(being donned)" or "(being worn)" (C tests
    /// `doffing` first, as `donning` holds for both); an amulet's or
    /// eyewear's "(being worn)"; else the weapon slots' phrase.
    // C: objnam.c doname_base
    pub(crate) fn slot_phrase(&self, id: ItemId) -> WornPhrase {
        let mask = self.worn.owornmask(id);
        if mask.intersects(WornMask::W_RING) {
            let left = mask.intersects(WornMask::W_RINGL);
            WornPhrase::OnHand {
                left,
                hand: self.body_part(self.player_id, Part::Hand),
            }
        } else if mask.intersects(WornMask::W_AMUL | WornMask::W_TOOL) {
            WornPhrase::BeingWorn
        } else if !mask.intersects(WornMask::W_ARMOR) {
            self.worn_phrase(id)
        } else if self.worn.uskin == Some(id) {
            WornPhrase::Embedded
        } else if self.worn.doffing(id) {
            WornPhrase::BeingDoffed
        } else if self.worn.donning(id) {
            WornPhrase::BeingDonned
        } else {
            WornPhrase::BeingWorn
        }
    }

    /// `doname_base`'s quote of an unpaid object, in inventory or in a
    /// container in inventory (objnam.c:1654): C `is_unpaid(obj)`, the
    /// object's own `unpaid` or that of something inside it, and
    /// `unpaid_cost(obj, COST_CONTENTS)`; none while `iflags.suppress_price`
    /// is set (objnam.c:1652).
    // C: objnam.c doname_base
    pub(crate) fn unpaid_quote(&self, id: ItemId) -> Option<(bool, i64, String)> {
        // C also tests program_state.restoring: no object is named here
        // while a save is read
        if self.move_ctx.suppress_price != 0 {
            return None;
        }
        fn count_unpaid(w: &SimulationWorld, id: ItemId) -> bool {
            let inside = w.arena.items_in_container(id);
            inside
                .into_iter()
                .any(|o| w.arena.items[o].obj.unpaid || count_unpaid(w, o))
        }
        let own = self.arena.items[id].obj.unpaid;
        if !own && !count_unpaid(self, id) {
            return None;
        }
        // not modelled: record_price_quote of the price shown, which doname
        // cannot do as it reads the world (M8)
        let price = self.unpaid_cost(id, crate::shk::COST_CONTENTS);
        Some((
            own,
            price,
            nethacked_i18n::currency(price, self.locale).into(),
        ))
    }

    /// C `doffing(obj)`: worn armor or an accessory is being taken off, by
    /// `T`'s delay or `A`'s list.
    // C: do_wear.c doffing
    pub fn doffing(&self, obj: ItemId) -> bool {
        self.worn.doffing(obj)
    }

    /// C `donning(obj)`: armor is being put on, or taken off.
    // C: do_wear.c donning
    pub fn donning(&self, obj: ItemId) -> bool {
        self.worn.donning(obj)
    }
}

/// C `helm_simple_name` of a helmet of material `m`.
// C: objnam.c helm_simple_name, do_wear.c hard_helmet
fn helm_name(m: Material) -> &'static str {
    let metallic = m >= Material::Iron && m <= Material::Mithril;
    // C is_crackable: glass armor
    let crackable = m == Material::Glass;
    if metallic || crackable {
        "helm"
    } else {
        "hat"
    }
}

// C: objnam.c shield_simple_name
fn shield_simple_name(otyp: Option<K>, dknown: bool) -> &'static str {
    match otyp == Some(K::SHIELD_OF_REFLECTION) {
        true if dknown => "silver shield",
        true => "smooth shield",
        false => "shield",
    }
}

#[cfg(test)]
#[path = "names_tests.rs"]
mod names_tests;
