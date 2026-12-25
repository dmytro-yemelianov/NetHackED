//! Whether the hero can take a trap apart, and what a failure does to her
//! (trap.c), card T4.

use nethacked_arena::{ActorId, ItemId};
use nethacked_data::mondata::{bigmonst, passes_walls, webmaker};
use nethacked_data::{ItemKindId as K, RoleId};
use nethacked_i18n::monnam::monnam_cap;
use nethacked_i18n::{Messages, UntrapLine};
use nethacked_types::{Coord, DamageType, TrapType, MAXULEV};

use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::memory::trapname;
use crate::monmove::carry::WT_TOOMUCH_DIAGONAL;
use crate::mtrap::mintrapflags::{FAILEDUNTRAP, NOWEBMSG};
use crate::question::PendingQuestion;
use crate::steed::Dismount;
use crate::trap::web_fight::is_blade;
use crate::travel::TEST_MOVE;
use crate::weapon::WeaponObj;
use crate::world::{say, SimulationWorld};

/// What `try_disarm` returns (C 0, 1 and 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Disarm {
    /// She does not even try.
    NoTry,
    Fails,
    Succeeds,
}

impl Disarm {
    /// What `#untrap` returns for a try that came to nothing.
    pub(super) fn time(self) -> i32 {
        i32::from(self != Disarm::NoTry)
    }
}

impl SimulationWorld {
    /// The blade she cuts a web with: her weapon, or the second of two.
    // C: trap.c untrap_prob
    pub(super) fn web_blade(&self) -> Option<WeaponObj> {
        let blade = |id: Option<ItemId>| id.and_then(|id| self.weapon_obj(id)).filter(is_blade);
        blade(self.uwep()).or_else(|| blade(self.uswapwep().filter(|_| self.worn.twoweap)))
    }

    /// C `u_wield_art(ART_STING) || attacks(AD_FIRE, wep)`.
    // C: part of `untrap_prob` (trap.c), `disarm_holdingtrap` (trap.c)
    pub(super) fn web_artifact(&self, wep: &WeaponObj) -> bool {
        self.u_wield_art("ART_STING") || self.attacks(DamageType::Fire, wep.id)
    }

    /// C `untrap_prob(ttmp)`: whether taking the trap at `at` apart fails.
    // C: trap.c untrap_prob
    pub(super) fn untrap_prob(&mut self, at: Coord) -> bool {
        let Some(ttmp) = self.level.traps.get(&at) else {
            return true;
        };
        let (ttyp, madeby_u) = (ttmp.trap_type, ttmp.madeby_u);
        let mut chance = 3;
        // non-spiders are less adept at dealing with webs
        if ttyp == TrapType::Web {
            match self.web_blade().filter(|_| self.m_at(at).is_none()) {
                Some(wep) if self.web_artifact(&wep) => chance = 1,
                Some(_) => {}
                None if !self.youmonst_data().is_some_and(webmaker) => chance = 7,
                None => {}
            }
        }
        chance += i32::from(self.confusion() || self.hallucination());
        chance += i32::from(self.blind());
        if self.stunned() {
            chance += 2;
        }
        if self.fumbling() {
            chance *= 2;
        }
        // Your own traps are better known than others.
        chance -= i32::from(madeby_u);
        let ranger = self.role_is(nethacked_data::RoleId::Ranger);
        if ranger && ttyp == TrapType::BearTrap && chance <= 3 {
            return false; // always succeeds
        }
        if self.role_is(RoleId::Rogue) {
            if self.rn2(2 * MAXULEV) < self.hero_level() {
                chance -= 1;
            }
            if self.has_quest_artifact() && chance > 1 {
                chance -= 1;
            }
        } else if ranger && chance > 1 {
            chance -= 1;
        }
        self.rn2(chance.max(1) as u32) != 0
    }

    /// C `u.uhave.questart`.
    pub(crate) fn has_quest_artifact(&self) -> bool {
        (self.invent().into_iter()).any(|o| self.is_quest_artifact(o))
    }

    /// C `cnv_trap_obj(otyp, cnt, ttmp, bury_it)`: the trap at `trap` gives
    /// way to `cnt` objects.
    // C: trap.c cnv_trap_obj
    pub(crate) fn cnv_trap_obj(
        &mut self,
        otyp: i32,
        cnt: i32,
        trap: Coord,
        bury_it: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let kind = K(otyp as _);
        let otmp = self.mksobj(kind, true, false);
        let obj = &mut self.arena.items[otmp];
        obj.quantity = cnt as u32;
        // Only dart traps are capable of being poisonous
        if kind != K::DART {
            obj.poisoned = false;
        }
        self.set_own_weight(otmp);
        self.place_object_with(otmp, trap, events);
        if bury_it {
            // magical digging first disarms this trap, then will unearth it
            self.bury_an_obj(otmp, events);
        } else {
            // Sell your own traps only...
            if self.trap_madeby_u(trap) {
                self.sellobj(otmp, trap, events);
            }
            // the shopkeeper's offer names this object; it stays apart from
            // the pile until she has answered
            if !matches!(self.pending, Some(PendingQuestion::Sell(_))) {
                self.stackobj(otmp, events);
            }
        }
        if self.plight.utrap != 0 && trap == self.hero_coord() {
            self.reset_utrap(true, events);
        }
        if let Some(mtmp) = self.m_at(trap) {
            self.arena.actors[mtmp].mon.mtrapped = false;
        }
        self.deltrap(trap, events);
    }

    /// C `into_vs_onto(traptype)`: whether she moves "into" the trap, or
    /// "onto" it.
    // C: trap.c into_vs_onto
    #[allow(clippy::wrong_self_convention)] // C's name
    pub(crate) fn into_vs_onto(&self, traptype: i32) -> bool {
        use TrapType as T;
        matches!(
            TrapType::from_ttyp(traptype),
            Some(
                T::BearTrap
                    | T::Pit
                    | T::SpikedPit
                    | T::Hole
                    | T::Teleport
                    | T::LevelTeleport
                    | T::MagicPortal
                    | T::Web
            )
        )
    }

    /// C `move_into_trap(ttmp)`: while attempting to disarm an adjacent
    /// trap, she has fallen into it.
    // C: trap.c move_into_trap
    fn move_into_trap(&mut self, trap: Coord, events: &mut Vec<GameEvent>) {
        let from = self.hero_coord();
        let step = |to: usize, from: usize| (to as i32 - from as i32).signum();
        let dir = (step(trap.x, from.x), step(trap.y, from.y));
        let free = self.test_move(from, dir, TEST_MOVE, events);
        let Some(dragged) = free.then(|| self.drag_along(trap, events)).flatten() else {
            // caller has just printed "Whoops..." so if hero is prevented
            // from moving, a followup message is needed
            let ttyp = self.trap_at(trap).map_or(0, TrapType::ttyp);
            let into = self.into_vs_onto(ttyp);
            return say(
                events,
                Messages::fortunately_you_dont_move(into, self.locale),
            );
        };
        self.plight.set_u0(from);
        self.u_on_newpos(trap);
        self.earth_sense(events);
        self.move_ctx.umoved = true;
        events.push(GameEvent::ActorMoved {
            actor: self.player_id,
            from,
            to: trap,
        });
        self.vision_recalc();
        self.check_leash(from, events);
        self.put_bc_back(dragged, events);
        // marking the trap unseen forces dotrap() to treat it like a new
        // discovery
        self.see_trap(trap, false);
        self.spoteffects_flagged(from, true, FAILEDUNTRAP, events);
        self.see_trap(self.hero_coord(), true);
        self.exercise(Attr::Wis, false, events);
    }

    /// C `ttmp->tseen = seen` of the trap at `at`, if there is one.
    fn see_trap(&mut self, at: Coord, seen: bool) {
        if let Some(t) = self.level.traps.get_mut(&at) {
            t.tseen = seen;
        }
    }

    /// C `try_disarm(ttmp, force_failure)` of the trap at `at`.
    // C: trap.c try_disarm
    pub(super) fn try_disarm(
        &mut self,
        at: Coord,
        force_failure: bool,
        events: &mut Vec<GameEvent>,
    ) -> Disarm {
        let Some(ttype) = self.trap_at(at) else {
            return Disarm::NoTry;
        };
        let mtmp = self.m_at(at);
        if !self.gets_at_trap(at, ttype, mtmp, events) {
            return Disarm::NoTry;
        }
        // Will our hero succeed?
        if !force_failure && !self.untrap_prob(at) {
            return Disarm::Succeeds;
        }
        let under_u = at == self.hero_coord();
        let loc = self.locale;
        if self.rnl(5) == 0 {
            let which = (self.trap_madeby_u(at), under_u);
            let web = ttype == TrapType::Web;
            let line = Messages::trap_is_difficult(which, trapname(ttype), web, loc);
            say(events, &line);
            return Disarm::Fails;
        }
        say(events, Messages::untrap_line(UntrapLine::Whoops, loc));
        match mtmp {
            // must be a trap that holds monsters
            Some(mtmp) if ttype == TrapType::BearTrap => self.trap_hurts_it(mtmp, events),
            Some(mtmp) => self.web_spreads(mtmp, events),
            None if under_u => self.dotrap(at, FAILEDUNTRAP, events),
            None => self.move_into_trap(at, events),
        }
        Disarm::Fails
    }

    /// `try_disarm`'s refusals: whether she comes to try at all.
    // C: trap.c try_disarm
    fn gets_at_trap(
        &mut self,
        at: Coord,
        ttype: TrapType,
        mtmp: Option<ActorId>,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let (loc, here) = (self.locale, self.hero_coord());
        let under_u = at == here;
        let holdingtrap = matches!(ttype, TrapType::BearTrap | TrapType::Web);
        // Test for monster first, monsters are displayed instead of trap.
        if let Some(mtmp) = mtmp {
            if !self.arena.actors[mtmp].mon.mtrapped || !holdingtrap {
                let who = monnam_cap(&self.augmented_view(mtmp), loc);
                say(events, &Messages::is_in_the_way(&who, loc));
                return false;
            }
        }
        // We might be forced to move onto the trap's location.
        if self.sobj_at(K::BOULDER, at)
            && !self.youmonst_data().is_some_and(passes_walls)
            && !under_u
        {
            say(
                events,
                Messages::untrap_line(UntrapLine::BoulderInYourWay, loc),
            );
            return false;
        }
        // duplicate tight-space checks from test_move; untrappable traps are
        // located on the ground
        let tight = self.trap_past_tight_corner(at);
        if tight || !self.can_reach_floor(under_u) {
            if let Some(steed) = self.unskilled_rider().filter(|_| !tight) {
                self.rider_cant_reach(steed, events);
                return false;
            }
            let line = Messages::unable_to_reach_trap(trapname(ttype), loc);
            say(events, &line);
            return false;
        }
        true
    }

    /// Whether a tight diagonal squeeze parts her from the trap at `at`.
    // C: trap.c try_disarm
    fn trap_past_tight_corner(&self, at: Coord) -> bool {
        let here = self.hero_coord();
        let corners = [
            Coord::new_unchecked(here.x, at.y),
            Coord::new_unchecked(at.x, here.y),
        ];
        let Some(you) = self.youmonst_data() else {
            return false;
        };
        let load = self.inv_weight() + i64::from(self.hero_weight_capacity());
        here.x != at.x
            && here.y != at.y
            && corners.iter().all(|c| self.bad_rock(you, *c))
            && ((!self.invent().is_empty() && load > WT_TOOMUCH_DIAGONAL) || bigmonst(you))
    }

    /// `try_disarm`: the bear trap bites the monster it holds.
    // C: trap.c try_disarm
    fn trap_hurts_it(&mut self, mtmp: ActorId, events: &mut Vec<GameEvent>) {
        if self.arena.actors[mtmp].is_tame {
            self.abuse_dog(mtmp, events);
        }
        let dmg = self.rnd(4);
        let m = &mut self.arena.actors[mtmp];
        m.hp = m.hp.saturating_sub(dmg);
        if self.deadmonster(mtmp) {
            self.killed(mtmp, events);
        }
    }

    /// `try_disarm`: the web that holds a monster may take the hero too.
    // C: trap.c try_disarm
    fn web_spreads(&mut self, mtmp: ActorId, events: &mut Vec<GameEvent>) {
        let (loc, here) = (self.locale, self.hero_coord());
        if !self.youmonst_data().is_some_and(webmaker) && self.rn2(3) == 0 {
            // is there already a trap at hero's spot? if so, don't clobber it
            // with spreading web
            let caught = match self.trap_at(here) {
                Some(ttyp) => ttyp == TrapType::Web,
                None => self.maketrap(here, TrapType::Web, events),
            };
            if caught {
                say(
                    events,
                    Messages::untrap_line(UntrapLine::WebSticksToYou, loc),
                );
                self.dotrap(here, NOWEBMSG, events);
                if self.usteed().is_some() && self.plight.utrap != 0 {
                    // you, not steed, are trapped
                    self.dismount_steed(Dismount::Fell, events);
                }
            }
        }
        if self.arena.actors[mtmp].mon.mtrapped {
            let who = monnam_cap(&self.augmented_view(mtmp), loc);
            say(events, &Messages::remains_entangled(&who, loc));
        }
    }
}
