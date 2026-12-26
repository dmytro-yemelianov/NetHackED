//! Throwing and firing (C `dothrow.c`): `t` and `f`, the volley, the
//! missile's flight and landing, hitting a monster, breaking.

mod boomerang;
mod breaks;
mod caught;
pub(crate) mod drawn;
pub(crate) mod flight;
mod gold;
mod hurtle;
mod kicked;
mod leader;
mod liquid;
mod range;
mod skip;
mod thit;
mod unicorn;
mod up;
mod volley;

pub(crate) use flight::{closed_door, isok, throwing_weapon, zap_pos};
pub(crate) use thit::msize;
pub(crate) use volley::multishot_class_bonus;

use nethacked_arena::ItemId;
use nethacked_core::energy::NORMAL_SPEED;
use nethacked_core::ActionAst;
use nethacked_data::mondata::{nohands, notake};
use nethacked_data::{ItemKindId as K, WornMask};
use nethacked_i18n::Messages;
use nethacked_types::{Buc, Coord, Direction, SlotId};

use crate::attributes::{Attr, STR19_25};
use crate::events::GameEvent;
use crate::weapon::{ammo_and_launcher, is_ammo, is_pole};
use crate::world::{say, SimulationWorld};

/// C's state of one throw: `gm.m_shot`, the direction `u.dx/dy/dz`,
/// `gb.bhitpos`, `gt.thrownobj` and `iflags.returning_missile`.
#[derive(Debug, Clone)]
pub(crate) struct Shot {
    /// C `m_shot.n`, `m_shot.i`: the volley's size and this missile.
    pub(crate) n: u32,
    pub(crate) i: u32,
    /// C `m_shot.o`: the volley's object type.
    pub(crate) o: Option<K>,
    /// C `m_shot.s`: shot from a launcher.
    pub(crate) s: bool,
    pub(crate) dx: isize,
    pub(crate) dy: isize,
    pub(crate) dz: i32,
    pub(crate) bhitpos: Coord,
    /// C `gt.thrownobj`.
    pub(crate) thrown: Option<ItemId>,
    /// C `HMON_KICKED`: kicked, not thrown.
    pub(crate) kicked: bool,
    /// C `iflags.returning_missile`.
    pub(crate) returning: bool,
    /// C `context.objsplit`: the last part split off and its stack.
    pub(crate) split: Option<(ItemId, ItemId)>,
}

impl Shot {
    pub(crate) fn new(dir: Direction, at: Coord) -> Self {
        let (dx, dy) = dir.delta();
        let dz = match dir {
            Direction::Up => -1,
            Direction::Down => 1,
            _ => 0,
        };
        Shot {
            n: 0,
            i: 0,
            o: None,
            s: false,
            dx,
            dy,
            dz,
            bhitpos: at,
            thrown: None,
            kicked: false,
            returning: false,
            split: None,
        }
    }

    /// C `throwit_return(clear_thrownobj)`: the missile no longer returns,
    /// and with `clear` no throw is in flight.
    // C: dothrow.c throwit_return
    pub(crate) fn throwit_return(&mut self, clear: bool) {
        self.returning = false;
        if clear {
            self.thrown = None;
        }
    }

    /// C `mshot_xname`'s ordinal: `Some(i)` within a volley of this type.
    pub(crate) fn ordinal(&self, otyp: Option<K>) -> Option<u32> {
        (self.n > 1 && self.o == otyp).then_some(self.i)
    }
}

impl SimulationWorld {
    /// `t`: throw the carried item at `item` toward `dir`, at most
    /// `shotlimit` of a volley (C's count prefix). `count` is the count
    /// typed at getobj's prompt: getobj splits that many off the stack and
    /// `throw_obj` throws the part; a cancelled or refused throw puts what
    /// is left of it back (`unsplit_stack`). A2 asks getobj's question and
    /// its one-at-a-time rule (invent.c:2028-2047).
    // C: dothrow.c dothrow
    pub(crate) fn throw(
        &mut self,
        item: usize,
        count: Option<u32>,
        shotlimit: Option<u32>,
        dir: Option<Direction>,
    ) -> Vec<GameEvent> {
        let mut events = Vec::new();
        if !self.ok_to_throw(&mut events) {
            return events;
        }
        let Some(obj) = self.carried_at(item) else {
            say(&mut events, Messages::no_such_object(self.locale));
            return events;
        };
        let Some((obj, split)) = self.getobj_split(obj, count) else {
            return events;
        };
        if self.throw_obj(obj, shotlimit.unwrap_or(0), dir, split, &mut events) {
            self.scheduler.hero_act(NORMAL_SPEED);
        }
        events
    }

    /// getobj's split of a counted pick (invent.c:2075-2084): the object
    /// handed on and the split (the part, its stack). `None`: a count of 0,
    /// getobj's cancel. A count of the whole stack splits nothing, nor
    /// does an unsplittable stack. The count of a cursed loadstone (C's
    /// `corpsenm` kludge for `canletgo`) is that of a throw alone, which
    /// the line reads from its verb.
    // not modelled here: getobj's prompt, which the interface asks: its
    // lists (`sortloot`) and its refusal of an object the command would not
    // take (`silly_thing`, which the command says, as `drink` does) (M8)
    // C: invent.c getobj (split_otmp)
    pub(crate) fn getobj_split(
        &mut self,
        obj: ItemId,
        count: Option<u32>,
    ) -> Option<(ItemId, Option<(ItemId, ItemId)>)> {
        let quan = self.arena.items.get(obj).map_or(0, |i| i.quantity);
        match count {
            Some(0) => None,
            Some(cnt) if cnt < quan && self.splittable(obj) => {
                let part = self.splitobj(obj, cnt);
                Some((part, Some((part, obj))))
            }
            _ => Some((obj, None)),
        }
    }

    /// C `splittable`: not a cursed loadstone, nor the welded weapon, whose
    /// curse the hero learns of by this.
    // C: invent.c splittable
    pub fn splittable(&mut self, obj: ItemId) -> bool {
        let cursed = self
            .arena
            .items
            .get(obj)
            .is_some_and(|i| i.buc == Buc::Cursed);
        let loadstone = self.weapon_obj(obj).and_then(|o| o.otyp) == Some(K::LOADSTONE);
        let welded = Some(obj) == self.uwep() && self.welded_learn(self.uwep());
        !((loadstone && cursed) || welded)
    }

    /// `f`: fire the quivered item toward `dir`, or the wielded aklys. C's
    /// fire-assist (on by default) queues commands; see [`Self::fireassist`]:
    /// when it has a plan, `f` takes no time and does nothing else.
    /// Not modelled: `flags.autoquiver` (off by default). C's
    /// `doquiver_core("fire")` when the quiver is empty is
    /// [`Self::fire_refill`] (A2 asks its question).
    // not modelled: the option `autoquiver` (off by default), with
    // `autoquiver` and its `prinv` line (M8)
    // C: dothrow.c dofire
    pub(crate) fn fire(&mut self, dir: Direction) -> Vec<GameEvent> {
        let mut events = Vec::new();
        if !self.ok_to_throw(&mut events) {
            return events;
        }
        if let Some(uwep) = self.fire_applies() {
            let took = match self.otyp(uwep) {
                Some(K::BULLWHIP) => self.use_whip(uwep, &mut events),
                _ => self.use_pole(uwep, true, &mut events),
            };
            if took {
                self.scheduler.hero_act(NORMAL_SPEED);
            }
            return events;
        }
        let uwep_throw_and_return = self.uwep().is_some_and(|w| self.throw_and_return(w));
        let mut obj = self.uquiver();
        let mut skip_fireassist = false;
        let quiver_ammo = obj
            .and_then(|o| self.weapon_obj(o))
            .is_some_and(|o| is_ammo(o.class, o.skill));
        if uwep_throw_and_return && (obj.is_none() || quiver_ammo) {
            obj = self.uwep();
            skip_fireassist = true;
        } else if obj.is_none() {
            if self.fireassist(dir).is_none() {
                say(&mut events, Messages::have_no_ammunition(self.locale));
            }
            return events;
        }
        if !skip_fireassist && self.fireassist(dir).is_some() {
            // C queues the swap or wield, then `dofire` (CQ_CANNED);
            // ECMD_OK here.
            return events;
        }
        let Some(obj) = obj else {
            return events;
        };
        if self.throw_obj(obj, 0, Some(dir), None, &mut events) {
            self.scheduler.hero_act(NORMAL_SPEED);
        }
        events
    }

    /// `f` with nothing quivered, from C `dofire`'s refill on:
    /// `doquiver_core("fire")` readies `count` of the carried `item` (0:
    /// the whole stack) with C's "You ready:" line; then fire-assist, when
    /// it has a plan, ends this `f` (A2 sends its steps), else `throw_obj`
    /// throws the quiver toward `dir` (`None`: the direction was
    /// cancelled). One command, so it takes one move when either part
    /// takes time (dothrow.c:582-585). A2 sends it only when `dofire`
    /// reaches the refill: no wielded aklys, polearm or bullwhip, and no
    /// polearm to swap to.
    // C: dothrow.c dofire
    pub(crate) fn fire_refill(
        &mut self,
        item: SlotId,
        count: u32,
        shotlimit: Option<u32>,
        dir: Option<Direction>,
    ) -> Vec<GameEvent> {
        let mut events = Vec::new();
        if !self.ok_to_throw(&mut events) {
            return events;
        }
        let pick = self.fire_pick(item, count);
        let res = self.doquiver_core("fire", pick, &mut events);
        // C obj = uquiver: nothing readied ends `f`, and so does a plan of
        // fire-assist's (it queues its steps and returns res)
        let altres = match self.uquiver() {
            Some(obj) if self.fireassist(Direction::None).is_none() => {
                self.throw_obj(obj, shotlimit.unwrap_or(0), dir, None, &mut events)
            }
            _ => false,
        };
        if res || altres {
            self.scheduler.hero_act(NORMAL_SPEED);
        }
        events
    }

    /// The wielded polearm or bullwhip that `f` applies: with nothing
    /// quivered, or a polearm which reaches a monster while ammunition is.
    // C: dothrow.c dofire
    pub fn fire_applies(&self) -> Option<ItemId> {
        let id = self.uwep().filter(|&w| !self.throw_and_return(w))?;
        let uwep = self.weapon_obj(id)?;
        let quiver = self.uquiver().and_then(|q| self.weapon_obj(q));
        let applied = match quiver {
            None => is_pole(&uwep) || uwep.otyp == Some(K::BULLWHIP),
            Some(q) => is_ammo(q.class, q.skill) && is_pole(&uwep) && self.could_pole_mon(),
        };
        applied.then_some(id)
    }

    /// C `dofire`'s fire-assist (`iflags.fireassist`, on by default): the
    /// commands C queues for `f` when the quivered ammunition's launcher is
    /// not wielded: `x` to the alternate weapon when it is the launcher,
    /// else `x` (when something is wielded) and `w` of a carried
    /// launcher, then `f` again. `None`: `f` fires now. The engine has no
    /// command queue; A2 sends these in turn.
    // not modelled here: the queue's `cmdq_add_ec` of `doswapweapon`,
    // `dowield` and `dofire`: the client sends the plan (M8)
    // C: dothrow.c dofire
    pub fn fireassist(&self, dir: Direction) -> Option<Vec<ActionAst>> {
        let uwep = self.uwep().and_then(|w| self.weapon_obj(w));
        let swap = self.uswapwep().and_then(|w| self.weapon_obj(w));
        let Some(quiver) = self.uquiver().and_then(|q| self.weapon_obj(q)) else {
            // C: the empty quiver's swap to a polearm not known to be cursed
            let applies = uwep
                .as_ref()
                .is_some_and(|u| is_pole(u) || u.otyp == Some(K::BULLWHIP));
            let known_cursed = |w| self.is_cursed(w) && self.bknown(w);
            let pole =
                swap.as_ref().is_some_and(is_pole) && !self.uswapwep().is_some_and(known_cursed);
            return (!applies && pole).then(|| vec![ActionAst::Swap, ActionAst::Fire(dir)]);
        };
        if !is_ammo(quiver.class, quiver.skill) {
            return None;
        }
        if ammo_and_launcher(&quiver, uwep.as_ref()) {
            return None;
        }
        if ammo_and_launcher(&quiver, swap.as_ref()) {
            return Some(vec![ActionAst::Swap, ActionAst::Fire(dir)]);
        }
        let launcher = self.find_launcher(&quiver)?;
        let carried = self.invent();
        let idx = carried.iter().position(|c| *c == launcher)?;
        let mut queue = Vec::new();
        // not modelled: flags.pushweapon (off by default)
        if uwep.is_some() {
            queue.push(ActionAst::Swap);
        }
        queue.extend([ActionAst::Wield(idx), ActionAst::Fire(dir)]);
        Some(queue)
    }

    /// A carried launcher for `ammo`, never one known to be cursed; one
    /// known not to be goes before one of unknown state.
    // C: dothrow.c find_launcher
    fn find_launcher(&self, ammo: &crate::weapon::WeaponObj) -> Option<ItemId> {
        let carried = self.invent();
        let mut unknown = None; // C's oX
        for c in carried {
            let bknown = self.bknown(c);
            if self.is_cursed(c) && bknown {
                continue;
            }
            if ammo_and_launcher(ammo, self.weapon_obj(c).as_ref()) {
                if bknown {
                    return Some(c);
                }
                unknown = unknown.or(Some(c));
            }
        }
        unknown
    }

    /// C `uwep_Throw_and_Return` of `dofire`: the wielded `id` returns when
    /// thrown, and she is strong enough to throw it.
    // C: dothrow.c dofire
    pub fn throw_and_return(&self, id: ItemId) -> bool {
        self.auto_return(id, WornMask::W_WEP)
            && (!self.is_art(Some(id), "ART_MJOLLNIR") || self.acurr(Attr::Str) >= STR19_25)
    }

    /// Whether her form and her load let her throw or shoot at all; the
    /// count prefix's `multi` is the agent's.
    // C: dothrow.c ok_to_throw
    fn ok_to_throw(&mut self, events: &mut Vec<GameEvent>) -> bool {
        let form = self.youmonst_data();
        if let Some(form) = form.filter(|d| notake(d) || nohands(d)) {
            let line = Messages::cannot_throw_form(!notake(form), self.locale);
            say(events, line);
            return false;
        }
        !self.check_capacity(events)
    }

    /// C `obj->otyp == LEASH && obj->leashmon`: a leash tied to a pet.
    pub fn leash_in_use(&self, obj: ItemId) -> bool {
        self.otyp(obj) == Some(K::LEASH) && self.arena.items[obj].obj.leashmon != 0
    }

    /// Whether `obj` may leave the hero's hands to `verb` it. The saddle she
    /// sits on, which C refuses too, is never in her pack. Not modelled: the
    /// count of a dropped cursed loadstone (`corpsenm`) (M8).
    // C: do.c canletgo
    pub(crate) fn canletgo(
        &mut self,
        obj: ItemId,
        verb: &str,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let worn = WornMask(WornMask::W_ARMOR.0 | WornMask::W_ACCESSORY.0);
        if self.owornmask(obj).intersects(worn) {
            if !verb.is_empty() {
                say(events, &Messages::canletgo(verb, None, self.locale));
            }
            return false;
        }
        if Some(obj) == self.uwep() && self.welded_learn(self.uwep()) {
            if !verb.is_empty() {
                let hands = self.bimanual(self.uwep());
                say(events, &Messages::canletgo(verb, Some(hands), self.locale));
            }
            return false;
        }
        if self.otyp(obj) == Some(K::LOADSTONE) && self.arena.items[obj].buc == Buc::Cursed {
            if !verb.is_empty() {
                let many = self.arena.items[obj].quantity > 1;
                let line = Messages::cannot_leave_stone(verb, many, self.locale);
                say(events, &line);
            }
            self.set_bknown(obj, true);
            return false;
        }
        if self.leash_in_use(obj) {
            if !verb.is_empty() {
                let hand = self.body_part(self.player_id, crate::trap::parts::Part::Hand);
                say(events, &Messages::leash_tied(hand, self.locale));
            }
            return false;
        }
        true
    }
}
