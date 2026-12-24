//! The occupations of locks: C `picklock` and `forcelock`, and what becomes of
//! a box whose lock is forced.

use nethacked_arena::{ItemId, ItemLocation};
use nethacked_data::ItemKindId as K;
use nethacked_dungeon::room::rtype::SHOPBASE;
use nethacked_i18n::{objnam, Forcing, LockWork, Messages, NoLock};
use nethacked_types::{Coord, DoorState, ItemClass, Tile};

use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::question::LockStage;
use crate::shk::COST_BRKLCK;
use crate::trap::parts::Part;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `nohands(gy.youmonst.data)`.
    pub(crate) fn hero_nohands(&self) -> bool {
        (self.youmonst_data()).is_some_and(nethacked_data::mondata::nohands)
    }

    /// The work is over (C `return ((gx.xlock.usedtime = 0))`).
    fn lock_work_ends(&mut self) -> bool {
        self.carry.xlock.usedtime = 0;
        false
    }

    /// C `picklock()`: one move at the lock; whether she is still busy.
    // C: lock.c picklock
    pub(crate) fn picklock(&mut self, events: &mut Vec<GameEvent>) -> bool {
        if !self.lock_still_there(events) {
            return self.lock_work_ends();
        }
        let (loc, act) = (self.locale, self.lock_action());
        let used = self.carry.xlock.usedtime;
        self.carry.xlock.usedtime += 1;
        if used >= 50 || self.hero_nohands() {
            say(events, &Messages::lock_work(LockWork::GiveUp, act, loc));
            self.exercise(Attr::Dex, true, events); // even if you don't succeed
            return self.lock_work_ends();
        }
        if self.rn2(100) as i32 >= self.carry.xlock.chance {
            return true; // still busy
        }
        // using the Master Key of Thievery finds traps if its bless/curse state is adequate
        if self.worked_lock_trapped() && self.carry.xlock.magic_key {
            self.magic_key_finds_trap(events);
            return self.lock_work_ends();
        }
        say(events, &Messages::lock_work(LockWork::Succeed, act, loc));
        if let Some(at) = self.carry.xlock.door {
            self.turn_door_lock(at, events);
        } else if let Some(b) = self.carry.xlock.container {
            let item = &mut self.arena.items[b];
            item.locked = !item.locked;
            item.obj.lknown = true;
            if item.trapped {
                self.chest_trap(b, Part::Finger, false, events);
            }
        }
        self.exercise(Attr::Dex, true, events);
        self.lock_work_ends()
    }

    /// The start of `picklock`: the box is under her, or the door before her
    /// has a lock to turn.
    // not modelled: a hero who came back to the door from another side, whose
    // last direction (`u.dx`, `u.dy`) C reads and the engine does not keep (M7)
    // C: lock.c picklock
    fn lock_still_there(&mut self, events: &mut Vec<GameEvent>) -> bool {
        let here = self.hero_coord();
        if let Some(b) = self.carry.xlock.container {
            let item = self.arena.items.get(b);
            return item.is_some_and(|i| i.location == ItemLocation::Floor(here));
        }
        let Some(at) = self.carry.xlock.door.filter(|d| here.is_adjacent(*d)) else {
            return false; // you moved
        };
        let Tile::Door { state, trapped } = *self.level.get_tile(at) else {
            return false;
        };
        let line = match state {
            _ if trapped => return true, // C compares the whole doormask
            DoorState::NoDoor | DoorState::Broken => Messages::this_door(state, self.locale),
            DoorState::Open => Messages::no_lock(NoLock::OpenDoor, self.locale),
            DoorState::Closed | DoorState::Locked => return true,
        };
        say(events, line);
        false
    }

    /// The trap of the box or the door in `xlock`.
    fn worked_lock_trapped(&self) -> bool {
        let x = &self.carry.xlock;
        match (x.door, x.container) {
            (Some(at), _) => {
                matches!(self.level.get_tile(at), Tile::Door { trapped: true, .. })
            }
            (None, Some(b)) => self.arena.items[b].trapped,
            (None, None) => false,
        }
    }

    /// `picklock`'s trap found by the Master Key: does she disarm it?
    // C: lock.c picklock
    fn magic_key_finds_trap(&mut self, events: &mut Vec<GameEvent>) {
        self.carry.xlock.chance += 20; // less effort needed next time
        if self.carry.xlock.door.is_none() {
            if let Some(b) = self.carry.xlock.container {
                if !self.arena.items[b].trap_known {
                    say(events, Messages::find_a_trap(self.locale));
                }
                self.arena.items[b].trap_known = true;
            }
        }
        let prompt = Messages::try_to_disarm_it(self.locale).into();
        self.ask_lock(prompt, LockStage::Disarm);
    }

    /// `picklock` after the answer: disarming while using the magic key
    /// always succeeds.
    // C: lock.c picklock
    pub(crate) fn disarm_by_magic_key(&mut self, yes: bool, events: &mut Vec<GameEvent>) {
        let loc = self.locale;
        if !yes {
            let act = self.lock_action();
            say(events, &Messages::lock_work(LockWork::Stop, act, loc));
            self.exercise(Attr::Wis, false, events);
            return;
        }
        let (what, locked) = if let Some(at) = self.carry.xlock.door {
            let Tile::Door { state, trapped } = self.level.get_tile_mut(at) else {
                return;
            };
            *trapped = false;
            ("door", *state == DoorState::Locked)
        } else if let Some(b) = self.carry.xlock.container {
            let chest = self.otyp(b) == Some(K::CHEST);
            let item = &mut self.arena.items[b];
            (item.trapped, item.trap_known) = (false, true); // known not trapped
            (if chest { "chest" } else { "box" }, item.locked)
        } else {
            return;
        };
        say(events, &Messages::disarmed_by_key(what, locked, loc));
        self.exercise(Attr::Wis, true, events);
    }

    /// `picklock`'s door: its trap goes off, or its lock turns.
    // C: lock.c picklock
    fn turn_door_lock(&mut self, at: Coord, events: &mut Vec<GameEvent>) {
        let Tile::Door { state, trapped } = *self.level.get_tile(at) else {
            return;
        };
        if trapped {
            self.b_trapped("door", true, events);
        }
        let state = match state {
            _ if trapped => DoorState::NoDoor,
            DoorState::Locked => DoorState::Closed,
            _ => DoorState::Locked,
        };
        let trapped_door = std::mem::replace(
            self.level.get_tile_mut(at),
            Tile::Door {
                state,
                trapped: false,
            },
        );
        if matches!(trapped_door, Tile::Door { trapped: true, .. }) {
            self.unblock_point(at);
            if !self.in_rooms(at, SHOPBASE).is_empty() {
                self.add_damage(at, crate::shk::SHOP_DOOR_COST);
            }
        }
    }

    /// C `breakchestlock(box, destroyit)`.
    // C: lock.c breakchestlock
    pub(crate) fn breakchestlock(
        &mut self,
        b: ItemId,
        destroyit: bool,
        events: &mut Vec<GameEvent>,
    ) {
        if destroyit {
            self.destroy_forced_box(b, events);
            return;
        }
        // bill for the box but not for its contents
        let hidden = self.arena.items_in_container(b);
        for &c in &hidden {
            self.arena.items[c].location = ItemLocation::Limbo;
        }
        self.costly_alteration(b, COST_BRKLCK, events);
        for &c in &hidden {
            self.arena.items[c].location = ItemLocation::InContainer(b);
        }
        let item = &mut self.arena.items[b];
        item.locked = false;
        (item.obj.obroken, item.obj.lknown) = (true, true);
    }

    /// `breakchestlock` of a box that `#force` has destroyed: its contents
    /// fall at the hero's feet, or break.
    // C: lock.c breakchestlock
    fn destroy_forced_box(&mut self, b: ItemId, events: &mut Vec<GameEvent>) {
        let (loc, here) = (self.locale, self.hero_coord());
        let shop = self.hero_rooms.ushops[0];
        let shkp = (shop != 0 && self.costly_spot(here))
            .then(|| self.shop_keeper(shop))
            .flatten();
        // C's `costly` and `peaceful_shk`
        let bill = shkp.map(|s| self.arena.actors[s].is_peaceful);
        let mut loss = 0;
        let name = self.the_xname_observe(b);
        say(events, &Messages::box_destroyed(&name, loc));
        for otmp in self.arena.items_in_container(b) {
            let frozen = self.corpse_freeze_snapshot(otmp);
            self.obj_extract_self(otmp);
            if self.rn2(3) == 0 || self.arena.items[otmp].class == ItemClass::Potion {
                self.chest_shatter_msg(otmp, events);
                if let Some(peaceful) = bill {
                    loss += self.stolen_value(otmp, here, peaceful, true, events);
                }
                if self.arena.items[otmp].quantity == 1 {
                    self.obfree(otmp);
                    continue;
                }
                self.useup(otmp); // of a stack that is not in the pack: one less
            }
            self.apply_corpse_freeze_transitions(frozen);
            self.place_object_with(otmp, here, events);
            self.stackobj(otmp, events);
        }
        if let Some(peaceful) = bill {
            loss += self.stolen_value(b, here, peaceful, true, events);
        }
        if loss != 0 {
            let unit = self.currency(loss);
            say(events, &Messages::owe_for_destroyed(loss, &unit, loc));
        }
        self.delobj(b, events);
    }

    /// C `chest_shatter_msg(otmp)`: an object of the box breaks.
    // C: lock.c chest_shatter_msg
    fn chest_shatter_msg(&mut self, otmp: ItemId, events: &mut Vec<GameEvent>) {
        if self.arena.items[otmp].class == ItemClass::Potion {
            let bottle = self.bottlename();
            let line = Messages::box_bottle_shatters(bottle, self.blind(), self.locale);
            say(events, &line);
            if self.takes_vapors() {
                self.potionbreathe(otmp, events);
            }
            return;
        }
        // C names it as the hero would without a look: HBlinded for a moment
        let view = self.obj_view_unobserved(otmp);
        let thing = objnam::singular(&view, &objnam::xname, self.locale);
        say(
            events,
            &Messages::box_content_breaks(&thing, self.material(otmp), self.locale),
        );
    }

    /// C `forcelock()`: one move at forcing the box's lock; whether she is
    /// still busy.
    // C: lock.c forcelock
    pub(crate) fn forcelock(&mut self, events: &mut Vec<GameEvent>) -> bool {
        let (loc, here) = (self.locale, self.hero_coord());
        let at = |b: ItemId| self.arena.items.get(b).map(|i| &i.location);
        let b = self.carry.xlock.container;
        let Some(b) = b.filter(|b| at(*b) == Some(&ItemLocation::Floor(here))) else {
            return self.lock_work_ends(); // you or it moved
        };
        let blade = self.carry.xlock.picktyp != 0;
        let effort = if blade { Attr::Dex } else { Attr::Str };
        let used = self.carry.xlock.usedtime;
        self.carry.xlock.usedtime += 1;
        let uwep = self.uwep().filter(|_| used < 50 && !self.hero_nohands());
        let Some(uwep) = uwep else {
            say(events, Messages::forcing_lock(Forcing::GiveUp, loc));
            if self.carry.xlock.usedtime >= 50 {
                self.exercise(effort, true, events); // you made the effort
            }
            return self.lock_work_ends();
        };
        if !blade {
            self.wake_nearby(false, events); // due to hammering on the container
        } else if self.forcing_breaks_blade(uwep) {
            let one_of = self.arena.items[uwep].quantity > 1;
            let name = self.xname_observe(uwep);
            say(events, &Messages::force_weapon_broke(&name, one_of, loc));
            self.useup(uwep);
            say(events, Messages::forcing_lock(Forcing::GiveUp, loc));
            self.exercise(Attr::Dex, true, events);
            return self.lock_work_ends();
        }
        if self.rn2(100) as i32 >= self.carry.xlock.chance {
            return true; // still busy
        }
        say(events, Messages::forcing_lock(Forcing::Succeed, loc));
        self.exercise(effort, true, events);
        let destroyit = !blade && self.rn2(3) == 0;
        self.breakchestlock(b, destroyit, events);
        self.reset_pick(); // lock-picking context is no longer valid
        false
    }

    /// `forcelock`'s blade: for a +0 weapon, probability that it survives an
    /// unsuccessful attempt to force the lock is (.992)^50 = .67.
    // C: lock.c forcelock
    fn forcing_breaks_blade(&mut self, uwep: ItemId) -> bool {
        let spe = i32::from(self.arena.items[uwep].enchantment);
        let worn = 992 - i32::from(self.greatest_erosion(uwep)) * 10;
        self.rn2((1000 - spe) as u32) as i32 > worn
            && !self.is_cursed(uwep)
            && !self.obj_resists(uwep, 0, 99)
    }
}
