//! The traps that a magic opening or locking works on (trap.c), card T4.

use nethacked_arena::ActorId;
use nethacked_i18n::monnam::{monnam_cap, noit_monnam_cap, y_monnam};
use nethacked_i18n::{LetGoBy, Messages};
use nethacked_types::{Coord, TrapType};

use crate::events::GameEvent;
use crate::memory::trapname;
use crate::mon_types::MTrap;
use crate::mtrap::mintrapflags::{FORCETRAP, NOWEBMSG};
use crate::mtravel::is_pit;
use crate::sight::UTrapType;
use crate::world::{say, SimulationWorld};

/// C's `BEAR_TRAP` and `WEB`, which hold.
fn is_holding(ttyp: TrapType) -> bool {
    matches!(ttyp, TrapType::BearTrap | TrapType::Web)
}

impl SimulationWorld {
    /// The hero stands for her steed (C `ishero`); and the square of `mon`.
    fn trap_target(&self, mon: ActorId) -> (bool, Coord) {
        let ishero = mon == self.player_id || self.is_usteed(mon);
        let at = match ishero {
            true => self.hero_coord(),
            false => self.arena.actors[mon].coord,
        };
        (ishero, at)
    }

    /// C `openholdingtrap(mon, noticed)`: a magic opening lets `mon`, or the
    /// hero, go; the trap stays. `noticed` becomes true when she notices.
    // C: trap.c openholdingtrap
    pub fn openholdingtrap(
        &mut self,
        mon: ActorId,
        noticed: &mut bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let (ishero, at) = self.trap_target(mon);
        if ishero {
            if self.plight.utrap == 0 {
                return false;
            }
            *noticed = true;
            self.hero_let_go(at, events);
            return true;
        }
        let Some(ttyp) = self.trap_at(at).filter(|t| is_holding(*t)) else {
            return false;
        };
        if !self.arena.actors[mon].mon.mtrapped {
            return false;
        }
        self.arena.actors[mon].mon.mtrapped = false;
        let (loc, name) = (self.locale, trapname(ttyp));
        let tseen = self.level.traps.get(&at).is_some_and(|t| t.tseen);
        let yours = self.trap_madeby_u(at);
        let owner = tseen.then_some(yours);
        if self.canspotmon(&self.arena.actors[mon]) {
            *noticed = true;
            let who = monnam_cap(&self.augmented_view(mon), loc);
            say(
                events,
                &Messages::mon_is_released(Some(&who), owner, name, loc),
            );
        } else if self.cansee(at) && tseen {
            *noticed = true;
            let line = match ttyp {
                TrapType::Web => Messages::mon_is_released(None, owner, name, loc),
                _ => Messages::bear_trap_opens(yours, name, loc),
            };
            say(events, &line);
        }
        // might pacify monster if adjacent
        if self.rn2(2) != 0 && self.m_next2u(mon) {
            self.reward_untrap(at, mon, events);
        }
        true
    }

    /// `openholdingtrap` of the hero at `at`: what held her, of any kind.
    // C: trap.c openholdingtrap
    fn hero_let_go(&mut self, at: Coord, events: &mut Vec<GameEvent>) {
        let trap = self.level.traps.get(&at);
        let yours = trap.is_some_and(|t| t.tseen && t.madeby_u);
        let from = match self.plight.utraptype {
            UTrapType::Lava => LetGoBy::Named("molten lava", yours),
            // solidified lava, so not "floor" even if within a room
            UTrapType::InFloor => LetGoBy::Named("ground", yours),
            UTrapType::BuriedBall => LetGoBy::Anchor,
            UTrapType::BearTrap => LetGoBy::Named(trapname(TrapType::BearTrap), yours),
            UTrapType::Pit => LetGoBy::Named(trapname(TrapType::Pit), yours),
            UTrapType::Web => LetGoBy::Named(trapname(TrapType::Web), yours),
            UTrapType::None => LetGoBy::Named("trap", yours),
        };
        let loc = self.locale;
        let steed = self.usteed().map(|steed| {
            let view = self.augmented_view(steed);
            match from {
                LetGoBy::Anchor => y_monnam(&view, loc),
                LetGoBy::Named(..) => noit_monnam_cap(&view, loc),
            }
        });
        // give release message before untrap in case it triggers a message
        say(
            events,
            &Messages::hero_is_released(steed.as_deref(), from, loc),
        );
        self.reset_utrap(true, events); // might float up
        self.vision_recalc(); // vision limits can change (pit escape)
    }

    /// C `closeholdingtrap(mon, noticed)`: a magic locking springs the bear
    /// trap or the web under `mon`, or the hero; whether it holds.
    // C: trap.c closeholdingtrap
    pub fn closeholdingtrap(
        &mut self,
        mon: ActorId,
        noticed: &mut bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let (ishero, at) = self.trap_target(mon);
        if !self.trap_at(at).is_some_and(is_holding) {
            return false;
        }
        if ishero {
            if self.plight.utrap != 0 {
                return false; // already trapped
            }
            *noticed = true;
            // dotrap calls mintrap when mounted hero encounters a web
            let riding = match self.usteed() {
                Some(_) => NOWEBMSG,
                None => 0,
            };
            self.dotrap(at, FORCETRAP | riding, events);
            return self.plight.utrap != 0;
        }
        self.springs_under(mon, at, false, noticed, events)
    }

    /// The trap at `at` springs under a monster that it does not hold yet;
    /// `anger` wakes it as an attack does. Whether it was hit.
    // C: trap.c closeholdingtrap, openfallingtrap
    fn springs_under(
        &mut self,
        mon: ActorId,
        at: Coord,
        anger: bool,
        noticed: &mut bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        if self.arena.actors[mon].mon.mtrapped {
            return false; // already trapped
        }
        // you notice it if you see the trap close/tremble/whatever or if you
        // sense the monster who becomes trapped
        *noticed = self.cansee(at) || self.canspotmon(&self.arena.actors[mon]);
        if anger {
            // monster will be angered; mintrap doesn't handle that
            self.wakeup(mon, true, events);
        }
        self.mintrap(mon, FORCETRAP, events) != MTrap::NotCaught
    }

    /// C `openfallingtrap(mon, trapdoor_only, noticed)`: a magic opening
    /// springs the trap door under `mon`, or the one over it (a rock trap),
    /// or, without `trapdoor_only`, a hole or a pit.
    // C: trap.c openfallingtrap
    pub fn openfallingtrap(
        &mut self,
        mon: ActorId,
        trapdoor_only: bool,
        noticed: &mut bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let (ishero, at) = self.trap_target(mon);
        let falls = |t: TrapType| match t {
            TrapType::TrapDoor | TrapType::RockFall => true,
            t => !trapdoor_only && (t == TrapType::Hole || is_pit(t)),
        };
        if !self.trap_at(at).is_some_and(falls) {
            return false;
        }
        if ishero {
            if self.plight.utrap != 0 {
                return false; // already trapped
            }
            *noticed = true;
            self.dotrap(at, FORCETRAP, events);
            return self.plight.utrap != 0;
        }
        self.springs_under(mon, at, true, noticed, events)
    }
}
