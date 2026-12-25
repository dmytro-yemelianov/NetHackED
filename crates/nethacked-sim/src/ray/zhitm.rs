//! C zap.c `zhitm`, a ray that strikes a monster, and `disintegrate_mon`.

use nethacked_arena::{ActorId, ItemId};
use nethacked_data::attack_tables::{
    is_hero_spell, zaptype, ZT_ACID, ZT_COLD, ZT_DEATH, ZT_FIRE, ZT_LIGHTNING, ZT_MAGIC_MISSILE,
    ZT_POISON_GAS, ZT_SLEEP,
};
use nethacked_data::{mondata, MonsterSpeciesId as M, Prop, RoleId, WornMask};
use nethacked_i18n::Messages;
use nethacked_types::{DamageType, ItemClass};

use super::{c_oclass, zt_breath, zt_spell, MAGIC_COOKIE};
use crate::afflict::NOTELL;
use crate::elements::ErodeType;
use crate::events::GameEvent;
use crate::mdeath::{KilledHow, XKILL_NOCORPSE, XKILL_NOMSG};
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `zhitm(mon, type, nd, ootmp)` (zap.c:4238): the ray of `kind` and
    /// `nd` dice strikes `mon`; the damage it took, and a worn armor that
    /// a disintegration destroys instead. The caller kills a dead `mon`.
    // not modelled: shieldeff (display, M8)
    // C: zap.c zhitm
    pub fn zhitm(
        &mut self,
        mon: ActorId,
        kind: i32,
        nd: i32,
        events: &mut Vec<GameEvent>,
    ) -> (i32, Option<ItemId>) {
        let damgtype = zaptype(kind) % 10;
        let mut kind = kind;
        let mut ootmp = None;
        let nd = nd.max(0) as u32;
        let mut tmp = match damgtype {
            ZT_MAGIC_MISSILE | ZT_FIRE | ZT_COLD => self.zhitm_element(mon, kind, nd, events),
            ZT_SLEEP => {
                // resistance and shield effect are sleep_monst's
                let amt = self.d(nd, 25) as i32;
                let how = if kind == ZT_SLEEP {
                    c_oclass(ItemClass::Wand)
                } else {
                    0
                };
                self.sleep_monst(mon, amt, how, events);
                0
            }
            ZT_DEATH => self.zhitm_death(mon, &mut kind, &mut ootmp, events),
            ZT_LIGHTNING => self.zhitm_lightning(mon, kind, nd, events),
            ZT_POISON_GAS => self.zhitm_resisted(mon, Prop::PoisonRes, DamageType::DrainStr, nd),
            ZT_ACID => self.zhitm_acid(mon, nd, events),
            _ => 0,
        };
        if is_hero_spell(kind) && self.role_is(RoleId::Knight) && self.has_quest_artifact() {
            tmp *= 2;
        }
        if tmp > 0 && kind >= 0 {
            let oclass = if kind < zt_spell(0) {
                c_oclass(ItemClass::Wand)
            } else {
                0
            };
            if self.resist(mon, oclass, 0, NOTELL, events) {
                tmp /= 2;
            }
        }
        let tmp = tmp.max(0); // don't allow negative damage
        let m = &mut self.arena.actors[mon];
        m.hp = m.hp.saturating_sub(tmp as u32);
        (tmp, ootmp)
    }

    /// `zhitm`'s magic missile, fire and cold (zap.c:4250-4290).
    fn zhitm_element(
        &mut self,
        mon: ActorId,
        kind: i32,
        nd: u32,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        let damgtype = zaptype(kind) % 10;
        let (prop, adtyp) = match damgtype {
            ZT_FIRE => (Some(Prop::FireRes), DamageType::Fire),
            ZT_COLD => (Some(Prop::ColdRes), DamageType::Cold),
            _ => (None, DamageType::MagicMissile),
        };
        let resists = match prop {
            Some(p) => self.resists_elem(mon, p),
            None => self.resists_magm(mon),
        };
        if resists || self.defended(mon, adtyp) {
            return 0;
        }
        let mut tmp = self.d(nd, 6) as i32;
        if is_hero_spell(kind) {
            tmp = self.spell_damage_bonus(tmp);
        }
        let orig_dmg = tmp;
        if damgtype == ZT_FIRE {
            if self.resists_elem(mon, Prop::ColdRes) {
                tmp += 7;
            }
            if self.burnarmor(mon, events) && self.rn2(3) == 0 {
                tmp += self.destroy_items(mon, DamageType::Fire, orig_dmg, events);
                let pack = self.arena.items_carried_by(mon);
                self.ignite_items(&pack, events);
            }
        } else if damgtype == ZT_COLD {
            if self.resists_elem(mon, Prop::FireRes) {
                tmp += self.d(nd, 3) as i32;
            }
            if self.rn2(3) == 0 {
                tmp += self.destroy_items(mon, DamageType::Cold, orig_dmg, events);
            }
        }
        tmp
    }

    /// `zhitm`'s poison gas (zap.c:4371): `d(nd, 6)` unless resisted.
    fn zhitm_resisted(&mut self, mon: ActorId, prop: Prop, adtyp: DamageType, nd: u32) -> i32 {
        if self.resists_elem(mon, prop) || self.defended(mon, adtyp) {
            return 0;
        }
        self.d(nd, 6) as i32
    }

    /// `zhitm`'s acid (zap.c:4378).
    fn zhitm_acid(&mut self, mon: ActorId, nd: u32, events: &mut Vec<GameEvent>) -> i32 {
        if self.resists_elem(mon, Prop::AcidRes) || self.defended(mon, DamageType::Acid) {
            return 0;
        }
        let tmp = self.d(nd, 6) as i32;
        if self.rn2(6) == 0 {
            let mw = self.arena.actors[mon].mon.mw;
            self.acid_damage(mw, events);
        }
        if self.rn2(6) == 0 {
            self.erode_armor(mon, ErodeType::Corrode, events);
        }
        tmp
    }

    /// `zhitm`'s death ray and disintegration (zap.c:4298-4345); `kind`
    /// becomes -1, no saving throw.
    fn zhitm_death(
        &mut self,
        mon: ActorId,
        kind: &mut i32,
        ootmp: &mut Option<ItemId>,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        if kind.abs() != zt_breath(ZT_DEATH) {
            // death
            if self.mdat(mon).and_then(|d| d.id) == Some(M::DEATH) {
                let mhpmax = self.arena.actors[mon].max_hp as i32;
                self.healmon(mon, mhpmax * 3 / 2, mhpmax / 2);
                let m = &mut self.arena.actors[mon];
                if m.max_hp >= MAGIC_COOKIE as u32 {
                    m.max_hp = MAGIC_COOKIE as u32 - 1;
                }
                return 0;
            }
            let ptr = self.mdat(mon).cloned();
            let immune = ptr
                .as_ref()
                .is_some_and(|p| mondata::nonliving(p) || mondata::is_demon(p));
            if immune || self.is_vampshifter(mon) || self.resists_magm(mon) {
                return 0; // similar to player
            }
            *kind = -1; // so they don't get saving throws
            return self.arena.actors[mon].hp as i32 + 1;
        }
        let worn = self.arena.actors[mon].mon.misc_worn_check;
        let mut tmp = 0;
        if self.resists_elem(mon, Prop::DisintRes) || self.defended(mon, DamageType::Disintegrate) {
            // shieldeff
        } else if worn & WornMask::W_ARMS.bits() != 0 {
            // destroy shield; victim survives
            *ootmp = self.which_armor(mon, WornMask::W_ARMS);
        } else if worn & WornMask::W_ARM.bits() != 0 {
            // destroy suit, also cloak if present
            *ootmp = self.which_armor(mon, WornMask::W_ARM);
            if let Some(cloak) = self.which_armor(mon, WornMask::W_ARMC) {
                self.m_useup(mon, cloak, events);
            }
        } else {
            // no suit, victim dies; destroy cloak and shirt now in case
            // target gets life-saved
            tmp = MAGIC_COOKIE;
            for slot in [WornMask::W_ARMC, WornMask::W_ARMU] {
                if let Some(o) = self.which_armor(mon, slot) {
                    self.m_useup(mon, o, events);
                }
            }
        }
        *kind = -1; // no saving throw wanted
        tmp
    }

    /// `zhitm`'s lightning (zap.c:4346-4370): it may blind; the damage
    /// stands even when it is resisted, for the pack.
    fn zhitm_lightning(
        &mut self,
        mon: ActorId,
        kind: i32,
        nd: u32,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        let mut tmp = self.d(nd, 6) as i32;
        if is_hero_spell(kind) {
            tmp = self.spell_damage_bonus(tmp);
        }
        let orig_dmg = tmp;
        if self.resists_elem(mon, Prop::ShockRes) || self.defended(mon, DamageType::Elec) {
            tmp = 0; // can still blind the monster
        }
        let spared = self.mon_resists_blnd(mon) || (kind > 0 && self.engulfing_u(mon));
        if !spared && nd > 2 {
            // sufficiently powerful lightning blinds monsters
            let rnd_tmp = self.rnd(50);
            let m = &mut self.arena.actors[mon].mon;
            m.mcansee = false;
            m.mblinded = (u32::from(m.mblinded) + rnd_tmp).min(127) as u8;
        }
        if self.rn2(3) == 0 {
            tmp += self.destroy_items(mon, DamageType::Elec, orig_dmg, events);
        }
        tmp
    }

    /// C `disintegrate_mon(mon, type, fltxt)` (zap.c:4723): `mon` and all
    /// it carries are dust, but for what resists and its amulet of life
    /// saving.
    // not modelled: is_quest_artifact for a monster's pack is the hero's
    // own quest artifact only (as C)
    // C: zap.c disintegrate_mon
    pub(crate) fn disintegrate_mon(
        &mut self,
        mon: ActorId,
        kind: i32,
        fltxt: &str,
        events: &mut Vec<GameEvent>,
    ) {
        let m_amulet = self.mlifesaver(mon);
        if self.canseemon(&self.arena.actors[mon]) {
            if m_amulet.is_none() {
                let who = self.ray_monnam(mon);
                say(events, &Messages::mon_disintegrated(&who, self.locale));
            } else {
                self.ray_hit(fltxt, mon, "!", events);
            }
        }
        for otmp in self.minvent(mon) {
            // note: worn amulet of life saving must be preserved
            let resists = self.oc_oprop(otmp) == Some(Prop::DisintRes)
                || self.obj_resists(otmp, 5, 50)
                || self.is_quest_artifact(otmp)
                || Some(otmp) == m_amulet;
            if !resists {
                self.extract_from_minvent(mon, otmp, true, true, events);
                self.obfree(otmp);
            }
        }
        if kind < 0 {
            self.monkilled(mon, None, KilledHow::Disintegrated, events);
        } else {
            self.xkilled(mon, XKILL_NOMSG | XKILL_NOCORPSE, events);
        }
    }
}
