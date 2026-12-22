//! The squeaky board, the bear trap and the sleeping gas trap (C trap.c
//! `trapeffect_sqky_board`, `trapeffect_bear_trap`, `trapeffect_slp_gas_trap`),
//! card T1.

use nethacked_arena::ActorId;
use nethacked_data::mondata::{amorphous, breathless, is_whirly, mindless, unsolid};
use nethacked_data::monsters::MonsterSize;
use nethacked_data::ruleset::MonsterDef;
use nethacked_data::{MonsterSpeciesId as M, Prop, WornMask};
use nethacked_i18n::{BearMisses, Messages};
use nethacked_types::{Coord, BOLT_LIM};

use super::hit::TrapHit;
use super::make::{tnote, trapnote};
use super::parts::Part;
use crate::attributes::Attr;
use crate::end::Killer;
use crate::events::GameEvent;
use crate::mon_types::MTrap;
use crate::monmove::lined::M_SEEN_SLEEP;
use crate::mtrap::mintrapflags::{FAILEDUNTRAP, FORCETRAP, VIASITTING};
use crate::props::effects::dist2;
use crate::sight::UTrapType;
use crate::world::{maybe_half_phys, say, SimulationWorld};

/// `amorphous(ptr) || is_whirly(ptr) || unsolid(ptr)`: the jaws of a bear
/// trap close on nothing.
fn no_hold(ptr: &MonsterDef) -> bool {
    amorphous(ptr) || is_whirly(ptr) || unsolid(ptr)
}

/// `ptr == &mons[PM_OWLBEAR] || ptr == &mons[PM_BUGBEAR]`.
fn is_bear(ptr: &MonsterDef) -> bool {
    matches!(ptr.id, Some(M::OWLBEAR | M::BUGBEAR))
}

impl SimulationWorld {
    /// The note of the board at `trap`, "an F sharp", in the player's
    /// language.
    fn board_note(&self, trap: Coord) -> String {
        let board = self.level.traps.get(&trap);
        board.map_or_else(String::new, |t| {
            let local = Messages::board_note(tnote(t).unwrap_or(0), self.locale);
            local.map_or_else(|| trapnote(t, false), str::to_owned)
        })
    }

    /// `trap->madeby_u`.
    pub(super) fn trap_madeby_u(&self, trap: Coord) -> bool {
        self.level.traps.get(&trap).is_some_and(|t| t.madeby_u)
    }

    /// C `trapeffect_sqky_board(mtmp, trap, trflags)`.
    // not modelled: Soundeffect of the note (M8)
    // C: trap.c trapeffect_sqky_board
    pub(super) fn trapeffect_sqky_board(
        &mut self,
        mon: ActorId,
        trap: Coord,
        trflags: u32,
        events: &mut Vec<GameEvent>,
    ) -> MTrap {
        if mon != self.player_id {
            return self.board_squeaks_under(mon, trap, events);
        }
        let forcetrap = trflags & (FORCETRAP | FAILEDUNTRAP) != 0
            || (self.flying() && trflags & VIASITTING != 0);
        if (self.levitation() || self.flying()) && !forcetrap {
            if !self.blind() {
                self.seetrap(trap);
                let hallu = self.hallucination();
                say(events, Messages::notice_loose_board(hallu, self.locale));
            }
            return MTrap::NotCaught;
        }
        self.seetrap(trap);
        let note = (!self.deaf()).then(|| self.board_note(trap));
        let line = Messages::board_beneath_you(note.as_deref(), self.locale);
        say(events, &line);
        self.wake_nearby(false, events);
        MTrap::NotCaught
    }

    /// `trapeffect_sqky_board` of a monster.
    // C: trap.c trapeffect_sqky_board
    fn board_squeaks_under(
        &mut self,
        mon: ActorId,
        trap: Coord,
        events: &mut Vec<GameEvent>,
    ) -> MTrap {
        let in_sight = self.trap_in_sight(mon);
        if self.m_in_air(mon) {
            return MTrap::NotCaught;
        }
        let (at, note) = (self.arena.actors[mon].coord, self.board_note(trap));
        // stepped on a squeaky board
        if in_sight {
            let who = self.monster_view(mon);
            if !self.deaf() {
                say(
                    events,
                    &Messages::board_beneath_mon(&who, &note, self.locale),
                );
                self.seetrap(trap);
            } else if !self.mdat(mon).is_some_and(mindless) {
                say(events, &Messages::mon_cringes(&who, self.locale));
            }
        } else {
            // same near/far threshold as mzapmsg(): 9 or 5
            let range = match self.couldsee(at) {
                true => BOLT_LIM + 1,
                false => BOLT_LIM - 3,
            };
            let near = dist2(at, self.hero_coord()) <= i64::from(range * range);
            if let Some(you) = self.you_hear() {
                say(
                    events,
                    &Messages::hear_squeak(you, &note, near, self.locale),
                );
            }
        }
        // wake up nearby monsters
        self.wake_nearto(at, 40, events);
        MTrap::NotCaught
    }

    /// C `trapeffect_bear_trap(mtmp, trap, trflags)`.
    // C: trap.c trapeffect_bear_trap
    pub(super) fn trapeffect_bear_trap(
        &mut self,
        mon: ActorId,
        trap: Coord,
        trflags: u32,
        events: &mut Vec<GameEvent>,
    ) -> MTrap {
        if mon != self.player_id {
            return self.bear_trap_mon(mon, trap, trflags, events);
        }
        let forcetrap = trflags & (FORCETRAP | FAILEDUNTRAP | VIASITTING) != 0;
        let dmg = self.d(2, 4) as i32;
        if (self.levitation() || self.flying()) && !forcetrap {
            return MTrap::NotCaught;
        }
        self.feeltrap(trap);
        let by_you = self.trap_madeby_u(trap);
        let steed = self.hero.mount.as_ref().map(|m| m.steed_id);
        let you = self.youmonst_data();
        let misses = if you.is_some_and(no_hold) {
            Some(BearMisses::Through)
        } else if steed.is_none() && you.is_some_and(|d| d.size <= MonsterSize::Small) {
            Some(BearMisses::Over)
        } else {
            None
        };
        if let Some(how) = misses {
            let line = Messages::bear_trap_misses(by_you, how, self.locale);
            say(events, &line);
            return MTrap::NotCaught;
        }
        let tim = self.rn1(4, 4) as u32;
        self.set_utrap(tim, UTrapType::BearTrap);
        let foot = self.body_part(steed.unwrap_or(self.player_id), Part::Foot);
        let view = steed.map(|s| self.monster_view(s));
        let line = Messages::bear_trap_closes(by_you, view.as_ref(), foot, self.locale);
        say(events, &line);
        if let Some(steed) = steed {
            let hit = TrapHit {
                d_override: dmg,
                ..TrapHit::default()
            };
            if self.thitm(steed, None, hit, events) {
                self.reset_utrap(true, events); // steed died, hero not trapped
            }
        } else {
            self.bear_trap_bites(dmg, events);
        }
        self.exercise(Attr::Dex, false, events);
        MTrap::NotCaught
    }

    /// The jaws on the leg of the hero on foot.
    // C: trap.c trapeffect_bear_trap
    fn bear_trap_bites(&mut self, dmg: i32, events: &mut Vec<GameEvent>) {
        if self.hero.polymorph.is_some() && self.youmonst_data().is_some_and(is_bear) {
            say(events, Messages::howl_in_anger(self.locale));
        }
        if self.wearing_iron_shoes(self.player_id) {
            if let Some(uarmf) = self.worn.uarmf {
                let boots = self.yname2_observe(uarmf);
                say(events, &Messages::boots_protect_leg(&boots, self.locale));
            }
            return;
        }
        let side = match self.rn2(2) {
            0 => WornMask::W_RINGL, // LEFT_SIDE
            _ => WornMask::W_RINGR, // RIGHT_SIDE
        };
        let timex = self.rn1(10, 10) as u32;
        self.set_wounded_legs(side, timex, events);
        let dmg = maybe_half_phys(dmg, self.half_physical_damage());
        self.losehp(dmg, Killer::an("bear trap"), events);
    }

    /// `trapeffect_bear_trap` of a monster.
    // C: trap.c trapeffect_bear_trap
    fn bear_trap_mon(
        &mut self,
        mon: ActorId,
        trap: Coord,
        trflags: u32,
        events: &mut Vec<GameEvent>,
    ) -> MTrap {
        let forcetrap = trflags & (FORCETRAP | FAILEDUNTRAP) != 0;
        let in_sight = self.trap_in_sight(mon);
        let ptr = self.mdat(mon);
        let holds =
            ptr.is_some_and(|d| d.size > MonsterSize::Small && !no_hold(d)) && !self.m_in_air(mon);
        let bear = ptr.is_some_and(is_bear);
        if holds {
            self.arena.actors[mon].mon.mtrapped = true;
        }
        if in_sight && (holds || forcetrap) {
            let (who, by_you) = (self.monster_view(mon), self.trap_madeby_u(trap));
            let line = Messages::mon_in_bear_trap(&who, by_you, !holds, self.locale);
            say(events, &line);
            self.seetrap(trap);
        } else if holds && bear {
            // not modelled: Soundeffect(se_roar) (M8)
            if let Some(you) = self.you_hear() {
                say(events, &Messages::hear_angry_bear(you, self.locale));
            }
        }
        let mut killed = false;
        if self.arena.actors[mon].mon.mtrapped && !self.wearing_iron_shoes(mon) {
            let hit = TrapHit {
                d_override: self.d(2, 4) as i32,
                ..TrapHit::default()
            };
            killed = self.thitm(mon, None, hit, events);
        }
        self.mtrap_result(mon, killed)
    }

    /// `!resists_sleep(mtmp) && !breathless(mtmp->data) && !helpless(mtmp)`,
    /// then `sleep_monst(mtmp, rnd(25), -1)`: whether the gas puts it to
    /// sleep.
    // C: trap.c trapeffect_slp_gas_trap, steedintrap
    pub(super) fn gas_puts_to_sleep(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) -> bool {
        let safe = self.resists_elem(mon, Prop::SleepRes)
            || self.mdat(mon).is_some_and(breathless)
            || crate::mtravel::levels::helpless(&self.arena.actors[mon]);
        if safe {
            return false;
        }
        let amt = self.rnd(25) as i32;
        self.sleep_monst(mon, amt, -1, events)
    }

    /// C `trapeffect_slp_gas_trap(mtmp, trap, trflags)`.
    // C: trap.c trapeffect_slp_gas_trap
    pub(super) fn trapeffect_slp_gas_trap(
        &mut self,
        mon: ActorId,
        trap: Coord,
        events: &mut Vec<GameEvent>,
    ) -> MTrap {
        if mon != self.player_id {
            let in_sight = self.trap_in_sight(mon);
            if self.gas_puts_to_sleep(mon, events) && in_sight {
                let who = self.monster_view(mon);
                say(events, &Messages::mon_suddenly_asleep(&who, self.locale));
                self.seetrap(trap);
            }
            return MTrap::NotCaught;
        }
        self.seetrap(trap);
        // breathless(youmonst.data), not Breathless
        let safe = self.sleep_resistance() || self.youmonst_data().is_some_and(breathless);
        say(events, Messages::cloud_of_gas(!safe, self.locale));
        if safe {
            self.monstseesu(M_SEEN_SLEEP);
        } else {
            let turns = self.rnd(25);
            self.fall_asleep(turns, true, events);
            self.monstunseesu(M_SEEN_SLEEP);
        }
        self.steedintrap(trap, None, events);
        MTrap::NotCaught
    }
}
