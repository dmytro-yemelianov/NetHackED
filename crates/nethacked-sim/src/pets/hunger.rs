//! A pet's hunger (P2; C dogmove.c `dog_hunger`, `dog_starve`).

use nethacked_arena::ActorId;
use nethacked_data::mondata::{carnivorous, herbivorous};
use nethacked_i18n::monnam::y_monnam;
use nethacked_i18n::{LeashLine, Messages};

use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

/// C `DOG_WEAK` (dogmove.c:11): turns past `hungrytime` until a pet weakens.
const DOG_WEAK: i64 = 500;
/// C `DOG_STARVE` (dogmove.c:12): turns past `hungrytime` until it starves.
const DOG_STARVE: i64 = 750;

impl SimulationWorld {
    /// C `dog_starve(mtmp)`: the pet starves to death.
    // C: dogmove.c dog_starve
    pub fn dog_starve(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        if self.arena.actors[mon].mon.mleashed && !self.is_usteed(mon) {
            self.leash_says(LeashLine::GoesSlack, events);
        } else if self.cansee(self.arena.actors[mon].coord) {
            let view = self.monster_view(mon);
            say(events, &Messages::mon_starves(&view, self.locale));
        } else {
            let line = Messages::you_feel_sad_for_a_moment(self.hallucination(), self.locale);
            say(events, line);
        }
        self.mondied(mon, events);
    }

    /// C `dog_hunger(mtmp, edog)`: 500 turns after it got hungry the pet's
    /// maximum falls to a third and it is confused; 750 turns after, it
    /// starves. True when it starved.
    // C: dogmove.c dog_hunger
    pub fn dog_hunger(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) -> bool {
        let moves = self.scheduler.turn as i64;
        let eats = self
            .mdat(mon)
            .is_some_and(|d| carnivorous(d) || herbivorous(d));
        let m = &mut self.arena.actors[mon];
        let Some(edog) = m.mon.edog.as_mut() else {
            return false;
        };
        if moves <= edog.hungrytime + DOG_WEAK {
            return false;
        }
        if !eats {
            // but not too high; it might polymorph
            edog.hungrytime = moves + DOG_WEAK;
            return false;
        }
        if edog.mhpmax_penalty == 0 {
            // starving pets are limited in healing
            let newmhpmax = m.max_hp / 3;
            m.mon.mconf = true;
            edog.mhpmax_penalty = (m.max_hp - newmhpmax) as i32;
            m.max_hp = newmhpmax;
            m.hp = m.hp.min(newmhpmax);
            if m.hp == 0 {
                self.dog_starve(mon, events);
                return true;
            }
            self.weakens(mon, events);
            return false;
        }
        if moves > edog.hungrytime + DOG_STARVE || m.hp == 0 {
            self.dog_starve(mon, events);
            return true;
        }
        false
    }

    /// The line of a pet that weakens: seen, in a line with the hero (it
    /// begs), or not at all.
    // C: dogmove.c dog_hunger
    fn weakens(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        let at = self.arena.actors[mon].coord;
        if self.cansee(at) {
            let view = self.monster_view(mon);
            say(
                events,
                &Messages::mon_confused_from_hunger(&view, self.locale),
            );
        } else if self.couldsee(at) {
            self.beg(mon, events);
        } else {
            let pet = y_monnam(&self.monster_view(mon), self.locale);
            say(events, &Messages::you_feel_worried_about(&pet, self.locale));
        }
        self.stop_occupation(events);
    }
}
