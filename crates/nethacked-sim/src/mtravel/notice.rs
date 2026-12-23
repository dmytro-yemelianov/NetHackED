//! What the hero notices of the monsters near her (V2; C hack.c
//! `notice_mon`, `notice_all_mons`; mon.c `see_monster_closeup`,
//! `see_nearby_monsters`).

use nethacked_arena::{ActorId, MApType};
use nethacked_data::mondata::is_hider;
use nethacked_i18n::Messages;

use crate::events::GameEvent;
use crate::props::effects::dist2;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `a11y.mon_notices`: an option, off by default, that tells of each
    /// monster that comes into view.
    // not modelled: the option itself (M8)
    fn mon_notices(&self) -> bool {
        false
    }

    /// C `notice_mon(mtmp)` (hack.c:1708): with the option, "You see a
    /// jackal." the first time the hero spots `mon`; one she no longer spots
    /// may be told of again.
    // C: hack.c notice_mon
    pub fn notice_mon(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        if !self.mon_notices() {
            return;
        }
        let m = &self.arena.actors[mon];
        let hidden =
            matches!(m.mon.m_ap_type, MApType::Furniture | MApType::Object) || m.mon.mundetected;
        let hider = self.mdat(mon).is_some_and(is_hider);
        let spot = self.canspotmon(m) && !(hider && hidden);
        if spot && !m.mon.mspotted && m.hp > 0 {
            let seen = self.canseemon(m);
            self.arena.actors[mon].mon.mspotted = true;
            let (view, peaceful) = (self.monster_view(mon), self.arena.actors[mon].is_peaceful);
            let who = nethacked_i18n::monnam::noticed_nam(&view, peaceful, self.locale);
            say(events, &Messages::you_notice(&who, seen, self.locale));
        } else if !spot {
            self.arena.actors[mon].mon.mspotted = false;
        }
    }

    /// C `notice_all_mons(reset)` (hack.c:1744): `notice_mon` for each monster
    /// she spots, nearest first; with `reset` those she does not spot are
    /// forgotten.
    // C: hack.c notice_all_mons
    pub fn notice_all_mons(&mut self, reset: bool, events: &mut Vec<GameEvent>) {
        if !self.mon_notices() {
            return;
        }
        let hero = self.hero_coord();
        let mut spotted = Vec::new();
        for mon in self.fmon() {
            let m = &self.arena.actors[mon];
            if m.hp == 0 {
                continue;
            }
            if self.canspotmon(m) {
                spotted.push(mon);
            } else if reset {
                self.arena.actors[mon].mon.mspotted = false;
            }
        }
        spotted.sort_by_key(|m| dist2(self.arena.actors[*m].coord, hero));
        for mon in spotted {
            self.notice_mon(mon, events);
        }
    }

    /// C `see_monster_closeup(mtmp, photo)` (mon.c:5971): the hero has seen
    /// `mon`'s kind next to her, or photographed it.
    // not modelled: `mvitals[].seen_close` and `photographed`, the counts of
    // the hero's lifelist (M8), and a tourist's photographs, her
    // `more_experienced` and `newexplevel` (M7)
    // C: mon.c see_monster_closeup
    pub fn see_monster_closeup(&mut self, _mon: ActorId, _photo: bool) {}

    /// C `see_nearby_monsters()` (mon.c:6025): the kinds of the monsters next
    /// to the hero that she sees are seen close up.
    // C: mon.c see_nearby_monsters
    pub fn see_nearby_monsters(&mut self) {
        if self.hallucination() || (self.blind() && !self.blind_telepat()) {
            return;
        }
        let hero = self.hero_coord();
        let near: Vec<ActorId> = self
            .fmon()
            .into_iter()
            .filter(|m| dist2(self.arena.actors[*m].coord, hero) <= 2)
            .collect();
        for mon in near {
            let m = &self.arena.actors[mon];
            if self.canseemon(m) || (m.mon.mundetected && self.sensemon(m)) {
                self.see_monster_closeup(mon, false);
            }
        }
    }
}
