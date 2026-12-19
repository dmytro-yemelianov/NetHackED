//! What the handlers of card D1 share (uhitm.c): the resistance of fire,
//! cold and shock, a golem destroyed by a monster, the erosion of a body and
//! acid on a monster.

use nethacked_arena::ActorId;
use nethacked_data::mondata::{completelyrots, completelyrusts};
use nethacked_data::monsters::MonsterSpeciesId as Pm;
use nethacked_data::{MonsterDef, Prop};
use nethacked_i18n::{Element, Messages, OnFire};
use nethacked_types::{Attack, AttackType, DamageType as D};

use super::ErodeType;
use crate::events::GameEvent;
use crate::makemon::STRAT_WAITFORU;
use crate::mdeath::{KilledHow, XKILL_NOMSG};
use crate::mhitm_ad::MhitmData;
use crate::mon_types::MAttk;
use crate::monmove::lined::{M_SEEN_COLD, M_SEEN_ELEC, M_SEEN_FIRE};
use crate::world::{say, SimulationWorld};

/// What fire, cold and shock differ in: the damage type, its resistance and
/// the bit of `monstseesu`.
pub(crate) fn element(e: Element) -> (D, Prop, u32) {
    match e {
        Element::Fire => (D::Fire, Prop::FireRes, M_SEEN_FIRE),
        Element::Cold => (D::Cold, Prop::ColdRes, M_SEEN_COLD),
        Element::Elec => (D::Elec, Prop::ShockRes, M_SEEN_ELEC),
    }
}

/// C `on_fire(mptr, mattk)` (mondata.c:1411): how fire takes a monster.
// C: mondata.c on_fire
pub(crate) fn on_fire(mptr: Option<&MonsterDef>, aatyp: AttackType) -> OnFire {
    match mptr.and_then(|d| d.id) {
        Some(Pm::FLAMING_SPHERE | Pm::FIRE_VORTEX | Pm::FIRE_ELEMENTAL | Pm::SALAMANDER) => {
            OnFire::Already
        }
        Some(Pm::WATER_ELEMENTAL | Pm::FOG_CLOUD | Pm::STEAM_VORTEX) => OnFire::Boiling,
        Some(Pm::ICE_VORTEX | Pm::GLASS_GOLEM) => OnFire::Melting,
        Some(
            Pm::STONE_GOLEM
            | Pm::CLAY_GOLEM
            | Pm::GOLD_GOLEM
            | Pm::AIR_ELEMENTAL
            | Pm::EARTH_ELEMENTAL
            | Pm::DUST_VORTEX
            | Pm::ENERGY_VORTEX,
        ) => OnFire::HeatingUp,
        _ if aatyp == AttackType::Hug => OnFire::Roasted,
        _ => OnFire::OnFire,
    }
}

impl SimulationWorld {
    /// C mhitm_ad_fire, _cold and _elec: `resists_fire(mdef) ||
    /// defended(mdef, AD_FIRE)` and the like; a golem heals or slows.
    pub(crate) fn element_resisted(
        &mut self,
        mdef: ActorId,
        e: Element,
        sees: bool,
        by_monster: bool,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        let (ad, prop, _) = element(e);
        if !(self.resists_elem(mdef, prop) || self.defended(mdef, ad)) {
            return;
        }
        if sees {
            let view = self.monster_view(mdef);
            say(
                events,
                &Messages::element_spares(&view, e, by_monster, self.locale),
            );
        }
        // not modelled: shieldeff, a display effect (M8)
        self.golemeffects(mdef, ad, mhm.damage, events);
        mhm.damage = 0;
    }

    /// C's tail of a golem a monster destroys: `monkilled`, then the attacker
    /// grows up from the kill (uhitm.c:2603-2612).
    pub(crate) fn mhitm_killed(
        &mut self,
        magr: ActorId,
        mdef: ActorId,
        ad: D,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        self.monkilled(mdef, None, KilledHow::Attack(ad), events);
        mhm.done = true;
        if self.arena.actors.get(mdef).is_some_and(|m| m.hp > 0) {
            mhm.hitflags = MAttk::MISS;
            return;
        }
        let grew = self.grow_up(magr, Some(mdef), events).is_some();
        mhm.hitflags = MAttk::DEF_DIED | if grew { MAttk::MISS } else { MAttk::AGR_DIED };
    }

    /// C mhitm_ad_rust and mhitm_ad_dcay: an iron golem falls to pieces from
    /// rust, a wood or leather golem from rot; the rest have their armor
    /// eroded.
    pub(crate) fn erodes_body(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        hurt: ErodeType,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        let rot = hurt == ErodeType::Rot;
        let completely = if rot { completelyrots } else { completelyrusts };
        if magr == self.player_id {
            if self.mdat(mdef).is_some_and(completely) {
                // the life-saved case is hypothetical: life-saving doesn't work for golems
                let view = self.monster_view(mdef);
                let saved = self.mlifesaver(mdef).is_some();
                say(
                    events,
                    &Messages::falls_to_pieces(&view, saved, self.locale),
                );
                self.xkilled(mdef, XKILL_NOMSG, events);
                if !rot {
                    mhm.hitflags = mhm.hitflags | MAttk::DEF_DIED;
                }
            }
            self.erode_armor(mdef, hurt, events);
            mhm.damage = 0;
        } else if mdef == self.player_id {
            let slot = self.mattk_slot(magr, mattk);
            self.hitmsg(magr, mattk, slot, events);
            if self.arena.actors[magr].is_cancelled {
                return;
            }
            if self.youmonst_data().is_some_and(completely) {
                say(events, Messages::you_rust_or_rot(rot, self.locale));
                // not modelled: rehumanize, the polymorphed hero's form (M7)
                return;
            }
            self.erode_armor(mdef, hurt, events);
        } else if !self.arena.actors[magr].is_cancelled {
            self.erodes_body_of_monster(magr, mdef, hurt, mhm, events);
        }
    }

    /// C mhitm_ad_rust's and mhitm_ad_dcay's mhitm branch.
    fn erodes_body_of_monster(
        &mut self,
        magr: ActorId,
        mdef: ActorId,
        hurt: ErodeType,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        let (ad, completely): (D, fn(&MonsterDef) -> bool) = match hurt {
            ErodeType::Rot => (D::Decay, completelyrots),
            _ => (D::Rust, completelyrusts),
        };
        if self.mdat(mdef).is_some_and(completely) {
            // the life-saved case is hypothetical: life-saving doesn't work for golems
            if self.attack.vis && self.canseemon(&self.arena.actors[mdef]) {
                let view = self.monster_view(mdef);
                let saved = self.mlifesaver(mdef).is_some();
                say(
                    events,
                    &Messages::falls_to_pieces(&view, saved, self.locale),
                );
            }
            self.mhitm_killed(magr, mdef, ad, mhm, events);
            return;
        }
        self.erode_armor(mdef, hurt, events);
        self.arena.actors[mdef].mon.mstrategy &= !STRAT_WAITFORU;
        mhm.damage = 0;
    }

    /// C mhitm_ad_acid's mhitm branch (uhitm.c:2770-2784).
    pub(crate) fn acid_hits_monster(
        &mut self,
        magr: ActorId,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        if self.arena.actors[magr].is_cancelled {
            mhm.damage = 0;
            return;
        }
        let sees = self.attack.vis && self.canseemon(&self.arena.actors[mdef]);
        let view = self.monster_view(mdef);
        // not modelled: hliquid, a hallucinating hero's liquid (M7)
        if self.resists_elem(mdef, Prop::AcidRes) || self.defended(mdef, D::Acid) {
            if sees {
                say(
                    events,
                    &Messages::mon_covered_in_acid(&view, true, self.locale),
                );
            }
            mhm.damage = 0;
        } else if sees {
            say(
                events,
                &Messages::mon_covered_in_acid(&view, false, self.locale),
            );
            say(events, &Messages::it_burns_mon(&view, self.locale));
        }
        if self.rn2(30) == 0 {
            self.erode_armor(mdef, ErodeType::Corrode, events);
        }
        if self.rn2(6) == 0 {
            self.acid_damage(self.arena.actors[mdef].mon.mw, events);
        }
    }
}
