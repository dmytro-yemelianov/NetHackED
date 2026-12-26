//! What a hit of the hero does besides its damage: silver and blessings on
//! bare flesh, the light of an artifact, poison and confusing hands (C
//! uhitm.c, weapon.c).

use nethacked_arena::ActorId;
use nethacked_data::mondata::{amorphous, noncorporeal};
use nethacked_data::{Material, Prop, RoleId, WornMask};
use nethacked_i18n::{Messages, Seared, SilverRings};

use super::HitData;
use crate::events::GameEvent;
use crate::ray::c_oclass;
use crate::trap::parts::Part;
use crate::weapon::WeaponObj;
use crate::world::{say, SimulationWorld};
use nethacked_types::{Alignment, ItemClass};

/// C `W_RING`, both hands' rings.
const RINGS: WornMask = WornMask(WornMask::W_RINGL.0 | WornMask::W_RINGR.0);

impl SimulationWorld {
    /// C `special_dmgval(magr, mdef, armask, &silverhit)`: the extra damage of
    /// blessed or silver armor, or of the hero's silver rings, in a hit that
    /// no weapon makes, and the slots whose silver hit.
    // C: weapon.c special_dmgval
    pub(crate) fn special_dmgval(
        &mut self,
        magr: ActorId,
        mdef: ActorId,
        armask: WornMask,
    ) -> (i32, WornMask) {
        let (body, hands) = (
            [WornMask::W_ARMC, WornMask::W_ARM, WornMask::W_ARMU],
            armask.intersects(WornMask::W_ARMG | RINGS),
        );
        let worn = if body.iter().any(|m| armask.intersects(*m)) {
            (body.into_iter())
                .filter(|m| armask.intersects(*m))
                .find_map(|m| self.which_armor(magr, m).map(|o| (o, m)))
        } else if hands {
            (self.which_armor(magr, WornMask::W_ARMG)).map(|o| (o, WornMask::W_ARMG))
        } else {
            self.which_armor(magr, armask).map(|o| (o, armask))
        };
        let (mut bonus, mut silverhit) = (0, WornMask(0));
        if let Some((obj, mask)) = worn {
            let blessed = self.arena.items[obj].buc == nethacked_types::Buc::Blessed;
            if blessed && self.mon_hates_blessings(mdef) {
                bonus += self.rnd(4) as i32;
            }
            if self.material(obj) == Material::Silver && self.mon_hates_silver(mdef) {
                bonus += self.rnd(20) as i32;
                silverhit = mask;
            }
        } else if armask.intersects(RINGS) && magr == self.player_id {
            // when no gloves we check for silver rings (blessed rings ignored)
            for hand in [WornMask::W_RINGL, WornMask::W_RINGR] {
                let ring = self.worn.slot(hand).filter(|_| armask.intersects(hand));
                let silver = ring.is_some_and(|r| self.material(r) == Material::Silver);
                if silver && self.mon_hates_silver(mdef) {
                    // two silver rings don't give double silver damage
                    if silverhit.0 == 0 {
                        bonus += self.rnd(20) as i32;
                    }
                    silverhit = silverhit | hand;
                }
            }
        }
        (bonus, silverhit)
    }

    /// Whom the silver or the light sears: its name when the hero can spot
    /// it, and whether it has flesh.
    // C: part of `hmon_hitmon_msg_silver` (uhitm.c)
    fn seared(&self, mon: ActorId) -> Seared {
        let flesh = !(self.mdat(mon)).is_some_and(|d| noncorporeal(d) || amorphous(d));
        let m = self.arena.actors.get(mon);
        let whom = m.filter(|m| self.canspotmon(m)).map(|m| self.mon_nam(m));
        Seared { whom, flesh }
    }

    /// C `silver_sears(magr, mdef, silverhit)`: the hero's rings sear one
    /// that her form's body strikes; nothing for armor, or for no silver.
    // C: weapon.c silver_sears
    pub(super) fn silver_sears(
        &mut self,
        mdef: ActorId,
        silverhit: WornMask,
        events: &mut Vec<GameEvent>,
    ) {
        if !silverhit.intersects(RINGS) {
            return;
        }
        // the ring that sears, whether its description is known
        let ring = |w: &Self, hand: WornMask| {
            let worn = w.worn.slot(hand)?;
            let typ = w.otyp(worn).filter(|_| silverhit.intersects(hand));
            Some((typ, w.arena.items[worn].obj.dknown))
        };
        let (l, r) = (ring(self, WornMask::W_RINGL), ring(self, WornMask::W_RINGR));
        let typ = |r: Option<(_, bool)>| r.and_then(|r| r.0);
        let known = |r: Option<(_, bool)>| r.is_some_and(|r| r.1);
        // only a silver ring is in `silverhit`
        let silver = |r| typ(r).is_some() && known(r);
        let same = typ(l) == typ(r) && known(l) == known(r);
        let both = same || (silver(l) && silver(r));
        let rings = match (silver(l) || silver(r), both) {
            (true, both) => SilverRings::Silver { both },
            (_, true) => SilverRings::Both,
            _ if silverhit.intersects(WornMask::W_RINGL) => SilverRings::Left,
            _ => SilverRings::Right,
        };
        let whom = self.mon_nam(&self.arena.actors[mdef]);
        say(
            events,
            &Messages::silver_rings_sear(rings, &whom, self.locale),
        );
    }

    /// C `hmon_hitmon_msg_silver`: "Your silver saber sears the imp's flesh!"
    // C: uhitm.c hmon_hitmon_msg_silver
    pub(super) fn hmon_hitmon_msg_silver(
        &mut self,
        hmd: &HitData,
        mon: ActorId,
        events: &mut Vec<GameEvent>,
    ) {
        let whom = self.seared(mon);
        let line = match (hmd.barehand_silver_rings, hmd.silverobj) {
            (true, _) => Messages::silver_ring_sears(&whom, self.locale),
            (_, true) => Messages::your_silver_sears(&hmd.saved_oname, &whom, self.locale),
            (..) => Messages::your_silver_sears("", &whom, self.locale),
        };
        say(events, &line);
    }

    /// C `hmon_hitmon_msg_lightobj`: "Sunsword's radiance penetrates deep into
    /// the gremlin's flesh!"
    // C: uhitm.c hmon_hitmon_msg_lightobj
    pub(super) fn hmon_hitmon_msg_lightobj(
        &mut self,
        hmd: &HitData,
        mon: ActorId,
        events: &mut Vec<GameEvent>,
    ) {
        let whom = self.seared(mon);
        let line = Messages::radiance_penetrates(&hmd.saved_oname, &whom, self.locale);
        say(events, &line);
    }

    /// C `hmon_hitmon_poison`: a poisoned weapon costs a Samurai's honor and a
    /// lawful hero's conscience, may lose its poison, and hurts or kills.
    // C: uhitm.c hmon_hitmon_poison
    pub(super) fn hmon_hitmon_poison(
        &mut self,
        hmd: &mut HitData,
        mon: ActorId,
        obj: &WeaponObj,
        events: &mut Vec<GameEvent>,
    ) {
        let nopoison = 10u32.saturating_sub(obj.owt / 10).max(2);
        let align = self.hero_alignment();
        if self.role_is(RoleId::Samurai) {
            say(events, Messages::dishonorably_poison(self.locale));
            self.adjalign_now(match align {
                Alignment::Lawful => -1,
                Alignment::Neutral | Alignment::Unaligned => 0,
                Alignment::Chaotic => 1,
            });
        } else if align == Alignment::Lawful && self.alignment_record > -10 {
            say(events, Messages::evil_coward(self.locale));
            self.adjalign_now(-1);
        }
        if !self.permapoisoned(obj.id) && self.rn2(nopoison) == 0 {
            // remove poison now in case obj ends up in a bones file
            self.arena.items[obj.id].poisoned = false;
            // defer "obj is no longer poisoned" until after hit message
            hmd.unpoisonmsg = true;
        }
        if self.resists_elem(mon, Prop::PoisonRes) {
            hmd.needpoismsg = true;
        } else if self.rn2(10) != 0 {
            hmd.dmg += self.rnd(6) as i32;
        } else {
            hmd.poiskilled = true;
        }
    }

    /// The branch of `hmon_hitmon` for hands that glow: `mon` may get
    /// confused.
    // C: uhitm.c hmon_hitmon
    pub(super) fn hands_confuse(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        self.nohandglow(mon, events);
        let spbook = c_oclass(ItemClass::Spellbook);
        if self.arena.actors[mon].mon.mconf || self.resist(mon, spbook, 0, 0, events) {
            return;
        }
        self.arena.actors[mon].mon.mconf = true;
        let m = &self.arena.actors[mon];
        if !m.mon.mstun && !self.mon_helpless(mon) && self.canseemon(m) {
            let line = Messages::appears_confused(&self.monster_view(mon), self.locale);
            say(events, &line);
        }
    }

    /// C `nohandglow(mon)`: one of the hits that confuse is used up.
    // C: uhitm.c nohandglow
    fn nohandglow(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        if self.hero.umconf == 0 || self.arena.actors[mon].mon.mconf {
            return;
        }
        // C Invisible: Invis && !See_invis
        let felt = self.blind() || self.invisible();
        let hand = self.body_part(self.player_id, Part::Hand);
        let last = self.hero.umconf == 1;
        say(
            events,
            &Messages::hands_stop_glowing(hand, last, felt, self.locale),
        );
        self.hero.umconf -= 1;
    }
}
