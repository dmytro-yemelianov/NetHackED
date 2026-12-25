//! The hero's starting inventory (C `u_init.c`): the role's kit and its
//! optional extras, the race's extras and the starting gold, then what the
//! hero wears, wields, readies and knows from it.
//!
//! Every object is C's `mksobj` or `mkobj` (`mkobj.rs`). Not here yet: what
//! the hero knows of types (`knows_object`, `knows_class`, `discover_object`)
//! is `knows.rs`, I2's.

mod knows;

use nethacked_arena::ItemId;
use nethacked_core::ac::ArmorSlot;
use nethacked_data::props::intrinsic::FROMOUTSIDE;
use nethacked_data::u_init as kits;
use nethacked_data::{
    item_skill_id, objclass_of, race_kit_substitute, role_kits, role_skill_max, ItemDef,
    ItemKindId as K, KitItem, Prop, RaceId, RoleId, SkillLevel, WornMask,
};
use nethacked_types::{Alignment, Buc, ItemClass};

use crate::actions::equipment::resolve_item_def;
use crate::attributes::Attr;
use crate::experience::record;
use crate::spell::spell_skilltype;
use crate::weapon::{is_ammo, is_missile};
use crate::world::SimulationWorld;
use crate::worn::armor_mask;

/// C `SPELL_LEV_PW(1)` (spell.h).
const SPELL_LEV_PW_1: u32 = 5;

/// C `gn.nocreate`..`gn.nocreate4`: kinds `ini_inv_mkobj_filter` refuses
/// until `u_init_role` ends.
type NoCreate = [Option<K>; 4];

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
        RoleId::Caveman | RoleId::Knight | RoleId::Ranger => vec![],
        RoleId::Priest => vec![(5, kits::MAGICMARKER), (10, kits::LAMP)],
        RoleId::Samurai => vec![(5, kits::BLINDFOLD)],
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
pub(crate) fn is_graystone(otyp: Option<K>) -> bool {
    matches!(
        otyp,
        Some(K::LUCKSTONE | K::LOADSTONE | K::FLINT | K::TOUCHSTONE)
    )
}

/// C `objects[].oc_level` of a spellbook: C's `SPELL` macro sets its cost to
/// `level * 100` (objects.h:1280).
pub(crate) fn spell_level(def: &ItemDef) -> u32 {
    def.cost / 100
}

impl SimulationWorld {
    /// The end of C `newgame` (allmain.c:827-850): the monsters the hero notices.
    // not modelled: `com_pager` of the legacy text, an option off in the
    // engine (M8); `welcome` (allmain.c:843), the greeting, which the agent
    // gives (nethacked-agent session.rs `welcome`)
    // not modelled: `obj_delivery` of the wizard's kit, which only the debug
    // mode reads (M8)
    // C: allmain.c newgame
    pub(crate) fn newgame_end(&mut self) {
        self.notice_all_mons(true, &mut Vec::new());
    }

    /// An empty pack, the kits of the role and the race and the gold, then the attributes.
    // not modelled: the wand of wishing of explore mode (M8)
    // C: u_init.c u_init_inventory_attrs
    pub fn u_init_inventory_attrs(&mut self) {
        // from the last, so that the arena gives the new pack the slots in order
        let pack = self.invent();
        for id in pack.into_iter().rev() {
            self.arena.destroy_item(id); // C: useupall
        }
        self.worn = Default::default();
        self.player_gold = 0;
        self.ending.umoney0 = 0;
        if let Some(role) = self.role_id {
            self.u_init_role(role);
            self.u_init_race(role);
        }
        if self.ending.umoney0 > 0 {
            self.ini_inv(kits::MONEY);
        }
        self.ending.umoney0 += self.hidden_gold(true) as u32; // in case sack has gold in it
        self.init_hero_attributes();
        // C `encumber_msg` waits for the move loop: what it last told stays
        let told = self.progress.last_reported_encumbrance;
        self.vary_init_attr();
        self.u_init_carry_attr_boost();
        self.progress.last_reported_encumbrance = told;
    }

    /// Makes sure that she can carry all she has, especially a Tourist.
    // C: u_init.c u_init_carry_attr_boost
    fn u_init_carry_attr_boost(&mut self) {
        let mut more = |a| self.inv_weight() > 0 && self.adjattrib_into(a, 1, 1, &mut Vec::new());
        while more(Attr::Str) || more(Attr::Con) {}
    }

    /// What she wears, wields and knows from the kit, her skills, the power for a first spell
    /// and her armor class.
    // not modelled: `pauper_reinit` (M8)
    // C: u_init.c u_init_skills_discoveries
    pub fn u_init_skills_discoveries(&mut self) {
        for id in self.invent() {
            self.ini_inv_use_obj(id);
        }
        self.skill_init();
        if self.num_spells() != 0 && self.player_max_pw < SPELL_LEV_PW_1 {
            (self.player_pw, self.player_max_pw) = (SPELL_LEV_PW_1, SPELL_LEV_PW_1);
            self.plight.uenpeak = SPELL_LEV_PW_1 as i32;
            let (level, pw) = (self.hero_level(), SPELL_LEV_PW_1 as i32);
            record(&mut self.progress.en_increments, level, pw);
        }
        self.recompute_hero_ac();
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
        self.knows_role(role);
    }

    /// The race's extras: an elven wizard's instrument, an orc's extra food.
    // C: u_init.c u_init_race
    fn u_init_race(&mut self, role: RoleId) {
        match self.hero_race {
            RaceId::Elf if matches!(role, RoleId::Priest | RoleId::Wizard) => {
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
        self.knows_race();
    }

    /// Gives the hero `kit` (C `struct trobj[]`): each entry made, adjusted
    /// and added to the pack as C's `ini_inv` does.
    // C: u_init.c ini_inv
    pub fn ini_inv(&mut self, kit: &[KitItem]) {
        self.ini_inv_with(kit, &mut NoCreate::default());
    }

    /// Not modelled: the pauper's and the nudist's conducts (M8).
    // C: u_init.c ini_inv
    fn ini_inv_with(&mut self, kit: &[KitItem], nc: &mut NoCreate) {
        let mut got_sp1 = false;
        for trop in kit {
            let mut quan = self.trquan(trop);
            while quan > 0 {
                quan -= 1;
                let id = match trop.trotyp {
                    // a ruleset without the type gives nothing for it
                    Some(otyp) if self.ruleset.item_by_id(otyp).is_none() => continue,
                    Some(otyp) => self.mksobj(otyp, true, false),
                    None => self.ini_inv_mkobj(trop.trclass, got_sp1, nc),
                };
                if trop.trclass == ItemClass::Coin {
                    // C ini_inv_adjust_obj: no "blessed" or "identified" money
                    self.arena.items[id].quantity = self.ending.umoney0;
                    self.kit_addinv(id);
                    continue;
                }
                self.ini_inv_obj_substitution(id);
                if self.ini_inv_adjust_obj(trop, id) {
                    quan = 0;
                }
                let id = self.kit_addinv(id);
                // C: first spellbook should be level 1 - did we get it?
                let item = &self.arena.items[id];
                let level = resolve_item_def(item, &self.ruleset).map(spell_level);
                got_sp1 |= item.class == ItemClass::Spellbook && level == Some(1);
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

    /// A class-only entry's object, and the kinds it bars from later entries.
    // C: u_init.c ini_inv
    fn ini_inv_mkobj(&mut self, class: ItemClass, got_sp1: bool, nc: &mut NoCreate) -> ItemId {
        let id = self.ini_inv_mkobj_filter(class, got_sp1, nc);
        let otyp = self.otyp(id);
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
        let class = self.arena.items[id].class;
        if matches!(class, ItemClass::Ring | ItemClass::Spellbook) {
            nc[3] = otyp;
        }
        id
    }

    /// A random object of `class`, remade while C refuses it; a pancake after
    /// 1000 refusals, or if a pack turned the class off.
    // C: u_init.c ini_inv_mkobj_filter
    fn ini_inv_mkobj_filter(&mut self, class: ItemClass, got_sp1: bool, nc: &NoCreate) -> ItemId {
        let place = self.birthplace();
        for _ in 0..=1000 {
            let Some(id) = self.mkobj_in(Some(class), false, place) else {
                break;
            };
            if !self.ini_inv_refuses(id, got_sp1, nc) {
                return id;
            }
            self.dealloc_obj(id);
        }
        self.mksobj(K::PANCAKE, true, false)
    }

    /// C `ini_inv_mkobj_filter`'s test: too powerful, useless, or a spell
    /// the hero should not start with.
    // C: u_init.c ini_inv_mkobj_filter
    fn ini_inv_refuses(&self, id: ItemId, got_sp1: bool, nc: &NoCreate) -> bool {
        let item = &self.arena.items[id];
        let book = item.class == ItemClass::Spellbook;
        let Some((otyp, def)) =
            resolve_item_def(item, &self.ruleset).and_then(|d| d.id.map(|o| (o, d)))
        else {
            // A pack's own spellbook has no school: C's P_NONE is restricted.
            return book;
        };
        let role = self.role_id;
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
        match (self.role_id, spell_skilltype(otyp)) {
            (Some(role), Some(skill)) => role_skill_max(role, skill) == SkillLevel::Restricted,
            _ => true,
        }
    }

    /// The race's object in place of the kit's (C `inv_subs[]`): only the
    /// type changes.
    // C: u_init.c ini_inv_obj_substitution
    fn ini_inv_obj_substitution(&mut self, id: ItemId) {
        let otyp = self.otyp(id);
        if let Some(subs) = otyp.and_then(|o| race_kit_substitute(self.hero_race, o)) {
            self.set_otyp(id, subs);
        }
    }

    /// What the hero knows of a kit object, its quantity, enchantment and
    /// blessing; `true` ends the entry (a weapon or tool is one stack of
    /// `trquan`).
    // C: u_init.c ini_inv_adjust_obj
    fn ini_inv_adjust_obj(&mut self, trop: &KitItem, id: ItemId) -> bool {
        let otyp = self.otyp(id);
        let chaotic = self.hero_alignment() == Alignment::Chaotic;
        let item = &mut self.arena.items[id];
        // C sets `known` where the type uses it; mksobj set it elsewhere.
        item.obj.known = true;
        (item.obj.dknown, item.obj.bknown, item.obj.rknown) = (true, true, true);
        if item.is_container || otyp == Some(K::STATUE) {
            (item.obj.cknown, item.obj.lknown) = (true, true);
            (item.trapped, item.trap_known) = (false, false);
        }
        if item.buc == Buc::Cursed {
            item.buc = Buc::Uncursed;
        }
        item.poisoned &= chaotic;
        let stop = matches!(item.class, ItemClass::Weapon | ItemClass::Tool);
        if stop {
            self.arena.items[id].quantity = self.trquan(trop);
        } else if is_graystone(otyp) && otyp != Some(K::FLINT) {
            item.quantity = 1;
        }
        self.ini_inv_adjust_spe(trop, id);
        if trop.trbless != KitItem::UNDEF_BLESS {
            let blessed = trop.trbless == 1;
            self.arena.items[id].buc = if blessed { Buc::Blessed } else { Buc::Uncursed };
        }
        self.set_own_weight(id);
        stop
    }

    /// The entry's enchantment, or a positive one for a random charged ring.
    // C: u_init.c ini_inv_adjust_obj
    fn ini_inv_adjust_spe(&mut self, trop: &KitItem, id: ItemId) {
        let item = &self.arena.items[id];
        let charged = self.otyp(id).is_some_and(|o| objclass_of(o).charged);
        let charged_ring = item.class == ItemClass::Ring && charged;
        let mut spe = item.enchantment;
        if trop.trspe != KitItem::UNDEF_SPE {
            spe = trop.trspe;
            if trop.trotyp == Some(K::MAGIC_MARKER) && spe < 96 {
                spe += self.rn2(4) as i8;
            }
        } else if charged_ring && spe <= 0 {
            // C: don't start with +0 or negative rings
            spe = self.rne(3) as i8;
        }
        self.arena.items[id].enchantment = spe;
    }

    /// C `addinv` for a kit object: it joins a carried stack it merges with,
    /// or is carried itself; returns what holds it.
    // C: invent.c addinv_core0
    fn kit_addinv(&mut self, id: ItemId) -> ItemId {
        // new objects differ in nothing the hero could learn: no line
        self.addinv(id, &mut Vec::new())
    }

    /// Wears, wields, readies or learns from a starting item.
    // C: u_init.c ini_inv_use_obj
    fn ini_inv_use_obj(&mut self, id: ItemId) {
        self.discover_kit_object(id); // C: discover_object() of a known OBJ_DESCR item, and POT_OIL for an OIL_LAMP
        let Some(item) = self.arena.items.get(id) else {
            return;
        };
        let class = item.class;
        let def = self.ruleset.item(&item.name);
        let otyp = def.and_then(|d| d.id);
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
            if let Some(otyp) = otyp {
                self.initialspell(otyp);
            }
        }
    }
}
