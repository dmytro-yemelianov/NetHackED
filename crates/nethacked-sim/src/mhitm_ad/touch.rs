//! Handlers of G2: touches that change the defender. C uhitm.c
//! `mhitm_ad_poly`, `_halu`, `_famn`, `_pest` and `_dise` here; `_tlpt`,
//! `_curs`, `_drin` (with `m_slips_free`), `_heal` and `_legs` in the
//! modules.

mod curs;
mod drin;
mod heal;
mod legs;
mod tlpt;

use nethacked_arena::ActorId;
use nethacked_data::{mondata, MonsterSpeciesId};
use nethacked_i18n::monnam::monnam_cap;
use nethacked_i18n::Messages;
use nethacked_types::{Attack, DamageType};

use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::mhitm_ad::MhitmData;
use crate::mon_types::MAttk;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `mhitm_ad_poly(magr, mattk, mdef, mhm)`: unless negated (or the
    /// attacker's power is spent) and the hit would not kill, `mon_poly`
    /// changes the defender's form; the hero's own touch needs bare hands.
    // C: uhitm.c mhitm_ad_poly
    pub fn mhitm_ad_poly(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        let negated = self.mhitm_mgc_atk_negated(magr, mdef, false, events)
            || self.arena.actors[magr].mspec_used != 0;
        if magr == self.player_id {
            // uhitm: require weaponless attack in order to honor AD_POLY
            if self.uwep().is_none() && mhm.damage < self.arena.actors[mdef].hp as i32 {
                if negated {
                    // assume that you can tell by touch if blinded
                    let who = monnam_cap(&self.monster_view(mdef), self.locale);
                    say(events, &Messages::touch_fails(Some(&who), 1, self.locale));
                } else {
                    self.poly_hits(magr, mdef, mhm, events);
                }
            }
        } else if mdef == self.player_id {
            // mhitu
            self.handler_hitmsg(magr, mattk, events);
            // Maybe_Half_Phys(damage) < (Upolyd ? u.mh : u.uhp)
            let dealt = if self.half_physical_damage() {
                (mhm.damage + 1) / 2
            } else {
                mhm.damage
            };
            if dealt < self.arena.actors[self.player_id].hp as i32 {
                if !negated {
                    mhm.damage = self.mon_poly(magr, mdef, mhm.damage, events);
                    (mhm.hitflags, mhm.done) = (mhm.hitflags | MAttk::HIT, true);
                } else if self.arena.actors[magr].is_cancelled {
                    say(events, &Messages::touch_fails(None, 1, self.locale));
                }
            }
        } else if mhm.damage < self.arena.actors[mdef].hp as i32 && !negated {
            // mhitm
            self.poly_hits(magr, mdef, mhm, events);
        }
    }

    /// uhitm.c:3743-3748, 3765-3770: `mon_poly` on a monster, the flags.
    fn poly_hits(
        &mut self,
        magr: ActorId,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        mhm.damage = self.mon_poly(magr, mdef, mhm.damage, events);
        if self.arena.actors[mdef].hp == 0 {
            mhm.hitflags = mhm.hitflags | MAttk::DEF_DIED;
        }
        mhm.hitflags = mhm.hitflags | MAttk::HIT;
        mhm.done = true;
    }

    /// C `mhitm_ad_halu(magr, mattk, mdef, mhm)`: no damage; an uncancelled
    /// attacker confuses a monster that has eyes and can see.
    // C: uhitm.c mhitm_ad_halu
    pub fn mhitm_ad_halu(
        &mut self,
        magr: ActorId,
        _mattk: &Attack,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        if magr != self.player_id && mdef != self.player_id {
            // mhitm
            let d = &self.arena.actors[mdef];
            let eyes = self.mdat(mdef).is_some_and(mondata::haseyes);
            if !self.arena.actors[magr].is_cancelled && eyes && d.mon.mcansee {
                if self.attack.vis && self.canseemon(d) {
                    // not modelled: pline_mon's highlight of mdef (M8)
                    let who = monnam_cap(&self.monster_view(mdef), self.locale);
                    say(
                        events,
                        &Messages::looks_confused(&who, d.mon.mconf, self.locale),
                    );
                }
                self.arena.actors[mdef].mon.mconf = true;
                self.stop_waiting(mdef);
            }
        }
        mhm.damage = 0; // uhitm, mhitu and mhitm alike
    }

    /// C `mhitm_ad_famn(magr, mattk, mdef, mhm)`: Famine's touch shrivels
    /// the hero's body (hungrier unless fainted) with the normal damage; a
    /// monster that does not eat is not harmed.
    // C: uhitm.c mhitm_ad_famn
    pub fn mhitm_ad_famn(
        &mut self,
        magr: ActorId,
        _mattk: &Attack,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        if mdef == self.player_id && magr != self.player_id {
            // mhitu; not modelled: pline_mon's highlight of magr (M8)
            let who = monnam_cap(&self.monster_view(magr), self.locale);
            say(events, &Messages::body_shrivels(&who, self.locale));
            self.exercise(Attr::Con, false, events);
            if !self.fainted() {
                let n = self.rn1(40, 40);
                self.more_hungry(n, events);
            }
            return; // plus the normal damage
        }
        // uhitm goes to mhitm_famn: hero can't polymorph into anything
        // with this attack. mhitm: a target that doesn't eat isn't harmed
        let eats = self.mdat(mdef).is_some_and(|pd| {
            mondata::carnivorous(pd) || mondata::herbivorous(pd) || mondata::metallivorous(pd)
        });
        if !eats {
            mhm.damage = 0;
        }
    }

    /// C `mhitm_ad_pest(magr, mattk, mdef, mhm)`: Pestilence's touch gives
    /// the hero fever and chills (`diseasemu`) with the normal damage; on a
    /// monster it is a hit of `AD_DISE`.
    // C: uhitm.c mhitm_ad_pest
    pub fn mhitm_ad_pest(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        if mdef == self.player_id && magr != self.player_id {
            // mhitu; not modelled: pline_mon's highlight of magr (M8)
            let who = monnam_cap(&self.monster_view(magr), self.locale);
            say(events, &Messages::fever_and_chills(&who, self.locale));
            let _ = self.diseasemu(magr, events);
            return; // plus the normal damage
        }
        // uhitm goes to mhitm_pest; mhitm: the same as AD_DISE
        let alt_attk = Attack {
            ad: DamageType::Disease,
            ..*mattk
        };
        self.mhitm_ad_dise(magr, &alt_attk, mdef, mhm, events);
    }

    /// C `mhitm_ad_dise(magr, mattk, mdef, mhm)`: the hero falls ill unless
    /// she resists (then no damage); fungi, ghouls and a monster that
    /// `defended` against disease take none either.
    // C: uhitm.c mhitm_ad_dise
    pub fn mhitm_ad_dise(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        if mdef == self.player_id && magr != self.player_id {
            // mhitu
            self.handler_hitmsg(magr, mattk, events);
            if !self.diseasemu(magr, events) {
                mhm.damage = 0;
            }
            return;
        }
        // uhitm goes to mhitm_dise; mhitm: protected monsters use the same
        // criteria as for poly'd hero gaining sick resistance
        let pd = self.mdat(mdef);
        let fungus = pd.is_some_and(|d| d.glyph == 'F'); // S_FUNGUS
        let ghoul = pd.and_then(|d| d.id) == Some(MonsterSpeciesId::GHOUL);
        if fungus || ghoul || self.defended(mdef, DamageType::Disease) {
            mhm.damage = 0;
        }
        // else does ordinary damage
    }
}
