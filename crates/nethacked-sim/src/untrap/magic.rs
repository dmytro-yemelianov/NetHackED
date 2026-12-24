//! The traps that a magic opening or locking works on (trap.c), card T4.

use nethacked_arena::{ActorId, ItemId};
use nethacked_data::{DamageType, ItemKindId as K};
use nethacked_i18n::monnam::{monnam_cap, noit_monnam_cap, y_monnam};
use nethacked_i18n::{LetGoBy, Messages, Sense};
use nethacked_types::{Coord, TrapType};

use crate::events::GameEvent;
use crate::memory::trapname;
use crate::mon_types::MTrap;
use crate::monmove::lined::{M_SEEN_COLD, M_SEEN_FIRE};
use crate::mtrap::mintrapflags::{FORCETRAP, NOWEBMSG};
use crate::mtravel::is_pit;
use crate::polyself::{AD_COLD, AD_FIRE};
use crate::sight::UTrapType;
use crate::world::{say, SimulationWorld};

/// C's `BEAR_TRAP` and `WEB`, which hold.
fn is_holding(ttyp: TrapType) -> bool {
    matches!(ttyp, TrapType::BearTrap | TrapType::Web)
}

impl SimulationWorld {
    /// `zapyourself` with a wand of opening or locking: the trap that holds
    /// her lets go, or the one under her closes on her.
    // not modelled: release_hold, unpunish and boxlock_invent (M7)
    // C: part of zapyourself (zap.c)
    pub(crate) fn zap_opens_or_locks_hero(&mut self, wand: ItemId, events: &mut Vec<GameEvent>) {
        let (me, held) = (self.player_id, self.plight.utrap != 0);
        let mut learn_it = false;
        match self.otyp(wand) {
            Some(K::WAN_OPENING) => {
                if !held || !self.openholdingtrap(me, &mut learn_it, events) {
                    // trigger previously escaped trapdoor
                    self.openfallingtrap(me, true, &mut learn_it, events);
                }
            }
            Some(K::WAN_LOCKING) if !held => {
                self.closeholdingtrap(me, &mut learn_it, events);
            }
            _ => {}
        }
        if learn_it {
            self.learnwand(wand);
        }
    }

    /// `zapyourself` with a fire or a frost horn: the damage she takes, not
    /// dealt yet.
    // not modelled: shieldeff, a display effect (M8)
    // C: part of zapyourself (zap.c)
    pub(crate) fn zap_horn_at_hero(&mut self, horn: ItemId, events: &mut Vec<GameEvent>) -> i32 {
        let (me, cold) = (self.player_id, self.otyp(horn) == Some(K::FROST_HORN));
        let orig_dmg = self.d(12, 6) as i32;
        let (resists, seen) = match cold {
            true => (self.cold_resistance(), M_SEEN_COLD),
            false => (self.fire_resistance(), M_SEEN_FIRE),
        };
        let feels = Messages::you_sense(Sense::Feel, self.unaware(), false, self.locale);
        let line = Messages::horn_on_herself(cold, resists, feels, self.locale);
        say(events, &line);
        if resists {
            self.monstseesu(seen);
            let adtyp = if cold { AD_COLD } else { AD_FIRE };
            self.ugolemeffects(adtyp, orig_dmg, events);
        } else {
            self.monstunseesu(seen);
        }
        if cold {
            self.destroy_items(me, DamageType::Cold, orig_dmg, events);
        } else {
            self.burn_away_slime(events);
            self.burnarmor(me, events);
            self.destroy_items(me, DamageType::Fire, orig_dmg, events);
            let chain = self.invent();
            self.ignite_items(&chain, events);
        }
        self.learnwand(horn);
        if resists {
            0
        } else {
            orig_dmg
        }
    }

    /// `bhitm` with a wand of opening or locking: the trap under the monster
    /// at `at` lets it go, or closes on it.
    // not modelled: the box or door that a mimic plays, release_hold outside
    // an engulfer, the saddle that falls off (M7)
    // C: zap.c bhitm (opening, locking)
    pub(crate) fn zap_opens_or_locks_mon(
        &mut self,
        at: Coord,
        wand: ItemId,
        events: &mut Vec<GameEvent>,
    ) {
        let Some(mon) = self.actor_at(at) else {
            return;
        };
        let (mut wake, mut learn_it) = (false, false);
        if self.otyp(wand) == Some(K::WAN_LOCKING) {
            wake = self.closeholdingtrap(mon, &mut learn_it, events);
        } else if self.plight.ustuck != Some(mon)
            && !self.openholdingtrap(mon, &mut learn_it, events)
        {
            self.openfallingtrap(mon, true, &mut learn_it, events);
        }
        if wake && !self.deadmonster(mon) {
            self.wakeup(mon, true, events);
            self.m_respond(mon, events);
            if self.hero_rooms.ushops[0] == 0 {
                self.hot_pursuit(mon, events); // only a shopkeeper pursues
            }
        }
        if learn_it {
            self.learnwand(wand);
        }
    }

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
