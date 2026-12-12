//! What do_wear.c asks of an object: its kind and armor category (C
//! `objects[otyp]`, `is_suit` ..), the simple garment names of its messages
//! (objnam.c `suit_simple_name` ..) and the hero's view of it (`doname`).
//! Object identification is not modelled (M4): an object is named by its
//! kind, `dknown` and `oc_name_known` hold, and `bknown` and `known` do not.

use nethacked_arena::ItemId;
use nethacked_core::ac::ArmorSlot;
use nethacked_data::{item_descr, item_skill_id, ItemKindId as K, Material, Prop, WornMask};
use nethacked_i18n::{an, t_item, Messages, WornPhrase};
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
            .map_or(Material::NoMaterial, |d| d.material())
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

    /// C `suit_simple_name(suit)`.
    // C: objnam.c suit_simple_name
    pub(crate) fn suit_simple_name(&self, id: ItemId) -> &'static str {
        let Some(otyp) = self.otyp(id) else {
            return "suit";
        };
        if (K::GRAY_DRAGON_SCALE_MAIL..=K::YELLOW_DRAGON_SCALE_MAIL).contains(&otyp) {
            return "dragon mail";
        }
        if (K::GRAY_DRAGON_SCALES..=K::YELLOW_DRAGON_SCALES).contains(&otyp) {
            return "dragon scales";
        }
        let name = self.arena.items.get(id).map_or("", |i| i.name.as_str());
        if name.len() > 5 && name.ends_with(" mail") {
            "mail"
        } else if name.len() > 7 && name.ends_with(" jacket") {
            "jacket"
        } else {
            "suit"
        }
    }

    /// C `cloak_simple_name(cloak)`; the alchemy smock's name is known.
    // C: objnam.c cloak_simple_name
    pub(crate) fn cloak_simple_name(&self, id: Option<ItemId>) -> &'static str {
        match id.and_then(|c| self.otyp(c)) {
            Some(K::ROBE) => "robe",
            Some(K::MUMMY_WRAPPING) => "wrapping",
            Some(K::ALCHEMY_SMOCK) => "smock",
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

    /// C `gloves_simple_name(gloves)`.
    // C: objnam.c gloves_simple_name
    pub(crate) fn gloves_simple_name(&self, id: Option<ItemId>) -> &'static str {
        // not modelled: OBJ_DESCR, the unidentified look (M4)
        let name = id
            .and_then(|g| self.arena.items.get(g))
            .map_or("", |i| i.name.as_str());
        if name.contains("gauntlets") {
            "gauntlets"
        } else {
            "gloves"
        }
    }

    /// C `boots_simple_name(boots)`.
    // C: objnam.c boots_simple_name
    pub(crate) fn boots_simple_name(&self, id: ItemId) -> &'static str {
        // C tests the look whether or not the name is known ("walking
        // shoes" are low boots); no shuffled boots look says "shoes"
        let descr = self.otyp(id).and_then(item_descr).unwrap_or("");
        let name = self.arena.items.get(id).map_or("", |i| i.name.as_str());
        if descr.contains("shoes") || name.contains("shoes") {
            "shoes"
        } else {
            "boots"
        }
    }

    /// C `shield_simple_name(shield)`.
    // C: objnam.c shield_simple_name
    pub(crate) fn shield_simple_name(&self, id: ItemId) -> &'static str {
        if self.otyp(id) == Some(K::SHIELD_OF_REFLECTION) {
            "silver shield"
        } else {
            "shield"
        }
    }

    /// The simple name of a worn armor of category `slot` (C `armoroff`'s
    /// `what`).
    pub(crate) fn armor_simple_name(&self, id: ItemId) -> &'static str {
        match self.armcat(id) {
            Some(ArmorSlot::Suit) => self.suit_simple_name(id),
            Some(ArmorSlot::Shield) => self.shield_simple_name(id),
            Some(ArmorSlot::Helmet) => self.helm_simple_name(id),
            Some(ArmorSlot::Gloves) => self.gloves_simple_name(Some(id)),
            Some(ArmorSlot::Boots) => self.boots_simple_name(id),
            Some(ArmorSlot::Cloak) => self.cloak_simple_name(Some(id)),
            Some(ArmorSlot::Shirt) | None => "shirt",
        }
    }

    /// The object's name in the hero's language (C `xname` without
    /// identification): "pair of" boots, gloves and lenses, "set of"
    /// dragon scales.
    // C: objnam.c xname
    pub(crate) fn xname(&self, id: ItemId) -> String {
        let name = self.arena.items.get(id).map_or("", |i| i.name.as_str());
        let name = t_item(name, self.locale);
        if self.locale != Locale::En {
            return name;
        }
        // not modelled: unidentified appearances, dknown and known (M4)
        let scales = self
            .otyp(id)
            .is_some_and(|k| (K::GRAY_DRAGON_SCALES..=K::YELLOW_DRAGON_SCALES).contains(&k));
        let pair = self.otyp(id) == Some(K::LENSES)
            || matches!(self.armcat(id), Some(ArmorSlot::Boots | ArmorSlot::Gloves));
        match (scales, pair) {
            (true, _) => format!("set of {name}"),
            (_, true) => format!("pair of {name}"),
            _ => name,
        }
    }

    /// C `an(xname(obj))`.
    pub(crate) fn an_xname(&self, id: ItemId) -> String {
        match self.locale {
            Locale::En => an(&self.xname(id)),
            Locale::Uk => self.xname(id),
        }
    }

    /// C `the(xname(obj))`.
    pub(crate) fn the_xname(&self, id: ItemId) -> String {
        match self.locale {
            Locale::En => format!("the {}", self.xname(id)),
            Locale::Uk => self.xname(id),
        }
    }

    /// C `doname(obj)`: `an(xname)` and the phrase of its slot.
    // C: objnam.c doname
    pub(crate) fn doname(&self, id: ItemId) -> String {
        // not modelled: the BUC, enchantment and charges a known object shows (M4)
        let phrase = Messages::worn_phrase(self.slot_phrase(id), 1, self.locale);
        self.an_xname(id) + &phrase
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

    /// C `prinv((char *) 0, obj, 0L)`: "f - <doname>." with the engine's
    /// letter for the carried index (wear's own line: `doname` names the
    /// worn slot).
    // C: invent.c prinv
    pub(crate) fn prinv_worn(&self, id: ItemId) -> String {
        let carried = self.arena.items_carried_by(self.player_id);
        let index = carried.iter().position(|c| *c == id).unwrap_or(0);
        let letter = match index {
            0..=25 => (b'a' + index as u8) as char,
            26..=51 => (b'A' + (index - 26) as u8) as char,
            _ => '#',
        };
        Messages::inventory_line(letter, &self.doname(id))
    }
}

#[cfg(test)]
#[path = "names_tests.rs"]
mod names_tests;
