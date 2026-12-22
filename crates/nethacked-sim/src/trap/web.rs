//! A spider web: who is caught in it, who destroys it, and the hero who
//! fights it with `F` (C trap.c, hack.c), card T2.

use nethacked_arena::ActorId;
use nethacked_data::mondata::{
    acidic, amorphous, extra_nasty, flaming, is_whirly, strongmonst, unsolid, webmaker,
};
use nethacked_data::MonsterDef;
use nethacked_data::MonsterSpeciesId as M;
use nethacked_i18n::{Messages, WebWay};
use nethacked_types::Coord;

use super::effects::TRAP_EFFECT_FINISHED;
use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::mon_types::MTrap;
use crate::mtrap::mintrapflags::{FAILEDUNTRAP, FORCETRAP, NOWEBMSG, VIASITTING};
use crate::sight::UTrapType;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `mu_maybe_destroy_web(mtmp, domsg, trap)`: `mon`, or the hero,
    /// goes through the web, or destroys it. Whether it does.
    // C: trap.c mu_maybe_destroy_web
    fn mu_maybe_destroy_web(
        &mut self,
        mon: ActorId,
        domsg: bool,
        trap: Coord,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let isyou = mon == self.player_id;
        let mptr = match isyou {
            true => self.youmonst_data(),
            false => self.mdat(mon),
        };
        let Some(mptr) = mptr else {
            return false;
        };
        if !(amorphous(mptr)
            || is_whirly(mptr)
            || flaming(mptr)
            || unsolid(mptr)
            || mptr.id == Some(M::GELATINOUS_CUBE))
        {
            return false;
        }
        let (burns, destroys) = (flaming(mptr), flaming(mptr) || acidic(mptr));
        let (yours, locale) = (self.made_by_hero(trap), self.locale);
        let who = (!isyou).then(|| self.monster_view(mon));
        if destroys {
            if domsg {
                let line = Messages::web_is_destroyed(who.as_ref(), burns, yours, locale);
                say(events, &line);
            }
            self.deltrap(trap, events);
            return true;
        }
        if domsg {
            let line = Messages::flows_through_web(who.as_ref(), yours, locale);
            say(events, &line);
            if !isyou {
                self.seetrap(trap);
            }
        }
        true
    }

    /// C `trapeffect_web`.
    // C: trap.c trapeffect_web
    #[allow(dead_code)] // the callers are dotrap and mintrap (T1)
    pub(crate) fn trapeffect_web(
        &mut self,
        mon: ActorId,
        trap: Coord,
        trflags: u32,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        if mon != self.player_id {
            return self.mon_in_web(mon, trap, events);
        }
        let mut webmsgok = trflags & NOWEBMSG == 0;
        let caught = trflags & (FORCETRAP | FAILEDUNTRAP | VIASITTING) != 0;
        let (yours, locale) = (self.made_by_hero(trap), self.locale);
        self.seetrap(trap); // feeltrap
        if self.mu_maybe_destroy_web(mon, webmsgok, trap, events) {
            return TRAP_EFFECT_FINISHED;
        }
        if self.youmonst_data().is_some_and(webmaker) {
            if webmsgok {
                say(events, Messages::webmaker_on_web(yours, locale));
            }
            return TRAP_EFFECT_FINISHED;
        }
        if webmsgok {
            let steed = self.steed_in_trap(Some("poor"));
            let verb = self.u_locomotion("stumble");
            let how = match &steed {
                _ if caught => WebWay::Caught,
                Some(steed) => WebWay::LeadSteed(steed),
                None => WebWay::Moves(&verb),
            };
            say(events, &Messages::into_the_web(how, yours, locale));
        }
        // time will be adjusted below
        self.set_utrap(1, UTrapType::Web);
        // Time stuck in the web depends on your/steed's strength.
        let mut str = self.acurr(Attr::Str);
        if let Some(steed) = self.usteed().filter(|_| webmsgok) {
            if !self.steed_in_web(steed, trflags, events) {
                self.reset_utrap(false, events);
                return TRAP_EFFECT_FINISHED;
            }
            if self.mdat(steed).is_some_and(strongmonst) {
                str = 17;
            }
            webmsgok = false; // mintrap printed the messages
        }
        let tim = self.time_in_web(str);
        if tim == 0 {
            if webmsgok {
                say(events, &Messages::you_tear_the_web(yours, locale));
            }
            self.deltrap(trap, events);
        }
        self.set_utrap(tim, UTrapType::Web);
        TRAP_EFFECT_FINISHED
    }

    /// `trapeffect_web`'s steed, which is caught for the hero: mintrap does
    /// all the work. Whether the web holds it.
    // C: trap.c trapeffect_web
    fn steed_in_web(&mut self, steed: ActorId, trflags: u32, events: &mut Vec<GameEvent>) -> bool {
        // mtmp location might not be up to date
        self.arena.actors[steed].coord = self.hero_coord();
        if self.mintrap(steed, trflags, events) == MTrap::NotCaught {
            return false;
        }
        self.arena.actors[steed].mon.mtrapped = false;
        true
    }

    /// `trapeffect_web`'s turns in the web for a strength of `str`; 0 tears
    /// it.
    // C: trap.c trapeffect_web
    fn time_in_web(&mut self, str: i32) -> u32 {
        match str {
            ..=3 => 6 + self.rn2(6),
            4..=5 => 4 + self.rn2(6),
            6..=8 => 4 + self.rn2(4),
            9..=11 => 2 + self.rn2(4),
            12..=14 => 2 + self.rn2(2),
            15..=17 => self.rnd(2),
            18..=68 => 1,
            _ => 0,
        }
    }

    /// `trapeffect_web` of a monster.
    // C: trap.c trapeffect_web
    fn mon_in_web(&mut self, mon: ActorId, trap: Coord, events: &mut Vec<GameEvent>) -> i32 {
        let Some(mptr) = self.mdat(mon).cloned() else {
            return TRAP_EFFECT_FINISHED;
        };
        let in_sight = self.trap_in_sight(mon);
        if webmaker(&mptr) || self.mu_maybe_destroy_web(mon, in_sight, trap, events) {
            return TRAP_EFFECT_FINISHED;
        }
        let (yours, locale) = (self.made_by_hero(trap), self.locale);
        let who = self.monster_view(mon);
        let bear = matches!(mptr.id, Some(M::OWLBEAR | M::BUGBEAR));
        if bear && !in_sight {
            // not modelled: Soundeffect (M8)
            if let Some(you_hear) = self.you_hear() {
                say(
                    events,
                    &Messages::roaring_of_a_confused_bear(you_hear, locale),
                );
            }
            self.arena.actors[mon].mon.mtrapped = true;
            return self.trap_result(mon, false);
        }
        let long = self.arena.actors[mon].mon.wormno != 0 && self.count_wsegs(mon) > 5;
        if !tears_webs(&mptr) && !long {
            if in_sight {
                say(events, &Messages::mon_caught_in_web(&who, yours, locale));
                self.seetrap(trap);
            }
            self.arena.actors[mon].mon.mtrapped = true;
            return self.trap_result(mon, false);
        }
        // C's `else if (forcetrap && !mtmp->mtrapped)`, "%s avoids %s spider
        // web!", is never reached: what does not tear the web is trapped
        if !is_web_breaker(&mptr) {
            self.arena.actors[mon].mon.mtrapped = false;
        }
        if in_sight {
            say(events, &Messages::mon_tears_the_web(&who, yours, locale));
        }
        self.deltrap(trap, events);
        self.trap_result(mon, false)
    }
}

/// `trapeffect_web`'s list of those who tear a web, fairly arbitrary: it
/// deliberately excludes wumpus and giant or ettin zombies and mummies.
// C: trap.c trapeffect_web
fn is_web_breaker(mptr: &MonsterDef) -> bool {
    matches!(
        mptr.id,
        Some(
            M::TITANOTHERE
                | M::BALUCHITHERIUM
                | M::PURPLE_WORM
                | M::JABBERWOCK
                | M::IRON_GOLEM
                | M::BALROG
                | M::KRAKEN
                | M::MASTODON
                | M::ORION
                | M::NORN
                | M::CYCLOPS
                | M::LORD_SURTUR
        )
    )
}

/// [`is_web_breaker`], a giant, or a dragon that is not a baby.
// C: trap.c trapeffect_web
fn tears_webs(mptr: &MonsterDef) -> bool {
    // S_GIANT, S_DRAGON
    is_web_breaker(mptr) || mptr.glyph == 'H' || (mptr.glyph == 'D' && extra_nasty(mptr))
}
