//! Detecting objects and monsters (C `detect.c` `object_detect`,
//! `monster_detect`), of the potions, the spells, the fountain and the ball.

use nethacked_arena::{chain, inv_rank, ActorId, ItemId, ItemLocation, ItemRecord, MApType};
use nethacked_data::{MonsterSpeciesId as M, ObjIdx};
use nethacked_dungeon::Posed;
use nethacked_i18n::{BrowseGoal, Messages};
use nethacked_types::{Buc, Coord, ItemClass};

use super::gold::Detected;
use super::objects::{Mapping, Stale};
use super::{TER_DETECT, TER_MON, TER_OBJ};
use crate::events::GameEvent;
use crate::memory::posed_as;
use crate::mtravel::levels::helpless;
use crate::question::BrowseView;
use crate::world::{say, SimulationWorld};

/// S_WORM_TAIL, the class of a long worm's tail.
const WORM_TAIL: char = '~';

impl SimulationWorld {
    /// C `map_monst(mtmp, showtail)`: the monster shows while she looks about.
    // not modelled: worm.c detect_wsegs, the tail of a long worm (display, M8)
    // C: detect.c map_monst
    pub(crate) fn map_monst(&self, mtmp: ActorId, at: Coord, view: &mut BrowseView) {
        view.monsters.push((at, mtmp));
    }

    /// Looks for monsters, all of them or those of a class, and shows them
    /// once; `otmp` detects, a cursed one wakes the sleepers.
    // C: detect.c monster_detect
    pub(crate) fn monster_detect(
        &mut self,
        otmp: Option<&ItemRecord>,
        mclass: Option<char>,
        events: &mut Vec<GameEvent>,
    ) -> Detected {
        let monsters = self.detectable_monsters();
        if monsters.is_empty() {
            let line = Messages::you_feel_threatened(self.hallucination(), self.locale);
            return Detected::Nothing(line.to_owned());
        }
        let buc = otmp.map(|otmp| otmp.buc);
        let unconstrained = self.unconstrain_map();
        let mut woken = false;
        let mut view = BrowseView {
            ter_typ: TER_DETECT | TER_MON,
            ..BrowseView::default()
        };
        for (mon, at) in monsters {
            let worm = self.mdat(mon).and_then(|d| d.id) == Some(M::LONG_WORM);
            let wanted = mclass.is_none_or(|class| {
                self.mdat(mon).is_some_and(|d| d.glyph == class) || (worm && class == WORM_TAIL)
            });
            if wanted {
                self.map_monst(mon, at, &mut view);
            }
            if buc == Some(Buc::Cursed) && helpless(&self.arena.actors[mon]) {
                self.wake_from_all(mon);
                woken = true;
            }
        }
        say(events, Messages::sense_presence_of_monsters(self.locale));
        if woken {
            say(events, Messages::monsters_sense_you(self.locale));
        }
        // a blessed one is persistent: C just shows the updated map
        if buc != Some(Buc::Blessed) || unconstrained {
            self.browse_map(view, BrowseGoal::Monster.text(self.locale));
        }
        self.map_redisplay();
        Detected::Something { known: true }
    }

    /// C `mtmp->msleeping = mtmp->mfrozen = 0; mtmp->mcanmove = 1`.
    // C: part of detect.c monster_detect
    fn wake_from_all(&mut self, mon: ActorId) {
        let m = &mut self.arena.actors[mon];
        m.mon.msleeping = false;
        m.mon.mfrozen = 0;
        m.mon.mcanmove = true;
    }

    /// The object of a class that shows for `obj`, itself without a class.
    // C: part of detect.c object_detect
    fn shows_for(&self, obj: ItemId, class: Option<ItemClass>) -> Option<ItemId> {
        class.map_or(Some(obj), |class| self.o_in(obj, class))
    }

    /// Whether `mon` plays an object of the class, for a cursed detector.
    // C: part of detect.c object_detect
    fn plays_object(&self, mon: ActorId, class: Option<ItemClass>) -> bool {
        let m = &self.arena.actors[mon].mon;
        let idx = u16::try_from(m.mappearance).ok();
        let row = idx.and_then(ObjIdx::from_c_otyp);
        let of = row.map(|idx| self.objects.row(idx).class);
        m.m_ap_type == MApType::Object && (class.is_none() || class == of)
    }

    /// `ct` and `ctu`: the objects elsewhere, which count what a monster
    /// carries, and those under the hero.
    // C: part of detect.c object_detect
    fn count_objects(&self, cursed: bool, class: Option<ItemClass>) -> (u32, u32) {
        let (mut ct, mut ctu) = (0, 0);
        let (here, floor) = (self.hero_coord(), self.floor_objects());
        for (obj, at) in floor.into_iter().chain(self.buriedobjlist()) {
            if self.shows_for(obj, class).is_some() {
                match at == here {
                    true => ctu += 1,
                    false => ct += 1,
                }
            }
        }
        for (mon, _) in self.detectable_monsters() {
            let pack = self.minvent(mon).into_iter();
            ct += pack.filter(|o| self.shows_for(*o, class).is_some()).count() as u32;
            if (cursed && self.plays_object(mon, class)) || self.shows_gold(mon, class) {
                ct += 1;
                break;
            }
        }
        (ct, ctu)
    }

    fn shows_gold(&self, mon: ActorId, class: Option<ItemClass>) -> bool {
        self.findgold(mon).is_some() && class.is_none_or(|class| class == ItemClass::Coin)
    }

    /// Looks for objects, all of them or those of a class.
    // not modelled: a class whose symbol is the player's own for boulders
    // (options, M8)
    // C: detect.c object_detect
    pub(crate) fn object_detect(
        &mut self,
        detector: Option<&mut ItemRecord>,
        class: Option<ItemClass>,
        events: &mut Vec<GameEvent>,
    ) -> Detected {
        let buc = detector.as_ref().map(|d| d.buc);
        let cursed = buc == Some(Buc::Cursed);
        let teaches = |c| matches!(c, ItemClass::Potion | ItemClass::Spellbook);
        if let Some(d) = detector.filter(|d| teaches(d.class) && d.buc == Buc::Blessed) {
            self.observe_all_objects(d);
        }
        let vague = self.hallucination() || (self.confusion() && class == Some(ItemClass::Scroll));
        let stuff = (!vague).then_some(class);
        let (ct, ctu) = self.count_objects(cursed, class);
        let stale = self.clear_stale_map(class.map_or(Stale::All, Stale::Class));
        if !stale && ct == 0 {
            if ctu == 0 {
                let line = Messages::you_feel_a_lack(self.locale);
                return Detected::Nothing(line.to_owned());
            }
            say(events, &Messages::sense_objects_nearby(stuff, self.locale));
            return Detected::Something { known: true };
        }
        let _ = self.unconstrain_map();
        let map = self.map_all_objects(cursed, class);
        let line = Messages::detect_objects(ct != 0, stuff, self.locale);
        say(events, &line);
        match ct {
            0 => self.map_redisplay(),
            _ => self.browse_found(map, TER_OBJ, BrowseGoal::Object),
        }
        Detected::Something { known: true }
    }

    /// First what is buried, then the top of each pile, then the first thing
    /// of each monster's pack: the later shows.
    // C: part of detect.c object_detect
    fn map_all_objects(&mut self, cursed: bool, class: Option<ItemClass>) -> Mapping {
        let mut map = Mapping::default();
        for (obj, at) in self.buriedobjlist() {
            if let Some(otmp) = self.shows_for(obj, class) {
                self.map_found(at, otmp, &mut map);
            }
        }
        let mut squares: Vec<Coord> = self.floor_objects().iter().map(|(_, at)| *at).collect();
        squares.sort_unstable_by_key(|at| (at.x, at.y));
        squares.dedup();
        for at in squares {
            let mut pile = self.arena.items_at_floor(at).into_iter();
            if let Some(otmp) = pile.find_map(|obj| self.shows_for(obj, class)) {
                self.map_found(at, otmp, &mut map);
            }
        }
        for (mon, at) in self.detectable_monsters() {
            let mut pack = self.minvent(mon).into_iter();
            if let Some(otmp) = pack.find_map(|obj| self.shows_for(obj, class)) {
                self.map_found(at, otmp, &mut map);
            }
            // a mimic overrides what it carries
            if cursed && self.plays_object(mon, class) {
                let posed = posed_as(&self.arena.actors[mon].mon);
                if let Some(Posed::Object { otyp, corpsenm }) = posed {
                    self.map_fake_object(at, otyp, corpsenm, &mut map);
                }
            } else if self.shows_gold(mon, class) {
                self.map_monsters_gold(at, &mut map);
            }
        }
        map
    }

    /// The `do_dknown` loops of `object_detect`: the pack, the floor, then
    /// what the monsters carry. The engine has used the potion `detector` up
    /// already; in C it is still in the pack, at its letter. A spell's book
    /// is in no pack.
    // C: part of `object_detect` (detect.c)
    fn observe_all_objects(&mut self, detector: &mut ItemRecord) {
        let rank = |item: &ItemRecord| inv_rank(item.obj.invlet);
        let pack = self.invent();
        let before = |id: &ItemId| rank(&self.arena.items[*id]) < rank(detector);
        let (before, after) = pack.split_at(pack.partition_point(before));
        for obj in before {
            self.observe_recursively(*obj);
        }
        if detector.class == ItemClass::Potion {
            self.observe_used(detector);
        }
        for obj in after {
            self.observe_recursively(*obj);
        }
        for obj in self.floor_chain() {
            self.observe_recursively(obj);
        }
        for (obj, _) in self.buriedobjlist() {
            self.observe_recursively(obj);
        }
        for (mon, _) in self.detectable_monsters() {
            for obj in chain(&self.arena.items, &ItemLocation::CarriedBy(mon)) {
                self.observe_recursively(obj);
            }
            if self.shows_gold(mon, None) {
                break; // the detector is blessed, no mimic plays a part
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
    pub(super) fn floor_chain(&self) -> Vec<ItemId> {
        let floor = self.arena.items.iter();
        let floor = floor.filter(|(_, item)| matches!(item.location, ItemLocation::Floor(_)));
        let mut ids: Vec<_> = floor.map(|(id, item)| (item.link, id)).collect();
        ids.sort_by_key(|(link, _)| std::cmp::Reverse(*link));
        ids.into_iter().map(|(_, id)| id).collect()
    }
}
