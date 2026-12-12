//! The potions that detect (C `potion.c` `peffect_monster_detection` and
//! `peffect_object_detection`, `detect.c`): what they show by their blessing
//! before they say a line.

use nethacked_arena::{chain, inv_rank, ItemId, ItemLocation, ItemRecord};
use nethacked_data::{props::intrinsic::TIMEOUT, Prop};
use nethacked_i18n::Messages;
use nethacked_types::Buc;

use super::by_quaff::Quaffed;
use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// A blessed potion lets the hero detect monsters for a while, and shows
    /// itself by the first one on the level; the others look once.
    // C: potion.c peffect_monster_detection, detect.c monster_detect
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
        } else {
            self.rn1(100, 100) // C: rn2(100) + 100
        };
        self.incr_itimeout(Prop::DetectMonsters, i);
        // not modelled: the remembered, unseen monsters go from the map (M5)
        let steed = self.hero.mount.as_ref().map(|m| m.steed_id); // not on C's map
        let mut monsters = self.arena.actors.iter();
        let someone = monsters.any(|(id, m)| !m.is_player && !m.is_dead && Some(id) != steed);
        // not modelled: a hero swallowed (M5) or underwater (M6), who goes on
        // with monster_detect
        if !someone {
            say(events, Messages::you_feel_lonely(self.locale));
        }
        match (already, someone) {
            (true, _) => Quaffed::Nothing,
            (false, true) => Quaffed::Shown,
            (false, false) => Quaffed::Unknown,
        }
    }

    /// Object detection: a blessed potion shows the hero every object of the
    /// level and of the pack, itself too, before it finds one or none.
    // C: potion.c peffect_object_detection, detect.c object_detect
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
    // C: detect.c object_detect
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
        // not modelled: the buried objects (M6)
        let monsters = self.arena.actors.iter();
        let monsters = monsters.filter(|(_, m)| !m.is_player && !m.is_dead);
        let mut fmon: Vec<_> = monsters.map(|(id, _)| id).collect();
        fmon.reverse(); // C has the newest monster first
        for mon in fmon {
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
