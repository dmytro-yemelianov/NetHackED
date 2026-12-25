//! What a passive attack does to a monster that hits: the hero's own,
//! when she is polymorphed into a form that has one (C mhitu.c
//! `passiveum`), and another monster's (C mhitm.c `passivemm`).

use std::sync::Arc;

use nethacked_arena::{ActorId, ItemId};
use nethacked_data::mondata::{haseyes, perceives};
use nethacked_data::Prop;
use nethacked_data::{pmname, MonGender, MonsterDef, MonsterSpeciesId as Pm, WornMask};
use nethacked_i18n::{Felt, Gait, Messages};
use nethacked_types::{Attack, AttackType, DamageType};

use super::first_none_slot;
use crate::elements::ErodeType;
use crate::events::GameEvent;
use crate::mdeath::{KilledHow, XKILL_NOMSG};
use crate::mhitm::damage::attk_protection;
use crate::mkobj::species::Mndx;
use crate::mon_types::MAttk;
use crate::monmove::gait::gait;
use crate::world::{say, SimulationWorld};

/// C's dice of a passive attack: `d(damn, damd)`, or `d(mlevel + 1, damd)`
/// when it gives no number of dice.
fn passive_dice(w: &mut SimulationWorld, pattk: &Attack, mlevel: u32) -> i32 {
    if pattk.n != 0 {
        w.d(u32::from(pattk.n), u32::from(pattk.d)) as i32
    } else if pattk.d != 0 {
        w.d(mlevel + 1, u32::from(pattk.d)) as i32
    } else {
        0
    }
}

impl SimulationWorld {
    /// C `passiveum(olduasmon, mtmp, mattk)`: the passive attack of the
    /// hero's form `olduasmon` (before `mtmp`'s blow) answers its attack
    /// `mattk`.
    // C: mhitu.c passiveum
    pub fn passiveum(
        &mut self,
        olduasmon: Option<Mndx>,
        mon: ActorId,
        mattk: &Attack,
        events: &mut Vec<GameEvent>,
    ) -> MAttk {
        let rules = Arc::clone(&self.ruleset);
        let Some(old) = olduasmon.map(|m| &rules.monsters[m]) else {
            return MAttk::HIT;
        };
        let Some(pattk) = first_none_slot(old, true) else {
            return MAttk::HIT;
        };
        let tmp = passive_dice(self, &pattk, old.level);
        match pattk.ad {
            DamageType::Acid => return self.passiveum_acid(mon, tmp, events),
            DamageType::Stone => return self.passiveum_stones(mon, mattk, events),
            DamageType::Disenchant => {
                // KMH -- remove enchantment (Charlie Gibbs)
                let wep = self.attack.mon_currwep;
                if wep.is_some() {
                    // by_you: hero's passive counterattack
                    self.drain_item(wep, true, events);
                }
                return MAttk::HIT;
            }
            _ => {}
        }
        // These only affect you if you still live
        if !self.hero.upolyd() {
            return MAttk::HIT;
        }
        let tmp = if self.rn2(3) != 0 {
            match self.passiveum_alive(mon, &pattk, tmp, events) {
                Ok(left) => left,
                Err(ret) => return ret,
            }
        } else {
            0
        };
        self.assess_dmg(mon, tmp, events)
    }

    /// C `passiveum`'s `AD_ACID`: the hero's acid splashes the monster
    /// `mon` that hit her, its armor and its weapon.
    // C: part of mhitu.c passiveum
    fn passiveum_acid(&mut self, mon: ActorId, mut tmp: i32, events: &mut Vec<GameEvent>) -> MAttk {
        if self.rn2(2) == 0 {
            let view = self.monster_view(mon);
            let yours = self.hero.upolyd();
            say(
                events,
                &Messages::splashed_by_your_acid(&view, yours, self.locale),
            );
            if self.resists_elem(mon, Prop::AcidRes) {
                let who = nethacked_i18n::monnam::monnam_cap(&view, self.locale);
                say(events, &Messages::touch_fails(Some(&who), 0, self.locale));
                tmp = 0;
            }
        } else {
            tmp = 0;
        }
        if self.rn2(30) == 0 {
            self.erode_armor(mon, ErodeType::Corrode, events);
        }
        if self.rn2(6) == 0 {
            let wep = self.arena.actors[mon].mon.mw;
            self.acid_damage(wep, events);
        }
        self.assess_dmg(mon, tmp, events)
    }

    /// C `passiveum`'s `AD_STON`: a monster that touches the hero's
    /// petrifying form unprotected turns to stone.
    // C: part of mhitu.c passiveum
    fn passiveum_stones(
        &mut self,
        mon: ActorId,
        mattk: &Attack,
        events: &mut Vec<GameEvent>,
    ) -> MAttk {
        // mhitu.c:2484: the armour that protects against this attack
        let protector = attk_protection(mattk.at);
        let mut wornitems = self.arena.actors[mon].mon.misc_worn_check;
        // wielded weapon gives same protection as gloves here
        if self.arena.actors[mon].mon.mw.is_some() {
            wornitems |= WornMask::W_ARMG.bits();
        }
        let bare = protector == 0 || (protector != !0 && wornitems & protector != protector);
        if self.resists_elem(mon, Prop::StoneRes) || !bare {
            return MAttk::HIT;
        }
        if self.poly_when_stoned(mon) {
            self.mon_to_stone(mon, events);
            return MAttk::HIT;
        }
        let view = self.monster_view(mon);
        say(events, &Messages::mon_turns_to_stone(&view, self.locale));
        self.attack.stoned = true;
        self.xkilled(mon, XKILL_NOMSG, events);
        if !self.deadmonster(mon) {
            return MAttk::HIT;
        }
        MAttk::AGR_DIED
    }

    /// C `passiveum`'s second switch, two times in three for a hero still
    /// polymorphed: `Ok` of the damage left for `assess_dmg`, `Err` of what
    /// `passiveum` answers without it. Its `shieldeff` is the frontends'.
    // C: part of mhitu.c passiveum
    fn passiveum_alive(
        &mut self,
        mon: ActorId,
        pattk: &Attack,
        tmp: i32,
        events: &mut Vec<GameEvent>,
    ) -> Result<i32, MAttk> {
        let view = self.monster_view(mon);
        let feels = |w: &Self, f: Felt| Messages::mon_feels(&view, f, w.locale);
        let resists = |w: &Self, p: Prop| w.resists_elem(mon, p);
        let (felt, element) = match pattk.ad {
            DamageType::Phys if pattk.at == AttackType::Boom => {
                say(
                    events,
                    Messages::engulf_line(nethacked_i18n::EngulfLine::YouExplode, self.locale),
                );
                self.rehumanize(events);
                return Ok(tmp);
            }
            DamageType::Paralyze => return Err(self.passiveum_freezes(mon, tmp, events)),
            DamageType::Cold if resists(self, Prop::ColdRes) => (Felt::Chilly, true),
            DamageType::Cold => {
                say(events, &feels(self, Felt::VeryCold));
                let hero = self.player_id;
                let heal = ((tmp + self.rn2(2) as i32) / 2) as u32;
                let you = &mut self.arena.actors[hero];
                you.hp += heal;
                if you.max_hp < you.hp {
                    you.max_hp = you.hp;
                }
                let level = self.youmonst_data().map_or(0, |d| i64::from(d.level));
                if i64::from(self.arena.actors[hero].max_hp) > (level + 1) * 8 {
                    self.split_hero(Some(mon), events);
                }
                return Ok(tmp);
            }
            DamageType::Stun => {
                if !self.arena.actors[mon].mon.mstun {
                    self.arena.actors[mon].mon.mstun = true;
                    let g = self.mdat(mon).map_or(Gait::Walks, gait);
                    say(
                        events,
                        &Messages::mon_staggers(&view, g, false, self.locale),
                    );
                }
                return Ok(0);
            }
            DamageType::Fire if resists(self, Prop::FireRes) => (Felt::Warm, true),
            DamageType::Fire => (Felt::VeryHot, false),
            DamageType::Elec if resists(self, Prop::ShockRes) => (Felt::SlightlyTingled, true),
            DamageType::Elec => (Felt::JoltedByYou, false),
            _ => return Ok(0),
        };
        say(events, &feels(self, felt));
        if element {
            self.golemeffects(mon, pattk.ad, tmp, events);
            return Ok(0);
        }
        Ok(tmp)
    }

    /// C `passiveum`'s `AD_PLYS`: a floating eye form freezes the monster
    /// that sees it, a gelatinous cube form the one that touches it.
    // C: part of mhitu.c passiveum
    fn passiveum_freezes(
        &mut self,
        mon: ActorId,
        mut tmp: i32,
        events: &mut Vec<GameEvent>,
    ) -> MAttk {
        tmp = tmp.min(127);
        let view = self.monster_view(mon);
        if self.youmonst_data().and_then(|d| d.id) != Some(Pm::FLOATING_EYE) {
            say(events, &Messages::frozen_by_your(&view, false, self.locale));
            self.paralyze_monst(mon, tmp);
            return MAttk::AGR_DONE;
        }
        if self.rn2(4) == 0 {
            tmp = 127;
        }
        let mcansee = self.arena.actors[mon].mon.mcansee;
        let ptr = self.mdat(mon);
        let (eyes, sees_invis) = (ptr.is_some_and(haseyes), ptr.is_some_and(perceives));
        if mcansee && eyes && self.rn2(3) != 0 && (sees_invis || !self.invis()) {
            if self.blind() {
                let female = if self.hero_female() {
                    MonGender::Female
                } else {
                    MonGender::Male
                };
                let you = self
                    .youmonst_data()
                    .and_then(|d| d.id)
                    .map_or("", |id| pmname(id, female));
                say(events, &Messages::blind_cannot_defend(you, self.locale));
            } else {
                let line = Messages::your_gaze_reflected;
                if self.mon_reflects_say(mon, line, events) {
                    return MAttk::HIT;
                }
                say(events, &Messages::frozen_by_your(&view, true, self.locale));
                self.paralyze_monst(mon, tmp);
                return MAttk::AGR_DONE;
            }
        }
        MAttk::HIT
    }

    /// C `passivemm(magr, mdef, mhitb, mdead, mwep)`: `mdef`'s passive
    /// attack answers `magr`'s blow; `mdead` is `M_ATTK_DEF_DIED` when the
    /// blow killed it.
    // not modelled: hliquid, a hallucinating hero's liquid (M7)
    // C: mhitm.c passivemm
    pub fn passivemm(
        &mut self,
        magr: ActorId,
        mdef: ActorId,
        mhitb: bool,
        mdead: i32,
        mwep: Option<ItemId>,
        events: &mut Vec<GameEvent>,
    ) -> MAttk {
        let mhit = if mhitb { MAttk::HIT } else { MAttk::MISS };
        let answer = MAttk(mdead as u32) | mhit;
        let rules = Arc::clone(&self.ruleset);
        let Some(mddat) = rules.monster_for_actor(&self.arena.actors[mdef]) else {
            return answer;
        };
        let Some(pattk) = first_none_slot(mddat, false) else {
            return answer;
        };
        let tmp = passive_dice(self, &pattk, mddat.level);
        // These affect the attacker even if the defender is dead
        match pattk.ad {
            DamageType::Acid => {
                let tmp = self.passivemm_acid((magr, mdef), mhitb, tmp, events);
                return self.passivemm_hurts(magr, answer, &pattk, tmp, events);
            }
            DamageType::Disenchant => {
                // mhitm.c:1351: remove enchantment
                if mhitb && !self.arena.actors[mdef].is_cancelled && mwep.is_some() {
                    self.drain_item(mwep, false, events);
                }
            }
            _ => {}
        }
        if mdead != 0 || self.arena.actors[mdef].is_cancelled {
            return answer;
        }
        // These affect the attacker only if the defender is still alive
        let tmp = if self.rn2(3) != 0 {
            match self.passivemm_alive(magr, mdef, mddat, &pattk, tmp, events) {
                Ok(left) => left,
                Err(frozen) => return if frozen { answer } else { MAttk::HIT },
            }
        } else {
            0
        };
        self.passivemm_hurts(magr, answer, &pattk, tmp, events)
    }

    /// C `passivemm`'s `AD_ACID`: `mdef`'s acid splashes `magr`, its armor
    /// and its weapon; the damage `tmp` left.
    // C: part of mhitm.c passivemm
    fn passivemm_acid(
        &mut self,
        (magr, mdef): (ActorId, ActorId),
        mhitb: bool,
        mut tmp: i32,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        let seen = |w: &Self| w.canseemon(&w.arena.actors[magr]);
        if mhitb && self.rn2(2) == 0 {
            let (a, d) = (self.monster_view(magr), self.monster_view(mdef));
            if seen(self) {
                say(events, &Messages::splashed_by_mon_acid(&a, &d, self.locale));
            }
            if self.resists_elem(magr, Prop::AcidRes) {
                if seen(self) {
                    let who = nethacked_i18n::monnam::monnam_cap(&a, self.locale);
                    say(events, &Messages::touch_fails(Some(&who), 0, self.locale));
                }
                tmp = 0;
            }
        } else {
            tmp = 0;
        }
        if self.rn2(30) == 0 {
            self.erode_armor(magr, ErodeType::Corrode, events);
        }
        if self.rn2(6) == 0 {
            let wep = self.arena.actors[magr].mon.mw;
            self.acid_damage(wep, events);
        }
        tmp
    }

    /// C `passivemm`'s label `assess_dmg`: the damage left hurts `magr`,
    /// which may die of it.
    // C: part of mhitm.c passivemm
    fn passivemm_hurts(
        &mut self,
        magr: ActorId,
        answer: MAttk,
        pattk: &Attack,
        tmp: i32,
        events: &mut Vec<GameEvent>,
    ) -> MAttk {
        let rec = &mut self.arena.actors[magr];
        let mhp = i64::from(rec.hp) - i64::from(tmp);
        rec.hp = u32::try_from(mhp.max(0)).unwrap_or(u32::MAX);
        if mhp <= 0 {
            self.monkilled(magr, Some(""), KilledHow::Attack(pattk.ad), events);
            return answer | MAttk::AGR_DIED;
        }
        answer
    }

    /// C `passivemm`'s second switch, two times in three for a defender
    /// still alive: `Ok` of the damage left, `Err` when `passivemm` answers
    /// at once: `mdead | mhit` when the attacker froze or its gaze came
    /// back (true), C's `return 1` when it did not see the eye (false).
    // C: part of mhitm.c passivemm
    fn passivemm_alive(
        &mut self,
        magr: ActorId,
        mdef: ActorId,
        mddat: &MonsterDef,
        pattk: &Attack,
        tmp: i32,
        events: &mut Vec<GameEvent>,
    ) -> Result<i32, bool> {
        let seen = self.canseemon(&self.arena.actors[magr]);
        let view = self.monster_view(magr);
        let feels = |w: &Self, f: Felt| Messages::mon_feels(&view, f, w.locale);
        let resists = |w: &Self, p: Prop| w.resists_elem(magr, p);
        let (felt, element) = match pattk.ad {
            DamageType::Paralyze => {
                return Err(self.passivemm_freezes(magr, mdef, mddat, tmp, events));
            }
            DamageType::Cold if resists(self, Prop::ColdRes) => (Felt::Chilly, true),
            DamageType::Cold => {
                if seen {
                    say(events, &feels(self, Felt::VeryCold));
                }
                self.healmon(mdef, tmp / 2, tmp / 2);
                let m = &self.arena.actors[mdef];
                if i64::from(m.max_hp) > (i64::from(m.level) + 1) * 8 {
                    self.split_mon(mdef, Some(magr), true, events);
                }
                return Ok(tmp);
            }
            DamageType::Stun => {
                if !self.arena.actors[magr].mon.mstun {
                    self.arena.actors[magr].mon.mstun = true;
                    if seen {
                        let g = self.mdat(magr).map_or(Gait::Walks, gait);
                        say(events, &Messages::mon_staggers(&view, g, true, self.locale));
                    }
                }
                return Ok(0);
            }
            DamageType::Fire if resists(self, Prop::FireRes) => (Felt::Warmed, true),
            DamageType::Fire => (Felt::VeryHot, false),
            DamageType::Elec if resists(self, Prop::ShockRes) => (Felt::MildlyTingled, true),
            DamageType::Elec => (Felt::Jolted, false),
            _ => return Ok(0),
        };
        if seen {
            say(events, &feels(self, felt));
            if element {
                self.golemeffects(magr, pattk.ad, tmp, events);
            }
        }
        Ok(if element { 0 } else { tmp })
    }

    /// C `passivemm`'s `AD_PLYS`: a floating eye freezes the monster that
    /// sees it, a gelatinous cube the one that touches it. False when the
    /// attacker does not see the eye.
    // C: part of mhitm.c passivemm
    fn passivemm_freezes(
        &mut self,
        magr: ActorId,
        mdef: ActorId,
        mddat: &MonsterDef,
        mut tmp: i32,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        tmp = tmp.min(127);
        let seen = |w: &Self| w.canseemon(&w.arena.actors[magr]);
        let (a, d) = (self.monster_view(magr), self.monster_view(mdef));
        if mddat.id != Some(Pm::FLOATING_EYE) {
            if seen(self) {
                say(events, &Messages::mon_frozen_by(&a, &d, self.locale));
            }
            self.paralyze_monst(magr, tmp);
            return true;
        }
        if self.rn2(4) == 0 {
            tmp = 127;
        }
        let (ra, rd) = (&self.arena.actors[magr], &self.arena.actors[mdef]);
        let madat = self.mdat(magr);
        if ra.mon.mcansee
            && madat.is_some_and(haseyes)
            && rd.mon.mcansee
            && (madat.is_some_and(perceives) || !rd.mon.minvis)
        {
            let reflects = match seen(self) {
                true => {
                    let line =
                        |o: &_, what: &str, loc| Messages::mon_gaze_reflected(&d, o, what, loc);
                    self.mon_reflects_say(magr, line, events)
                }
                false => self.mon_reflects(magr).is_some(),
            };
            if !reflects {
                if seen(self) {
                    say(events, &Messages::mon_frozen_by_gaze(&a, &d, self.locale));
                }
                self.paralyze_monst(magr, tmp);
            }
            return true;
        }
        false
    }
}
