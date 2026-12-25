//! A monster swallows the hero (C mhitu.c `gulpmu`): she is taken in, hurt
//! by what holds her each turn, and let out when its time runs out.

use nethacked_arena::ActorId;
use nethacked_data::mondata::{
    amorphous, amphibious, digests, enfolds, flaming, is_animal, is_whirly, touch_petrifies,
    unsolid,
};
use nethacked_data::Prop;
use nethacked_data::{ItemKindId as K, MonsterSize, MonsterSpeciesId as Pm};
use nethacked_i18n::monnam::{mon_nam, some_monnam_cap};
use nethacked_i18n::{EngulfLine, LeashLine, Messages, Plucks};
use nethacked_types::{Attack, DamageType};

use crate::attributes::Attr;
use crate::polyself::{AD_COLD, AD_ELEC, AD_FIRE};

use super::engulfer_kind;
use crate::events::GameEvent;
use crate::mon_types::MAttk;
use crate::monmove::lined::{M_SEEN_ACID, M_SEEN_COLD, M_SEEN_ELEC, M_SEEN_FIRE};
use crate::mtravel::is_pit;
use crate::sight::UTrapType;
use crate::steed::Dismount;
use crate::world::{maybe_half_phys, say, SimulationWorld};

impl SimulationWorld {
    /// C `gulpmu(mtmp, mattk)`: `mon` swallows the hero, or hurts her when
    /// it already holds her.
    // C: mhitu.c gulpmu
    pub fn gulpmu(&mut self, mon: ActorId, mattk: &Attack, events: &mut Vec<GameEvent>) -> MAttk {
        let tmp = self.d(u32::from(mattk.n), u32::from(mattk.d)) as i32;
        if !self.plight.uswallow {
            if let Some(ret) = self.gulp_swallow(mon, mattk, events) {
                return ret;
            }
        }
        if self.plight.ustuck != Some(mon) {
            return MAttk::MISS;
        }
        self.bc_go_with_engulfer(mon);
        if self.plight.uswldtim > 0 {
            self.plight.uswldtim -= 1;
        }
        let (mut tmp, physical_damage) = self.gulp_damage(mon, mattk, tmp, events);
        if physical_damage {
            // Mitigation by armor class
            let uac = self.arena.actors[self.player_id].ac;
            if uac < 0 {
                tmp -= self.rnd(uac.unsigned_abs()) as i32;
            }
            if tmp < 0 {
                tmp = 1;
            }
            tmp = maybe_half_phys(tmp, self.half_physical_damage());
        }
        self.attack.mswallower = Some(mon); // match gulpmu() above
        self.mdamageu(mon, tmp, events);
        self.attack.mswallower = None;
        if tmp != 0 {
            self.stop_occupation(events);
        }
        self.gulp_let_out(mon, events);
        MAttk::HIT
    }

    /// The first part of C `gulpmu`, for a hero not yet swallowed: `Some`
    /// of what `gulpmu` answers when she is not, `None` when she is.
    // not modelled: swallowed(1), newsym (M8)
    // C: part of mhitu.c gulpmu
    fn gulp_swallow(
        &mut self,
        mon: ActorId,
        mattk: &Attack,
        events: &mut Vec<GameEvent>,
    ) -> Option<MAttk> {
        let here = self.hero_coord();
        let omc = self.arena.actors[mon].coord;
        if !self.engulf_target(mon, self.player_id) {
            return Some(MAttk::MISS);
        }
        if (self.trap_at(here).is_some_and(is_pit) && self.sobj_at(K::BOULDER, here))
            || self.failed_grab(mon, self.player_id, mattk, events)
        {
            return Some(MAttk::MISS);
        }
        self.unplacebc(events); // ball&chain go away
        self.arena.actors[mon].mon.mtrapped = false; // no longer on old trap
        self.place_monster(mon, here); // remove_monster
        self.set_ustuck(Some(mon));
        let ptr = self.mdat(mon).expect("an engulfer has a form");
        let (kind, lit) = (engulfer_kind(ptr), flaming(ptr));
        // dismount for all engulfers, not just for purple worms
        if !self.plucked_off(mon, events) {
            let line = Messages::engulfs_you(&self.monster_view(mon), kind, self.locale);
            say(events, &line); // urgent_pline
        }
        self.stop_occupation(events);
        self.reset_occupations(); // behave as if you had moved
        if self.plight.utrap > 0 {
            let web = self.plight.utraptype == UTrapType::Web;
            let line =
                [EngulfLine::ReleasedFromTrap, EngulfLine::ReleasedFromWeb][usize::from(web)];
            say(events, Messages::engulf_line(line, self.locale));
            self.reset_utrap(false, events);
        }
        let leashed = self.number_leashed();
        if leashed > 0 {
            self.leash_says(LeashLine::AllSnap { more: leashed > 1 }, events);
            self.unleash_all();
        }
        let you_petrify = self.youmonst_data().is_some_and(touch_petrifies);
        if you_petrify && !self.resists_elem(mon, Prop::StoneRes) {
            self.place_monster(mon, omc); // remove_monster
            self.minstapetrify(mon, true, events);
            self.placebc(events); // unstuck() would, but she isn't fully swallowed yet
            self.set_ustuck(None);
            let dead = self.deadmonster(mon);
            return Some(if dead { MAttk::AGR_DIED } else { MAttk::MISS });
        }
        self.plight.uswallow = true;
        self.vision_recalc(); // C vision_recalc(2): she sees nothing in here
        self.plight.uswldtim = self.gulp_time(mon, mattk);
        if !lit {
            for otmp in self.invent() {
                self.snuff_lit(otmp, events);
            }
        }
        None
    }

    /// C `gulpmu`: the engulfer takes the hero from her saddle.
    // C: part of mhitu.c gulpmu
    fn plucked_off(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) -> bool {
        let Some(steed) = self.usteed() else {
            return false;
        };
        let how = match self.mdat(mon) {
            Some(d) if is_animal(d) => Plucks::Lunges,
            Some(d) if is_whirly(d) => Plucks::Whirls,
            Some(d) if unsolid(d) => Plucks::Flows,
            Some(d) if amorphous(d) => Plucks::Oozes,
            _ => Plucks::Surges,
        };
        let whom = mon_nam(&self.monster_view(steed), self.locale);
        let who = some_monnam_cap(&self.augmented_view(mon), self.locale);
        let line = Messages::plucks_you_off(&who, how, &whom, self.locale);
        say(events, &line); // urgent_pline
        self.dismount_steed(Dismount::Engulfed, events);
        true
    }

    /// C `gulpmu`'s `u.uswldtim` of a hero just swallowed.
    // C: part of mhitu.c gulpmu
    fn gulp_time(&mut self, mon: ActorId, mattk: &Attack) -> u32 {
        let level = self.arena.actors[mon].level as i32;
        let tim_tmp = if mattk.ad == DamageType::Digest {
            // Apply up to two pieces of armor to the time it takes
            let uac = self.arena.actors[self.player_id].ac;
            let tim_tmp = (self.acurr(Attr::Con) + 10 - uac + self.rn2(20) as i32).max(0);
            tim_tmp / level.max(1) + 3 // C's level 0 digester divides by zero
        } else {
            self.rnd((level + 10 / 2) as u32) as i32
        };
        // having good armor & high constitution makes it take longer for
        // you to be digested, but you'll end up trapped inside for longer too
        tim_tmp.max(2) as u32
    }

    /// C `gulpmu`'s `switch (mattk->adtyp)`: the damage `tmp` of the
    /// engulfer's attack after what it does, and whether it is physical.
    // C: part of mhitu.c gulpmu
    fn gulp_damage(
        &mut self,
        mon: ActorId,
        mattk: &Attack,
        mut tmp: i32,
        events: &mut Vec<GameEvent>,
    ) -> (i32, bool) {
        let line = |w: &Self, l: EngulfLine| Messages::engulf_line(l, w.locale);
        match mattk.ad {
            DamageType::Digest => tmp = self.gulp_digest(mon, tmp, events),
            DamageType::Phys => tmp = self.gulp_squeeze(mon, tmp, events),
            DamageType::Acid => {
                if self.acid_resistance() {
                    say(events, line(self, EngulfLine::HarmlessGoo));
                    self.monstseesu(M_SEEN_ACID);
                    tmp = 0;
                } else {
                    let l = [EngulfLine::SlimeBurns, EngulfLine::SlimedHallu];
                    say(events, line(self, l[usize::from(self.hallucination())]));
                    self.exercise(Attr::Str, false, events);
                    self.monstunseesu(M_SEEN_ACID);
                }
            }
            DamageType::Blind => {
                if self.can_blnd(mon, self.player_id, mattk.at) {
                    self.gulp_blinds(tmp, events);
                }
                tmp = 0;
            }
            DamageType::Elec | DamageType::Cold | DamageType::Fire => {
                tmp = self.gulp_element(mon, mattk.ad, tmp, events);
            }
            DamageType::Disease => {
                if !self.diseasemu(mon, events) {
                    tmp = 0;
                }
            }
            DamageType::DrainEnergy => {
                // AC magic cancellation doesn't help when engulfed
                if !self.arena.actors[mon].is_cancelled && self.rn2(4) != 0 {
                    self.drain_en(tmp as u32, false, events);
                }
                tmp = 0;
            }
            _ => return (0, true),
        }
        let physical = matches!(mattk.ad, DamageType::Digest | DamageType::Phys);
        (tmp, physical)
    }

    /// C `gulpmu`'s `AD_DGST`: the damage `tmp` of the digester's attack.
    // C: part of mhitu.c gulpmu
    fn gulp_digest(&mut self, mon: ActorId, mut tmp: i32, events: &mut Vec<GameEvent>) -> i32 {
        if self.slow_digestion() {
            // Messages are handled below
            self.plight.uswldtim = 0;
            tmp = 0;
        } else if self.plight.uswldtim == 0 {
            let view = self.monster_view(mon);
            say(events, &Messages::digests_you(&view, 0, self.locale));
            tmp = self.uhp().0;
            if self.half_physical_damage() {
                tmp *= 2; // sorry
            }
        } else {
            let view = self.monster_view(mon);
            let n = self.plight.uswldtim;
            say(events, &Messages::digests_you(&view, n, self.locale));
            self.exercise(Attr::Str, false, events);
        }
        tmp
    }

    /// C `gulpmu`'s `AD_PHYS`: a fog cloud's moisture or the squeeze of
    /// the engulfer `mon`; the damage `tmp` of it.
    // C: part of mhitu.c gulpmu
    fn gulp_squeeze(&mut self, mon: ActorId, mut tmp: i32, events: &mut Vec<GameEvent>) -> i32 {
        let ptr = self.mdat(mon).expect("an engulfer has a form");
        let line = |w: &Self, l: EngulfLine| Messages::engulf_line(l, w.locale);
        if ptr.id == Some(Pm::FOG_CLOUD) {
            let you = self.youmonst_data();
            let hot = you.is_some_and(flaming);
            let l = match () {
                _ if hot => EngulfLine::MoistureSmolder,
                _ if self.breathless() => EngulfLine::MoistureUncomfortable,
                _ if you.is_some_and(amphibious) => EngulfLine::MoistureComforted,
                _ => EngulfLine::MoistureBarelyBreathe,
            };
            say(events, line(self, l));
            if (self.hero_amphibious() || self.breathless()) && !hot {
                tmp = 0;
            }
        } else {
            let l = [EngulfLine::PummeledWithDebris, EngulfLine::BeingSquashed];
            say(events, line(self, l[usize::from(enfolds(ptr))]));
            self.exercise(Attr::Str, false, events);
        }
        tmp
    }

    /// C `gulpmu`'s `AD_BLND` of a hero it can blind.
    // C: part of mhitu.c gulpmu
    fn gulp_blinds(&mut self, tmp: i32, events: &mut Vec<GameEvent>) {
        if !self.blind() {
            let was_blinded = self.hblinded();
            if !was_blinded {
                say(
                    events,
                    Messages::engulf_line(EngulfLine::CantSeeInHere, self.locale),
                );
            }
            self.make_blinded(tmp as u32, false, events);
            if !was_blinded && !self.blind() {
                say(events, Messages::vision_quickly_clears(self.locale));
            }
        } else {
            // keep him blind until disgorged
            self.hero.afflictions.transient.blinded += 1;
        }
    }

    /// C `gulpmu`'s `AD_ELEC`, `AD_COLD` and `AD_FIRE`: what is left of the
    /// damage `tmp`.
    // shieldeff only animates the display
    // C: part of mhitu.c gulpmu
    fn gulp_element(
        &mut self,
        mon: ActorId,
        ad: DamageType,
        tmp: i32,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        if self.arena.actors[mon].is_cancelled || self.rn2(2) == 0 {
            return 0;
        }
        let (res, seen, unhurt, hurt) = match ad {
            DamageType::Elec => {
                say(
                    events,
                    Messages::engulf_line(EngulfLine::AirCrackles, self.locale),
                );
                let res = self.shock_resistance();
                (res, M_SEEN_ELEC, EngulfLine::SeemUnhurt, None)
            }
            DamageType::Cold => {
                let res = self.cold_resistance();
                (
                    res,
                    M_SEEN_COLD,
                    EngulfLine::MildlyChilly,
                    Some(EngulfLine::FreezingToDeath),
                )
            }
            _ => {
                let res = self.fire_resistance();
                (
                    res,
                    M_SEEN_FIRE,
                    EngulfLine::MildlyHot,
                    Some(EngulfLine::BurningToCrisp),
                )
            }
        };
        let left = if res {
            say(events, Messages::engulf_line(unhurt, self.locale));
            self.monstseesu(seen);
            let adtyp = match ad {
                DamageType::Elec => AD_ELEC,
                DamageType::Cold => AD_COLD,
                _ => AD_FIRE,
            };
            self.ugolemeffects(adtyp, tmp, events);
            0
        } else {
            if let Some(hurt) = hurt {
                say(events, Messages::engulf_line(hurt, self.locale));
            }
            self.monstunseesu(seen);
            tmp
        };
        if ad == DamageType::Fire {
            self.burn_away_slime(events);
        }
        left
    }

    /// The end of C `gulpmu`: a cockatrice hero is spat out at once, and
    /// one whose time is up, or too big to hold, is let out.
    // C: part of mhitu.c gulpmu
    fn gulp_let_out(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        // life-saving has already expelled swallowed hero; C's done() does
        // not come back from a death
        if !self.plight.uswallow || self.ending.game.is_some() {
            return;
        }
        let Some(ptr) = self.mdat(mon) else {
            return;
        };
        let (how, digester) = (engulfer_kind(ptr), digests(ptr));
        let you = self.youmonst_data();
        let you_petrify = you.is_some_and(touch_petrifies);
        let huge = you.is_some_and(|y| y.size >= MonsterSize::Huge);
        if you_petrify && !self.resists_elem(mon, Prop::StoneRes) {
            let view = self.monster_view(mon);
            say(events, &Messages::hurriedly_expels(&view, how, self.locale));
            self.expels(mon, None, false, events);
        } else if self.plight.uswldtim == 0 || huge {
            say(events, Messages::you_get_out(how, self.locale));
            // flags.verbose is on
            if digester && self.slow_digestion() {
                let view = self.monster_view(mon);
                say(
                    events,
                    &Messages::doesnt_like_your_taste(&view, self.locale),
                );
            }
            self.expels(mon, None, false, events);
        }
    }
}
