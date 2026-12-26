//! C `missum` and `hmon_hitmon_msg_hit`: the hero's lines of a miss and of
//! a hit in melee.

use nethacked_arena::ActorId;
use nethacked_core::ac::ArmorSlot;
use nethacked_data::{ItemKindId as K, RoleId};
use nethacked_i18n::{monnam::unseen_monster, BlowVerb, Messages};
use nethacked_types::{Attack, Skill};

use super::{Blow, HitData, Hmon};
use crate::events::GameEvent;
use crate::ray::exclam;
use crate::weapon::WeaponObj;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `missum(mdef, mattk, wouldhavehit)`: the hero's line of a miss (a
    /// Monk may blame the suit), then the target wakes unless it is helpless.
    // C: uhitm.c missum
    pub(crate) fn missum(
        &mut self,
        mdef: ActorId,
        mattk: &Attack,
        wouldhavehit: bool,
        events: &mut Vec<GameEvent>,
    ) {
        events.push(GameEvent::AttackMissed {
            attacker: self.player_id,
            target: mdef,
        });
        if wouldhavehit {
            say(events, Messages::armor_is_cumbersome(self.locale));
        }
        let seduce = self.could_seduce(self.player_id, mdef, Some(mattk)) != 0;
        let m = &self.arena.actors[mdef];
        let line = if seduce {
            Messages::you_pretend_friendly(&self.mon_nam(m), self.locale)
        } else if self.canspotmon(m) {
            // && flags.verbose, which is on
            Messages::you_miss(&self.mon_nam(m), self.locale)
        } else {
            Messages::you_miss(unseen_monster(self.locale), self.locale)
        };
        say(events, &line);
        // C !helpless(mdef)
        let m = &self.arena.actors[mdef];
        if !m.mon.msleeping && m.mon.mcanmove {
            self.wakeup(mdef, true, events);
        }
    }

    /// How the hero strikes with `obj` (`None`: bare hands) in
    /// `hmon_hitmon_msg_hit` (uhitm.c:1651-1656).
    // C: uhitm.c hmon_hitmon_msg_hit
    fn blow_verb(&self, obj: Option<&WeaponObj>) -> BlowVerb {
        let bash = |o: &WeaponObj| {
            self.armcat(o.id) == Some(ArmorSlot::Shield) || o.otyp == Some(K::HEAVY_IRON_BALL)
        };
        // C oc_skill == P_WHIP, is_wet_towel
        let lash = |o: &WeaponObj| {
            o.skill == Some((Skill::Whip, false)) || (o.otyp == Some(K::TOWEL) && o.spe > 0)
        };
        match obj {
            Some(o) if bash(o) => BlowVerb::Bash,
            Some(o) if lash(o) => BlowVerb::Lash,
            _ if self.role_id == Some(RoleId::Barbarian) => BlowVerb::Smite,
            _ => BlowVerb::Hit,
        }
    }

    /// C `hmon_hitmon_msg_hit`: "You hit the jackal!", or "The dart hits the
    /// jackal." of what flew, unless the blow said its own line or killed;
    /// each missile of a volley tells its hit.
    // not modelled: "You hit it." without the option `verbose`, on (M8)
    // C: uhitm.c hmon_hitmon_msg_hit
    pub(super) fn hmon_hitmon_msg_hit(
        &mut self,
        hmd: &HitData,
        mon: ActorId,
        obj: Option<&WeaponObj>,
        blow: Blow<'_>,
        events: &mut Vec<GameEvent>,
    ) {
        let shot = blow.shot.zip(obj);
        let ordinal = shot.and_then(|(shot, obj)| shot.ordinal(obj.otyp));
        if hmd.hittxt || (hmd.destroyed && ordinal.is_none()) {
            return;
        }
        let line = if let Some(obj) = obj.filter(|_| hmd.thrown != Hmon::Melee) {
            let name = self.obj_name_observe(obj.id);
            let who = self.hit_target(mon);
            let it = who == Messages::ray_it(self.locale);
            let force = if it { "." } else { exclam(hmd.dmg) };
            Messages::missile_hits(name.obj(), ordinal, &who, force, self.locale)
        } else {
            let m = &self.arena.actors[mon];
            let end = match self.canseemon(m) {
                true => exclam(hmd.dmg),
                false => ".",
            };
            Messages::you_strike(self.blow_verb(obj), &self.mon_nam(m), end, self.locale)
        };
        say(events, &line);
    }
}
