//! The hero held in a trap tries to walk out of it (C hack.c `trapmove`),
//! card T2.

use nethacked_i18n::monnam::y_monnam;
use nethacked_i18n::{HeldIn, Messages};
use nethacked_types::Coord;

use crate::events::GameEvent;
use crate::mtravel::is_pit;
use crate::props::effects::dist2;
use crate::sight::UTrapType;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `trapmove(x, y, desttrap)`: the hero in a trap tries to walk to
    /// `at`, where the trap `desttrap` may be. Whether the step goes on to
    /// `at`: all failures and most escapes leave her where she is. The caller
    /// calls [`Self::reset_utrap`] once `utrap` is 0.
    // not modelled: the option `verbose`, on (M8)
    // C: hack.c trapmove
    pub(crate) fn trapmove(
        &mut self,
        at: Coord,
        desttrap: Option<Coord>,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        if self.plight.utrap == 0 {
            return true; // sanity check
        }
        let steed = self.usteed();
        let steed = steed.map(|s| y_monnam(&self.monster_view(s), self.locale));
        let steed = steed.as_deref();
        let here = self.hero_coord();
        match self.plight.utraptype {
            UTrapType::BearTrap => {
                self.still_held(HeldIn::BearTrap, steed, events);
                // [why does diagonal movement give quickest escape?]
                if (at.x != here.x && at.y != here.y) || self.rn2(5) == 0 {
                    self.plight.utrap -= 1;
                }
                if self.plight.utrap == 0 {
                    say(events, &Messages::finally_free(steed, false, self.locale));
                }
            }
            UTrapType::Pit => {
                let next = desttrap.and_then(|c| self.level.traps.get(&c));
                if next.is_some_and(|t| t.tseen && is_pit(t.trap_type)) {
                    return true; // move into adjacent pit
                }
                // try to escape; position stays same regardless of success
                self.climb_pit(events);
            }
            UTrapType::Web => self.held_in_web(steed, events),
            UTrapType::Lava => self.held_in_lava(at, steed, events),
            UTrapType::InFloor => {
                self.plight.utrap -= 1;
                if self.plight.utrap != 0 {
                    let surface = self.surface(here);
                    self.still_held(HeldIn::Floor(surface), steed, events);
                } else {
                    say(events, &Messages::finally_free(steed, false, self.locale));
                }
            }
            UTrapType::BuriedBall => return self.held_by_ball(at, steed, events),
            // C: impossible("trapmove: trapped in nothing?")
            UTrapType::None => {}
        }
        false
    }

    fn still_held(&self, held: HeldIn<'_>, steed: Option<&str>, events: &mut Vec<GameEvent>) {
        self.norep(events, &Messages::held_in(held, steed, self.locale));
    }

    /// `trapmove` out of a web.
    // C: hack.c trapmove
    fn held_in_web(&mut self, steed: Option<&str>, events: &mut Vec<GameEvent>) {
        if self.u_wield_art("ART_STING") {
            // escape trap but don't move and don't destroy it
            self.plight.utrap = 0; // caller will call reset_utrap()
            say(events, Messages::sting_cuts_the_web(self.locale));
            return;
        }
        self.plight.utrap -= 1;
        if self.plight.utrap != 0 {
            self.still_held(HeldIn::Web, steed, events);
        } else {
            say(events, &Messages::out_of_the_web(steed, self.locale));
        }
    }

    /// `trapmove` out of molten lava, which the hero leaves only for a
    /// square without any. The low byte of `utrap` counts the way out.
    // not modelled: hliquid's hallucinated liquids (M7); u.umoved, which the
    // engine sets only for a hero who moved (M7)
    // C: hack.c trapmove
    fn held_in_lava(&mut self, at: Coord, steed: Option<&str>, events: &mut Vec<GameEvent>) {
        self.still_held(HeldIn::Lava, steed, events);
        if self.level.get_tile(at).is_lava() {
            return;
        }
        self.plight.utrap -= 1;
        if self.plight.utrap & 0xff == 0 {
            self.plight.utrap = 0;
            say(events, &Messages::edge_of_the_lava(steed, self.locale));
        }
    }

    /// `trapmove` of a hero on the chain of a buried ball: she moves within
    /// a square of the ball.
    // C: hack.c trapmove
    fn held_by_ball(
        &mut self,
        at: Coord,
        steed: Option<&str>,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let ball = self.buried_ball(self.hero_coord());
        if ball.is_some_and(|(_, cc)| dist2(at, cc) <= 2) {
            // ugly hack: some message, else the next "you are chained to the
            // buried ball" would be suppressed by Norep
            self.norep(events, Messages::within_the_chains_reach(self.locale));
            return true;
        }
        self.plight.utrap -= 1;
        if self.plight.utrap != 0 {
            self.still_held(HeldIn::BuriedBall, steed, events);
        } else {
            say(events, &Messages::finally_free(steed, true, self.locale));
            self.buried_ball_to_punishment(events);
        }
        false
    }
}
