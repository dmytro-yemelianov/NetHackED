//! The potions that detect (C `potion.c` `peffect_monster_detection` and
//! `peffect_object_detection`, `detect.c`): what they show by their blessing
//! before they say a line. And what the hero finds next to her when she
//! searches or is warned (C `detect.c` `mfind0`, `warnreveal`).

use nethacked_arena::{ActorId, ItemRecord, MApType};
use nethacked_data::mondata::{hides_under, is_hider};
use nethacked_data::{props::intrinsic::TIMEOUT, Prop};
use nethacked_i18n::{monnam, Messages};
use nethacked_types::{Buc, Coord, ItemClass};

use super::by_quaff::Quaffed;
use crate::attributes::Attr;
use crate::detect::Detected;
use crate::events::GameEvent;
use crate::mturn::swap::tame;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// A blessed potion lets the hero detect monsters for a while, and shows
    /// itself by the first one on the level; the others look once.
    // C: potion.c peffect_monster_detection
    pub(crate) fn peffect_monster_detection(
        &mut self,
        otmp: &ItemRecord,
        events: &mut Vec<GameEvent>,
    ) -> Quaffed {
        if otmp.buc != Buc::Blessed {
            let detected = self.monster_detect(Some(otmp), None, events);
            return self.detected_by_drinking(otmp, detected, events);
        }
        let already = self.detect_monsters();
        // after a while, repeated uses become less effective
        let i = if self.uprop(Prop::DetectMonsters).intrinsic & TIMEOUT >= 300 {
            1
        } else if otmp.class == ItemClass::Spellbook {
            self.rn1(40, 21)
        } else {
            self.rn1(100, 100) // C: rn2(100) + 100
        };
        self.incr_itimeout(Prop::DetectMonsters, i);
        for at in std::mem::take(&mut self.level.remembered_unseen) {
            self.unmap_object(at); // C newsym: the memory's update after the step
        }
        let steed = self.hero.mount.as_ref().map(|m| m.steed_id); // not on C's map
        let mut monsters = self.arena.actors.iter();
        let someone = monsters.any(|(id, m)| {
            !m.is_player && !m.is_dead && Some(id) != steed && !crate::mtravel::is_migrating(m)
        });
        // if swallowed or underwater, fall through to uncursed case
        if self.plight.uswallow || self.plight.uinwater {
            let detected = self.monster_detect(Some(otmp), None, events);
            if self.detected_by_drinking(otmp, detected, events) == Quaffed::Unknown {
                return Quaffed::Unknown; // C returns 1: no more than its line
            }
        } else {
            self.see_monsters(events);
            if !someone {
                say(events, Messages::you_feel_lonely(self.locale));
            }
        }
        match (already, someone) {
            (true, _) => Quaffed::Nothing,
            (false, true) => Quaffed::Shown,
            (false, false) => Quaffed::Unknown,
        }
    }

    /// C `mfind0(mtmp, via_warning)`: the hero who searches, or is warned,
    /// finds the monster next to her: a mimic shows itself, a hider comes
    /// out. `1`: she found it and the search ends; `0`: nothing there; `-1`:
    /// the search goes on (no warning of it, or an 'I' marks it already).
    // C: detect.c mfind0
    pub(crate) fn mfind0(
        &mut self,
        mtmp: ActorId,
        via_warning: bool,
        ev: &mut Vec<GameEvent>,
    ) -> i32 {
        let m = &self.arena.actors[mtmp];
        let at = m.coord;
        if via_warning && self.warning_of(m) == 0 {
            return -1;
        }
        let found = match m.mon.m_ap_type {
            MApType::Nothing => self.hider_found(mtmp, via_warning, ev),
            _ => {
                self.seemimic(mtmp, ev);
                true
            }
        };
        if !found {
            return 0;
        }
        if !self.canspotmon(&self.arena.actors[mtmp]) && self.level.remembered_unseen.contains(&at)
        {
            // logically it takes time, but she would find the same monster
            // every turn
            return -1;
        }
        self.exercise(Attr::Wis, true, ev);
        let m = &self.arena.actors[mtmp];
        if !self.canspotmon(m) {
            self.map_invisible(at);
            say(ev, Messages::feel_unseen_monster(self.locale));
        } else if !self.sensemon(m) {
            let view = self.monster_view(mtmp);
            let name = match tame(m) {
                true => monnam::y_monnam(&view, self.locale),
                false => monnam::a_monnam(&view, self.locale),
            };
            say(ev, &Messages::find_monster(&name, self.locale));
        }
        1
    }

    /// `mfind0` of a monster that plays nothing: found if she does not spot
    /// it, or if it hid and comes out (C's `newsym` is the memory's update
    /// after the step).
    // C: detect.c mfind0
    fn hider_found(&mut self, mtmp: ActorId, via_warning: bool, ev: &mut Vec<GameEvent>) -> bool {
        let m = &self.arena.actors[mtmp];
        // not only for one she does not spot: sensed ones come out too
        let unseen = !self.canspotmon(m);
        let hider = self
            .mdat(mtmp)
            .is_some_and(|d| is_hider(d) || hides_under(d) || d.glyph == ';'); // S_EEL
        if !(m.mon.mundetected && hider) {
            return unseen;
        }
        if via_warning && unseen {
            say(ev, Messages::danger_sense(self.blind(), self.locale));
        }
        self.arena.actors[mtmp].mon.mundetected = false;
        true
    }

    /// C `warnreveal()`: each turn Warning finds a hidden monster next to the
    /// hero that it warns her of.
    // C: detect.c warnreveal
    pub(crate) fn warnreveal(&mut self, events: &mut Vec<GameEvent>) {
        let here = self.hero_coord();
        for x in here.x.saturating_sub(1)..=here.x + 1 {
            for y in here.y.saturating_sub(1)..=here.y + 1 {
                // C isok: column 0 is never on the map
                let Some(c) = Coord::new(x, y).filter(|c| c.x >= 1 && *c != here) else {
                    continue;
                };
                let Some(mon) = self.m_at(c) else {
                    continue;
                };
                let m = &self.arena.actors[mon];
                if self.warning_of(m) != 0 && m.mon.mundetected {
                    self.mfind0(mon, true, events);
                }
            }
        }
    }

    /// Object detection, by the potion or the spell.
    // C: potion.c peffect_object_detection
    pub(crate) fn peffect_object_detection(
        &mut self,
        otmp: &ItemRecord,
        events: &mut Vec<GameEvent>,
    ) -> Quaffed {
        let mut detector = otmp.clone();
        let detected = self.object_detect(Some(&mut detector), None, events);
        self.detected_by_drinking(&detector, detected, events)
    }

    /// The potion that found nothing says so, `strange_feeling`; one that
    /// found something exercises her wisdom.
    // C: part of potion.c peffect_monster_detection, peffect_object_detection
    fn detected_by_drinking(
        &mut self,
        otmp: &ItemRecord,
        detected: Detected,
        events: &mut Vec<GameEvent>,
    ) -> Quaffed {
        match detected {
            Detected::Something { .. } => {
                self.exercise(Attr::Wis, true, events);
                Quaffed::Shown
            }
            Detected::Nothing(line) | Detected::NothingPlain(line) => {
                self.strange_feeling(otmp, &line, events);
                Quaffed::Unknown
            }
        }
    }
}
