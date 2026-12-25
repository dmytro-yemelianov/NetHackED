//! The traps that teleport the hero (C teleport.c `tele_trap`,
//! `level_tele_trap`, `domagicportal`).

use nethacked_i18n::Messages;
use nethacked_types::Coord;

use crate::carry_over::utotype;
use crate::events::GameEvent;
use crate::mtrap::mintrapflags;
use crate::question::TeleportAfter;
use crate::sight::UTrapType;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `tele_trap(trap)`: the teleportation trap at `trap` sends the hero
    /// into the vault (`once`), to its fixed place, or anywhere.
    // not modelled: shieldeff (M8)
    // C: teleport.c tele_trap
    pub(crate) fn tele_trap(&mut self, trap: Coord, events: &mut Vec<GameEvent>) {
        let Some((once, teledest)) = self.level.traps.get(&trap).map(|t| (t.once, t.launch)) else {
            return;
        };
        // the trap at a fixed place sends her no further
        if std::mem::replace(&mut self.attack.in_tele_trap, true) {
            return;
        }
        if self.in_endgame() || self.antimagic() || self.noteleport_level(self.player_id) {
            say(events, Messages::you_feel_a_wrench(self.locale));
        } else if !self.next_to_u(events) {
            say(events, Messages::you_shudder(self.locale));
        } else if once {
            self.deltrap(trap, events);
            self.vault_tele(events);
        } else if let Some(dest) = teledest {
            self.settrack();
            if self.tele_trap_makes_room(dest, events) {
                self.teleds(dest, events);
            } else {
                say(events, Messages::you_shudder(self.locale));
            }
        } else {
            self.tele(events);
        }
        self.attack.in_tele_trap = false;
    }

    /// A monster on the trap's fixed place gives way; false when the level
    /// has no room for it.
    // C: teleport.c tele_trap
    fn tele_trap_makes_room(&mut self, dest: Coord, events: &mut Vec<GameEvent>) -> bool {
        let Some(mon) = self.mon_at(dest) else {
            return true;
        };
        let at = self.arena.actors[mon].coord;
        let Some(mdat) = self.mdat(mon).cloned() else {
            return false;
        };
        match self.enexto(at, &mdat) {
            Some(cc) => {
                self.rloc_to(mon, cc, events);
                true
            }
            None => false,
        }
    }

    /// C `level_tele_trap(trap, trflags)`: the level teleporter at `trap`
    /// goes off under the hero.
    // not modelled: shieldeff (M8)
    // C: teleport.c level_tele_trap
    pub(crate) fn level_tele_trap(
        &mut self,
        trap: Coord,
        trflags: u32,
        events: &mut Vec<GameEvent>,
    ) {
        let intentional = trflags & (mintrapflags::VIASITTING | mintrapflags::FORCETRAP) != 0;
        let verb = (!intentional).then(|| self.u_locomotion("step"));
        let line = Messages::a_level_teleport_trap(verb.as_deref(), self.locale);
        say(events, &line);
        if (self.antimagic() && !intentional) || self.in_endgame() {
            say(events, Messages::you_feel_a_wrench(self.locale));
            return;
        }
        self.deltrap(trap, events);
        if !self.level_tele(TeleportAfter::Trap, events) {
            self.level_tele_trap_ends(events);
        }
    }

    /// The end of `level_tele_trap`, after the level was chosen: magic
    /// portals stun, a level teleport confuses who lacks control.
    // C: teleport.c level_tele_trap
    pub(crate) fn level_tele_trap_ends(&mut self, events: &mut Vec<GameEvent>) {
        let (halluc, control) = (self.hallucination(), self.teleport_control());
        let line = if halluc || control {
            Messages::briefly_feel(halluc, self.locale)
        } else {
            Messages::feel_disoriented(self.confusion(), self.locale)
        };
        say(events, line);
        if !control {
            let left = self.hero.afflictions.transient.confused;
            self.make_confused(left + 3, false, events);
        }
    }

    /// C `domagicportal(ttmp)`: the hero steps into the portal at `trap`.
    /// C's `on_level(&u.uz, &u.uz0)` holds outside `goto_level`, so it is
    /// not asked.
    // not modelled: the tutorial's portal, which stuns nobody (M8)
    // C: teleport.c domagicportal
    pub(crate) fn domagicportal(&mut self, trap: Coord, events: &mut Vec<GameEvent>) {
        let dst = self.level.traps.get(&trap).and_then(|t| t.dst);
        if self.plight.utrap != 0 && self.plight.utraptype == UTrapType::BuriedBall {
            self.buried_ball_to_punishment(events);
        }
        if !self.next_to_u(events) {
            return say(events, Messages::you_shudder(self.locale));
        }
        say(events, Messages::activated_a_portal(self.locale));
        // prevent the poor shnook, whose amulet was stolen while in the
        // endgame, from accidently triggering the portal to the next level,
        // and thus losing the game
        if self.in_endgame() && !self.hero_has_amulet() {
            say(events, Messages::dizzy_but_nothing(self.locale));
            return;
        }
        let Some(dst) = dst else {
            return; // the engine makes no portal without a destination
        };
        let left = self.hero.afflictions.transient.stunned;
        let stunmsg = Messages::portal_dizziness(self.stunned(), self.locale);
        self.make_stunned(left + 3, false, events);
        self.schedule_goto(dst, utotype::PORTAL, Some(stunmsg), None);
    }
}
