//! `#untrap` (trap.c), card T4: what she may take a trap from, the traps of
//! the floor first, then the boxes under her, then a door.

mod boxes;
mod chance;
mod disarm;
mod help;
mod magic;

use nethacked_arena::{ActorId, ItemId, MApType};
use nethacked_core::inventory::EncumbranceTier;
use nethacked_data::mondata::webmaker;
use nethacked_data::{ItemKindId as K, RoleId};
use nethacked_dungeon::room::rtype::SHOPBASE;
use nethacked_i18n::objnam;
use nethacked_i18n::{CantUntrap, Messages, UntrapLine};
use nethacked_types::{Coord, DoorState, Tile, TrapType, MAXULEV};

pub use self::disarm::GetobjOk;
use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::mdeath::sticks;
use crate::memory::trapname;
use crate::monmove::isok;
use crate::mtravel::is_pit;
use crate::question::untrap::UntrapStage;
use crate::trap::parts::Part;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `dountrap()`: `#untrap` toward `at`. True when it took time; a
    /// question takes its time when it is answered.
    // C: trap.c dountrap
    pub(crate) fn dountrap(&mut self, at: Coord, events: &mut Vec<GameEvent>) -> bool {
        if self.could_untrap(true, false, events) == 0 {
            return false;
        }
        let Some((dx, dy)) = self.getdir_toward(at) else {
            return false;
        };
        let here = self.hero_coord();
        let Some(at) = isok(here.x as i32 + dx, here.y as i32 + dy) else {
            let line = Messages::untrap_line(UntrapLine::PerilsBeyondGrasp, self.locale);
            say(events, line);
            return false;
        };
        self.untrap(false, at, None, events) != 0 && !self.asks_to_untrap()
    }

    /// C `could_untrap(verbosely, check_floor)`: whether she can try at all,
    /// with the line of why not.
    // C: trap.c could_untrap
    pub(crate) fn could_untrap(
        &mut self,
        verbosely: bool,
        check_floor: bool,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        let you = self.youmonst_data();
        let handless = you
            .is_some_and(|d| (nethacked_data::mondata::nohands(d) && !webmaker(d)) || d.speed == 0);
        let holds = you.is_some_and(sticks);
        let uwep = self.uwep();
        let ustuck = self.plight.ustuck;
        let stuck_to = ustuck.map(|m| self.mon_nam(&self.arena.actors[m]));
        let hands = self.her_parts(Part::Hand);
        let why = if self.hero_encumbrance() >= EncumbranceTier::Strained {
            CantUntrap::Strained
        } else if handless {
            CantUntrap::NoHands
        } else if let Some(who) = stuck_to.as_deref().filter(|_| holds) {
            CantUntrap::LetGo(who)
        } else if ustuck.is_some() || (self.welded(uwep) && self.bimanual(uwep)) {
            CantUntrap::Busy(&hands)
        } else if check_floor && !self.can_reach_floor(false) {
            CantUntrap::Floor(self.surface(self.hero_coord()))
        } else {
            return 1;
        };
        if verbosely {
            say(events, &Messages::cant_untrap(why, self.locale));
        }
        0
    }

    /// The type of the trap at `at`, if she has seen it.
    pub(super) fn seen_trap(&self, at: Coord) -> Option<TrapType> {
        (self.level.traps.get(&at))
            .filter(|t| t.tseen)
            .map(|t| t.trap_type)
    }

    /// `untrap`'s `force`: #invoke's, or the Master Key of Thievery's.
    // C: trap.c untrap
    pub(crate) fn untrap_force(&self, force: bool) -> bool {
        force || self.has_magic_key(self.player_id)
    }

    /// C `untrap(force, rx, ry, container)`: she can try, so she does, at
    /// `at` or, for autounlock, on `container`. Whether it takes time; when
    /// it asks, the answer goes on.
    // not modelled: autounlock's untrap of a door, which asks nothing of
    // the floor (M8)
    // C: trap.c untrap
    pub(crate) fn untrap(
        &mut self,
        force: bool,
        at: Coord,
        container: Option<ItemId>,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        let force = self.untrap_force(force);
        if let Some(b) = container {
            self.untrap_box(b, force, events);
            return 1;
        }
        let trap = self.seen_trap(at);
        let first = self.box_under_her(at, None);
        let second = first.and_then(|b| self.box_under_her(at, Some(b)));
        let boxcnt = [first, second].iter().flatten().count();
        let loc = self.locale;
        if !self.can_reach_floor(false) {
            if trap.is_some() || boxcnt > 0 {
                let place = (at == self.hero_coord(), self.usteed().is_some());
                let name = trap.map(trapname);
                let line = Messages::there_but_out_of_reach(name, boxcnt, place, loc);
                say(events, &line);
            }
            return self.untrap_door(at, force, events);
        }
        match trap {
            None => {}
            Some(ttyp) if boxcnt == 0 => return self.untrap_floor(at, ttyp, events),
            Some(ttyp) if is_pit(ttyp) => {
                let stuck = self.plight.utrap != 0;
                let line = Messages::cant_do_much_about(trapname(ttyp), stuck, loc);
                say(events, &line);
            }
            Some(ttyp) => {
                let web = ttyp == TrapType::Web;
                let (many, name) = (boxcnt > 1, trapname(ttyp));
                let prompt = Messages::trap_and_boxes_question(many, name, web, loc);
                self.ask_untrap(prompt, UntrapStage::Floor { at });
                return 1;
            }
        }
        self.untrap_next_box(at, None, events)
    }

    /// The next box after `after` where she stands, if `at` is there; one
    /// she knows to be free of traps is passed over.
    fn box_under_her(&self, at: Coord, after: Option<ItemId>) -> Option<ItemId> {
        if at != self.hero_coord() {
            return None;
        }
        let mut b = self.next_box_here(after, None)?;
        while self.arena.items[b].trap_known && !self.arena.items[b].trapped {
            b = self.next_box_here(Some(b), None)?;
        }
        Some(b)
    }

    /// `untrap`'s floor trap at `at`, of the type `ttyp`.
    // C: trap.c untrap
    pub(crate) fn untrap_floor(
        &mut self,
        at: Coord,
        ttyp: TrapType,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        let (loc, here) = (self.locale, at == self.hero_coord());
        if self.plight.utrap != 0 {
            let line = Messages::cannot_deal_while_trapped(trapname(ttyp), here, loc);
            say(events, &line);
            return 1;
        }
        let mtmp = self.m_at(at);
        let hides = |m: &ActorId| {
            let shape = self.arena.actors[*m].mon.m_ap_type;
            matches!(shape, MApType::Furniture | MApType::Object)
        };
        if let Some(mimic) = mtmp.filter(hides) {
            self.stumble_onto_mimic(mimic, events);
            return 1;
        }
        let line = match (ttyp, mtmp) {
            (TrapType::BearTrap | TrapType::Web, _) => return self.disarm_holdingtrap(at, events),
            (TrapType::Landmine, _) => return self.disarm_landmine(at, events),
            (TrapType::SqueakyBoard, _) => return self.ask_board_tool(at),
            (TrapType::Dart, _) => return self.disarm_shooting_trap(at, K::DART, events),
            (TrapType::Arrow, _) => return self.disarm_shooting_trap(at, K::ARROW, events),
            (ttyp, _) if !is_pit(ttyp) => Messages::cannot_disable_trap(here, loc),
            _ if here => Messages::untrap_line(UntrapLine::AlreadyOnTheEdge, loc),
            (_, None) => Messages::untrap_line(UntrapLine::TryFilling, loc),
            (_, Some(mtmp)) => return self.help_monster_out(mtmp, at, events),
        };
        say(events, line);
        0
    }

    /// `disarm_squeaky_board`'s getobj: what will she untrap it with?
    // C: trap.c disarm_squeaky_board
    fn ask_board_tool(&mut self, at: Coord) -> i32 {
        let pack = self.invent();
        let likely = pack
            .iter()
            .filter(|o| self.unsqueak_ok(**o) == GetobjOk::Suggest);
        let letters: Vec<char> = likely.map(|o| self.inv_letter(*o)).collect();
        let letters = match letters.len() {
            0..=5 => letters.iter().collect(),
            _ => crate::compactify(&letters),
        };
        let prompt = Messages::getobj_prompt("untrap with", &letters, self.locale);
        self.ask_untrap(prompt, UntrapStage::Tool { at });
        1
    }

    /// `untrap`'s loop over the boxes where she stands, from the one after
    /// `after`, which she declined: at most one per move is checked. Then a
    /// door mimic, and the door.
    // C: trap.c untrap
    pub(crate) fn untrap_next_box(
        &mut self,
        at: Coord,
        after: Option<ItemId>,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        let loc = self.locale;
        if let Some(b) = self.box_under_her(at, after) {
            let known = self.untrap_knows_trap(b);
            let func: objnam::NameFn<'_> = match known {
                true => &objnam::xname,
                false => &objnam::doname,
            };
            let (prefix, suffix, last_r) = Messages::untrap_box_question(known, loc);
            let simple = Some(&objnam::ansimpleoname as _);
            let prompt = self.safe_qbuf_observe(prefix, suffix, b, func, simple, last_r);
            self.ask_untrap(prompt, UntrapStage::Box { b, at });
            return 1;
        }
        if after.is_some() {
            say(events, Messages::untrap_line(UntrapLine::NoOtherBoxes, loc));
        }
        if self.stumble_on_door_mimic(at, events) {
            return 1;
        }
        let force = self.untrap_force(false);
        self.untrap_door(at, force, events)
    }

    /// C `otmp->tknown && otmp->otrapped && otmp->dknown`.
    pub(crate) fn untrap_knows_trap(&self, b: ItemId) -> bool {
        let item = &self.arena.items[b];
        item.trap_known && item.trapped && item.obj.dknown
    }

    /// `untrap`'s door at `at`, which she reaches even while levitating.
    // C: trap.c untrap
    fn untrap_door(&mut self, at: Coord, force: bool, events: &mut Vec<GameEvent>) -> i32 {
        let loc = self.locale;
        let Tile::Door { state, trapped } = *self.level.get_tile(at) else {
            // a trap that she knows was skipped, with its own line
            if self.seen_trap(at).is_none() {
                say(events, Messages::untrap_line(UntrapLine::NoTrapsThere, loc));
            }
            return 0;
        };
        let line = match state {
            DoorState::NoDoor if !trapped => Messages::no_door_there(self.blind(), loc),
            DoorState::Open if !trapped => Messages::untrap_line(UntrapLine::DoorSafelyOpen, loc),
            DoorState::Broken if !trapped => Messages::this_door(DoorState::Broken, loc),
            _ => {
                self.untrap_shut_door(at, (trapped, force), events);
                return 1;
            }
        };
        say(events, line);
        0
    }

    /// `untrap`: is there a trap on the door at `at`?
    // C: trap.c untrap
    fn untrap_shut_door(
        &mut self,
        at: Coord,
        (trapped, force): (bool, bool),
        events: &mut Vec<GameEvent>,
    ) {
        let (loc, confused) = (self.locale, self.untrap_confused());
        let sides = MAXULEV - self.hero_level() + 11;
        let finds = (trapped && (force || (!confused && self.rn2(sides) < 10)))
            || (!force && confused && self.rn2(3) == 0);
        if !finds {
            let line = Messages::untrap_line(UntrapLine::NoTrapsOnTheDoor, loc);
            return say(events, line);
        }
        say(
            events,
            Messages::untrap_line(UntrapLine::TrapOnTheDoor, loc),
        );
        self.exercise(Attr::Wis, true, events);
        let prompt = Messages::disarm_it_question(loc).to_string();
        self.ask_untrap(prompt, UntrapStage::Door { at });
    }

    /// `untrap`: she takes the trap of the door at `at` apart, or tries.
    // C: trap.c untrap
    pub(crate) fn disarm_door(&mut self, at: Coord, events: &mut Vec<GameEvent>) {
        let loc = self.locale;
        let Tile::Door {
            state,
            trapped: true,
        } = *self.level.get_tile(at)
        else {
            let line = Messages::untrap_line(UntrapLine::DoorNotTrapped, loc);
            return say(events, line);
        };
        let level = self.hero_level() as i32;
        let skill = if self.role_is(RoleId::Rogue) { 3 } else { 1 };
        self.exercise(Attr::Dex, true, events);
        let slips = self.untrap_slips(self.untrap_force(false), 15 + level * skill);
        let left = match slips {
            true => DoorState::NoDoor,
            false => state,
        };
        if slips {
            say(events, Messages::untrap_line(UntrapLine::SetItOff, loc));
            self.b_trapped("door", true, events);
        } else {
            say(events, Messages::untrap_line(UntrapLine::DisarmIt, loc));
        }
        let tile = Tile::Door {
            state: left,
            trapped: false,
        };
        self.level.set_tile(at, tile);
        if !slips {
            crate::end::more_experienced(&mut self.progress, 8, 0);
            return self.newexplevel(events);
        }
        self.unblock_point(at);
        if !self.in_rooms(at, SHOPBASE).is_empty() {
            self.add_damage(at, 0);
        }
    }
}
