//! The leash (C apply.c): it is tied and untied, and it holds the pet and the
//! hero together. The whistles are in `whistle`.

mod whistle;

use nethacked_arena::{ActorId, ItemId};
use nethacked_data::mondata::{breathless, has_head, is_silent, nolimbs, unsolid};
use nethacked_data::{MonsterDef, MonsterSpeciesId as M};
use nethacked_i18n::{monnam, LeashLine, LeashedTo, Messages, NoLeash};
use nethacked_types::Coord;

use crate::events::GameEvent;
use crate::mdeath::XKILL_NOMSG;
use crate::mtravel::RLOC_NOMSG;
use crate::props::effects::dist2;
use crate::question::Aim;
use crate::world::{say, SimulationWorld};

/// C `MAXLEASHED`.
const MAXLEASHED: usize = 2;

impl SimulationWorld {
    /// The leashes in her pack that are tied to a pet.
    fn leashes_in_use(&self) -> Vec<ItemId> {
        let mut leashes = self.invent();
        leashes.retain(|&o| self.leash_in_use(o));
        leashes
    }

    /// C `number_leashed()`.
    // C: apply.c number_leashed
    pub(crate) fn number_leashed(&self) -> usize {
        self.leashes_in_use().len()
    }

    /// C `o_unleash(otmp)`: the leash is about to be destroyed or stolen.
    // C: apply.c o_unleash
    pub(crate) fn o_unleash(&mut self, otmp: ItemId) {
        let leashmon = std::mem::take(&mut self.arena.items[otmp].obj.leashmon);
        let of = |m: &ActorId| self.arena.actors[*m].mon.m_id == leashmon;
        if let Some(mtmp) = self.fmon().into_iter().find(of) {
            self.arena.actors[mtmp].mon.mleashed = false;
        }
    }

    /// C `m_unleash(mtmp, feedback)`: the pet is about to die or to become
    /// untame.
    // C: apply.c m_unleash
    pub(crate) fn m_unleash(&mut self, mtmp: ActorId, feedback: bool, events: &mut Vec<GameEvent>) {
        if feedback {
            if self.canseemon(&self.arena.actors[mtmp]) {
                let his = self.mhis(mtmp);
                let who = monnam::monnam_cap(&self.monster_view(mtmp), self.locale);
                self.leash_says(LeashLine::PullsFree(&who, his), events);
            } else {
                self.leash_says(LeashLine::FallsSlack, events);
            }
        }
        if let Some(otmp) = self.get_mleash(mtmp) {
            self.arena.items[otmp].obj.leashmon = 0;
        }
        self.arena.actors[mtmp].mon.mleashed = false;
    }

    pub(crate) fn leash_says(&self, line: LeashLine, events: &mut Vec<GameEvent>) {
        say(events, &Messages::leash_line(line, self.locale));
    }

    /// C `unleash_all()`: the hero is about to die, or is swallowed.
    // C: apply.c unleash_all
    pub(crate) fn unleash_all(&mut self) {
        for otmp in self.leashes_in_use() {
            self.arena.items[otmp].obj.leashmon = 0;
        }
        for mtmp in self.fmon() {
            self.arena.actors[mtmp].mon.mleashed = false;
        }
    }

    /// C `leashable(mtmp)`.
    // C: apply.c leashable
    pub(crate) fn leashable(&self, mtmp: ActorId) -> bool {
        self.mdat(mtmp).is_some_and(Self::mnum_leashable)
    }

    /// C `mnum_leashable(mnum)`, of the species itself.
    // C: apply.c mnum_leashable
    pub(crate) fn mnum_leashable(d: &MonsterDef) -> bool {
        d.id != Some(M::LONG_WORM) && !unsolid(d) && (!nolimbs(d) || has_head(d))
    }

    /// C `use_leash(obj)` up to its direction: whether it took time.
    // C: apply.c use_leash
    pub(crate) fn use_leash(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) -> bool {
        let loc = self.locale;
        let leashmon = self.arena.items[obj].obj.leashmon;
        if let Some(ustuck) = self.engulfer() {
            let tied = match leashmon {
                0 => LeashedTo::Nothing,
                id if id == self.arena.actors[ustuck].mon.m_id => LeashedTo::Engulfer,
                _ => LeashedTo::Another,
            };
            let who = monnam::noit_mon_nam(&self.monster_view(ustuck), loc);
            say(
                events,
                &Messages::no_leash(NoLeash::Inside(&who, tied), loc),
            );
            return false;
        }
        if leashmon == 0 && self.number_leashed() >= MAXLEASHED {
            say(events, &Messages::no_leash(NoLeash::TooMany, loc));
            return false;
        }
        let prompt = Messages::in_what_direction(loc).to_string();
        self.ask_direction(prompt, obj, Aim::Leash);
        false
    }

    /// The rest of `use_leash(obj)`: `dir` is `None` where getdir failed.
    // C: apply.c use_leash
    pub(crate) fn use_leash_aimed(
        &mut self,
        obj: ItemId,
        dir: Option<(i32, i32, i32)>,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let here = self.hero_coord();
        let to = dir.map(|(dx, dy, _)| (dx, dy));
        let Some(cc) = self.get_adjacent_loc(to, None, here, events) else {
            return false;
        };
        let loc = self.locale;
        if cc == here {
            let down = dir.is_some_and(|d| d.2 > 0);
            if let Some(steed) = self.usteed().filter(|_| down) {
                self.use_leash_core(obj, steed, cc, true, events);
                return true;
            }
            say(events, &Messages::no_leash(NoLeash::Yourself, loc));
            return false;
        }
        let Some(mtmp) = self.m_at(cc) else {
            say(events, &Messages::no_leash(NoLeash::NoCreature, loc));
            self.unmap_invisible(cc);
            return true;
        };
        let spotmon = self.canspotmon(&self.arena.actors[mtmp]);
        self.use_leash_core(obj, mtmp, cc, spotmon, events);
        true
    }

    // C: apply.c use_leash_core
    fn use_leash_core(
        &mut self,
        obj: ItemId,
        mtmp: ActorId,
        cc: Coord,
        spotted: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let loc = self.locale;
        let leashmon = self.arena.items[obj].obj.leashmon;
        let tied = leashmon != 0;
        if !spotted && !self.level.remembered_unseen.contains(&cc) {
            // trying again will work provided the monster is tame
            say(
                events,
                &Messages::no_leash(NoLeash::Something { tied }, loc),
            );
            self.map_invisible(cc);
            return;
        }
        let view = self.monster_view(mtmp);
        let (who, l_monnam) = (monnam::monnam_cap(&view, loc), monnam::l_monnam(&view, loc));
        if !self.arena.actors[mtmp].is_tame {
            let who = &who;
            say(
                events,
                &Messages::no_leash(NoLeash::Wild { who, tied }, loc),
            );
            return;
        }
        let refused = match tied {
            true => self.leash_stays(obj, mtmp),
            false => self.leash_wont_do(mtmp, cc, &who, (&l_monnam, spotted)),
        };
        if let Some(why) = refused {
            say(events, &Messages::no_leash(why, loc));
            return;
        }
        let m = &mut self.arena.actors[mtmp].mon;
        m.mleashed = !tied;
        self.arena.items[obj].obj.leashmon = if tied { 0 } else { m.m_id };
        if !tied {
            m.msleeping = false;
        }
        say(
            events,
            &Messages::leash_changes(&l_monnam, !tied, spotted, loc),
        );
    }

    /// Why a leash that is not in use cannot be tied to the tame `mtmp`.
    // C: part of use_leash_core (apply.c)
    fn leash_wont_do<'a>(
        &self,
        mtmp: ActorId,
        cc: Coord,
        monnam: &'a str,
        (l_monnam, spotted): (&'a str, bool),
    ) -> Option<NoLeash<'a>> {
        let m = &self.arena.actors[mtmp];
        let is = |f: fn(&nethacked_data::MonsterDef) -> bool| self.mdat(mtmp).is_some_and(f);
        if m.mon.mleashed {
            Some(NoLeash::Already(spotted.then_some(l_monnam)))
        } else if is(unsolid) {
            Some(NoLeash::FallsOff)
        } else if is(nolimbs) && !is(has_head) {
            Some(NoLeash::NoExtremities(monnam))
        } else if !self.leashable(mtmp) {
            let tail = m.coord != cc;
            Some(NoLeash::WontFit {
                who: l_monnam,
                tail,
                spotted,
            })
        } else {
            None
        }
    }

    /// Why the leash in use does not come off `mtmp`.
    // C: part of use_leash_core (apply.c)
    fn leash_stays(&mut self, obj: ItemId, mtmp: ActorId) -> Option<NoLeash<'static>> {
        if self.arena.items[obj].obj.leashmon != self.arena.actors[mtmp].mon.m_id {
            return Some(NoLeash::OtherCreature);
        }
        if self.is_cursed(obj) {
            self.set_bknown(obj, true);
            return Some(NoLeash::Cursed);
        }
        None
    }

    /// C `get_mleash(mtmp)`: the leash that `mtmp` is on.
    // C: apply.c get_mleash
    pub(crate) fn get_mleash(&self, mtmp: ActorId) -> Option<ItemId> {
        let m_id = self.arena.actors[mtmp].mon.m_id;
        let on = |o: &ItemId| self.arena.items[*o].obj.leashmon == m_id;
        self.leashes_in_use().into_iter().find(on)
    }

    /// C `mleashed_next2u(mtmp)`: whether a leashed pet that cannot come next
    /// to the hero holds her back.
    // C: apply.c mleashed_next2u
    fn mleashed_next2u(&mut self, mtmp: ActorId, events: &mut Vec<GameEvent>) -> bool {
        if !self.arena.actors[mtmp].mon.mleashed {
            return false;
        }
        if !self.m_next2u(mtmp) {
            self.mnexto(mtmp, RLOC_NOMSG, events);
        }
        if self.m_next2u(mtmp) {
            return false;
        }
        let Some(otmp) = self.get_mleash(mtmp) else {
            return true; // impossible("leashed-unleashed mon?")
        };
        if self.is_cursed(otmp) {
            return true;
        }
        self.arena.actors[mtmp].mon.mleashed = false;
        self.arena.items[otmp].obj.leashmon = 0;
        let more = self.number_leashed() > 1;
        self.leash_says(LeashLine::FeltSlack { more }, events);
        false
    }

    /// C `next_to_u()`: whether her leashed pets are next to her, or come,
    /// so that she may leave the level.
    // C: apply.c next_to_u
    pub(crate) fn next_to_u(&mut self, events: &mut Vec<GameEvent>) -> bool {
        for mtmp in self.fmon() {
            if !self.deadmonster(mtmp) && self.mleashed_next2u(mtmp, events) {
                return false;
            }
        }
        // no pack mules for the Amulet
        !self
            .usteed()
            .is_some_and(|steed| self.mon_has_amulet(steed))
    }

    /// C `um_dist(x, y, n)`: `at` is more than `n` squares from the hero.
    // C: apply.c um_dist
    fn um_dist(&self, at: Coord, n: usize) -> bool {
        let u = self.hero_coord();
        u.x.abs_diff(at.x) > n || u.y.abs_diff(at.y) > n
    }

    /// C `check_leash(x, y)`: she has moved from `from` and pulls at the
    /// leashes of the pets she went away from.
    // C: apply.c check_leash
    pub(crate) fn check_leash(&mut self, from: Coord, events: &mut Vec<GameEvent>) {
        for otmp in self.leashes_in_use() {
            let Some(leash) = self.arena.items.get(otmp) else {
                continue;
            };
            let (leashmon, cursed) = (leash.obj.leashmon, self.is_cursed(otmp));
            let of =
                |m: &ActorId| !self.deadmonster(*m) && self.arena.actors[*m].mon.m_id == leashmon;
            let Some(mtmp) = self.fmon().into_iter().find(of) else {
                // impossible("leash in use isn't attached to anything?")
                self.arena.items[otmp].obj.leashmon = 0;
                continue;
            };
            let at = self.arena.actors[mtmp].coord;
            if dist2(self.hero_coord(), at) <= dist2(from, at) || !self.um_dist(at, 3) {
                continue; // still close enough
            }
            if cursed && !self.mdat(mtmp).is_some_and(breathless) {
                self.leash_chokes(mtmp, events);
            } else if self.um_dist(at, 5) {
                let who = monnam::monnam_cap(&self.monster_view(mtmp), self.locale);
                self.leash_says(LeashLine::SnapsLoose(&who), events);
                self.m_unleash(mtmp, false, events);
            } else {
                self.leash_says(LeashLine::Pulled, events);
                self.pulled_pet_complains(mtmp, events);
            }
        }
    }

    // C: part of check_leash (apply.c)
    fn pulled_pet_complains(&mut self, mtmp: ActorId, events: &mut Vec<GameEvent>) {
        if self.mdat(mtmp).is_none_or(is_silent) {
            return;
        }
        match self.rn2(3) {
            0 => self.growl(mtmp, events),
            1 => self.yelp(mtmp, events),
            _ => self.whimper(mtmp, events),
        }
    }

    /// The cursed leash of a pet that is pulled along.
    // C: part of check_leash (apply.c)
    fn leash_chokes(&mut self, mtmp: ActorId, events: &mut Vec<GameEvent>) {
        let at = self.arena.actors[mtmp].coord;
        let far = self.um_dist(at, 5);
        if !far {
            let dmg = self.rnd(2);
            let m = &mut self.arena.actors[mtmp];
            m.hp = m.hp.saturating_sub(dmg);
        }
        let view = self.monster_view(mtmp);
        if far || self.arena.actors[mtmp].hp == 0 {
            let save_pacifism = self.conducts.killer;
            let who = monnam::mon_nam(&view, self.locale);
            self.leash_says(LeashLine::Chokes(&who), events);
            // that's the result of her actions: she gains experience, loses
            // pacifism, and takes the alignment and luck hit
            self.xkilled(mtmp, XKILL_NOMSG, events);
            if !self.deadmonster(mtmp) {
                self.conducts.killer = save_pacifism;
            }
            return;
        }
        let who = monnam::monnam_cap(&view, self.locale);
        self.leash_says(LeashLine::Choked(&who), events);
        // tameness eventually drops to 1 here (never 0)
        let mtame = self.arena.actors[mtmp].tameness;
        if mtame != 0 && self.rn2(mtame) != 0 {
            self.arena.actors[mtmp].tameness -= 1;
        }
    }
}
