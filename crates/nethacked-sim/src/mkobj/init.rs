//! The random state of a new object (C `mksobj_init`): one handler for each
//! class, in C's draw order.

use nethacked_types::ONAME_RANDOM;
use std::sync::Arc;

use nethacked_arena::ItemId;
use nethacked_data::{ItemKindId as K, RoleId};
use nethacked_types::generated::grammar::CANDY_WRAPPERS;
use nethacked_types::{Buc, ItemClass};

use super::kinds::{is_multigen, is_pudding};
use super::species::TinForce;
use super::Birthplace;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `mksobj_init(&obj, artif)`: the random state by class, then
    /// erosions.
    // C: mkobj.c mksobj_init
    pub(super) fn mksobj_init(&mut self, id: ItemId, artif: bool, place: Birthplace) {
        let otyp = self.otyp(id);
        match self.arena.items[id].class {
            ItemClass::Weapon => self.init_weapon(id, otyp, artif),
            ItemClass::Food => self.init_food(id, otyp, place),
            ItemClass::Gem => self.init_gem(id, otyp),
            ItemClass::Tool => self.init_tool(id, otyp, place),
            ItemClass::Amulet => self.init_amulet(id, otyp),
            // the tail adds a potion's own fields
            ItemClass::Potion => self.blessorcurse(id, 4),
            ItemClass::Scroll if otyp == Some(K::SCR_MAIL) => {}
            ItemClass::Scroll => self.blessorcurse(id, 4),
            ItemClass::Spellbook => self.blessorcurse(id, 17),
            ItemClass::Armor => self.init_armor(id, otyp, artif),
            ItemClass::Wand => self.init_wand(id, otyp),
            ItemClass::Ring => self.init_ring(id, otyp),
            ItemClass::Rock => self.init_rock(id, otyp, place),
            ItemClass::Venom
            | ItemClass::Chain
            | ItemClass::Ball
            | ItemClass::Coin
            | ItemClass::Illegal => {}
        }
        self.mkobj_erosions(id, place);
        if self.permapoisoned(id) {
            self.arena.items[id].poisoned = true;
        }
    }

    /// The object's enchantment or charges (C `spe`).
    pub(crate) fn set_spe(&mut self, id: ItemId, spe: i32) {
        self.arena.items[id].enchantment = spe as i8;
    }

    /// `blessed = rn2(2)`, without `bless()`.
    fn blessed_coin_flip(&mut self, id: ItemId) {
        if self.rn2(2) != 0 {
            self.arena.items[id].buc = Buc::Blessed;
        }
    }

    // C: mkobj.c mksobj_init
    fn init_weapon(&mut self, id: ItemId, otyp: Option<K>, artif: bool) {
        let multigen = is_multigen(ItemClass::Weapon, otyp);
        if multigen {
            self.arena.items[id].quantity = self.rn1(6, 6) as u32;
        }
        if self.rn2(11) == 0 {
            let spe = self.rne(3) as i32;
            self.set_spe(id, spe);
            self.blessed_coin_flip(id);
        } else if self.rn2(10) == 0 {
            self.curse(id);
            let spe = -(self.rne(3) as i32);
            self.set_spe(id, spe);
        } else {
            self.blessorcurse(id, 10);
        }
        // is_poisonable: the types that come in stacks
        if multigen && self.rn2(100) == 0 {
            self.arena.items[id].poisoned = true;
        }
        self.maybe_artifact(id, artif, 20);
    }

    /// `artif && !rn2(base + 10 * nartifact_exist())`: the object becomes an
    /// artifact of its type, if one is left.
    // C: mkobj.c mksobj_init
    fn maybe_artifact(&mut self, id: ItemId, artif: bool, base: u32) {
        if !artif {
            return;
        }
        // C: artifact.c nartifact_exist
        self.register_existing_artifacts();
        let exist = self.arena.artiexist.len() as u32;
        if self.rn2(base + 10 * exist) == 0 {
            self.mk_artifact(id, true);
        }
    }

    /// C `mk_artifact(otmp, A_NONE, 99, adjust_spe)`.
    // C: artifact.c mk_artifact
    pub(crate) fn mk_artifact(&mut self, id: ItemId, adjust_spe: bool) {
        let Some(base) = self.otyp(id) else {
            return;
        };
        let rules = Arc::clone(&self.ruleset);
        let role = self.role_name();
        let mut history = std::mem::take(&mut self.arena.artiexist);
        let mut item = self.arena.items[id].clone();
        rules.make_existing_artifact(&mut item, base, role, &mut history, |n| self.rn2(n));
        if !adjust_spe {
            item.enchantment = self.arena.items[id].enchantment;
        }
        self.arena.items[id] = item;
        self.arena.artiexist = history;
        self.artifact_origin(id, ONAME_RANDOM, &mut Vec::new());
    }

    // C: mkobj.c mksobj_init
    fn init_food(&mut self, id: ItemId, otyp: Option<K>, place: Birthplace) {
        match otyp {
            Some(K::CORPSE) => self.init_corpse(id, place),
            Some(K::EGG) => self.init_egg(id, place),
            Some(K::TIN) => self.init_tin(id, place),
            // C's current_fruit: the first fruit is the only one until the
            // hero can name them. Not modelled: named fruits (M8).
            Some(K::SLIME_MOLD) => self.set_spe(id, 1),
            Some(K::KELP_FROND) => self.arena.items[id].quantity = self.rnd(2),
            Some(K::CANDY_BAR) => self.assign_candy_wrapper(id),
            _ => {}
        }
        if is_pudding(otyp) {
            self.init_glob(id, otyp);
        } else if !matches!(otyp, Some(K::CORPSE | K::MEAT_RING | K::KELP_FROND))
            && self.rn2(6) == 0
        {
            self.arena.items[id].quantity = 2;
        }
    }

    /// A glob: one unit, known, of its pudding, which begins to shrink.
    // C: part of mkobj.c mksobj_init
    fn init_glob(&mut self, id: ItemId, otyp: Option<K>) {
        let pudding = otyp.and_then(|o| self.pudding_of(o));
        self.put_corpsenm(id, pudding);
        let item = &mut self.arena.items[id];
        item.quantity = 1;
        (item.obj.known, item.obj.dknown) = (true, true);
        self.start_glob_timeout(id, 0);
    }

    /// C `assign_candy_wrapper(obj)`: one of the wrappers, never the first,
    /// which is no wrapper.
    // C: read.c assign_candy_wrapper
    pub fn assign_candy_wrapper(&mut self, id: ItemId) {
        if self.otyp(id) == Some(K::CANDY_BAR) {
            let wrapper = 1 + self.rn2(CANDY_WRAPPERS.len() as u32 - 1);
            self.set_spe(id, wrapper as i32);
        }
    }

    /// Any species that leaves a corpse, or a human's after 50 tries.
    // C: mkobj.c mksobj_init
    fn init_corpse(&mut self, id: ItemId, place: Birthplace) {
        for _ in 0..50 {
            let m = self.rndmonnum(place);
            let m = self.undead_to_corpse(m);
            self.put_corpsenm(id, Some(m));
            if !self.mv_no_corpse(m) {
                return;
            }
        }
        if let Some(human) = self.human_species() {
            self.put_corpsenm(id, Some(human));
        }
    }

    /// 1 egg in 3 has a species, if one that can be hatched turns up.
    // C: mkobj.c mksobj_init
    fn init_egg(&mut self, id: ItemId, place: Birthplace) {
        if self.rn2(3) != 0 {
            return;
        }
        for _ in 0..200 {
            let m = self.rndmonnum(place);
            if let Some(m) = self.can_be_hatched(m) {
                if !self.dead_species(m, true) {
                    self.put_corpsenm(id, Some(m));
                    return;
                }
            }
        }
    }

    /// A tin of spinach, or of a species that is food.
    // C: mkobj.c mksobj_init
    fn init_tin(&mut self, id: ItemId, place: Birthplace) {
        if self.rn2(6) == 0 {
            self.set_tin_variety(id, TinForce::Spinach);
        } else {
            for _ in 0..200 {
                let m = self.rndmonnum(place);
                let m = self.undead_to_corpse(m);
                if self.ruleset.monsters[m].corpse_nutrition != 0 && !self.mv_no_corpse(m) {
                    self.put_corpsenm(id, Some(m));
                    self.set_tin_variety(id, TinForce::Random);
                    break;
                }
            }
        }
        self.blessorcurse(id, 10);
    }

    // C: mkobj.c mksobj_init
    fn init_gem(&mut self, id: ItemId, otyp: Option<K>) {
        if otyp == Some(K::LOADSTONE) {
            self.curse(id);
        } else if otyp == Some(K::ROCK) {
            self.arena.items[id].quantity = self.rn1(6, 6) as u32;
        } else if otyp != Some(K::LUCKSTONE) && self.rn2(6) == 0 {
            self.arena.items[id].quantity = 2;
        }
    }

    /// A tool's fuel, charges, lock or contents; the types left out have
    /// none. `lamplit` is false for every new light.
    // C: mkobj.c mksobj_init
    fn init_tool(&mut self, id: ItemId, otyp: Option<K>, place: Birthplace) {
        let Some(otyp) = otyp else {
            return;
        };
        match otyp {
            K::TALLOW_CANDLE | K::WAX_CANDLE | K::BRASS_LANTERN | K::OIL_LAMP | K::MAGIC_LAMP => {
                self.init_light(id, otyp);
            }
            K::CHEST | K::LARGE_BOX => {
                let item = &mut self.arena.items[id];
                (item.locked, item.trapped, item.trap_known) = (false, false, false);
                self.arena.items[id].locked = self.rn2(5) != 0;
                let trapped = self.rn2(10) == 0;
                self.arena.items[id].trapped = trapped;
                self.arena.items[id].trap_known = trapped && self.rn2(100) == 0;
                self.mkbox_cnts(id, place);
            }
            K::ICE_BOX | K::SACK | K::OILSKIN_SACK | K::BAG_OF_HOLDING => {
                self.mkbox_cnts(id, place);
            }
            K::FIGURINE => self.init_figurine(id, place),
            K::BELL_OF_OPENING => self.set_spe(id, 3),
            _ => self.init_charges(id, otyp),
        }
    }

    /// Candles come in stacks; a lantern or lamp holds 1000 to 1499 turns.
    // C: mkobj.c mksobj_init
    fn init_light(&mut self, id: ItemId, otyp: K) {
        self.set_spe(id, 1);
        match otyp {
            K::TALLOW_CANDLE | K::WAX_CANDLE => {
                let cost = self.ruleset.item_by_id(otyp).map_or(0, |d| d.cost);
                self.arena.items[id].obj.age = 20 * i64::from(cost);
                let more = if self.rn2(2) != 0 { self.rn2(7) } else { 0 };
                self.arena.items[id].quantity = 1 + more;
                self.blessorcurse(id, 5);
            }
            K::MAGIC_LAMP => self.blessorcurse(id, 2),
            _ => {
                self.arena.items[id].obj.age = i64::from(self.rn1(500, 1000));
                self.blessorcurse(id, 5);
            }
        }
    }

    // C: mkobj.c mksobj_init
    fn init_charges(&mut self, id: ItemId, otyp: K) {
        let (spe, chance) = match otyp {
            K::EXPENSIVE_CAMERA | K::TINNING_KIT | K::MAGIC_MARKER => (self.rn1(70, 30), 0),
            K::CAN_OF_GREASE => (self.rn1(21, 5), 10),
            K::CRYSTAL_BALL => (self.rn1(5, 3), 2),
            K::HORN_OF_PLENTY | K::BAG_OF_TRICKS => (self.rn1(18, 3), 0),
            K::MAGIC_FLUTE
            | K::MAGIC_HARP
            | K::FROST_HORN
            | K::FIRE_HORN
            | K::DRUM_OF_EARTHQUAKE => (self.rn1(5, 4), 0),
            _ => return,
        };
        self.set_spe(id, spe);
        if chance > 0 {
            self.blessorcurse(id, chance);
        }
    }

    /// A figurine of a slightly harder monster, rarely a human.
    // C: mkobj.c mksobj_init
    fn init_figurine(&mut self, id: ItemId, place: Birthplace) {
        let mut tryct = 0;
        loop {
            let m = self.rndmonnum_adj(place, 5, 10);
            self.put_corpsenm(id, Some(m));
            let again = self.ruleset.monsters[m].is_human && tryct < 30;
            tryct += 1;
            if !again {
                break;
            }
        }
        self.blessorcurse(id, 4);
    }

    /// An amulet: the Amulet of Yendor marks `made_amulet`, which the
    /// covetous then go for (wizard.c strategy).
    // C: mkobj.c mksobj_init
    fn init_amulet(&mut self, id: ItemId, otyp: Option<K>) {
        if otyp == Some(K::AMULET_OF_YENDOR) {
            self.attack.made_amulet = true;
        }
        let bad = matches!(
            otyp,
            Some(K::AMULET_OF_STRANGULATION | K::AMULET_OF_CHANGE | K::AMULET_OF_RESTFUL_SLEEP)
        );
        if self.rn2(10) != 0 && bad {
            self.curse(id);
        } else {
            self.blessorcurse(id, 10);
        }
    }

    // C: mkobj.c mksobj_init
    fn init_armor(&mut self, id: ItemId, otyp: Option<K>, artif: bool) {
        let bad = matches!(
            otyp,
            Some(
                K::FUMBLE_BOOTS
                    | K::LEVITATION_BOOTS
                    | K::HELM_OF_OPPOSITE_ALIGNMENT
                    | K::GAUNTLETS_OF_FUMBLING
            )
        );
        if self.rn2(10) != 0 && (bad || self.rn2(11) == 0) {
            self.curse(id);
            let spe = -(self.rne(3) as i32);
            self.set_spe(id, spe);
        } else if self.rn2(10) == 0 {
            self.blessed_coin_flip(id);
            let spe = self.rne(3) as i32;
            self.set_spe(id, spe);
        } else {
            self.blessorcurse(id, 10);
        }
        self.maybe_artifact(id, artif, 40);
        // simulate lacquered armor for samurai
        let early = self.scheduler.turn <= 1 || self.In_quest(self.u_uz());
        if otyp == Some(K::SPLINT_MAIL) && self.role_is(RoleId::Samurai) && early {
            let mail = &mut self.arena.items[id];
            (mail.proofed, mail.obj.rknown) = (true, true);
        }
    }

    // C: mkobj.c mksobj_init
    fn init_wand(&mut self, id: ItemId, otyp: Option<K>) {
        let def = self.ruleset.item(&self.arena.items[id].name);
        let nodir = def.is_some_and(|d| self.wand_is_nodir(d));
        let spe = match otyp {
            Some(K::WAN_WISHING) => 1,
            Some(K::WAN_STASIS) => self.rn1(4, 3),
            _ if nodir => self.rn1(5, 11),
            _ => self.rn1(5, 4),
        };
        self.set_spe(id, spe);
        self.blessorcurse(id, 17);
        self.arena.items[id].recharged = 0;
    }

    // C: mkobj.c mksobj_init
    fn init_ring(&mut self, id: ItemId, otyp: Option<K>) {
        if !self.oc_charged(otyp) {
            let bad = matches!(
                otyp,
                Some(
                    K::RIN_TELEPORTATION
                        | K::RIN_POLYMORPH
                        | K::RIN_AGGRAVATE_MONSTER
                        | K::RIN_HUNGER
                )
            );
            if self.rn2(10) != 0 && (bad || self.rn2(9) == 0) {
                self.curse(id);
            }
            return;
        }
        self.blessorcurse(id, 3);
        let mut spe = 0;
        if self.rn2(10) != 0 {
            let sign = if self.rn2(10) != 0 {
                self.bcsign(id)
            } else {
                0
            };
            let sign = match sign {
                0 if self.rn2(2) != 0 => 1,
                0 => -1,
                sign => sign,
            };
            spe = sign * self.rne(3) as i32;
        }
        // make useless +0 rings much less common
        if spe == 0 {
            spe = self.rn2(4) as i32 - self.rn2(3) as i32;
        }
        self.set_spe(id, spe);
        // negative rings are usually cursed
        if spe < 0 && self.rn2(5) != 0 {
            self.curse(id);
        }
    }

    /// A statue of any species; a spellbook may be in one that is not tiny.
    // C: mkobj.c mksobj_init
    fn init_rock(&mut self, id: ItemId, otyp: Option<K>, place: Birthplace) {
        if otyp != Some(K::STATUE) {
            return;
        }
        let m = self.rndmonnum(place);
        self.put_corpsenm(id, Some(m));
        let difficulty = self.level_difficulty(place.branch, place.depth) as u32;
        if !self.verysmall(m) && self.rn2(difficulty / 2 + 10) > 10 {
            let book = self.mkobj_no_novel(false, place);
            self.add_to_container(id, book);
        }
    }
}
