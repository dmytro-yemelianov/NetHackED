//! The doors that the hero opens and shuts by hand: C `doopen_indir` and
//! `doclose`; and a wand's work on the lock of a box, `boxlock`.

use nethacked_arena::{ItemId, MApType};
use nethacked_core::energy::NORMAL_SPEED;
use nethacked_data::mondata::{passes_walls, verysmall};
use nethacked_data::{ItemKindId as K, Prop, RoleId};
use nethacked_dungeon::room::rtype::SHOPBASE;
use nethacked_i18n::monnam::some_monnam_cap;
use nethacked_i18n::{DoorHands, Messages};
use nethacked_types::{Coord, DoorState, Tile};

use super::DID_NOTHING;
use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::monmove::isok;
use crate::sight::UTrapType;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `stumble_on_door_mimic(x, y)`: the door is a mimic, and she runs into
    /// it.
    // C: lock.c stumble_on_door_mimic
    pub(crate) fn stumble_on_door_mimic(&mut self, at: Coord, events: &mut Vec<GameEvent>) -> bool {
        let mimic = self.m_at(at).filter(|m| self.is_door_mappear(*m));
        let Some(mtmp) = mimic.filter(|_| !self.h_or_e(Prop::ProtFromShapeChangers)) else {
            return false;
        };
        self.stumble_onto_mimic(mtmp, events);
        true
    }

    /// C `get_adjacent_loc(prompt, emsg, x, y, cc)` after its getdir: the
    /// square next to `from` that `dir` leads to, with `emsg` or "Invalid
    /// location!" off the map. `None` for `dir` is a getdir that failed.
    // C: cmd.c get_adjacent_loc
    pub(crate) fn get_adjacent_loc(
        &mut self,
        dir: Option<(i32, i32)>,
        emsg: Option<&str>,
        from: Coord,
        events: &mut Vec<GameEvent>,
    ) -> Option<Coord> {
        let Some((dx, dy)) = dir else {
            say(events, Messages::never_mind(self.locale));
            return None;
        };
        let new = isok(from.x as i32 + dx, from.y as i32 + dy);
        if new.is_none() {
            let off = Messages::invalid_location(self.locale);
            say(events, emsg.unwrap_or(off));
        }
        new
    }

    /// getdir of `#open` and `#close`, whose command names the square: `None`
    /// when it is not next to her, else the direction, which a stunned or a
    /// confused hero does not hold to.
    // C: cmd.c getdir
    pub(crate) fn getdir_toward(&mut self, at: Coord) -> Option<(i32, i32)> {
        let here = self.hero_coord();
        if at != here && !here.is_adjacent(at) {
            return None;
        }
        if self.hero_moves_at_random() {
            let (x, y) = self.confdir().delta();
            self.plight.set_udir(x as i32, y as i32, 0);
            return Some((x as i32, y as i32));
        }
        let (dx, dy) = (at.x as i32 - here.x as i32, at.y as i32 - here.y as i32);
        self.plight.set_udir(dx, dy, 0);
        Some((dx, dy))
    }

    /// C `Confusion || Stunned`.
    fn dizzy(&self) -> bool {
        self.confusion() || self.stunned()
    }

    /// The `#open` command, C `doopen()`, toward `target`.
    // C: lock.c doopen_indir
    pub(crate) fn handle_open_door(&mut self, target: Coord) -> Vec<GameEvent> {
        let mut events = Vec::new();
        if self.hero_nohands() {
            let why = DoorHands::None { opening: true };
            say(&mut events, Messages::door_out_of_hands(why, self.locale));
            return events;
        }
        let here = self.hero_coord();
        let Some(dir) = self.getdir_toward(target) else {
            return events;
        };
        let Some(at) = self.get_adjacent_loc(Some(dir), None, here, &mut events) else {
            return events;
        };
        let shut = crate::throw::flight::closed_door(self.level.get_tile(here));
        if at == here && !shut {
            // open at yourself: switch to loot
            self.doloot(&mut events);
            return events;
        }
        if self.doopen_indir(at, &mut events) {
            self.scheduler.hero_act(NORMAL_SPEED);
        }
        events
    }

    /// C `doopen_indir(x, y)`: she opens the door at `at`; whether it took
    /// time. A locked door asks for her key (autounlock).
    // not modelled: a flowing amorphous form (M7); the kick of autounlock (M8);
    // `newsym` of the door, which shows nothing new here: the map of a hero who
    // sees is drawn after each of her moves, and a blind one learns nothing
    // C: lock.c doopen_indir
    pub(crate) fn doopen_indir(&mut self, at: Coord, events: &mut Vec<GameEvent>) -> bool {
        let loc = self.locale;
        if self.hero_nohands() {
            let why = DoorHands::None { opening: true };
            say(events, Messages::door_out_of_hands(why, loc));
            return false;
        }
        if self.plight.utrap != 0 && self.plight.utraptype == UTrapType::Pit {
            say(events, Messages::door_out_of_hands(DoorHands::InPit, loc));
            return false;
        }
        if self.stumble_on_door_mimic(at, events) {
            return true;
        }
        // when choosing a direction is impaired, use a turn regardless of
        // whether a door is successfully targeted
        let res = self.dizzy();
        self.update_mapseen_for(at.x as i32, at.y as i32);
        let tile = self.level.get_tile(at).clone();
        let door = match tile {
            Tile::Door { state, trapped } if self.is_drawbridge_wall(at).is_none() => {
                Some((state, trapped))
            }
            _ => None,
        };
        let Some((state, trapped)) = door else {
            let text = self.drawbridge_line(at, true);
            let text = text.unwrap_or_else(|| match self.container_at(at) {
                true => Messages::something_lootable(self.blind(), loc),
                false => Messages::no_door_there(self.blind(), loc),
            });
            say(events, text);
            return res;
        };
        if state == DoorState::Closed {
            let small = self.youmonst_data().is_some_and(verysmall);
            if small {
                let why = DoorHands::TooSmall { opening: true };
                say(events, Messages::door_out_of_hands(why, loc));
                return res;
            }
            self.pull_door(at, trapped, events);
            return true;
        }
        // C compares the whole doormask: with a trap it is "locked"
        let locked = trapped || state == DoorState::Locked;
        let named = if locked { DoorState::Locked } else { state };
        say(events, Messages::this_door(named, loc));
        match self.autokey(true).filter(|_| locked) {
            Some(tool) => self.pick_lock(tool, at, None, events) != DID_NOTHING,
            None => res,
        }
    }

    /// C `container_at(x, y, FALSE)`: whether a container lies there.
    // C: pickup.c container_at
    pub(crate) fn container_at(&self, at: Coord) -> bool {
        let pile = self.arena.items_at_floor(at);
        (pile.into_iter()).any(|o| self.otyp(o).is_some_and(crate::identify::is_container))
    }

    /// What `doopen_indir` and `doclose` (`opening` false) say of a
    /// drawbridge's portcullis, or of the bridge at `at`.
    // C: part of lock.c doopen_indir and doclose
    fn drawbridge_line(&self, at: Coord, opening: bool) -> Option<&'static str> {
        let tile = self.level.get_tile(at);
        let raised = matches!(tile, Tile::Drawbridge { open: false, .. }) || self.is_db_wall(at);
        let lowered = matches!(tile, Tile::Drawbridge { open: true, .. });
        if !raised && !lowered && self.is_drawbridge_wall(at).is_none() {
            return None;
        }
        Some(Messages::drawbridge_by_hand(opening, raised, self.locale))
    }

    /// The closed-door arm of `doopen_indir`: `rnl(20)` against the mean of
    /// `ACURRSTR`, Dex and Con. The agent prints "The door opens." for the
    /// `DoorToggled` event (lock.c:906).
    // C: lock.c doopen_indir
    fn pull_door(&mut self, at: Coord, trapped: bool, events: &mut Vec<GameEvent>) {
        if (self.rnl(20) as i32) >= self.door_pull_strength() {
            self.exercise(Attr::Str, true, events);
            say(events, Messages::door_resists(self.locale));
            return;
        }
        events.push(GameEvent::DoorToggled {
            coord: at,
            new_state: DoorState::Open,
        });
        if trapped {
            self.b_trapped("door", true, events);
        }
        let state = match trapped {
            true => DoorState::NoDoor,
            false => DoorState::Open,
        };
        let sprung = Tile::Door {
            state,
            trapped: false,
        };
        self.level.set_tile(at, sprung);
        if trapped && !self.in_rooms(at, SHOPBASE).is_empty() {
            self.add_damage(at, crate::shk::SHOP_DOOR_COST);
        }
        self.feel_newsym(at, events); // the hero knows she opened it
        self.unblock_point(at);
    }

    /// `(ACURRSTR + ACURR(A_DEX) + ACURR(A_CON)) / 3`.
    fn door_pull_strength(&self) -> i32 {
        (self.acurrstr() + self.acurr(Attr::Dex) + self.acurr(Attr::Con)) / 3
    }

    /// C `obstructed(x, y, quietly)`: a monster or an object keeps the door at
    /// `at` from closing.
    // C: lock.c obstructed
    pub(crate) fn obstructed(
        &mut self,
        at: Coord,
        quietly: bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let mtmp = self.m_at(at);
        let posing = mtmp.map(|m| self.arena.actors[m].mon.m_ap_type);
        if let Some(m) = mtmp.filter(|_| posing != Some(MApType::Furniture)) {
            if posing != Some(MApType::Object) {
                let spotted = self.canspotmon(&self.arena.actors[m]);
                if !quietly {
                    let who = some_monnam_cap(&self.monster_view(m), self.locale);
                    let tail = self.arena.actors[m].coord != at && spotted;
                    say(events, &Messages::blocks_the_way(&who, tail, self.locale));
                }
                if !spotted {
                    self.map_invisible(at);
                }
                return true;
            }
        } else if self.arena.items_at_floor(at).is_empty() {
            return false;
        }
        if !quietly {
            say(events, Messages::something_in_the_way(self.locale));
        }
        true
    }

    /// The `#close` command, C `doclose()`, toward `target`.
    // C: lock.c doclose
    pub(crate) fn handle_close_door(&mut self, target: Coord) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let pit = self.plight.utrap != 0 && self.plight.utraptype == UTrapType::Pit;
        let why = match self.hero_nohands() {
            true => Some(DoorHands::None { opening: false }),
            false => pit.then_some(DoorHands::InPit),
        };
        if let Some(why) = why {
            say(&mut events, Messages::door_out_of_hands(why, self.locale));
            return events;
        }
        let Some((dx, dy)) = self.getdir_toward(target) else {
            return events;
        };
        let here = self.hero_coord();
        let took = match isok(here.x as i32 + dx, here.y as i32 + dy) {
            None => {
                let text = Messages::no_door_there(self.blind(), self.locale);
                say(&mut events, text);
                false
            }
            Some(at) if at == here && !self.youmonst_data().is_some_and(passes_walls) => {
                say(&mut events, Messages::you_are_in_the_way(self.locale));
                true
            }
            Some(at) => self.doclose_at(at, &mut events),
        };
        if took {
            self.scheduler.hero_act(NORMAL_SPEED);
        }
        events
    }

    /// `doclose` once she knows where; whether it took time.
    // C: lock.c doclose
    fn doclose_at(&mut self, at: Coord, events: &mut Vec<GameEvent>) -> bool {
        let loc = self.locale;
        if self.stumble_on_door_mimic(at, events) {
            return true;
        }
        let dizzy = self.dizzy();
        let res = self.blind_feels_for_door(at, events) || dizzy;
        if let Some(text) = self.drawbridge_line(at, false) {
            say(events, text);
            return res;
        }
        let Tile::Door { state, trapped } = *self.level.get_tile(at) else {
            say(events, Messages::no_door_there(self.blind(), loc));
            return res;
        };
        let bare = !trapped; // C compares the whole doormask
        if state == DoorState::NoDoor && bare {
            say(events, Messages::this_door(state, loc));
            return res;
        } else if self.obstructed(at, false, events) {
            return res;
        }
        match state {
            DoorState::Broken if bare => say(events, Messages::this_door(state, loc)),
            DoorState::Closed | DoorState::Locked => {
                say(events, Messages::door_already_closed(loc));
            }
            DoorState::Open if bare => {
                if !self.youmonst_data().is_some_and(verysmall) || self.usteed().is_some() {
                    self.push_door(at, events);
                    return true;
                }
                let why = DoorHands::TooSmall { opening: false };
                say(events, Messages::door_out_of_hands(why, loc));
            }
            _ => return true,
        }
        res
    }

    /// The open-door arm of `doclose`: `rn2(25)` against the mean of
    /// `ACURRSTR`, Dex and Con. The agent prints "The door closes." for the
    /// `DoorToggled` event.
    // C: lock.c doclose
    fn push_door(&mut self, at: Coord, events: &mut Vec<GameEvent>) {
        let resists = self.usteed().is_none() && (self.rn2(25) as i32) >= self.door_pull_strength();
        if resists {
            self.exercise(Attr::Str, true, events);
            say(events, Messages::door_resists(self.locale));
            return;
        }
        let (state, trapped) = (DoorState::Closed, false);
        self.level.set_tile(at, Tile::Door { state, trapped });
        events.push(GameEvent::DoorToggled {
            coord: at,
            new_state: state,
        });
        self.feel_newsym(at, events); // the hero knows she closed it
        self.block_point(at); // vision: no longer see there
    }

    /// C `boxlock(obj, otmp)`: the box is hit by the wand or the spell `otmp`;
    /// true if something happened.
    // C: lock.c boxlock
    pub(crate) fn boxlock(&mut self, b: ItemId, otmp: ItemId, events: &mut Vec<GameEvent>) -> bool {
        let wizard = self.role_is(RoleId::Wizard);
        let locks = match self.otyp(otmp) {
            Some(K::WAN_LOCKING | K::SPE_WIZARD_LOCK) => true,
            Some(K::WAN_OPENING | K::SPE_KNOCK) => false,
            Some(K::WAN_POLYMORPH | K::SPE_POLYMORPH) => {
                // we must avoid any attempt to resume unlocking it
                if self.carry.xlock.container == Some(b) {
                    self.reset_pick();
                }
                return false;
            }
            _ => return false,
        };
        let item = &mut self.arena.items[b];
        if item.locked == locks {
            // else already closed and locked; silently fix if broken
            item.obj.obroken &= locks;
            return false;
        }
        item.locked = locks;
        if locks {
            item.obj.obroken = false; // lock it; fix if broken
        }
        item.obj.lknown = wizard;
        say(events, Messages::box_lock_sound(locks, self.locale));
        true
    }
}
