//! The hero's starting inventory (C `u_init.c`): the role's kit and its
//! optional extras, the race's extras and the starting gold, then what the
//! hero wears, wields, readies and knows from it.
//!
//! Not here yet: identification (`knows_object`, `knows_class`,
//! `discover_object` and the `known` bits) is M4's; the alternate weapon
//! (`setuswapwep`) has no slot until S2, so that item stays carried; C's
//! two-hander tests (`bimanual`) need `oc_bimanual`, which the tables lack, and
//! decide nothing for a C kit (every kit lists its weapons before its shield,
//! and no kit with a shield has a two-hander).

use std::sync::Arc;

use nethacked_arena::{ItemId, ItemLocation, ItemRecord};
use nethacked_core::{ac::ArmorSlot, SpellKind};
use nethacked_data::generation::ObjectTable;
use nethacked_data::item_init::ItemInitProfile;
use nethacked_data::props::intrinsic::FROMOUTSIDE;
use nethacked_data::u_init as kits;
use nethacked_data::{
    item_skill_id, race_kit_substitute, role_kits, role_skill_max, ItemDef, ItemKindId as K,
    KitItem, Prop, RaceId, RoleId, Skill, SkillLevel, WornMask,
};
use nethacked_types::{Alignment, Buc, ItemClass};

use crate::world::SimulationWorld;
use crate::worn::armor_mask;

/// C `gn.nocreate`..`gn.nocreate4`: kinds `ini_inv_mkobj_filter` refuses
/// until `u_init_role` ends.
type NoCreate = [Option<K>; 4];

/// C `KEEN` (spell.c): the memory of a spell learned at creation.
const KEEN: u32 = 20_000;

/// The optional extras `u_init_role` may give `role`, in C's order: the
/// chain `if (!rn2(a)) ini_inv(A); else if (!rn2(b)) ini_inv(B); ...`.
fn role_extras(role: RoleId) -> Vec<(u32, &'static [KitItem])> {
    match role {
        RoleId::Archaeologist => vec![
            (10, kits::TINOPENER),
            (4, kits::LAMP),
            (5, kits::MAGICMARKER),
        ],
        RoleId::Barbarian | RoleId::Valkyrie => vec![(6, kits::LAMP)],
        RoleId::Healer => vec![(25, kits::LAMP)],
        RoleId::Knight => vec![],
        RoleId::Monk => vec![(4, kits::MAGICMARKER), (10, kits::LAMP)],
        RoleId::Rogue | RoleId::Wizard => vec![(5, kits::BLINDFOLD)],
        RoleId::Tourist => vec![
            (25, kits::TINOPENER),
            (25, kits::LEASH),
            (25, kits::TOWEL),
            (20, kits::MAGICMARKER),
        ],
    }
}

/// C `is_graystone`.
fn is_graystone(otyp: Option<K>) -> bool {
    matches!(
        otyp,
        Some(K::LUCKSTONE | K::LOADSTONE | K::FLINT | K::TOUCHSTONE)
    )
}

/// C `is_ammo`: arrows, bolts, sling stones (C negates their launcher's skill).
fn is_ammo(class: ItemClass, skill: Option<(Skill, bool)>) -> bool {
    matches!(class, ItemClass::Weapon | ItemClass::Gem)
        && matches!(
            skill,
            Some((Skill::Bow | Skill::Sling | Skill::Crossbow, true))
        )
}

/// C `is_missile`: darts, shuriken, boomerangs.
fn is_missile(class: ItemClass, skill: Option<(Skill, bool)>) -> bool {
    matches!(class, ItemClass::Weapon | ItemClass::Tool)
        && matches!(
            skill,
            Some((Skill::Dart | Skill::Shuriken | Skill::Boomerang, true))
        )
}

/// C `objects[].oc_level` of a spellbook: C's `SPELL` macro sets its cost to
/// `level * 100` (objects.h:1280).
fn spell_level(def: &ItemDef) -> u32 {
    def.cost / 100
}

/// The engine's spell of a spellbook, if it has one.
fn book_spell(otyp: K) -> Option<SpellKind> {
    match otyp {
        K::SPE_FORCE_BOLT => Some(SpellKind::ForceBolt),
        K::SPE_MAGIC_MISSILE => Some(SpellKind::MagicMissile),
        K::SPE_HEALING => Some(SpellKind::CureLightWounds),
        K::SPE_EXTRA_HEALING => Some(SpellKind::ExtraHealing),
        _ => None,
    }
}

impl SimulationWorld {
    /// The starting inventory: C `u_init_inventory_attrs`' kits and gold,
    /// then `u_init_skills_discoveries`' `ini_inv_use_obj` over the pack.
    // C: u_init.c u_init_inventory_attrs
    pub(crate) fn u_init_inventory(&mut self) {
        let Some(role) = self.role_id else {
            return;
        };
        self.ending.umoney0 = 0;
        self.u_init_role(role);
        self.u_init_race(role);
        if self.ending.umoney0 > 0 {
            self.ini_inv(kits::MONEY);
        }
        for id in self.arena.items_carried_by(self.player_id) {
            self.ini_inv_use_obj(id);
        }
    }

    /// The role's kit and its optional extras, in C's draw order.
    // C: u_init.c u_init_role
    fn u_init_role(&mut self, role: RoleId) {
        let kit = |i: usize| role_kits(role).get(i).copied().unwrap_or(&[]);
        let mut nc = NoCreate::default();
        let main = match role {
            // C: if (rn2(100) >= 50) Barbarian_0 else Barbarian_1
            RoleId::Barbarian if self.rn2(100) >= 50 => kit(0),
            RoleId::Barbarian => kit(1),
            RoleId::Healer => {
                self.ending.umoney0 = self.rn1(1000, 1001) as u32;
                kit(0)
            }
            RoleId::Rogue => {
                self.ending.umoney0 = 0;
                kit(0)
            }
            RoleId::Tourist => {
                self.ending.umoney0 = self.rnd(1000);
                kit(0)
            }
            _ => kit(0),
        };
        self.ini_inv_with(main, &mut nc);
        if role == RoleId::Knight {
            // C u_init.c:691: chess-like mobility.
            self.set_intrinsic(Prop::Jumping, FROMOUTSIDE);
        }
        if role == RoleId::Monk {
            let book = kits::M_SPELL[self.rn2(90) as usize / 30];
            self.ini_inv_with(book, &mut nc);
        }
        for (n, extra) in role_extras(role) {
            if self.rn2(n) == 0 {
                self.ini_inv_with(extra, &mut nc);
                break;
            }
        }
    }

    /// The race's extras: an elven wizard's instrument, an orc's extra food.
    // C: u_init.c u_init_race
    fn u_init_race(&mut self, role: RoleId) {
        match self.hero_race {
            // C: Role_if(PM_CLERIC) || Role_if(PM_WIZARD); the engine has no Priest.
            RaceId::Elf if role == RoleId::Wizard => {
                let n = kits::ELF_INSTRUMENTS.len() as u32;
                let trotyp = Some(kits::ELF_INSTRUMENTS[self.rn2(n) as usize]);
                let instrument = [KitItem {
                    trotyp,
                    trspe: 0,
                    trclass: ItemClass::Tool,
                    trquan_min: 1,
                    trquan_max: 1,
                    trbless: 0,
                }];
                self.ini_inv(&instrument);
            }
            RaceId::Orc if role != RoleId::Wizard => self.ini_inv(kits::XTRA_FOOD),
            _ => {}
        }
    }

    /// Gives the hero `kit` (C `struct trobj[]`): each entry made, adjusted
    /// and added to the pack as C's `ini_inv` does.
    // C: u_init.c ini_inv
    pub fn ini_inv(&mut self, kit: &[KitItem]) {
        self.ini_inv_with(kit, &mut NoCreate::default());
    }

    // C: u_init.c ini_inv
    fn ini_inv_with(&mut self, kit: &[KitItem], nc: &mut NoCreate) {
        let mut got_sp1 = false;
        for trop in kit {
            let mut quan = self.trquan(trop);
            while quan > 0 {
                quan -= 1;
                if trop.trclass == ItemClass::Coin {
                    // C: the coins' quantity is u.umoney0; the engine counts gold.
                    self.player_gold = self.player_gold.saturating_add(self.ending.umoney0);
                    continue;
                }
                let (otyp, item) = match trop.trotyp {
                    Some(otyp) => (Some(otyp), self.mksobj(otyp)),
                    None => self.ini_inv_mkobj(trop.trclass, got_sp1, nc),
                };
                let Some(mut item) = item else { continue };
                let otyp = self.ini_inv_obj_substitution(otyp, &mut item);
                if self.ini_inv_adjust_obj(trop, otyp, &mut item) {
                    quan = 0;
                }
                let level1 = |d: &ItemDef| spell_level(d) == 1;
                let def = self.ruleset.item(&item.name);
                if item.class == ItemClass::Spellbook && def.is_some_and(level1) {
                    got_sp1 = true;
                }
                self.kit_addinv(item);
            }
        }
    }

    /// C `trquan`: an entry's quantity, one `rn2` between its bounds.
    // C: u_init.c trquan
    fn trquan(&mut self, trop: &KitItem) -> u32 {
        if trop.trquan_min == 0 {
            return 1;
        }
        let span = u32::from(trop.trquan_max.saturating_sub(trop.trquan_min)) + 1;
        u32::from(trop.trquan_min) + self.rn2(span)
    }

    /// C `mksobj(otyp, TRUE, FALSE)` through the engine's object generator.
    fn mksobj(&mut self, otyp: K) -> Option<ItemRecord> {
        let rules = Arc::clone(&self.ruleset);
        let loc = ItemLocation::CarriedBy(self.player_id);
        rules.create_random_item_supported_fields(otyp, loc, 1, |n| self.rn2(n))
    }

    /// A class-only entry's object, and the kinds it bars from later entries.
    // C: u_init.c ini_inv
    fn ini_inv_mkobj(
        &mut self,
        class: ItemClass,
        got_sp1: bool,
        nc: &mut NoCreate,
    ) -> (Option<K>, Option<ItemRecord>) {
        let (otyp, item) = self.ini_inv_mkobj_filter(class, got_sp1, nc);
        match otyp {
            Some(K::WAN_POLYMORPH | K::RIN_POLYMORPH | K::POT_POLYMORPH) => {
                nc[0] = Some(K::RIN_POLYMORPH_CONTROL);
            }
            Some(K::RIN_POLYMORPH_CONTROL) => {
                nc[0] = Some(K::RIN_POLYMORPH);
                nc[1] = Some(K::SPE_POLYMORPH);
                nc[2] = Some(K::POT_POLYMORPH);
            }
            _ => {}
        }
        // C: don't have 2 of the same ring or spellbook
        let class = item.as_ref().map(|i| i.class);
        if matches!(class, Some(ItemClass::Ring | ItemClass::Spellbook)) {
            nc[3] = otyp;
        }
        (otyp, item)
    }

    /// A random object of `class` through the engine's generator (C `mkobj`),
    /// remade while C refuses it; a pancake after 1000 refusals.
    // C: u_init.c ini_inv_mkobj_filter
    fn ini_inv_mkobj_filter(
        &mut self,
        class: ItemClass,
        got_sp1: bool,
        nc: &NoCreate,
    ) -> (Option<K>, Option<ItemRecord>) {
        let rules = Arc::clone(&self.ruleset);
        let loc = ItemLocation::CarriedBy(self.player_id);
        for _ in 0..=1000 {
            let Some(def) =
                rules.room_item_definition(Some(class), ObjectTable::Dungeon, |n| self.rn2(n))
            else {
                break;
            };
            let item =
                rules.create_random_item_supported_fields_by_name(&def.name, loc.clone(), 1, |n| {
                    self.rn2(n)
                });
            if !self.ini_inv_refuses(def, got_sp1, nc) {
                return (def.id, item);
            }
        }
        (Some(K::PANCAKE), self.mksobj(K::PANCAKE))
    }

    /// C `ini_inv_mkobj_filter`'s test: too powerful, useless, or a spell
    /// the hero should not start with.
    fn ini_inv_refuses(&self, def: &ItemDef, got_sp1: bool, nc: &NoCreate) -> bool {
        let Some(otyp) = def.id else {
            // A pack's own spellbook has no school: C's P_NONE is restricted.
            return def.class == ItemClass::Spellbook;
        };
        let role = self.role_id;
        let book = def.class == ItemClass::Spellbook;
        let max_level = if got_sp1 { 3 } else { 1 };
        nc.contains(&Some(otyp))
            || matches!(
                otyp,
                K::WAN_WISHING
                    | K::RIN_LEVITATION
                    | K::POT_HALLUCINATION
                    | K::POT_ACID
                    | K::SCR_AMNESIA
                    | K::SCR_FIRE
                    | K::SCR_BLANK_PAPER
                    | K::SPE_BLANK_PAPER
                    | K::RIN_AGGRAVATE_MONSTER
                    | K::RIN_HUNGER
                    | K::WAN_NOTHING
                    | K::SPE_NOVEL
            )
            || (otyp == K::RIN_POISON_RESISTANCE && self.hero_race == RaceId::Orc)
            || (otyp == K::SCR_ENCHANT_WEAPON && role == Some(RoleId::Monk))
            || (otyp == K::SPE_FORCE_BOLT && role == Some(RoleId::Wizard))
            || (book && (spell_level(def) > max_level || self.restricted_spell_discipline(otyp)))
    }

    /// Whether the role's skill table lacks the spellbook's school.
    // C: u_init.c restricted_spell_discipline
    fn restricted_spell_discipline(&self, otyp: K) -> bool {
        match (self.role_id, item_skill_id(otyp)) {
            (Some(role), Some((skill, _))) => role_skill_max(role, skill) == SkillLevel::Restricted,
            _ => true,
        }
    }

    /// The race's object in place of the kit's (C `inv_subs[]`).
    // C: u_init.c ini_inv_obj_substitution
    fn ini_inv_obj_substitution(&self, otyp: Option<K>, item: &mut ItemRecord) -> Option<K> {
        let Some(subs) = otyp.and_then(|o| race_kit_substitute(self.hero_race, o)) else {
            return otyp;
        };
        let Some(mut obj) =
            self.ruleset
                .create_item_record_by_id(subs, item.location.clone(), item.buc)
        else {
            return otyp;
        };
        // C changes only obj->otyp: the made object keeps its other fields.
        obj.enchantment = item.enchantment;
        obj.quantity = item.quantity;
        obj.poisoned = item.poisoned;
        obj.erosion = item.erosion;
        *item = obj;
        Some(subs)
    }

    /// Fixes a kit object's quantity, enchantment and blessing; `true` ends
    /// the entry (a weapon or tool is one stack of `trquan`).
    // C: u_init.c ini_inv_adjust_obj
    fn ini_inv_adjust_obj(
        &mut self,
        trop: &KitItem,
        otyp: Option<K>,
        item: &mut ItemRecord,
    ) -> bool {
        let mut stop = false;
        if item.is_container || otyp == Some(K::STATUE) {
            item.trapped = false;
            item.trap_known = false;
        }
        if item.buc == Buc::Cursed {
            item.buc = Buc::Uncursed;
        }
        if item.poisoned && self.hero_alignment() != Alignment::Chaotic {
            item.poisoned = false;
        }
        if matches!(item.class, ItemClass::Weapon | ItemClass::Tool) {
            item.quantity = self.trquan(trop);
            stop = true;
        } else if item.class == ItemClass::Gem && is_graystone(otyp) && otyp != Some(K::FLINT) {
            item.quantity = 1;
        }
        let def = self.ruleset.item(&item.name);
        let charged_ring = def.is_some_and(|d| {
            matches!(
                d.initialization,
                ItemInitProfile::Ring { charged: true, .. }
            )
        });
        if trop.trspe != KitItem::UNDEF_SPE {
            item.enchantment = trop.trspe;
            if trop.trotyp == Some(K::MAGIC_MARKER) && item.enchantment < 96 {
                item.enchantment += self.rn2(4) as i8;
            }
        } else if charged_ring && item.enchantment <= 0 {
            // C: don't start with +0 or negative rings
            item.enchantment = self.rne(3) as i8;
        }
        if trop.trbless != KitItem::UNDEF_BLESS {
            item.buc = if trop.trbless == 1 {
                Buc::Blessed
            } else {
                Buc::Uncursed
            };
        }
        let unit = self
            .ruleset
            .item(&item.name)
            .map_or(item.weight, |d| d.weight);
        item.weight = unit.saturating_mul(item.quantity);
        stop
    }

    /// C `addinv` for a kit object: it joins a carried stack it merges with
    /// (C `mergable`: same kind, BUC, enchantment and poison). C's `oc_merge`
    /// holds for every food, potion, scroll and gem a kit makes, and for no
    /// other class a kit repeats.
    fn kit_addinv(&mut self, item: ItemRecord) -> ItemId {
        let merges = matches!(
            item.class,
            ItemClass::Food | ItemClass::Potion | ItemClass::Scroll | ItemClass::Gem
        );
        let same = |s: &ItemRecord| {
            s.definition == item.definition
                && s.name == item.name
                && s.buc == item.buc
                && s.enchantment == item.enchantment
                && s.poisoned == item.poisoned
                && s.erosion == item.erosion
        };
        let carried = self.arena.items_carried_by(self.player_id);
        let stack = carried
            .into_iter()
            .find(|&id| merges && self.arena.items.get(id).is_some_and(same));
        match stack.and_then(|id| self.arena.items.get_mut(id).map(|s| (id, s))) {
            Some((id, s)) => {
                s.quantity += item.quantity;
                s.weight += item.weight;
                id
            }
            None => self.arena.spawn_item(item),
        }
    }

    /// Wears, wields, readies or learns from a starting item.
    // C: u_init.c ini_inv_use_obj
    fn ini_inv_use_obj(&mut self, id: ItemId) {
        let Some(item) = self.arena.items.get(id) else {
            return;
        };
        let class = item.class;
        let def = self.ruleset.item(&item.name);
        let otyp = def.and_then(|d| d.id);
        // not modelled: discover_object() of a known OBJ_DESCR item, and of POT_OIL for an OIL_LAMP (M4)
        if class == ItemClass::Armor {
            match def.and_then(|d| d.armor.as_ref()).map(|a| a.slot) {
                Some(ArmorSlot::Shield) => {
                    if self.worn_in(ArmorSlot::Shield).is_none() && !self.bimanual(self.uwep()) {
                        self.set_twoweap(false);
                        self.setworn(Some(id), WornMask::W_ARMS);
                    }
                }
                Some(s) if self.worn_in(s).is_none() => self.setworn(Some(id), armor_mask(s)),
                _ => {}
            }
        }
        let skill = otyp.and_then(item_skill_id);
        let weptool = class == ItemClass::Tool && skill.is_some();
        let other = matches!(otyp, Some(K::TIN_OPENER | K::FLINT | K::ROCK));
        if class == ItemClass::Weapon || weptool || other {
            if is_ammo(class, skill) || is_missile(class, skill) {
                if self.uquiver().is_none() {
                    self.set_uquiver(Some(id));
                }
            } else if self.uwep().is_none()
                && (self.worn_in(ArmorSlot::Shield).is_none() || !self.bimanual(Some(id)))
            {
                self.set_uwep(Some(id));
            } else if self.uswapwep().is_none() {
                self.set_uswapwep(Some(id));
            }
        }
        if class == ItemClass::Spellbook && otyp != Some(K::SPE_BLANK_PAPER) {
            self.initialspell(otyp);
        }
    }

    /// The hero knows a starting spellbook's spell, if the engine has it.
    // C: spell.c initialspell
    fn initialspell(&mut self, otyp: Option<K>) {
        let Some(spell) = otyp.and_then(book_spell) else {
            return;
        };
        if !self.known_spells.iter().any(|(s, _)| *s == spell) {
            self.known_spells.push((spell, KEEN));
        }
    }
}
