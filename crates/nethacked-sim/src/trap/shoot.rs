//! The traps that shoot or drop something (C trap.c `trapeffect_arrow_trap`,
//! `trapeffect_dart_trap`, `trapeffect_rocktrap`), card T1.

use nethacked_arena::{ActorId, ItemId};
use nethacked_data::mondata::passes_rocks;
use nethacked_data::ItemKindId as K;
use nethacked_i18n::Messages;
use nethacked_types::Coord;

use super::hit::TrapHit;
use super::parts::Part;
use crate::attributes::Attr;
use crate::end::Killer;
use crate::events::GameEvent;
use crate::mon_types::MTrap;
use crate::progress::A_CON;
use crate::world::{maybe_half_phys, say, SimulationWorld};

impl SimulationWorld {
    /// `trap->once && trap->tseen && !rn2(15)`: a trap that went off before
    /// and is known has nothing left.
    fn trap_is_spent(&mut self, trap: Coord) -> bool {
        let used = self.level.traps.get(&trap);
        used.is_some_and(|t| t.once && t.tseen) && self.rn2(15) == 0
    }

    /// `trap->once = 1`.
    fn trap_goes_off(&mut self, trap: Coord) {
        if let Some(t) = self.level.traps.get_mut(&trap) {
            t.once = true;
        }
    }

    /// C `canseemon(mtmp) || (mtmp == u.usteed)`.
    pub(super) fn trap_in_sight(&self, mon: ActorId) -> bool {
        self.is_usteed(mon) || self.canseemon(&self.arena.actors[mon])
    }

    /// What `trapeffect_*` returns for a monster: `killed`, else whether the
    /// trap holds it.
    pub(super) fn trap_result(&self, mon: ActorId, killed: bool) -> MTrap {
        let held = |m: &nethacked_arena::ActorRecord| m.mon.mtrapped;
        match self.arena.actors.get(mon) {
            _ if killed => MTrap::Killed,
            Some(m) if held(m) => MTrap::Caught,
            _ => MTrap::NotCaught,
        }
    }

    /// C `trapeffect_arrow_trap(mtmp, trap, trflags)`.
    // C: trap.c trapeffect_arrow_trap
    pub(super) fn trapeffect_arrow_trap(
        &mut self,
        mon: ActorId,
        trap: Coord,
        events: &mut Vec<GameEvent>,
    ) -> MTrap {
        if mon != self.player_id {
            return self.missile_trap_mon(mon, trap, K::ARROW, events);
        }
        if self.missile_trap_clicks(trap, true, events) {
            return MTrap::NotCaught; // Trap_Is_Gone
        }
        say(events, Messages::trap_shoots_at_you(false, self.locale));
        let otmp = self.t_missile(K::ARROW, trap);
        if self.missile_trap_hits(trap, otmp, (8, "arrow"), events) {
            self.dealloc_obj(otmp);
        }
        MTrap::NotCaught
    }

    /// C `trapeffect_dart_trap(mtmp, trap, trflags)`.
    // C: trap.c trapeffect_dart_trap
    pub(super) fn trapeffect_dart_trap(
        &mut self,
        mon: ActorId,
        trap: Coord,
        events: &mut Vec<GameEvent>,
    ) -> MTrap {
        if mon != self.player_id {
            return self.missile_trap_mon(mon, trap, K::DART, events);
        }
        let oldumort = self.ending.umortality;
        if self.missile_trap_clicks(trap, false, events) {
            return MTrap::NotCaught; // Trap_Is_Gone
        }
        say(events, Messages::trap_shoots_at_you(true, self.locale));
        let otmp = self.t_missile(K::DART, trap);
        if self.rn2(6) == 0 {
            self.arena.items[otmp].poisoned = true;
        }
        if self.missile_trap_hits(trap, otmp, (7, "little dart"), events) {
            if self.arena.items[otmp].poisoned {
                let told = Messages::missile_was_poisoned("dart", self.locale);
                // if damage triggered life-saving, poison is limited to
                // attrib loss
                let fatal = if self.ending.umortality > oldumort {
                    0
                } else {
                    10
                };
                let what = (A_CON, "little dart");
                self.poisoned(("dart", &told), what, (fatal, true), events);
            }
            self.dealloc_obj(otmp);
        }
        MTrap::NotCaught
    }

    /// The start of both for the hero: a spent trap clicks and is gone
    /// (true), or it goes off and is seen.
    // C: trap.c trapeffect_arrow_trap, trapeffect_dart_trap
    fn missile_trap_clicks(
        &mut self,
        trap: Coord,
        loud: bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        if self.trap_is_spent(trap) {
            // not modelled: Soundeffect(se_loud_click, se_soft_click) (M8)
            if let Some(you) = self.you_hear() {
                say(events, &Messages::hear_trap_click(you, loud, self.locale));
            }
            self.deltrap(trap, events);
            return true;
        }
        self.trap_goes_off(trap);
        self.seetrap(trap);
        false
    }

    /// The missile flies at the hero or her steed; one that missed lies
    /// here. True when it hit her and is still there to be freed.
    // C: trap.c trapeffect_arrow_trap, trapeffect_dart_trap
    fn missile_trap_hits(
        &mut self,
        trap: Coord,
        otmp: ItemId,
        (tlev, name): (i32, &str),
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let (wobj, you) = (self.weapon_obj(otmp), self.hero_target());
        let dam = wobj.map_or(0, |w| self.dmgval(&w, &you));
        let mounted = self.hero.mount.is_some();
        if mounted && self.rn2(2) == 0 && self.steedintrap(trap, Some(otmp), events) != 0 {
            return false;
        }
        let dam = maybe_half_phys(dam, self.half_physical_damage());
        let mut left = Some(otmp);
        if self.thitu(tlev, dam, &mut left, Some(name), events) {
            return left.is_some();
        }
        self.trap_missile_lies(otmp, events);
        false
    }

    /// `place_object(otmp, u.ux, u.uy)`, observed unless she is blind, and
    /// stacked.
    fn trap_missile_lies(&mut self, otmp: ItemId, events: &mut Vec<GameEvent>) {
        self.place_object_with(otmp, self.hero_coord(), events);
        if !self.blind() {
            self.observe_object(otmp);
        }
        self.stackobj(otmp, events);
    }

    /// The monster's half of the three traps: `otyp` flies at it.
    // C: trap.c trapeffect_arrow_trap, trapeffect_dart_trap, trapeffect_rocktrap
    fn missile_trap_mon(
        &mut self,
        mon: ActorId,
        trap: Coord,
        otyp: K,
        events: &mut Vec<GameEvent>,
    ) -> MTrap {
        let in_sight = self.trap_in_sight(mon);
        let see_it = self.cansee(self.arena.actors[mon].coord);
        if self.trap_is_spent(trap) {
            if in_sight && see_it {
                let who = self.monster_view(mon);
                let line = match otyp == K::ROCK {
                    true => Messages::trap_door_above_mon(&who, self.locale),
                    false => Messages::mon_triggers_nothing(&who, self.locale),
                };
                say(events, &line);
            }
            self.deltrap(trap, events);
            return MTrap::NotCaught; // Trap_Is_Gone
        }
        self.trap_goes_off(trap);
        let otmp = self.t_missile(otyp, trap);
        if otyp == K::DART && self.rn2(6) == 0 {
            self.arena.items[otmp].poisoned = true;
        }
        if in_sight {
            self.seetrap(trap);
        }
        let mut hit = TrapHit::default();
        match otyp {
            K::ARROW => hit.tlev = 8,
            K::DART => hit.tlev = 7,
            _ => hit.d_override = self.d(2, 6) as i32,
        }
        let killed = self.thitm(mon, Some(otmp), hit, events);
        self.trap_result(mon, killed)
    }

    /// C `trapeffect_rocktrap(mtmp, trap, trflags)`.
    // C: trap.c trapeffect_rocktrap
    pub(super) fn trapeffect_rocktrap(
        &mut self,
        mon: ActorId,
        trap: Coord,
        events: &mut Vec<GameEvent>,
    ) -> MTrap {
        if mon != self.player_id {
            return self.missile_trap_mon(mon, trap, K::ROCK, events);
        }
        let above = self.ceiling(self.hero_coord());
        if self.trap_is_spent(trap) {
            say(events, &Messages::trap_door_opens_empty(above, self.locale));
            self.deltrap(trap, events);
            return MTrap::NotCaught;
        }
        let dmg = self.d(2, 6) as i32; // should be std ROCK dmg?
        self.trap_goes_off(trap);
        self.seetrap(trap); // feeltrap
        let otmp = self.t_missile(K::ROCK, trap);
        self.place_object_with(otmp, self.hero_coord(), events);
        let head = self.body_part(self.player_id, Part::Head);
        let rock = self.xname_observe(otmp);
        let line = Messages::trap_door_drops(above, &rock, head, self.locale);
        say(events, &line);
        let dmg = self.rock_on_head(dmg, events);
        if !self.blind() {
            self.observe_object(otmp);
        }
        self.stackobj(otmp, events);
        if let Some(dmg) = dmg {
            let dmg = maybe_half_phys(dmg, self.half_physical_damage());
            self.losehp(dmg, Killer::an("falling rock"), events);
            self.exercise(Attr::Str, false, events);
        }
        MTrap::NotCaught
    }

    /// What the rock does to the hero's head: the damage left, or `None` when
    /// it goes through her.
    // C: trap.c trapeffect_rocktrap
    fn rock_on_head(&mut self, dmg: i32, events: &mut Vec<GameEvent>) -> Option<i32> {
        let through = self.youmonst_data().is_some_and(passes_rocks);
        let Some(uarmh) = self.worn.uarmh else {
            if through {
                say(events, Messages::passes_harmlessly_through_you(self.locale));
                return None;
            }
            return Some(dmg);
        };
        // normally passes_rocks() would protect against a falling rock, but
        // not when wearing a helmet
        if through {
            let helm = self.helm_simple_name(uarmh); // helm or hat
            say(events, &Messages::unfortunately_wearing(helm, self.locale));
            return Some(2);
        }
        if self.hard_helmet(uarmh) {
            say(events, Messages::fortunately_hard_helmet(self.locale));
            return Some(2);
        }
        // flags.verbose is on
        let hat = self.yname2_observe(uarmh);
        say(events, &Messages::does_not_protect_you(&hat, self.locale));
        Some(dmg)
    }
}
