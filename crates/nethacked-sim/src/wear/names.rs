//! What do_wear.c asks of an object: its kind and armor category (C
//! `objects[otyp]`, `is_suit` ..), the simple garment names of its messages
//! (objnam.c `suit_simple_name` ..) and its names as the hero sees it
//! (`xname`, `doname`; the one implementation is `nethacked_i18n::objnam`).
//! These forms take `&self`: they give the text C gives after it observed
//! the object, and store nothing (`xname_observe`, `doname_observe` do).

use nethacked_arena::ItemId;
use nethacked_core::ac::ArmorSlot;
use nethacked_data::{item_skill_id, ItemKindId as K, Material, Prop, WornMask};
use nethacked_i18n::grammar::{an, the};
use nethacked_i18n::{objnam, WornPhrase};
use nethacked_types::{ItemClass, Locale, Skill};

use crate::actions::equipment::resolve_item_def;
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
    fn material(&self, id: ItemId) -> Material {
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
    // C: objnam.c suit_simple_name
    pub(crate) fn suit_simple_name(&self, id: ItemId) -> &'static str {
        let otyp = self.otyp(id);
        let dragon = |range: std::ops::RangeInclusive<K>| otyp.is_some_and(|k| range.contains(&k));
        if dragon(K::GRAY_DRAGON_SCALE_MAIL..=K::YELLOW_DRAGON_SCALE_MAIL) {
            return "dragon mail";
        }
        if dragon(K::GRAY_DRAGON_SCALES..=K::YELLOW_DRAGON_SCALES) {
            return "dragon scales";
        }
        let name = self.obj_type_view(id).actual.unwrap_or_default();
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
        self.cloak_name(id, self.seen(id))
    }

    // C: objnam.c cloak_simple_name
    fn cloak_name(&self, id: Option<ItemId>, dknown: bool) -> &'static str {
        match id.and_then(|c| self.otyp(c)) {
            Some(K::ROBE) => "robe",
            Some(K::MUMMY_WRAPPING) => "wrapping",
            Some(K::ALCHEMY_SMOCK) if dknown && self.oc_name_known(K::ALCHEMY_SMOCK) => "smock",
            Some(K::ALCHEMY_SMOCK) => "apron",
            _ => "cloak",
        }
    }

    /// C `helm_simple_name(helmet)`: "helm" for a hard helmet, else "hat".
    // C: objnam.c helm_simple_name, do_wear.c hard_helmet
    pub(crate) fn helm_simple_name(&self, id: ItemId) -> &'static str {
        let m = self.material(id);
        let metallic = m >= Material::Iron && m <= Material::Mithril;
        // C is_crackable: glass armor
        let crackable = m == Material::Glass;
        if metallic || crackable {
            "helm"
        } else {
            "hat"
        }
    }

    /// C `gloves_simple_name(gloves)`: "gauntlets" when the known name, or
    /// else the look, says so.
    pub(crate) fn gloves_simple_name(&self, id: Option<ItemId>) -> &'static str {
        self.gloves_name(id, self.seen(id))
    }

    // C: objnam.c gloves_simple_name
    fn gloves_name(&self, id: Option<ItemId>, dknown: bool) -> &'static str {
        let Some(id) = id.filter(|_| dknown) else {
            return "gloves";
        };
        let typ = self.obj_type_view(id);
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
    fn boots_simple_name(&self, id: ItemId, dknown: bool) -> &'static str {
        let typ = self.obj_type_view(id);
        let shoes = |n: Option<String>| n.is_some_and(|n| n.contains("shoes"));
        if dknown && (shoes(typ.descr) || (typ.name_known && shoes(typ.actual))) {
            "shoes"
        } else {
            "boots"
        }
    }

    /// C `shield_simple_name(shield)`.
    // C: objnam.c shield_simple_name
    fn shield_simple_name(&self, id: ItemId, dknown: bool) -> &'static str {
        match self.otyp(id) == Some(K::SHIELD_OF_REFLECTION) {
            true if dknown => "silver shield",
            true => "smooth shield",
            false => "shield",
        }
    }

    /// The simple name of a worn armor of category `slot` (C `armoroff`'s
    /// `what`).
    pub(crate) fn armor_simple_name(&self, id: ItemId) -> &'static str {
        self.armor_name(id, self.seen(Some(id)))
    }

    /// C `armor_simple_name(armor)`, for an object whose `dknown` is given.
    // C: objnam.c armor_simple_name, shirt_simple_name
    pub(crate) fn armor_name(&self, id: ItemId, dknown: bool) -> &'static str {
        match self.armcat(id) {
            Some(ArmorSlot::Suit) => self.suit_simple_name(id),
            Some(ArmorSlot::Shield) => self.shield_simple_name(id, dknown),
            Some(ArmorSlot::Helmet) => self.helm_simple_name(id),
            Some(ArmorSlot::Gloves) => self.gloves_name(Some(id), dknown),
            Some(ArmorSlot::Boots) => self.boots_simple_name(id, dknown),
            Some(ArmorSlot::Cloak) => self.cloak_name(Some(id), dknown),
            Some(ArmorSlot::Shirt) | None => "shirt",
        }
    }

    /// C `xname(obj)`: the object's name as the hero knows it.
    pub(crate) fn xname(&self, id: ItemId) -> String {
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

    /// C `doname(obj)`: the whole name, with what the hero knows of its
    /// blessing, enchantment and state, and the phrase of its slot.
    pub(crate) fn doname(&self, id: ItemId) -> String {
        objnam::doname(&self.obj_view(id), self.locale)
    }

    /// `doname`'s phrase for the slot `id` fills: a ring's hand; armor
    /// "(being doffed)", "(being donned)" or "(being worn)" (C tests
    /// `doffing` first, as `donning` holds for both); an amulet's or
    /// eyewear's "(being worn)"; else the weapon slots' phrase.
    // C: objnam.c doname
    pub(crate) fn slot_phrase(&self, id: ItemId) -> WornPhrase {
        let mask = self.worn.owornmask(id);
        if mask.intersects(WornMask::W_RING) {
            let left = mask.intersects(WornMask::W_RINGL);
            WornPhrase::OnHand { left }
        } else if mask.intersects(WornMask::W_AMUL | WornMask::W_TOOL) {
            WornPhrase::BeingWorn
        } else if !mask.intersects(WornMask::W_ARMOR) {
            self.worn_phrase(id)
        } else if self.worn.doffing(id) {
            WornPhrase::BeingDoffed
        } else if self.worn.donning(id) {
            WornPhrase::BeingDonned
        } else {
            WornPhrase::BeingWorn
        }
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

#[cfg(test)]
#[path = "names_tests.rs"]
mod names_tests;
