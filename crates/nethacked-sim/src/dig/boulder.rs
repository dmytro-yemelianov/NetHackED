//! The hero who pushes a boulder (hack.c `moverock`), card D2: what stops
//! her, and what she does instead. The push itself is in `push.rs`.

use nethacked_arena::{ActorId, HowLost, ItemId, ItemLocation};
use nethacked_data::mondata::{is_rider, noncorporeal, throws_rocks, verysmall};
use nethacked_data::{ItemKindId as K, MonsterSpeciesId};
use nethacked_dungeon::room::rtype::SHOPBASE;
use nethacked_i18n::monnam::{a_monnam, y_monnam};
use nethacked_i18n::{next_boulder, Messages, PastBoulder};
use nethacked_types::{Coord, Skill, SkillLevel, Tile};

use crate::events::GameEvent;
use crate::invent::INVLET_BASIC;
use crate::mon_types::MmFlags;
use crate::monmove::isok;
use crate::mtravel::is_pit;
use crate::throw::closed_door;
use crate::uhitm::Shown;
use crate::world::{say, SimulationWorld};

/// A boulder of `moverock_core`'s pile and where it goes.
#[derive(Clone, Copy)]
pub(super) struct Push {
    pub obj: ItemId,
    /// C `sx`, `sy`: where it lies.
    pub from: Coord,
    /// C `rx`, `ry`: where it goes.
    pub to: Coord,
    /// C `u.dx`, `u.dy`.
    pub dir: (i32, i32),
    /// C `otmp->next_boulder`.
    pub next: bool,
    /// C `costly`.
    pub costly: bool,
}

/// What became of one boulder of the pile.
pub(super) enum Pushed {
    /// C's `continue`, or the end of the loop's body: the next one.
    Next,
    /// C's `return`.
    Ends(i32),
}

impl SimulationWorld {
    /// C `moverock()`: the hero pushes the boulders of the square she steps
    /// on; `(dx, dy)` are C's `u.dx` and `u.dy`. Negative when she stays.
    // C: hack.c moverock, moverock_core, moverock_done
    pub(crate) fn moverock(&mut self, dir: (i32, i32), events: &mut Vec<GameEvent>) -> i32 {
        let u = self.hero_coord();
        let by = |n: i32| {
            let (x, y) = (u.x as i32 + n * dir.0, u.y as i32 + n * dir.1);
            isok(x, y)
        };
        let Some(from) = by(1) else {
            return 0;
        };
        // C's next_boulder flag of an object is `Push::next` here, so that
        // moverock_done has nothing to reset
        let mut next = false;
        while let Some(obj) = self.sobj_here(K::BOULDER, from) {
            if self.blind() && !self.shows_a_boulder(from) {
                say(events, Messages::feels_like_a_boulder(self.locale));
                self.map_object(from, obj);
                self.nomul();
                return -1;
            }
            // make sure that this boulder is visible as the top object
            if self.arena.items_at_floor(from).first() != Some(&obj) {
                self.movobj(obj, from, events);
            }
            let to = by(2);
            self.nomul();
            if self.move_ctx.nopick {
                return self.steps_by_boulder(from, events);
            }
            let p = Push {
                obj,
                from,
                to: to.unwrap_or(from),
                dir,
                next,
                costly: false,
            };
            next = true;
            match self.push_one(p, to.is_some(), events) {
                Pushed::Next => {}
                Pushed::Ends(ret) => return ret,
            }
        }
        0
    }

    /// C `glyph_to_obj(glyph_at(x, y)) == BOULDER`.
    // C: hack.c moverock_core
    fn shows_a_boulder(&self, at: Coord) -> bool {
        matches!(self.glyph_at(at), Shown::Object(id) if self.otyp(id) == Some(K::BOULDER))
    }

    /// `moverock_core` with `m<dir>`: she steps over the boulder or squeezes
    /// by it without pushing, else stays; learning of it takes a move.
    // C: hack.c moverock_core
    fn steps_by_boulder(&mut self, from: Coord, events: &mut Vec<GameEvent>) -> i32 {
        let locale = self.locale;
        let oldglyph = self.glyph_at(from);
        self.feel_location(from, events);
        if self.hero_throws_rocks() {
            let step = self.u_locomotion("step");
            say(events, &Messages::step_over_a_boulder(&step, locale));
        } else if self.could_move_onto_boulder(from) {
            let over = self.flying();
            say(events, Messages::squeeze_by_the_boulder(over, locale));
        } else {
            say(events, Messages::boulder_in_your_way(locale));
            if self.glyph_at(from) != oldglyph {
                // context.door_opened = context.move = TRUE
                self.scheduler.hero_act(self.hero_move_cost());
            }
            return -1;
        }
        self.sokoban_guilt(events);
        0
    }

    /// The body of `moverock_core`'s loop once she is to push: `on_map` says
    /// that `p.to` is C's `isok(rx, ry)`.
    // C: hack.c moverock_core
    fn push_one(&mut self, mut p: Push, on_map: bool, events: &mut Vec<GameEvent>) -> Pushed {
        if self.levitation() || self.is_airlevel() {
            self.feel_if_blind(p.from, events);
            let what = self.pushed_name(&p);
            say(events, &Messages::no_leverage(&what, self.locale));
            return Pushed::Ends(-1); // no chance to climb over it
        }
        if self.youmonst_data().is_some_and(verysmall) && self.usteed().is_none() {
            self.feel_if_blind(p.from, events);
            let what = self.named_next(&p, Self::xname_observe);
            say(events, &Messages::too_small_to_push(&what, self.locale));
            return Pushed::Ends(self.cannot_push(&p, events));
        }
        if !on_map || !self.boulder_may_go(&p) {
            self.cannot_push_msg(&p, events);
            return Pushed::Ends(self.cannot_push(&p, events));
        }
        let mtmp = self.m_at(p.to);
        p.costly = self.costly_spot(p.from) && {
            let rmno = self.in_rooms(p.from, SHOPBASE).first().copied();
            self.shop_keeper(rmno.unwrap_or(0)).is_some()
        };
        // KMH -- Sokoban doesn't let you push boulders diagonally
        if self.sokoban_rules() && p.dir.0 != 0 && p.dir.1 != 0 {
            self.feel_if_blind(p.from, events);
            let (what, on) = (self.pushed_name(&p), self.surface(p.from));
            say(events, &Messages::no_diagonal_roll(&what, on, self.locale));
            return Pushed::Ends(self.cannot_push(&p, events));
        }
        let line = Messages::sense_movement_beyond(self.locale);
        if self.revive_nasty(p.to, Some(line), events) {
            return Pushed::Ends(-1);
        }
        if let Some(mon) = mtmp.filter(|&m| self.mon_stops_boulder(m, p.to)) {
            self.monster_behind(&p, mon, events);
            return Pushed::Ends(self.cannot_push(&p, events));
        }
        if closed_door(self.level.get_tile(p.to)) {
            self.cannot_push_msg(&p, events);
            return Pushed::Ends(self.cannot_push(&p, events));
        }
        // rumbling disturbs buried zombies
        self.disturb_buried_zombies(p.from);
        self.boulder_goes(&p, events)
    }

    /// Whether the square beyond takes a boulder: no rock, no bars, no
    /// doorway on the diagonal, no other boulder.
    // C: hack.c moverock_core
    fn boulder_may_go(&self, p: &Push) -> bool {
        let tile = self.level.get_tile(p.to);
        !tile.is_obstructed()
            && !matches!(tile, Tile::IronBars)
            && (!matches!(tile, Tile::Door { .. })
                || p.dir.0 == 0
                || p.dir.1 == 0
                || self.doorless_door(p.to))
            && self.sobj_here(K::BOULDER, p.to).is_none()
    }

    /// Whether `mon` beyond the boulder stops it: not a ghost, nor one that
    /// sits in a pit.
    // C: hack.c moverock_core
    fn mon_stops_boulder(&self, mon: ActorId, at: Coord) -> bool {
        let trapped = self.arena.actors.get(mon).is_some_and(|m| m.mon.mtrapped);
        !self.mdat(mon).is_some_and(noncorporeal)
            && !(trapped && self.trap_at(at).is_some_and(is_pit))
    }

    /// `moverock_core`'s lines of the monster beyond the boulder.
    // not modelled: Soundeffect; the option `verbose`, on (M8)
    // C: hack.c moverock_core
    fn monster_behind(&mut self, p: &Push, mon: ActorId, events: &mut Vec<GameEvent>) {
        let locale = self.locale;
        self.feel_if_blind(p.from, events);
        let mut deliver_part1 = false;
        if self.canspotmon(&self.arena.actors[mon]) {
            let who = a_monnam(&self.monster_view(mon), locale);
            say(events, &Messages::on_the_other_side(&who, locale));
            deliver_part1 = true;
        } else {
            let what = self.pushed_name(p);
            if let Some(hears) = self.you_hear() {
                let line = Messages::hears_monster_behind(hears, &what, locale);
                say(events, &line);
            }
            deliver_part1 |= !self.deaf();
            self.map_invisible(p.to);
        }
        let (steed, what) = (self.steed_who_pushes(), self.pushed_name(p));
        let line = Messages::that_is_why(deliver_part1, steed.as_deref(), &what, locale);
        say(events, &line);
    }

    // C: hack.c cannot_push_msg
    fn cannot_push_msg(&mut self, p: &Push, events: &mut Vec<GameEvent>) {
        let (steed, what) = (self.steed_who_pushes(), self.pushed_name(p));
        let line = Messages::boulder_stays(steed.as_deref(), &what, self.locale);
        say(events, &line);
        self.feel_if_blind(p.from, events);
    }

    /// C `cannot_push(otmp, sx, sy)`: a giant steps over the boulder, one who
    /// carries little squeezes by: 0 when she moves on, else -1.
    // C: hack.c cannot_push
    fn cannot_push(&mut self, p: &Push, events: &mut Vec<GameEvent>) -> i32 {
        let locale = self.locale;
        if !self.hero_throws_rocks() {
            if !self.could_move_onto_boulder(p.from) {
                return -1;
            }
            let line = Messages::past_the_boulder(PastBoulder::Squeezes, locale);
            say(events, line);
            self.sokoban_guilt(events);
            return 0;
        }
        // similar exception as in can_lift(): a giant can pick up a boulder
        // into a free slot, or into the overflow slot unless she has one
        let canpickup = !self.sokoban_rules()
            && (self.inv_cnt(false) < INVLET_BASIC || self.carrying(K::BOULDER).is_none());
        // not modelled: the option `pickup`, off (M8)
        let pickup = false;
        let willpickup = canpickup
            && pickup
            && !self.move_ctx.nopick
            && self.autopick_testobj(p.obj, true, events);
        let unskilled = self.hero.skills.level(Skill::Riding) < SkillLevel::Basic;
        if let Some(steed) = self.steed_who_pushes().filter(|_| unskilled) {
            let what = self.pushed_name(p);
            let line = Messages::unskilled_from_steed(willpickup, &what, &steed, locale);
            say(events, &line);
        } else {
            let how = match (willpickup, canpickup) {
                (true, _) => PastBoulder::PicksUp,
                (false, true) => PastBoulder::ManeuversCould,
                (false, false) => PastBoulder::Maneuvers,
            };
            say(events, Messages::past_the_boulder(how, locale));
            self.sokoban_guilt(events);
        }
        0
    }

    /// C `revive_nasty(x, y, msg)`: the corpses of the Riders and of the
    /// Wizard at `at` come back to life when they are disturbed. Whether one
    /// did.
    // C: hack.c revive_nasty
    pub(crate) fn revive_nasty(
        &mut self,
        at: Coord,
        msg: Option<&str>,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let mut revived = false;
        for otmp in self.arena.items_at_floor(at) {
            if !self.is_nasty_corpse(otmp) {
                continue;
            }
            // move any living monster already at that location
            self.moves_aside(at, events);
            if let Some(msg) = msg {
                self.norep(events, msg);
            }
            revived = self.revive_corpse(otmp, events);
        }
        // this location might not be safe, if not, move revived monster
        if let Some(mon) = self.m_at(at).filter(|_| revived) {
            if !self.goodpos_mon(at, mon, MmFlags::NONE) {
                self.moves_aside(at, events);
            }
        }
        revived
    }

    // C: hack.c revive_nasty
    fn is_nasty_corpse(&self, obj: ItemId) -> bool {
        let of = self.arena.items.get(obj).and_then(|o| self.corpse_def(o));
        self.otyp(obj) == Some(K::CORPSE)
            && of.is_some_and(|m| is_rider(m) || m.id == Some(MonsterSpeciesId::WIZARD_OF_YENDOR))
    }

    /// `enexto` and `rloc_to` for the monster at `at`.
    // C: hack.c revive_nasty
    fn moves_aside(&mut self, at: Coord, events: &mut Vec<GameEvent>) {
        let Some(mon) = self.m_at(at) else { return };
        let Some(mdat) = self.mdat(mon).cloned() else {
            return;
        };
        if let Some(cc) = self.enexto(at, &mdat) {
            self.rloc_to(mon, cc, events);
        }
    }

    /// C `autopick_testobj(otmp, calc_costly)`: whether autopickup takes
    /// `obj`. C keeps `costly` between the calls of one autopickup; here
    /// each asks.
    // not modelled: the options `pickup_types`, empty, `pickup_thrown`,
    // `pickup_stolen` and `nopick_dropped`, on (M8)
    // C: pickup.c autopick_testobj
    pub(crate) fn autopick_testobj(
        &mut self,
        obj: ItemId,
        calc_costly: bool,
        _events: &mut Vec<GameEvent>,
    ) -> bool {
        let costly = match self.arena.items[obj].location {
            ItemLocation::Floor(at) => calc_costly && self.costly_spot(at),
            _ => false,
        };
        let o = &self.arena.items[obj].obj;
        // first check: reject if an unpaid item in a shop
        if costly && !o.no_charge {
            return false;
        }
        match o.how_lost {
            HowLost::Thrown | HowLost::Stolen => true,
            HowLost::Dropped | HowLost::Exploding => false,
            HowLost::None => self.check_autopickup_exceptions(obj).unwrap_or(true),
        }
    }

    /// C `check_autopickup_exceptions(obj)`: whether the exception that
    /// matches `obj` grabs it; `None` when none does.
    // not modelled: the option `autopickup_exception`, whose list is empty (M8)
    // C: pickup.c check_autopickup_exceptions
    fn check_autopickup_exceptions(&self, _obj: ItemId) -> Option<bool> {
        None
    }

    // C: hack.c moverock_core, throws_rocks(youmonst.data)
    pub(super) fn hero_throws_rocks(&self) -> bool {
        self.youmonst_data().is_some_and(throws_rocks)
    }

    /// C `if (Blind) feel_location(x, y)`.
    // C: hack.c moverock_core
    pub(super) fn feel_if_blind(&mut self, at: Coord, events: &mut Vec<GameEvent>) {
        if self.blind() {
            self.feel_location(at, events);
        }
    }

    /// `y_monnam(u.usteed)`, `None` on foot.
    // C: hack.c moverock_core
    pub(super) fn steed_who_pushes(&self) -> Option<String> {
        let steed = self.usteed()?;
        Some(y_monnam(&self.monster_view(steed), self.locale))
    }

    /// C `the(xname(otmp))` with its `next_boulder`.
    // C: hack.c moverock_core
    pub(super) fn pushed_name(&mut self, p: &Push) -> String {
        self.named_next(p, Self::the_xname_observe)
    }

    // C: objnam.c xname_flags, next_boulder
    fn named_next(&mut self, p: &Push, name: fn(&mut Self, ItemId) -> String) -> String {
        let name = name(self, p.obj);
        match p.next {
            true => next_boulder(&name, self.locale),
            false => name,
        }
    }
}
