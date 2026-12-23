//! What a monster is armed with (C makemon.c `m_initweap`): one function for
//! each class of the switch, in C's order of draws.

use nethacked_arena::ActorId;
use nethacked_data::mondata;
use nethacked_data::{ItemKindId as K, MonsterSound, MonsterSpeciesId as M};
use nethacked_types::Skill;

use super::outfit::Outfit;
use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `m_initweap(mon)`: the weapons of a new monster, by class and
    /// species, and now and then something to attack with.
    // C: makemon.c m_initweap
    pub fn m_initweap(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        if self.is_rogue_level() {
            return; // nobody has anything there
        }
        self.outfit(mon, events, |kit| {
            match kit.def.glyph {
                'H' => kit.giant_weapons(),
                '@' if mondata::is_mercenary(kit.def) => kit.mercenary_weapons(),
                '@' => kit.human_weapons(),
                'A' => kit.angel_weapons(),
                'h' => kit.humanoid_weapons(),
                'K' => kit.kop_weapons(),
                'o' => kit.orc_weapons(),
                'O' => kit.ogre_weapons(),
                'T' => kit.troll_weapons(),
                'k' => {
                    if kit.rn2(4) == 0 {
                        kit.throws(K::DART, 12);
                    }
                }
                'C' => kit.centaur_weapons(),
                'W' => {
                    kit.get(K::KNIFE);
                    kit.get(K::LONG_SWORD);
                }
                'Z' => {
                    kit.get_sometimes(4, K::LEATHER_ARMOR);
                    if kit.rn2(4) == 0 {
                        kit.get_one(3, K::KNIFE, K::SHORT_SWORD);
                    }
                }
                ':' => kit.lizard_weapons(),
                '&' => kit.demon_weapons(),
                _ => kit.any_weapons(),
            }
            kit.something_to_attack_with();
        });
    }
}

impl Outfit<'_> {
    // C: makemon.c m_initweap, S_GIANT
    fn giant_weapons(&mut self) {
        let ettin = self.is(M::ETTIN);
        if self.rn2(2) != 0 {
            self.get(if ettin { K::CLUB } else { K::BOULDER });
        }
        if !ettin && self.rn2(5) == 0 {
            self.get_one(2, K::TWO_HANDED_SWORD, K::BATTLE_AXE);
        }
    }

    // C: makemon.c m_initweap, S_HUMAN
    fn mercenary_weapons(&mut self) {
        let mut w2 = None;
        let w1 = match self.def.id {
            Some(M::WATCHMAN | M::SOLDIER) => {
                if self.rn2(3) == 0 {
                    let pole = self.polearm();
                    w2 = Some(self.one_of(2, K::DAGGER, K::KNIFE));
                    Some(pole)
                } else {
                    Some(self.one_of(2, K::SPEAR, K::SHORT_SWORD))
                }
            }
            Some(M::SERGEANT) => Some(self.one_of(2, K::FLAIL, K::MACE)),
            Some(M::LIEUTENANT) => Some(self.one_of(2, K::BROADSWORD, K::LONG_SWORD)),
            Some(M::CAPTAIN | M::WATCH_CAPTAIN) => {
                Some(self.one_of(2, K::LONG_SWORD, K::SILVER_SABER))
            }
            _ => {
                let dagger = (self.rn2(4) == 0).then_some(K::DAGGER);
                w2 = (self.rn2(7) == 0).then_some(K::SPEAR);
                dagger
            }
        };
        if let Some(w1) = w1 {
            self.get(w1);
        }
        if w2.is_none() && w1 != Some(K::DAGGER) && self.rn2(4) == 0 {
            w2 = Some(K::KNIFE);
        }
        if let Some(w2) = w2 {
            self.get(w2);
        }
    }

    /// A polearm. C asks the skill because a lance and a dwarvish mattock, no
    /// choices for a soldier, once lay among them.
    // C: makemon.c m_initweap, PM_SOLDIER
    fn polearm(&mut self) -> K {
        let (first, last) = (K::PARTISAN.obj_index().0, K::BEC_DE_CORBIN.obj_index().0);
        loop {
            let i = self.w.rn1(u32::from(last - first) + 1, i32::from(first));
            let kind = nethacked_data::ObjIdx(i as u16).kind();
            let pole = kind.filter(|k| {
                nethacked_data::items::item_skill_id(*k) == Some((Skill::Polearms, false))
            });
            if let Some(kind) = pole {
                return kind;
            }
        }
    }

    // C: makemon.c m_initweap, S_HUMAN
    fn human_weapons(&mut self) {
        if mondata::is_elf(self.def) {
            self.elf_weapons();
        } else if self.is_priest() {
            let mace = self.w.mksobj(K::MACE, false, false);
            let spe = self.w.rnd(3) as i8;
            self.w.arena.items[mace].enchantment = spe;
            if self.rn2(2) == 0 {
                self.w.curse(mace);
            }
            self.take(mace);
        } else if self.is(M::NINJA) {
            self.get_one(4, K::SHURIKEN, K::DART);
            self.get_one(4, K::SHORT_SWORD, K::AXE);
        } else if self.def.msound == MonsterSound::Guardian {
            self.guardian_weapons();
        }
    }

    // C: makemon.c m_initweap, is_elf
    fn elf_weapons(&mut self) {
        if self.rn2(2) != 0 {
            self.get_one(2, K::ELVEN_MITHRIL_COAT, K::ELVEN_CLOAK);
        }
        if self.rn2(2) != 0 {
            self.get(K::ELVEN_LEATHER_HELM);
        } else {
            self.get_sometimes(4, K::ELVEN_BOOTS);
        }
        self.get_mostly(2, K::ELVEN_DAGGER);
        match self.rn2(3) {
            0 => {
                self.get_sometimes(4, K::ELVEN_SHIELD);
                self.get_mostly(3, K::ELVEN_SHORT_SWORD);
                self.get(K::ELVEN_BOW);
                self.throws(K::ELVEN_ARROW, 12);
            }
            1 => {
                self.get(K::ELVEN_BROADSWORD);
                self.get_mostly(2, K::ELVEN_SHIELD);
            }
            _ => {
                if self.rn2(2) != 0 {
                    self.get(K::ELVEN_SPEAR);
                    self.get(K::ELVEN_SHIELD);
                }
            }
        }
        if self.is(M::ELVEN_MONARCH) {
            if self.rn2(3) != 0 || self.made_with_the_plane_of_earth() {
                self.get(K::PICK_AXE);
            }
            self.get_sometimes(50, K::CRYSTAL_BALL);
        }
    }

    /// The quest guardians.
    // C: makemon.c m_initweap, MS_GUARDIAN
    fn guardian_weapons(&mut self) {
        match self.def.id {
            Some(M::STUDENT | M::ATTENDANT | M::ABBOT | M::ACOLYTE | M::GUIDE | M::APPRENTICE) => {
                for (some, n, a, b) in [
                    (2, 3, K::DAGGER, K::KNIFE),
                    (5, 3, K::LEATHER_JACKET, K::LEATHER_CLOAK),
                    (3, 3, K::LOW_BOOTS, K::HIGH_BOOTS),
                ] {
                    if self.rn2(some) != 0 {
                        self.get_one(n, a, b);
                    }
                }
                self.get_mostly(3, K::POT_HEALING);
            }
            Some(M::CHIEFTAIN | M::PAGE | M::ROSHI | M::WARRIOR) => {
                self.get_one(3, K::LONG_SWORD, K::SHORT_SWORD);
                self.get_one(3, K::CHAIN_MAIL, K::LEATHER_ARMOR);
                if self.rn2(2) != 0 {
                    self.get_one(2, K::LOW_BOOTS, K::HIGH_BOOTS);
                }
                self.get_sometimes(3, K::LEATHER_CLOAK);
                if self.rn2(3) == 0 {
                    self.get(K::BOW);
                    self.throws(K::ARROW, 12);
                }
            }
            Some(M::HUNTER) => {
                self.get_one(3, K::SHORT_SWORD, K::DAGGER);
                if self.rn2(2) != 0 {
                    self.get_one(2, K::LEATHER_JACKET, K::LEATHER_ARMOR);
                }
                self.get(K::BOW);
                self.throws(K::ARROW, 12);
            }
            Some(M::THUG) => {
                self.get(K::CLUB);
                self.get_one(3, K::DAGGER, K::KNIFE);
                self.get_mostly(2, K::LEATHER_GLOVES);
                self.get_one(2, K::LEATHER_JACKET, K::LEATHER_ARMOR);
            }
            Some(M::NEANDERTHAL) => {
                self.get(K::CLUB);
                self.get(K::LEATHER_ARMOR);
            }
            _ => {}
        }
    }

    /// The blessed weapon and the shield of a minion, which `mongets` does not
    /// change.
    // C: makemon.c m_initweap, S_ANGEL
    fn angel_weapons(&mut self) {
        if !mondata::humanoid(self.def) {
            return;
        }
        let lord = mondata::is_lord(self.def);
        let typ = self.one_of(3, K::LONG_SWORD, K::SILVER_MACE);
        let weapon = self.w.mksobj(typ, false, false);
        // maybe promote weapon to an artifact
        let m = &self.w.arena.actors[self.mon].mon;
        let own = m.emin.as_ref().filter(|_| m.isminion).map(|e| e.min_align);
        let lawful = own.unwrap_or(self.def.maligntyp) > 0; // sgn() == A_LAWFUL
        if (self.rn2(20) == 0 || lord) && lawful {
            let sword = typ == K::LONG_SWORD;
            self.promote(
                weapon,
                if sword {
                    K::ART_SUNSWORD
                } else {
                    K::ART_DEMONBANE
                },
            );
        }
        // a mace is weaker against large opponents: +3 to +6
        let spe = self.rn2(4) as i8 + if typ == K::SILVER_MACE { 3 } else { 0 };
        self.w.bless(weapon);
        let item = &mut self.w.arena.items[weapon];
        (item.proofed, item.enchantment) = (true, spe);
        self.take(weapon);

        let typ = if self.rn2(4) == 0 || lord {
            K::SHIELD_OF_REFLECTION
        } else {
            K::LARGE_SHIELD
        };
        let shield = self.w.mksobj(typ, false, false);
        let item = &mut self.w.arena.items[shield];
        (item.proofed, item.enchantment) = (true, 0);
        self.take(shield);
    }

    // C: makemon.c m_initweap, S_HUMANOID
    fn humanoid_weapons(&mut self) {
        if self.is(M::HOBBIT) {
            match self.rn2(3) {
                0 => self.get(K::DAGGER),
                1 => self.get(K::ELVEN_DAGGER),
                _ => {
                    self.get(K::SLING);
                    let stone = self.one_of(4, K::ROCK, K::FLINT);
                    self.throws(stone, 6);
                }
            }
            self.get_sometimes(10, K::ELVEN_MITHRIL_COAT);
            self.get_sometimes(10, K::DWARVISH_CLOAK);
        } else if mondata::is_dwarf(self.def) {
            self.get_mostly(7, K::DWARVISH_CLOAK);
            self.get_mostly(7, K::IRON_SHOES);
            if self.rn2(4) != 0 {
                self.get_one(3, K::DAGGER, K::PICK_AXE);
                return;
            }
            self.get(K::DWARVISH_SHORT_SWORD);
            // note: you can't use a mattock with a shield
            if self.rn2(2) != 0 {
                self.get(K::DWARVISH_MATTOCK);
            } else {
                self.get_one(2, K::AXE, K::DWARVISH_SPEAR);
                self.get(K::DWARVISH_ROUNDSHIELD);
            }
            self.get(K::DWARVISH_IRON_HELM);
            self.get_sometimes(3, K::DWARVISH_MITHRIL_COAT);
        }
    }

    /// Cream pies to throw.
    // C: makemon.c m_initweap, S_KOP
    fn kop_weapons(&mut self) {
        if self.rn2(4) == 0 {
            self.throws(K::CREAM_PIE, 2);
        }
        if self.rn2(3) == 0 {
            self.get_one(2, K::CLUB, K::RUBBER_HOSE);
        }
    }

    // C: makemon.c m_initweap, S_ORC
    fn orc_weapons(&mut self) {
        self.get_mostly(2, K::ORCISH_HELM);
        let mut tribe = self.def.id;
        if tribe == Some(M::ORC_CAPTAIN) {
            let mordor = self.rn2(2) != 0;
            tribe = Some(if mordor { M::MORDOR_ORC } else { M::URUK_HAI });
        }
        match tribe {
            Some(M::MORDOR_ORC) => {
                for kind in [
                    K::SCIMITAR,
                    K::ORCISH_SHIELD,
                    K::KNIFE,
                    K::ORCISH_CHAIN_MAIL,
                ] {
                    self.get_sometimes(3, kind);
                }
            }
            Some(M::URUK_HAI) => {
                for kind in [K::ORCISH_CLOAK, K::ORCISH_SHORT_SWORD, K::IRON_SHOES] {
                    self.get_sometimes(3, kind);
                }
                if self.rn2(3) == 0 {
                    self.get(K::ORCISH_BOW);
                    self.throws(K::ORCISH_ARROW, 12);
                }
                self.get_sometimes(3, K::URUK_HAI_SHIELD);
            }
            _ => {
                if !self.is(M::ORC_SHAMAN) && self.rn2(2) != 0 {
                    let dagger = self.is(M::GOBLIN) || self.rn2(2) == 0;
                    self.get(if dagger {
                        K::ORCISH_DAGGER
                    } else {
                        K::SCIMITAR
                    });
                }
            }
        }
    }

    // C: makemon.c m_initweap, S_OGRE
    fn ogre_weapons(&mut self) {
        let axe = match self.def.id {
            Some(M::OGRE_TYRANT) => 3,
            Some(M::OGRE_LEADER) => 6,
            _ => 12,
        };
        self.get_one(axe, K::CLUB, K::BATTLE_AXE);
    }

    // C: makemon.c m_initweap, S_TROLL
    fn troll_weapons(&mut self) {
        if self.rn2(2) == 0 {
            let pole = match self.rn2(4) {
                0 => K::RANSEUR,
                1 => K::PARTISAN,
                2 => K::GLAIVE,
                _ => K::SPETUM,
            };
            self.get(pole);
        }
    }

    // C: makemon.c m_initweap, S_CENTAUR
    fn centaur_weapons(&mut self) {
        if self.rn2(2) == 0 {
            return;
        }
        if self.is(M::FOREST_CENTAUR) {
            self.get(K::BOW);
            self.throws(K::ARROW, 12);
        } else {
            self.get(K::CROSSBOW);
            self.throws(K::CROSSBOW_BOLT, 12);
        }
    }

    // C: makemon.c m_initweap, S_LIZARD
    fn lizard_weapons(&mut self) {
        if self.is(M::SALAMANDER) {
            if self.rn2(7) != 0 {
                self.get(K::SPEAR);
            } else {
                self.get_one(3, K::TRIDENT, K::STILETTO);
            }
        }
    }

    // C: makemon.c m_initweap, S_DEMON
    fn demon_weapons(&mut self) {
        match self.def.id {
            Some(M::BALROG) => {
                self.get(K::BULLWHIP);
                self.get(K::BROADSWORD);
            }
            Some(M::ORCUS) => self.get(K::WAN_DEATH), // the Wand of Orcus
            Some(M::HORNED_DEVIL) => self.get_one(4, K::TRIDENT, K::BULLWHIP),
            Some(M::DISPATER) => self.get(K::WAN_STRIKING),
            Some(M::YEENOGHU) => self.get(K::FLAIL),
            _ => {}
        }
        // prevent djinn and mail daemons from leaving objects when they vanish
        if mondata::is_demon(self.def) {
            self.any_weapons();
        }
    }

    /// Some chance of some type of weapon for "normal" monsters.
    // C: makemon.c m_initweap, default
    fn any_weapons(&mut self) {
        let (def, strong) = (self.def, mondata::strongmonst(self.def));
        let bias = u32::from(mondata::is_lord(def))
            + u32::from(mondata::is_prince(def)) * 2
            + u32::from(mondata::extra_nasty(def));
        match (self.w.rnd(14 - 2 * bias), strong) {
            (1, true) => self.get(K::BATTLE_AXE),
            (1, false) => self.throws(K::DART, 12),
            (2, true) => self.get(K::TWO_HANDED_SWORD),
            (2, false) => {
                self.get(K::CROSSBOW);
                self.throws(K::CROSSBOW_BOLT, 12);
            }
            (3, _) => {
                self.get(K::BOW);
                self.throws(K::ARROW, 12);
            }
            (4, true) => self.get(K::LONG_SWORD),
            (4, false) => self.throws(K::DAGGER, 3),
            (5, true) => self.get(K::LUCERN_HAMMER),
            (5, false) => self.get(K::AKLYS),
            _ => {}
        }
    }

    // C: makemon.c m_initweap
    fn something_to_attack_with(&mut self) {
        if self.beats(75) {
            if let Some(otyp) = self.w.rnd_offensive_item(self.mon) {
                self.get(otyp);
            }
        }
    }
}
