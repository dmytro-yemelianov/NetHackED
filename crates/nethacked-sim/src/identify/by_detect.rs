//! The potions that detect (C `potion.c` `peffect_monster_detection` and
//! `peffect_object_detection`, `detect.c`): what they show by their blessing
//! before they say a line. And what the hero finds next to her when she
//! searches or is warned (C `detect.c` `mfind0`, `warnreveal`).

use nethacked_arena::{chain, inv_rank, ActorId, ItemId, ItemLocation, ItemRecord, MApType};
use nethacked_data::mondata::{hides_under, is_hider};
use nethacked_data::{props::intrinsic::TIMEOUT, Prop};
use nethacked_i18n::{monnam, Messages};
use nethacked_types::{Buc, Coord, ItemClass};

use super::by_quaff::Quaffed;
use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::mturn::swap::tame;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// A blessed potion lets the hero detect monsters for a while, and shows
    /// itself by the first one on the level; the others look once.
    // C: potion.c peffect_monster_detection
    pub(super) fn peffect_monster_detection(
        &mut self,
        otmp: &ItemRecord,
        events: &mut Vec<GameEvent>,
    ) -> Quaffed {
        if otmp.buc != Buc::Blessed {
            // not modelled: `monster_detect` (detect.c) of a monster (M7)
            let line = Messages::you_feel_threatened(self.hallucination(), self.locale);
            self.strange_feeling(otmp, line, events);
            return Quaffed::Unknown;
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
            // C monster_detect: the engulfer is there; its map is display
            say(events, Messages::sense_presence_of_monsters(self.locale));
            self.exercise(Attr::Wis, true, events);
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

    /// Object detection: a blessed potion shows the hero every object of the
    /// level and of the pack, itself too, before it finds one or none.
    // C: potion.c peffect_object_detection
    pub(super) fn peffect_object_detection(
        &mut self,
        otmp: &ItemRecord,
        events: &mut Vec<GameEvent>,
    ) -> Quaffed {
        let mut detector = otmp.clone();
        if otmp.buc == Buc::Blessed {
            self.observe_all_objects(&mut detector);
        }
        // not modelled: `object_detect` (detect.c) of an object (M7)
        self.strange_feeling(&detector, Messages::you_feel_a_lack(self.locale), events);
        Quaffed::Unknown
    }

    /// The `do_dknown` loops of `object_detect`: the pack, the floor, then
    /// what the monsters carry. The engine has used `detector` up already; in
    /// C it is still in the pack, at its letter.
    // C: part of `object_detect` (detect.c)
    fn observe_all_objects(&mut self, detector: &mut ItemRecord) {
        let rank = |item: &ItemRecord| inv_rank(item.obj.invlet);
        let pack = self.invent();
        let before = |id: &ItemId| rank(&self.arena.items[*id]) < rank(detector);
        let (before, after) = pack.split_at(pack.partition_point(before));
        for obj in before {
            self.observe_recursively(*obj);
        }
        self.observe_used(detector);
        for obj in after {
            self.observe_recursively(*obj);
        }
        for obj in self.floor_chain() {
            self.observe_recursively(obj);
        }
        for (obj, _) in self.buriedobjlist() {
            self.observe_recursively(obj);
        }
        for mon in self.fmon() {
            if self.arena.actors[mon].is_dead {
                continue;
            }
            for obj in chain(&self.arena.items, &ItemLocation::CarriedBy(mon)) {
                self.observe_recursively(obj);
            }
        }
    }

    /// C `observe_object` of an object the engine has used up already.
    // C: o_init.c observe_object
    fn observe_used(&mut self, obj: &mut ItemRecord) {
        if self.hallucination() {
            return;
        }
        obj.obj.dknown = true;
        if let Some(otyp) = self.kind_of(obj) {
            self.discover_object(otyp, false, true, false);
        }
    }

    /// `obj` is seen, and what is in it.
    // C: detect.c observe_recursively
    fn observe_recursively(&mut self, obj: ItemId) {
        self.observe_object(obj);
        for inside in self.arena.items_in_container(obj) {
            self.observe_recursively(inside);
        }
    }

    /// C `fobj`: the level's objects, the newest first.
    fn floor_chain(&self) -> Vec<ItemId> {
        let floor = self.arena.items.iter();
        let floor = floor.filter(|(_, item)| matches!(item.location, ItemLocation::Floor(_)));
        let mut ids: Vec<_> = floor.map(|(id, item)| (item.link, id)).collect();
        ids.sort_by_key(|(link, _)| std::cmp::Reverse(*link));
        ids.into_iter().map(|(_, id)| id).collect()
    }
}
