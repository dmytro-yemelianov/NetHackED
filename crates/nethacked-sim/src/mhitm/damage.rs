//! The damage of a monster's blow at another, and the monster that explodes
//! at another (C mhitm.c `mdamagem`, `attk_protection`, `explmm`).

use nethacked_arena::{ActorId, ItemId};
use nethacked_data::mondata::{slimeproof, touch_petrifies};
use nethacked_data::{MonsterSpeciesId as M, Prop, WornMask};
use nethacked_i18n::Messages;
use nethacked_types::{Attack, AttackType as At, DamageType as Ad};

use crate::events::GameEvent;
use crate::mdeath::{KilledHow, NC_SHOW_MSG};
use crate::mhitm_ad::MhitmData;
use crate::mkobj::species::Mndx;
use crate::mon_types::MAttk;
use crate::monmove::aggress::zombie_form;
use crate::world::{say, SimulationWorld};

/// C `attk_protection(aatyp)`: the armour a monster needs to touch a
/// petrifying monster with this attack safely; `!0` when it needs none, `0`
/// when nothing protects it. The caller counts a wielded weapon as gloves.
// C: mhitm.c attk_protection
pub(crate) fn attk_protection(aatyp: At) -> u32 {
    match aatyp {
        // special case; no defense needed
        At::Passive | At::Spit | At::Explode | At::Boom | At::Gaze | At::Breath | At::Magic => !0,
        // caller needs to check for weapon
        At::Claw | At::Touch | At::Weapon => WornMask::W_ARMG.0,
        At::Kick => WornMask::W_ARMF.0,
        At::Butt => WornMask::W_ARMH.0,
        // attacker needs both to be protected
        At::Hug => WornMask::W_ARMC.0 | WornMask::W_ARMG.0,
        // no defense available
        _ => 0,
    }
}

impl SimulationWorld {
    /// C `mdamagem(magr, mdef, mattk, mwep, dieroll)`: the damage of a blow
    /// that landed: a bare touch of a cockatrice stones the attacker; the
    /// handler of the damage type; the hit points; the death of the defender
    /// and what the killer gains. `M_ATTK_*` bits.
    // C: mhitm.c mdamagem
    pub fn mdamagem(
        &mut self,
        magr: ActorId,
        mdef: ActorId,
        mattk: &Attack,
        mwep: Option<ItemId>,
        dieroll: i32,
        events: &mut Vec<GameEvent>,
    ) -> MAttk {
        let pd = self.monsndx(mdef); // C pd = mdef->data, the form before the blow
        let mut mhm = MhitmData {
            damage: self.d(u32::from(mattk.n), u32::from(mattk.d)) as i32,
            hitflags: MAttk::MISS,
            permdmg: false,
            specialdmg: 0,
            dieroll,
            done: false,
        };
        if let Some(res) = self.mdamagem_stoned(magr, mdef, mattk, mwep, events) {
            return res;
        }
        self.mhitm_adtyping(magr, mattk, mdef, &mut mhm, events);
        let wielding = self.arena.actors[magr].mon.mw.is_some();
        if self.mhitm_knockback(magr, mdef, mattk, &mut mhm.hitflags, wielding, events)
            && (mhm.hitflags.contains(MAttk::DEF_DIED)
                || mhm.hitflags.contains(MAttk::HIT)
                || self.arena.actors[mdef].mon.mstate != 0)
        {
            return mhm.hitflags;
        }
        if mhm.done || mhm.damage == 0 {
            return mhm.hitflags;
        }
        let d = &mut self.arena.actors[mdef];
        let mhp = i64::from(d.hp) - i64::from(mhm.damage);
        d.hp = mhp.clamp(0, i64::from(u32::MAX)) as u32;
        if mhp >= 1 {
            return match mhm.hitflags == MAttk::AGR_DIED {
                true => MAttk::AGR_DIED,
                false => MAttk::HIT,
            };
        }
        self.mdamagem_kills((magr, mdef), pd, (mattk, mwep), mhm.hitflags, events)
    }

    /// C mdamagem: touching a petrifying monster (or digesting Medusa)
    /// without the armour `attk_protection` asks for turns the attacker to
    /// stone; `Some` with what `mdamagem` returns then.
    // C: mhitm.c mdamagem
    fn mdamagem_stoned(
        &mut self,
        magr: ActorId,
        mdef: ActorId,
        mattk: &Attack,
        mwep: Option<ItemId>,
        events: &mut Vec<GameEvent>,
    ) -> Option<MAttk> {
        let pd = self.mdat(mdef);
        let medusa = mattk.ad == Ad::Digest && pd.and_then(|d| d.id) == Some(M::MEDUSA);
        if !(pd.is_some_and(touch_petrifies) || medusa) || self.resists_elem(magr, Prop::StoneRes) {
            return None;
        }
        let protector = attk_protection(mattk.at);
        let mut wornitems = self.arena.actors[magr].mon.misc_worn_check;
        // a wielded weapon gives the same protection as gloves here
        if mwep.is_some() {
            wornitems |= WornMask::W_ARMG.0;
        }
        if protector != 0 && (protector == !0 || wornitems & protector == protector) {
            return None;
        }
        if self.poly_when_stoned(magr) {
            self.mon_to_stone(magr, events);
            return Some(MAttk::HIT); // no damage during the polymorph
        }
        if self.attack.vis && self.canspotmon(&self.arena.actors[magr]) {
            let line = Messages::mon_turns_to_stone(&self.monster_view(magr), self.locale);
            say(events, &line);
        }
        self.monstone(magr, events);
        if !self.deadmonster(magr) {
            return Some(MAttk::HIT); // lifesaved
        }
        if self.arena.actors[magr].tameness > 0 && !self.attack.vis {
            say(events, Messages::peculiarly_sad_feeling(self.locale));
        }
        Some(MAttk::AGR_DIED)
    }

    /// C mdamagem: the defender is below one hit point. It dies by
    /// `monkilled`, as a zombie's victim or a troll Trollsbane slew; the
    /// killer grows up, after it digested it. `pd` is its form before the
    /// blow, which `mondead` may have changed back to its own.
    // C: mhitm.c mdamagem
    fn mdamagem_kills(
        &mut self,
        (magr, mdef): (ActorId, ActorId),
        pd: Option<Mndx>,
        (mattk, mwep): (&Attack, Option<ItemId>),
        hitflags: MAttk,
        events: &mut Vec<GameEvent>,
    ) -> MAttk {
        if self.m_at(self.arena.actors[mdef].coord) == Some(magr) {
            // see gulpmm(): the defender is put back on its square
            self.attack.off_map = Some(magr);
        }
        let pd_def = pd.and_then(|i| self.ruleset.monsters.get(i)).cloned();
        if matches!(mattk.at, At::Weapon | At::Claw) {
            // C troll_baned: mlet == S_TROLL and the weapon is Trollsbane
            let trollsbane = mwep.is_some_and(|w| {
                self.arena.items[w].artifact_id.as_deref() == Some("ART_TROLLSBANE")
            });
            self.attack.mkcorpstat_norevive =
                pd_def.as_ref().is_some_and(|d| d.glyph == 'T') && trollsbane;
        }
        self.attack.zombify = mwep.is_none()
            && self.zombie_maker(magr)
            && matches!(mattk.at, At::Touch | At::Claw | At::Bite)
            && pd_def.as_ref().and_then(zombie_form).is_some();
        self.monkilled(mdef, Some(""), KilledHow::Attack(mattk.ad), events);
        self.attack.zombify = false;
        self.attack.mkcorpstat_norevive = false;
        if !self.deadmonster(mdef) {
            return hitflags; // mdef lifesaved
        }
        if hitflags == MAttk::AGR_DIED {
            return MAttk::DEF_DIED | MAttk::AGR_DIED;
        }
        if mattk.ad == Ad::Digest {
            if let Some(res) = self.mdamagem_digests(magr, mdef, pd, events) {
                return res;
            }
        }
        match self.grow_up(magr, Some(mdef), events) {
            Some(_) => MAttk::DEF_DIED,
            None => MAttk::DEF_DIED | MAttk::AGR_DIED,
        }
    }

    /// C mdamagem, `AD_DGST`: what the engulfer gets of the one it
    /// digested, after `monkilled` for the order of the lines; `Some` for a
    /// wraith, which it grows up on but once.
    // C: mhitm.c mdamagem
    fn mdamagem_digests(
        &mut self,
        magr: ActorId,
        mdef: ActorId,
        pd: Option<Mndx>,
        events: &mut Vec<GameEvent>,
    ) -> Option<MAttk> {
        let pd_id = pd
            .and_then(|i| self.ruleset.monsters.get(i))
            .and_then(|d| d.id);
        let slimeproof_a = self.mdat(magr).is_some_and(slimeproof);
        if self.arena.actors[mdef].mon.cham.is_some() {
            self.newcham(magr, None, NC_SHOW_MSG, true, events);
        } else if pd_id == Some(M::GREEN_SLIME) && !slimeproof_a {
            let slime = self.species_index(M::GREEN_SLIME);
            self.newcham(magr, slime, NC_SHOW_MSG, true, events);
        } else if pd_id == Some(M::WRAITH) {
            self.grow_up(magr, None, events);
            // don't grow up twice
            let died = self.deadmonster(magr);
            return Some(MAttk::DEF_DIED | if died { MAttk::AGR_DIED } else { MAttk::MISS });
        } else if pd_id == Some(M::NURSE) {
            let max = self.arena.actors[magr].max_hp as i32;
            self.healmon(magr, max, 0);
        }
        if let Some(corpse) = pd {
            self.mon_givit(magr, corpse, events);
        }
        None
    }

    /// C `explmm(magr, mdef, mattk)`: `magr` explodes at `mdef`; a cancelled
    /// one does not. It dies of it unless an amulet saves it.
    // not modelled: the leash that falls slack (mleashed, M7)
    // C: mhitm.c explmm
    pub fn explmm(
        &mut self,
        magr: ActorId,
        mdef: ActorId,
        mattk: &Attack,
        events: &mut Vec<GameEvent>,
    ) -> MAttk {
        if self.arena.actors[magr].is_cancelled {
            return MAttk::MISS;
        }
        if self.cansee(self.arena.actors[magr].coord) {
            say(
                events,
                &Messages::mon_explodes(&self.monster_view(magr), self.locale),
            );
        } else {
            self.noises(magr, mattk, events);
        }
        let mut result = match mattk.ad {
            // the explosions that make an explosion
            Ad::Fire | Ad::Cold | Ad::Elec => {
                self.mon_explodes(magr, mattk, events);
                // AGR_DIED unconditionally; life saving is counted below
                let def_died = self.deadmonster(mdef);
                MAttk::AGR_DIED
                    | if def_died {
                        MAttk::DEF_DIED
                    } else {
                        MAttk::MISS
                    }
            }
            _ => self.mdamagem(magr, mdef, mattk, None, 0, events),
        };
        // kill off the aggressor if it didn't die
        if !result.contains(MAttk::AGR_DIED) {
            self.mondead(magr, events);
            if !self.deadmonster(magr) {
                return result; // life saved
            }
            result = result | MAttk::AGR_DIED;
        }
        // given even when it was seen
        if self.arena.actors[magr].tameness > 0 {
            say(events, Messages::melancholy_feeling(self.locale));
        }
        result
    }
}
