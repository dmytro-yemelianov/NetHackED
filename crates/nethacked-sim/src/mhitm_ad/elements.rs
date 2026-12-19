//! The handlers of C's `mhitm_ad_*` of card D1 (uhitm.c): fire, cold,
//! shock, acid, rust, corrosion, decay, disenchantment and energy drain. Each
//! takes C's three branches: the hero hits (uhitm), a monster hits the hero
//! (mhitu), a monster hits a monster (mhitm).

use nethacked_arena::ActorId;
use nethacked_data::mondata::completelyburns;
use nethacked_data::monsters::MonsterSpeciesId as Pm;
use nethacked_data::Prop;
use nethacked_i18n::{Element, Messages};
use nethacked_types::{Attack, AttackType, DamageType as D};

use crate::attributes::Attr;
use crate::elements::{element, on_fire, ErodeType};
use crate::events::GameEvent;
use crate::makemon::STRAT_WAITFORU;
use crate::mdeath::{XKILL_NOCORPSE, XKILL_NOMSG};
use crate::mhitm_ad::MhitmData;
use crate::monmove::lined::{M_SEEN_ACID, M_SEEN_FIRE};
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `mhitm_ad_fire(magr, mattk, mdef, mhm)` (uhitm.c:2521).
    // C: uhitm.c mhitm_ad_fire
    pub fn mhitm_ad_fire(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        if magr == self.player_id || mdef != self.player_id {
            self.fire_hits_monster(magr, mattk, mdef, mhm, events);
        } else {
            self.fire_hits_hero(magr, mattk, mhm, events);
        }
    }

    /// C mhitm_ad_fire's uhitm and mhitm branches: a monster burns; a paper
    /// or straw golem burns up.
    fn fire_hits_monster(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        let by_hero = magr == self.player_id;
        let orig_dmg = mhm.damage;
        if self.mhitm_mgc_atk_negated(magr, mdef, true, events) {
            mhm.damage = 0;
            return;
        }
        let sees = match by_hero {
            true => !self.blind(),
            false => self.attack.vis && self.canseemon(&self.arena.actors[mdef]),
        };
        let view = self.monster_view(mdef);
        let how = on_fire(self.mdat(mdef), mattk.at);
        if sees {
            say(events, &Messages::mon_is_on_fire(&view, how, self.locale));
        }
        if self.mdat(mdef).is_some_and(completelyburns) {
            // the life-saved case is hypothetical: life-saving doesn't work for golems
            let saved = self.mlifesaver(mdef).is_some();
            if sees {
                say(
                    events,
                    &Messages::burns_completely(&view, saved, self.locale),
                );
            } else if by_hero {
                let what = match self.mdat(mdef).and_then(|d| d.id) {
                    Some(Pm::PAPER_GOLEM) => 1,
                    Some(Pm::STRAW_GOLEM) => 2,
                    _ => 0,
                };
                say(events, &Messages::smell_burning(what, self.locale));
            }
            match by_hero {
                true => {
                    self.xkilled(mdef, XKILL_NOMSG | XKILL_NOCORPSE, events);
                    mhm.damage = 0;
                }
                false => self.mhitm_killed(magr, mdef, D::Fire, mhm, events),
            }
            return;
        }
        self.element_resisted(mdef, Element::Fire, sees, !by_hero, mhm, events);
        mhm.damage += self.destroy_items(mdef, D::Fire, orig_dmg, events);
        // not modelled: ignite_items, lighting the candles and lamps it carries (M6)
    }

    /// C mhitm_ad_fire's mhitu branch.
    fn fire_hits_hero(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        let orig_dmg = mhm.damage;
        let slot = self.mattk_slot(magr, mattk);
        self.hitmsg(magr, mattk, slot, events);
        if self.mhitm_mgc_atk_negated(magr, self.player_id, true, events) {
            mhm.damage = 0;
            return;
        }
        let how = on_fire(self.youmonst_data(), mattk.at);
        say(events, &Messages::youre_on_fire(how, self.locale));
        if self.youmonst_data().is_some_and(completelyburns) {
            say(events, Messages::go_up_in_flames(self.locale));
            self.monstunseesu(M_SEEN_FIRE);
            // not modelled: rehumanize, the polymorphed hero's form (M7)
            return;
        } else if self.fire_resistance() {
            say(
                events,
                Messages::element_spares_you(Element::Fire, self.locale),
            );
            self.monstseesu(M_SEEN_FIRE);
            mhm.damage = 0;
        } else {
            self.monstunseesu(M_SEEN_FIRE);
        }
        if self.arena.actors[magr].level as i32 > self.rn2(20) as i32 {
            self.destroy_items(self.player_id, D::Fire, orig_dmg, events);
            // not modelled: ignite_items, lighting the candles and lamps she carries (M6)
        }
        self.burn_away_slime(events);
    }

    /// C `mhitm_ad_cold(magr, mattk, mdef, mhm)` (uhitm.c:2626).
    // C: uhitm.c mhitm_ad_cold
    pub fn mhitm_ad_cold(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        match mdef == self.player_id && magr != self.player_id {
            true => self.element_hits_hero(magr, mattk, Element::Cold, mhm, events),
            false => self.element_hits_monster(magr, mdef, Element::Cold, mhm, events),
        }
    }

    /// C `mhitm_ad_elec(magr, mattk, mdef, mhm)` (uhitm.c:2684).
    // C: uhitm.c mhitm_ad_elec
    pub fn mhitm_ad_elec(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        match mdef == self.player_id && magr != self.player_id {
            true => self.element_hits_hero(magr, mattk, Element::Elec, mhm, events),
            false => self.element_hits_monster(magr, mdef, Element::Elec, mhm, events),
        }
    }

    /// C mhitm_ad_cold's and mhitm_ad_elec's uhitm and mhitm branches.
    fn element_hits_monster(
        &mut self,
        magr: ActorId,
        mdef: ActorId,
        e: Element,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        let by_monster = magr != self.player_id;
        let orig_dmg = mhm.damage;
        if self.mhitm_mgc_atk_negated(magr, mdef, true, events) {
            mhm.damage = 0;
            return;
        }
        let sees = match by_monster {
            false => !self.blind(),
            true => self.attack.vis && self.canseemon(&self.arena.actors[mdef]),
        };
        if sees {
            let view = self.monster_view(mdef);
            say(
                events,
                &Messages::mon_struck_by(&view, e, by_monster, self.locale),
            );
        }
        self.element_resisted(mdef, e, sees, by_monster, mhm, events);
        mhm.damage += self.destroy_items(mdef, element(e).0, orig_dmg, events);
    }

    /// C mhitm_ad_cold's and mhitm_ad_elec's mhitu branch.
    fn element_hits_hero(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        e: Element,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        let (ad, _, seen) = element(e);
        let orig_dmg = mhm.damage;
        let slot = self.mattk_slot(magr, mattk);
        self.hitmsg(magr, mattk, slot, events);
        if self.mhitm_mgc_atk_negated(magr, self.player_id, true, events) {
            mhm.damage = 0;
            return;
        }
        say(events, Messages::you_struck_by(e, self.locale));
        let resists = match e {
            Element::Cold => self.cold_resistance(),
            _ => self.shock_resistance(),
        };
        if resists {
            say(events, Messages::element_spares_you(e, self.locale));
            self.monstseesu(seen);
            mhm.damage = 0;
        } else {
            self.monstunseesu(seen);
        }
        if self.arena.actors[magr].level as i32 > self.rn2(20) as i32 {
            self.destroy_items(self.player_id, ad, orig_dmg, events);
        }
    }

    /// C `mhitm_ad_acid(magr, mattk, mdef, mhm)` (uhitm.c:2742).
    // C: uhitm.c mhitm_ad_acid
    pub fn mhitm_ad_acid(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        if magr == self.player_id {
            if self.resists_elem(mdef, Prop::AcidRes) || self.defended(mdef, D::Acid) {
                mhm.damage = 0;
            }
        } else if mdef == self.player_id {
            let slot = self.mattk_slot(magr, mattk);
            self.hitmsg(magr, mattk, slot, events);
            if !self.arena.actors[magr].is_cancelled && self.rn2(3) == 0 {
                // not modelled: hliquid, a hallucinating hero's liquid (M7)
                let harmless = self.acid_resistance();
                say(events, Messages::you_covered_in_acid(harmless, self.locale));
                if harmless {
                    self.monstseesu(M_SEEN_ACID);
                    mhm.damage = 0;
                } else {
                    self.exercise(Attr::Str, false, events);
                    self.monstunseesu(M_SEEN_ACID);
                }
            } else {
                mhm.damage = 0;
            }
        } else {
            self.acid_hits_monster(magr, mdef, mhm, events);
        }
    }
    /// C `mhitm_ad_rust(magr, mattk, mdef, mhm)` (uhitm.c:2281).
    // C: uhitm.c mhitm_ad_rust
    pub fn mhitm_ad_rust(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        self.erodes_body(magr, mattk, mdef, ErodeType::Rust, mhm, events);
    }

    /// C `mhitm_ad_corr(magr, mattk, mdef, mhm)` (uhitm.c:2338).
    // C: uhitm.c mhitm_ad_corr
    pub fn mhitm_ad_corr(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        if magr == self.player_id {
            self.erode_armor(mdef, ErodeType::Corrode, events);
            mhm.damage = 0;
        } else if mdef == self.player_id {
            let slot = self.mattk_slot(magr, mattk);
            self.hitmsg(magr, mattk, slot, events);
            if self.arena.actors[magr].is_cancelled {
                return;
            }
            self.erode_armor(mdef, ErodeType::Corrode, events);
        } else {
            if self.arena.actors[magr].is_cancelled {
                return;
            }
            self.erode_armor(mdef, ErodeType::Corrode, events);
            self.arena.actors[mdef].mon.mstrategy &= !STRAT_WAITFORU;
            mhm.damage = 0;
        }
    }

    /// C `mhitm_ad_dcay(magr, mattk, mdef, mhm)` (uhitm.c:2363).
    // C: uhitm.c mhitm_ad_dcay
    pub fn mhitm_ad_dcay(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        self.erodes_body(magr, mattk, mdef, ErodeType::Rot, mhm, events);
    }

    /// C `mhitm_ad_ench(magr, mattk, mdef, mhm)` (uhitm.c:3603): only the
    /// hero's armor or rings lose their enchantment; against a monster it
    /// is plain damage, there being no `msomearmor`.
    // C: uhitm.c mhitm_ad_ench
    pub fn mhitm_ad_ench(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        _mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        if magr == self.player_id || mdef != self.player_id {
            return;
        }
        let negated = self.mhitm_mgc_atk_negated(magr, mdef, false, events);
        let slot = self.mattk_slot(magr, mattk);
        self.hitmsg(magr, mattk, slot, events);
        if negated {
            return;
        }
        let mut obj = self.some_armor(mdef);
        if obj.is_none() {
            // some rings are susceptible; amulets and blindfolds aren't (at present)
            obj = match self.rn2(5) {
                0 => None,
                1 => self.worn.uright,
                2 => self.worn.uleft,
                3 => self.worn.uamul,
                _ => self.worn.ublindf,
            };
        }
        if let Some(obj) = obj.filter(|o| self.drain_item(Some(*o), false)) {
            let seem = self.yobjnam2_observe(obj, Some("seem"));
            say(events, &Messages::seems_less_effective(&seem, self.locale));
        }
    }

    /// C `mhitm_ad_dren(magr, mattk, mdef, mhm)` (uhitm.c:2418).
    // C: uhitm.c mhitm_ad_dren
    pub fn mhitm_ad_dren(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        let negated = self.mhitm_mgc_atk_negated(magr, mdef, false, events);
        if magr == self.player_id {
            if !negated && self.rn2(4) == 0 {
                self.xdrainenergym(mdef, true, events);
            }
        } else if mdef == self.player_id {
            let slot = self.mattk_slot(magr, mattk);
            self.hitmsg(magr, mattk, slot, events);
            if !negated && self.rn2(4) == 0 {
                self.drain_en(mhm.damage.max(0) as u32, events);
            }
        } else if !negated && self.rn2(4) == 0 {
            let spots = self.attack.vis
                && self.canspotmon(&self.arena.actors[mdef])
                && mattk.at != AttackType::Engulf;
            self.xdrainenergym(mdef, spots, events);
        }
        mhm.damage = 0;
    }
}
