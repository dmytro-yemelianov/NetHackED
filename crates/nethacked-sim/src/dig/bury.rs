//! What lies under the ground: burying and unearthing objects, the buried
//! ball of a punished hero, the zombies below and what rots there (dig.c,
//! hack.c, mkobj.c), card D2.

use nethacked_arena::{ItemId, ItemLocation};
use nethacked_data::{mondata, ItemClass, ItemKindId as K, MonsterDef};
use nethacked_dungeon::room::rtype::SHOPBASE;
use nethacked_i18n::objnam::Cxn;
use nethacked_i18n::{BallLine, Messages};
use nethacked_types::Coord;

use crate::events::GameEvent;
use crate::object_timers::{ObjectTimerKind, ObjectTimerTarget};
use crate::props::effects::dist2;
use crate::sight::UTrapType;
use crate::trap::landmine::MINE_TRIGGER_WT;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `add_to_buried(obj)`: `obj`, whose `ox`, `oy` are the place in
    /// [`ItemLocation::Buried`], heads `level.buriedobjlist`. The caller has
    /// put it there: C's freed object keeps its square, the engine's does not.
    // C: mkobj.c add_to_buried
    pub(crate) fn add_to_buried(&mut self, obj: ItemId) {
        let place = self.arena.items[obj].location.clone();
        debug_assert!(matches!(place, ItemLocation::Buried(_)));
        self.arena.set_location(obj, place);
    }

    /// C `level.buriedobjlist`, the newest first, with their squares.
    pub(crate) fn buriedobjlist(&self) -> Vec<(ItemId, Coord)> {
        let place = |o: &ItemLocation| match o {
            ItemLocation::Buried(c) => Some(*c),
            _ => None,
        };
        let items = self.arena.items.iter();
        let mut list: Vec<_> = items
            .filter_map(|(id, o)| place(&o.location).map(|c| (o.link, id, c)))
            .collect();
        list.sort_by_key(|(link, ..)| std::cmp::Reverse(*link));
        list.into_iter().map(|(_, id, c)| (id, c)).collect()
    }

    /// C `buried_ball(&cc)`: the iron ball under `at`, or the nearest within
    /// two steps, and its square.
    // C: dig.c buried_ball
    pub(crate) fn buried_ball(&self, at: Coord) -> Option<(ItemId, Coord)> {
        // u.utrap might have already been cleared, in which case the value of
        // u.utraptype is no longer meaningful
        if self.plight.utrap != 0 && self.plight.utraptype != UTrapType::BuriedBall {
            return None;
        }
        let mut ball: Option<(ItemId, Coord)> = None;
        for (otmp, c) in self.buriedobjlist() {
            if self.otyp(otmp) != Some(K::HEAVY_IRON_BALL) {
                continue;
            }
            // if found at the target spot, we're done
            if c == at {
                return Some((otmp, c));
            }
            // find nearest within allowable vicinity: +/-2
            let odist = dist2(c, at);
            if odist <= 8 && ball.is_none_or(|(_, b)| odist < dist2(b, at)) {
                ball = Some((otmp, c));
            }
        }
        ball
    }

    /// C `buried_ball_to_punishment()`: the ball the hero is chained to
    /// leaves the ground, and she drags it.
    // C: dig.c buried_ball_to_punishment
    pub(crate) fn buried_ball_to_punishment(&mut self, events: &mut Vec<GameEvent>) {
        if let Some((ball, cc)) = self.buried_ball(self.hero_coord()) {
            self.obj_extract_self(ball);
            self.punish(Some(ball), events); // it is the ball she wears
            self.reset_utrap(false, events);
            let _ = self.level.remove_engraving(cc); // del_engr_at
        }
    }

    /// C `buried_ball_to_freedom()`: the ball lies on the floor, and the hero
    /// is free of it.
    // C: dig.c buried_ball_to_freedom
    pub(crate) fn buried_ball_to_freedom(&mut self, events: &mut Vec<GameEvent>) {
        if let Some((ball, cc)) = self.buried_ball(self.hero_coord()) {
            self.obj_extract_self(ball);
            self.place_object_with(ball, cc, events);
            self.stackobj(ball, events);
            self.reset_utrap(true, events);
            let _ = self.level.remove_engraving(cc); // del_engr_at
        }
    }

    /// C `bury_an_obj(otmp, &dealloced)`: `obj` goes under the ground where it
    /// lies. The next object of its pile, and whether `obj` is gone.
    // C: dig.c bury_an_obj
    pub(crate) fn bury_an_obj(
        &mut self,
        obj: ItemId,
        events: &mut Vec<GameEvent>,
    ) -> (Option<ItemId>, bool) {
        let at = self.get_obj_location(obj).unwrap_or(self.hero_coord());
        self.bury_from(obj, at, events)
    }

    /// `bury_an_obj` with C's `otmp->ox`, `otmp->oy`, which the contents of
    /// a rotten box do not have here.
    // C: dig.c bury_an_obj
    pub(crate) fn bury_from(
        &mut self,
        obj: ItemId,
        at: Coord,
        events: &mut Vec<GameEvent>,
    ) -> (Option<ItemId>, bool) {
        if self.worn.uball == Some(obj) {
            self.unpunish(events);
            let tim = self.rn1(50, 20) as u32;
            self.set_utrap(tim, UTrapType::BuriedBall);
            say(
                events,
                Messages::ball_line(BallLine::BallBuried, self.locale),
            );
        }
        let pile = self.arena.items_at_floor(at);
        let here = pile.iter().position(|o| *o == obj);
        let otmp2 = here.and_then(|i| pile.get(i + 1).copied());
        // obj_resists(,0,0) prevents Rider corpses from being buried, and the
        // Amulet and the invocation tools
        if self.worn.uchain == Some(obj) || self.obj_resists(obj, 0, 0) {
            return (otmp2, false);
        }
        // not modelled: o_unleash of a leash in use, which no state tells (M7c)
        if self.arena.items[obj].obj.lamplit && self.otyp(obj) != Some(K::POT_OIL) {
            self.end_burn(obj, true);
        }
        self.obj_extract_self(obj);
        let under_ice = self.level.get_tile(at).is_ice();
        let otyp = self.otyp(obj);
        if (otyp == Some(K::ROCK) && !under_ice) || otyp == Some(K::BOULDER) {
            // merges into burying material; boulder removal is for #wizbury
            self.obfree(obj);
            return (otmp2, true);
        }
        // Start a rot on organic material. Not corpses -- they are already
        // handled.
        let rots = if under_ice {
            self.arena.items[obj].class == ItemClass::Potion
        } else {
            self.is_organic(obj)
        };
        if otyp != Some(K::CORPSE) && rots && !self.obj_resists(obj, 5, 95) {
            let when = if under_ice { 0 } else { 250 } + u64::from(self.rnd(250));
            let target = ObjectTimerTarget::Active(obj);
            let _ = self.start_object_timer(target, ObjectTimerKind::RotOrganic, when);
        }
        self.arena.items[obj].location = ItemLocation::Buried(at);
        self.add_to_buried(obj);
        (otmp2, false)
    }

    /// C `bury_objs(x, y)`: everything at `at` goes under the ground; the hero
    /// pays for a shop's goods.
    // C: dig.c bury_objs
    pub(crate) fn bury_objs(&mut self, at: Coord, events: &mut Vec<GameEvent>) {
        let rmno = self.in_rooms(at, SHOPBASE).first().copied().unwrap_or(0);
        let shkp = self.shop_keeper(rmno).filter(|_| self.costly_spot(at));
        let mut loss = 0;
        let mut next = self.arena.items_at_floor(at).first().copied();
        while let Some(otmp) = next {
            if let Some(shkp) = shkp.filter(|_| !self.attack.mon_moving) {
                let peaceful = self.arena.actors[shkp].is_peaceful;
                loss += self.stolen_value(otmp, at, peaceful, true, events);
                if self.arena.items[otmp].class != ItemClass::Coin {
                    self.arena.items[otmp].obj.no_charge = true;
                }
            }
            next = self.bury_an_obj(otmp, events).0;
        }
        // don't expect any engravings here, but just in case
        let _ = self.level.remove_engraving(at); // del_engr_at
        self.maybe_unhide_at(at, events);
        if let Some(shkp) = shkp.filter(|_| loss != 0) {
            let (shk, unit) = (self.shkname(shkp), self.currency(loss));
            let line = Messages::you_owe_for_burying(&shk, loss, &unit, self.locale);
            say(events, &line);
        }
    }

    /// C `unearth_objs(x, y)`: what is buried at `at` lies on the floor. If
    /// the caller converts ice, it calls `obj_ice_effects`.
    // C: dig.c unearth_objs
    pub(crate) fn unearth_objs(&mut self, at: Coord, events: &mut Vec<GameEvent>) {
        let bball = self.buried_ball(at).map(|(ball, _)| ball);
        for (otmp, _) in self.buriedobjlist().into_iter().filter(|(_, c)| *c == at) {
            let held = self.plight.utrap != 0 && self.plight.utraptype == UTrapType::BuriedBall;
            if bball == Some(otmp) && held {
                self.buried_ball_to_punishment(events);
                continue;
            }
            self.obj_extract_self(otmp);
            let target = ObjectTimerTarget::Active(otmp);
            let _ = self.stop_object_timer(target, ObjectTimerKind::RotOrganic);
            self.place_object_with(otmp, at, events);
            self.stackobj(otmp, events);
        }
        let _ = self.level.remove_engraving(at); // del_engr_at
    }

    /// C `rot_organic`: a buried object has rotted away; what it held is
    /// buried in its place.
    // C: dig.c rot_organic
    pub(crate) fn rot_organic(&mut self, obj: ItemId) {
        let at = match self.arena.items[obj].location {
            ItemLocation::Floor(at) | ItemLocation::Buried(at) => at,
            _ => self.hero_coord(),
        };
        // everything which can be held in a container can also be buried
        for held in self.arena.items_in_container(obj) {
            let _ = self.bury_from(held, at, &mut Vec::new());
        }
        self.cancel_object_timers(ObjectTimerTarget::Active(obj));
        self.forget_rot_corpse_references(obj);
        self.obj_extract_self(obj);
        self.obfree(obj); // a billed corpse stays on the bill
    }

    /// C `rot_corpse`: a corpse has rotted away, wherever it is.
    // C: dig.c rot_corpse
    pub(crate) fn rot_corpse(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        let Some(place) = self.arena.items.get(obj).map(|o| o.location.clone()) else {
            return;
        };
        match place {
            ItemLocation::CarriedBy(who) if who == self.player_id => {
                self.corpse_rots_in_pack(obj, events);
            }
            ItemLocation::CarriedBy(mon) if self.arena.actors[mon].mon.mw == Some(obj) => {
                self.setmnotwielded(mon, obj, events); // clears owornmask
            }
            // the engine keeps a migrating object's destination apart from
            // its owornmask, which C clears here
            _ => {}
        }
        self.rot_organic(obj);
        if let ItemLocation::Floor(at) = place {
            // a hiding monster may be exposed
            let mon = self.m_at(at).filter(|m| *m != self.player_id);
            let hides = mon.filter(|m| self.mdat(*m).is_some_and(mondata::hides_under));
            if let Some(mon) = hides.filter(|_| self.arena.items_at_floor(at).is_empty()) {
                self.arena.actors[mon].mon.mundetected = false;
            }
            // not modelled: a hero who hides under it, in another form (M7)
        }
    }

    /// `rot_corpse` of a corpse the hero carries: its line, and her hand is
    /// empty.
    // C: dig.c rot_corpse
    fn corpse_rots_in_pack(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        let no_pfx = Cxn {
            no_pfx: true,
            ..Cxn::default()
        };
        let cname = self.corpse_xname(obj, "", no_pfx);
        let (wielded, plural) = (self.uwep() == Some(obj), self.is_plural(obj));
        let line = Messages::your_corpse_rots(&cname, wielded, plural, self.locale);
        say(events, &line); // flags.verbose is on
        if self.worn.owornmask(obj).bits() != 0 {
            self.remove_worn_item(obj, true, events);
            self.stop_occupation(events);
        }
    }

    /// C `impact_disturbs_zombies(obj, violent)`: `obj` has come down hard
    /// enough to stir the zombies below.
    // C: hack.c impact_disturbs_zombies
    pub(crate) fn impact_disturbs_zombies(&mut self, obj: ItemId, violent: bool) {
        // if object won't make a noticeable impact, let buried zombies rest
        if self.weight(obj) < if violent { 10 } else { 100 } || self.is_flimsy(obj) {
            return;
        }
        if let ItemLocation::Floor(at) = self.arena.items[obj].location {
            self.disturb_buried_zombies(at);
        }
    }

    /// `domove_core`: the hero's tread on the ground may disturb the slumber
    /// of nearby zombies.
    // C: hack.c domove_core
    pub(crate) fn tread_disturbs_zombies(&mut self) {
        let heavy = |d: &MonsterDef| d.body_weight >= MINE_TRIGGER_WT; // WT_ELF / 2
        let light = self.levitation() || self.flying() || self.stealth();
        if !light && self.youmonst_data().is_some_and(heavy) {
            self.disturb_buried_zombies(self.hero_coord());
        }
    }

    /// C `disturb_buried_zombies(x, y)`: the corpses around `at` that are to
    /// rise get up sooner.
    // C: hack.c disturb_buried_zombies
    pub(crate) fn disturb_buried_zombies(&mut self, at: Coord) {
        for (otmp, c) in self.buriedobjlist() {
            if self.otyp(otmp) != Some(K::CORPSE) || c.chebyshev_distance(at) > 1 {
                continue;
            }
            let (kind, target) = (ObjectTimerKind::ZombifyMon, ObjectTimerTarget::Active(otmp));
            if self.peek_timer(kind, target) > 0 {
                // C's stop_timer returns the turns that were left
                let left = self.stop_object_timer(target, kind).unwrap_or(0);
                let _ = self.start_object_timer(target, kind, (left * 2 / 3).max(1));
            }
        }
    }
}
