//! A thrown rock skipping over water: C `zap.c bhit`'s skipping rocks and
//! `skiprange`.

use nethacked_arena::{ActorId, ItemId};
use nethacked_data::ItemKindId as K;
use nethacked_i18n::Messages;
use nethacked_types::{Coord, Tile};

use super::Shot;
use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

/// C bhit's `skiprange_start`, `skiprange_end`, `allow_skip`, `in_skip`
/// and `skipcount`; `start` is 0 for anything but a thrown rock.
#[derive(Debug, Default)]
pub(super) struct RockSkip {
    start: i32,
    end: i32,
    allow: bool,
    in_skip: bool,
    count: u32,
}

impl SimulationWorld {
    /// C `skiprange(range, &start, &end)`: where the rock first touches
    /// the water and where it leaves it.
    // C: zap.c skiprange
    fn skiprange(&mut self, range: i32) -> (i32, i32) {
        let tr = range / 4;
        let tmp = range
            - if tr > 0 {
                self.rnd(tr as u32) as i32
            } else {
                0
            };
        let mut end = tmp - (tmp / 4) * self.rnd(3) as i32;
        if end >= tmp {
            end = tmp - 1;
        }
        (tmp, end)
    }

    /// bhit's setup for a thrown rock (zap.c:3856-3859): `skiprange`,
    /// then `allow_skip = !rn2(3)`.
    // C: zap.c bhit
    pub(super) fn rock_skip(&mut self, obj: ItemId, range: i32) -> RockSkip {
        if self.otyp(obj) != Some(K::ROCK) {
            return RockSkip::default();
        }
        let (start, end) = self.skiprange(range);
        let allow = self.rn2(3) == 0;
        RockSkip {
            start,
            end,
            allow,
            ..RockSkip::default()
        }
    }

    /// bhit's iron bars at `shot.bhitpos`: whether they stop the missile
    /// `obj`, which may break on them (then `shot.thrown` is `None`). A small
    /// one is never stopped right beside the hero.
    // C: zap.c bhit
    pub(super) fn bars_stop(
        &mut self,
        obj: ItemId,
        shot: &mut Shot,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let bars = shot.bhitpos;
        if *self.level.get_tile(bars) != Tile::IronBars {
            return false;
        }
        let (x, y) = (bars.x as isize - shot.dx, bars.y as isize - shot.dy);
        let from = Coord::new_unchecked(x as usize, y as usize);
        let point_blank = from == self.hero_coord();
        let always = i32::from(!point_blank && self.rn2(5) == 0);
        let mut left = Some(obj);
        if !self.hits_bars(&mut left, from, bars, always, 1, events) {
            return false;
        }
        if left.is_none() {
            shot.thrown = None;
        }
        shot.bhitpos = from;
        true
    }

    /// bhit's skipping rocks at `at`, `range` squares left
    /// (zap.c:3941-3972): the rock skips off water and passes over a
    /// monster in it. Returns the monster the rock still meets.
    // C: zap.c bhit
    pub(super) fn skip_rock(
        &mut self,
        skip: &mut RockSkip,
        (obj, at, range): (ItemId, Coord, i32),
        mon: Option<ActorId>,
        events: &mut Vec<GameEvent>,
    ) -> Option<ActorId> {
        let name = self.obj_name(obj);
        if skip.start != 0 && range == skip.start && skip.allow {
            if self.is_pool(at) && mon.is_none() {
                skip.in_skip = true;
                // Yname2 or yname (zap.c:3949-3953) name it, blind or not
                self.observe_for_name(obj);
                let blind = self.blind();
                let line = Messages::rock_skips(
                    name.obj(),
                    name.whose(),
                    skip.count > 0,
                    blind,
                    self.unaware(),
                    self.locale,
                );
                if !blind || self.you_hear().is_some() {
                    say(events, &line);
                }
                skip.count += 1;
            } else if skip.start > skip.end + 1 {
                skip.start -= 1;
            }
        }
        if !skip.in_skip {
            return mon;
        }
        if range <= skip.end {
            skip.in_skip = false;
            if range > 3 {
                // another bounce?
                (skip.start, skip.end) = self.skiprange(range);
            }
        } else if let Some(m) = mon.filter(|m| self.m_in_water(*m)) {
            if !self.blind() && self.canspotmon(&self.arena.actors[m]) {
                self.observe_for_name(obj);
                let target = self.mon_nam(&self.arena.actors[m]);
                say(
                    events,
                    &Messages::rock_passes_over(name.obj(), name.whose(), &target, self.locale),
                );
            }
            return None;
        }
        mon
    }

    /// C `M_IN_WATER(ptr)` (zap.c:61): an eel or a form that cannot drown.
    fn m_in_water(&self, mon: ActorId) -> bool {
        let def = self
            .arena
            .actors
            .get(mon)
            .and_then(|a| self.ruleset.monster_for_actor(a));
        def.is_some_and(|d| {
            // C cant_drown: is_swimmer || amphibious || breathless
            d.glyph == ';'
                || ["swim", "amphibious", "breathless"]
                    .iter()
                    .any(|f| d.has_flag(f))
        })
    }
}
