//! C `missum` and `hmon_hitmon_msg_hit`: the hero's lines of a miss and of
//! a hit in melee.

use nethacked_arena::ActorId;
use nethacked_core::ac::ArmorSlot;
use nethacked_data::{ItemKindId as K, RoleId};
use nethacked_i18n::{monnam::unseen_monster, BlowVerb, Messages};
use nethacked_types::Skill;

use crate::events::GameEvent;
use crate::ray::exclam;
use crate::weapon::WeaponObj;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `missum(mdef, mattk, wouldhavehit)`: the hero's line of a miss,
    /// then the target wakes unless it is helpless. `mattk` is `hitum`'s
    /// `uattk`, the first attack of her form.
    // not modelled: "Your armor is rather cumbersome...", of the Monk's suit
    // penalty that find_roll_to_hit does not take (roles, M7)
    // C: uhitm.c missum
    pub(crate) fn missum(&mut self, mdef: ActorId, events: &mut Vec<GameEvent>) {
        let uattk = self
            .youmonst_data()
            .and_then(|d| d.attacks.first().copied());
        let seduce = self.could_seduce(self.player_id, mdef, uattk.as_ref()) != 0;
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
    pub(crate) fn blow_verb(&self, obj: Option<&WeaponObj>) -> BlowVerb {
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

    /// C `hmon_hitmon_msg_hit` of a blow in melee that left `mon` alive (not
    /// `hmd->destroyed`): "You hit the jackal!". `verb` is `None` when the
    /// blow said its own line (C `hmd->hittxt`).
    // not modelled: the thrown branch, whose line thitmonst says
    // (throw/thit.rs), and "You hit it." without flags.verbose, which is on
    // C: uhitm.c hmon_hitmon_msg_hit
    pub(crate) fn hmon_hitmon_msg_hit(
        &mut self,
        mon: ActorId,
        verb: Option<BlowVerb>,
        dmg: u32,
        events: &mut Vec<GameEvent>,
    ) {
        let Some(verb) = verb else {
            return;
        };
        let m = &self.arena.actors[mon];
        let end = match self.canseemon(m) {
            true => exclam(i32::try_from(dmg).unwrap_or(i32::MAX)),
            false => ".",
        };
        let line = Messages::you_strike(verb, &self.mon_nam(m), end, self.locale);
        say(events, &line);
    }
}
