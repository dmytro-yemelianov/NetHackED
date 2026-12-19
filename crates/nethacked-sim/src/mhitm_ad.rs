//! C's `mhitm_ad_*` handlers (uhitm.c), one file for each card that fills them,
//! and the dispatch `mhitm_adtyping` (uhitm.c:4782).

use nethacked_arena::ActorId;
use nethacked_types::{Attack, DamageType as D};

use crate::events::GameEvent;
use crate::mon_types::MAttk;
use crate::world::SimulationWorld;

mod body;
mod elements;
mod engulf;
mod phys;
pub mod shared;
mod theft;
mod touch;
mod were;

/// C `struct mhitm_data` (monattk.h:94): what a handler works out for a hit.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MhitmData {
    /// `damage`.
    pub damage: i32,
    /// `hitflags`: the `M_ATTK_*` bits.
    pub hitflags: MAttk,
    /// `done`: the attacker is done, no more of its attacks.
    pub done: bool,
    /// `permdmg`: damage that lowers the maximum.
    pub permdmg: bool,
    /// `specialdmg`: the damage of a special effect.
    pub specialdmg: i32,
    /// `dieroll`.
    pub dieroll: i32,
}

impl SimulationWorld {
    /// C `mhitm_adtyping(magr, mattk, mdef, mhm)` (uhitm.c:4782): the handler of the attack's damage type.
    /// `AD_SITM` goes to the seducer's, `AD_DRDX` and `AD_DRCO` to the poison's; `AD_MAGM`, `AD_DISN`,
    /// `AD_SPC1`, `AD_SPC2`, `AD_CLRC`, `AD_SPEL` and `AD_RBRE` (and the engine's `Cancel`) leave `damage` at 0.
    // C: uhitm.c mhitm_adtyping
    pub fn mhitm_adtyping(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        match mattk.ad {
            D::Stun => self.mhitm_ad_stun(magr, mattk, mdef, mhm, events),
            D::Legs => self.mhitm_ad_legs(magr, mattk, mdef, mhm, events),
            D::Lycanthropy => self.mhitm_ad_were(magr, mattk, mdef, mhm, events),
            D::Heal => self.mhitm_ad_heal(magr, mattk, mdef, mhm, events),
            D::Phys => self.mhitm_ad_phys(magr, mattk, mdef, mhm, events),
            D::Fire => self.mhitm_ad_fire(magr, mattk, mdef, mhm, events),
            D::Cold => self.mhitm_ad_cold(magr, mattk, mdef, mhm, events),
            D::Elec => self.mhitm_ad_elec(magr, mattk, mdef, mhm, events),
            D::Acid => self.mhitm_ad_acid(magr, mattk, mdef, mhm, events),
            D::Stone => self.mhitm_ad_ston(magr, mattk, mdef, mhm, events),
            D::SeduceSex => self.mhitm_ad_ssex(magr, mattk, mdef, mhm, events),
            D::StealItem | D::Seduce => self.mhitm_ad_sedu(magr, mattk, mdef, mhm, events),
            D::StealGold => self.mhitm_ad_sgld(magr, mattk, mdef, mhm, events),
            D::Teleport => self.mhitm_ad_tlpt(magr, mattk, mdef, mhm, events),
            D::Blind => self.mhitm_ad_blnd(magr, mattk, mdef, mhm, events),
            D::Curse => self.mhitm_ad_curs(magr, mattk, mdef, mhm, events),
            D::DrainLife => self.mhitm_ad_drli(magr, mattk, mdef, mhm, events),
            D::Rust => self.mhitm_ad_rust(magr, mattk, mdef, mhm, events),
            D::Corrode => self.mhitm_ad_corr(magr, mattk, mdef, mhm, events),
            D::Decay => self.mhitm_ad_dcay(magr, mattk, mdef, mhm, events),
            D::DrainEnergy => self.mhitm_ad_dren(magr, mattk, mdef, mhm, events),
            D::DrainStr | D::DrainDex | D::DrainCon => {
                self.mhitm_ad_drst(magr, mattk, mdef, mhm, events)
            }
            D::DrainInt => self.mhitm_ad_drin(magr, mattk, mdef, mhm, events),
            D::Sticky => self.mhitm_ad_stck(magr, mattk, mdef, mhm, events),
            D::Wrap => self.mhitm_ad_wrap(magr, mattk, mdef, mhm, events),
            D::Paralyze => self.mhitm_ad_plys(magr, mattk, mdef, mhm, events),
            D::Sleep => self.mhitm_ad_slee(magr, mattk, mdef, mhm, events),
            D::Slime => self.mhitm_ad_slim(magr, mattk, mdef, mhm, events),
            D::Disenchant => self.mhitm_ad_ench(magr, mattk, mdef, mhm, events),
            D::Slow => self.mhitm_ad_slow(magr, mattk, mdef, mhm, events),
            D::Confuse => self.mhitm_ad_conf(magr, mattk, mdef, mhm, events),
            D::Polymorph => self.mhitm_ad_poly(magr, mattk, mdef, mhm, events),
            D::Disease => self.mhitm_ad_dise(magr, mattk, mdef, mhm, events),
            D::StealAmulet => self.mhitm_ad_samu(magr, mattk, mdef, mhm, events),
            D::Death => self.mhitm_ad_deth(magr, mattk, mdef, mhm, events),
            D::Pestilence => self.mhitm_ad_pest(magr, mattk, mdef, mhm, events),
            D::Famine => self.mhitm_ad_famn(magr, mattk, mdef, mhm, events),
            D::Digest => self.mhitm_ad_dgst(magr, mattk, mdef, mhm, events),
            D::Hallucinate => self.mhitm_ad_halu(magr, mattk, mdef, mhm, events),
            _ => mhm.damage = 0, // C's default
        }
    }

    /// What every handler stub does until its card fills it: on the hero, C's `hitmsg` where the
    /// handler opens with it, then today's `hero_ad_effect` of the type (its damage in
    /// `mhm.damage`, its `attacker_done` in `mhm.done`); on a monster, nothing.
    pub(crate) fn todays_handler(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        let Some(attacker) = self.arena.actors.get(magr).cloned() else {
            return;
        };
        if mdef != self.player_id {
            return;
        }
        // the handlers whose C mhitu branch has its own lines (uhitm.c)
        let own_lines = matches!(
            mattk.ad,
            D::Blind
                | D::Wrap
                | D::Famine
                | D::Pestilence
                | D::Death
                | D::Hallucinate
                | D::Legs
                | D::Digest
                | D::Seduce
                | D::SeduceSex
                | D::StealItem
                | D::Heal
        );
        if !own_lines {
            self.hitmsg(magr, mattk, None, events); // C: uhitm.c mhitm_ad_*
        }
        let dmg = mhm.damage.max(0) as u32;
        let effect = self.hero_ad_effect(&attacker, magr, mattk, dmg, events);
        mhm.damage = effect.damage as i32;
        mhm.done = effect.attacker_done;
    }
}
