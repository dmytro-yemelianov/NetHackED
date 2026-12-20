//! The helpers that the handlers of several lanes call (card H0): C mhitu.c
//! `hitmsg`, `mswings_verb`, `u_slip_free`, `mdamageu`; uhitm.c
//! `mhitm_mgc_atk_negated`; mhitm.c `slept_monst`, `xdrainenergym`; and the
//! seen resistances of mondata.c (`cvt_prop_to_mseenres`, `monstseesu`,
//! `monstunseesu`) with monst.h's `monstunseesu_prop`. `magic_negation` is in
//! `worn/ac.rs`, `cvt_adtyp_to_mseenres` and the `M_SEEN_*` bits in
//! `monmove/lined.rs`.

use nethacked_arena::{ActorId, ItemId};
use nethacked_data::mondata::thick_skinned;
use nethacked_data::{item_skill_id, objclass_of, ItemKindId as K, Prop};
use nethacked_i18n::{HitVerb, Messages, Smile, SwingVerb};
use nethacked_types::{Attack, AttackType, Buc, DamageType, Skill};

use crate::attack_state::AttackSlot;
use crate::end::EndHow;
use crate::events::GameEvent;
use crate::mdeath::sticks;
use crate::mgear::species::attacktype;
use crate::monmove::lined::{
    M_SEEN_ACID, M_SEEN_COLD, M_SEEN_DISINT, M_SEEN_ELEC, M_SEEN_FIRE, M_SEEN_MAGR, M_SEEN_NOTHING,
    M_SEEN_POISON, M_SEEN_REFL, M_SEEN_SLEEP,
};
use crate::world::{say, SimulationWorld};

/// C `PIERCE` (objclass.h:79), the bit of `oc_dir` of a piercing weapon.
const PIERCE: u8 = 1;

/// C `cvt_prop_to_mseenres(prop)`: the seen resistance of a property.
// C: mondata.c cvt_prop_to_mseenres
pub fn cvt_prop_to_mseenres(prop: Prop) -> u32 {
    match prop {
        Prop::Antimagic => M_SEEN_MAGR,
        Prop::FireRes => M_SEEN_FIRE,
        Prop::ColdRes => M_SEEN_COLD,
        Prop::SleepRes => M_SEEN_SLEEP,
        Prop::DisintRes => M_SEEN_DISINT,
        Prop::PoisonRes => M_SEEN_POISON,
        Prop::ShockRes => M_SEEN_ELEC,
        Prop::AcidRes => M_SEEN_ACID,
        Prop::Reflecting => M_SEEN_REFL,
        _ => M_SEEN_NOTHING,
    }
}

/// C `hitmsg`'s verb of `aatyp` (mhitu.c:43-71).
fn hit_verb(aatyp: AttackType) -> HitVerb {
    match aatyp {
        AttackType::Bite => HitVerb::Bites,
        AttackType::Kick => HitVerb::Kicks,
        AttackType::Sting => HitVerb::Stings,
        AttackType::Butt => HitVerb::Butts,
        AttackType::Touch => HitVerb::TouchesYou,
        AttackType::Tentacle => HitVerb::Tentacles,
        AttackType::Explode | AttackType::Boom => HitVerb::Explodes,
        _ => HitVerb::Hits,
    }
}

impl SimulationWorld {
    /// C `hitmsg(mtmp, mattk)`: the line of a monster's hit on the hero; a
    /// seducer that is neither cancelled nor tired smiles instead. `slot` is
    /// where `mattk` sits in the monster's attacks (C's pointer into
    /// `mattk[]`) in its current form; `None` takes the attack `mattacku`
    /// has under way (`hitmsg_cur`), which is `None` for one that `getmattk`
    /// copied into its buffer: that one is never the slot after the last one.
    // C: mhitu.c hitmsg
    pub fn hitmsg(
        &mut self,
        mtmp: ActorId,
        mattk: &Attack,
        slot: Option<usize>,
        events: &mut Vec<GameEvent>,
    ) {
        let here = match slot {
            Some(slot) => self.monsndx(mtmp).map(|form| AttackSlot { form, slot }),
            None => self.attack.hitmsg_cur,
        };
        let view = self.monster_view(mtmp);
        let compat = self.could_seduce(mtmp, self.player_id, Some(mattk));
        let m = &self.arena.actors[mtmp];
        let m_id = m.mon.m_id;
        if compat != 0 && !m.is_cancelled && m.mspec_used == 0 {
            let how = match (self.blind(), self.h_or_e(Prop::Deaf)) {
                (false, _) => Smile::SmilesAt,
                (true, false) => Smile::TalksTo,
                (true, true) => Smile::Touches,
            };
            say(
                events,
                &Messages::seducer_hits(&view, how, compat == 2, self.locale),
            );
        } else {
            let verb = hit_verb(mattk.at);
            let thick =
                mattk.at == AttackType::Kick && self.youmonst_data().is_some_and(thick_skinned);
            // if a monster hits more than once with similar attack, say so
            let again = self.attack.hitmsg_mid == m_id
                && self.attack.hitmsg_prev.is_some_and(|(prev, prev_at)| {
                    here == Some(AttackSlot {
                        slot: prev.slot + 1,
                        ..prev
                    }) && mattk.at == prev_at
                });
            say(
                events,
                &Messages::monster_hits(&view, verb, again, thick, self.locale),
            );
        }
        self.attack.hitmsg_mid = m_id;
        self.attack.hitmsg_prev = here.map(|h| (h, mattk.at));
    }

    /// C `mswings_verb(mwep, bash)`: how a monster strikes with `mwep`; a
    /// weapon that both pierces and does more draws `rn2(2)` for a thrust.
    // C: mhitu.c mswings_verb
    pub fn mswings_verb(&mut self, mwep: ItemId, bash: bool) -> SwingVerb {
        let otyp = self.otyp(mwep);
        let wet_towel = otyp == Some(K::TOWEL) && self.arena.items[mwep].enchantment > 0;
        let whip = matches!(otyp.and_then(item_skill_id), Some((Skill::Whip, false)));
        let lash = whip || wet_towel;
        let dir = otyp.map_or(0, |o| objclass_of(o).dir);
        let thrust = dir & PIERCE != 0 && (dir & !PIERCE == 0 || self.rn2(2) == 0);
        match () {
            _ if bash => SwingVerb::BashesWith,
            _ if lash => SwingVerb::Lashes,
            _ if thrust => SwingVerb::Thrusts,
            _ => SwingVerb::Swings,
        }
    }

    /// C `mhitm_mgc_atk_negated(magr, mdef, verbosely)`: the special
    /// damage of the attack is thwarted, always by a cancelled monster, else
    /// when `rn2(10) < 3 * magic_negation(mdef)`.
    // C: uhitm.c mhitm_mgc_atk_negated
    pub fn mhitm_mgc_atk_negated(
        &mut self,
        magr: ActorId,
        mdef: ActorId,
        verbosely: bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        if magr != self.player_id && self.arena.actors[magr].is_cancelled {
            return true;
        }
        let armpro = self.magic_negation(mdef);
        let negated = self.rn2(10) < 3 * armpro;
        if !negated {
            return false;
        }
        if verbosely {
            if mdef == self.player_id {
                say(events, Messages::avoid_harm(self.locale));
            } else if self.attack.vis && self.canseemon(&self.arena.actors[mdef]) {
                let line = Messages::avoids_harm(&self.monster_view(mdef), self.locale);
                say(events, &line);
            }
        }
        true
    }

    /// C `u_slip_free(mtmp, mattk)`: a grab slips off the hero's greased
    /// or oilskin cloak (else suit, else shirt; the helmet for a brain
    /// drain); a cursed one holds a third of the time.
    // C: mhitu.c u_slip_free
    pub fn u_slip_free(
        &mut self,
        mtmp: ActorId,
        mattk: &Attack,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        if mattk.at == AttackType::Engulf {
            return false;
        }
        let mut obj = self.worn.uarmc.or(self.worn.uarm);
        if obj.is_none() {
            obj = self.worn.uarmu;
        }
        if mattk.ad == DamageType::DrainInt {
            obj = self.worn.uarmh;
        }
        let Some(obj) = obj else { return false };
        let greased = self.arena.items[obj].obj.greased;
        let cursed = self.arena.items[obj].buc == Buc::Cursed;
        let otyp = self.otyp(obj);
        if !(greased || otyp == Some(K::OILSKIN_CLOAK)) || (cursed && self.rn2(3) == 0) {
            return false;
        }
        // avoid "slippery slippery cloak" for an undiscovered oilskin cloak
        let what = match greased || otyp.is_some_and(|o| self.oc_name_known(o)) {
            true => self.xname(obj),
            false => self.cloak_simple_name(Some(obj)).to_string(),
        };
        let wrap = mattk.ad == DamageType::Wrap;
        let view = self.monster_view(mtmp);
        say(
            events,
            &Messages::slips_free(&view, wrap, greased, &what, self.locale),
        );
        if greased && self.rn2(2) == 0 {
            say(events, Messages::grease_wears_off(self.locale));
            self.arena.items[obj].obj.greased = false;
            // not modelled: update_inventory, frontends draw every step (M3)
        }
        true
    }

    /// C `mdamageu(mtmp, n)`: `n` hit points off the hero, or off her
    /// polymorphed form (which ends below 1); at 0 she dies by `mtmp`.
    // C: mhitu.c mdamageu
    pub fn mdamageu(&mut self, mtmp: ActorId, n: i32, events: &mut Vec<GameEvent>) {
        // not modelled: impossible("mdamageu for negative damage? (%d)") (none)
        let n = n.max(0);
        // not modelled: disp.botl, the status line is drawn every step (M3)
        // not modelled: showdamage(n), iflags.showdamage is an option the engine has not (M3)

        // u.mh -= n, or u.uhp -= n: damage_hero
        // not modelled: rehumanize() below 1; damage_hero reverts her form
        // its own way, and rehumanize comes with polymorph (M7)
        let died = self.damage_hero(n, events);
        let p = &mut self.arena.actors[self.player_id];
        p.hp = p.hp.min(p.max_hp); // u.mh > u.mhmax, u.uhp > u.uhpmax
        Self::sync_hero_form_from_actor(&mut self.hero, p);
        if died {
            // not modelled: rehumanize's own deaths (Unchanging, an unhealthy old form) (M7)
            let mon = self.arena.actors[mtmp].clone();
            self.done_in_by(&mon, EndHow::Died, events);
        }
    }

    /// C `slept_monst(mon)`: the monster that holds the hero fell asleep
    /// or was paralysed, and lets her go.
    // C: mhitm.c slept_monst
    pub fn slept_monst(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        let you_stick = self.youmonst_data().is_some_and(sticks);
        let holds = self.plight.ustuck == Some(mon) && !you_stick && !self.plight.uswallow;
        if self.mon_helpless(mon) && holds {
            say(
                events,
                &Messages::grip_relaxes(&self.monster_view(mon), self.locale),
            );
            self.unstuck(mon, events);
        }
    }

    /// C `xdrainenergym(mon, givemsg)`: a caster or breather loses its
    /// energy, `d(2,2)` more turns before its next spell or breath.
    // C: mhitm.c xdrainenergym
    pub fn xdrainenergym(&mut self, mon: ActorId, givemsg: bool, events: &mut Vec<GameEvent>) {
        let data = self.mon_data(mon);
        let casts = data
            .is_some_and(|d| attacktype(d, AttackType::Magic) || attacktype(d, AttackType::Breath));
        if self.arena.actors[mon].mspec_used < 20 && casts {
            self.arena.actors[mon].mspec_used += self.d(2, 2) as u8;
            if givemsg {
                say(
                    events,
                    &Messages::seems_lethargic(&self.monster_view(mon), self.locale),
                );
            }
        }
    }

    /// C `monstseesu(seenres)`: every monster that sees the hero now knows
    /// she resists `seenres`.
    // C: mondata.c monstseesu
    pub fn monstseesu(&mut self, seenres: u32) {
        if seenres == M_SEEN_NOTHING || self.plight.uswallow {
            return;
        }
        for mtmp in self.fmon() {
            if self.arena.actors[mtmp].hp > 0 && self.m_canseeu(mtmp) {
                self.arena.actors[mtmp].mon.seen_resistance |= seenres; // m_setseenres
            }
        }
    }

    /// C `monstunseesu(seenres)`: every monster that sees the hero forgets
    /// that she resists `seenres`.
    // C: mondata.c monstunseesu
    pub fn monstunseesu(&mut self, seenres: u32) {
        if seenres == M_SEEN_NOTHING || self.plight.uswallow {
            return;
        }
        for mtmp in self.fmon() {
            if self.arena.actors[mtmp].hp > 0 && self.m_canseeu(mtmp) {
                self.arena.actors[mtmp].mon.seen_resistance &= !seenres; // m_clearseenres
            }
        }
    }

    /// C `monstunseesu_prop(prop)` (monst.h:94): the hero lost what gave
    /// her `prop`; the monsters that see it will try that attack again.
    pub fn monstunseesu_prop(&mut self, prop: Prop) {
        self.monstunseesu(cvt_prop_to_mseenres(prop));
    }
}
