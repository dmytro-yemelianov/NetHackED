//! C `gx.xlock`: which lock the hero works on, and with what.

use nethacked_arena::{ItemId, ItemLocation};
use nethacked_data::{ItemKindId as K, RoleId};
use nethacked_i18n::LockAct;
use nethacked_types::{Coord, DoorState, Tile};

use crate::carry_over::Xlock;
use crate::occupation::Occupation;
use crate::question::PendingQuestion;
use crate::world::SimulationWorld;

/// C's `picktyp` of a tool.
pub(super) fn picktyp(otyp: Option<K>) -> i32 {
    otyp.map_or(0, |k| i32::from(k.0))
}

impl SimulationWorld {
    /// C `picking_lock(&x, &y)`: the square whose lock the hero picks, if she
    /// does.
    // C: lock.c picking_lock
    pub(crate) fn picking_lock(&self) -> Option<Coord> {
        matches!(self.moveloop.occupation, Some(Occupation::PickingLock(_)))
            .then(|| self.carry.xlock.door.unwrap_or(self.hero_coord()))
    }

    /// C `picking_at(x, y)`: she picks the lock of the door at `at`.
    // C: lock.c picking_at
    pub(crate) fn picking_at(&self, at: Coord) -> bool {
        self.picking_lock().is_some() && self.carry.xlock.door == Some(at)
    }

    /// C `lock_action()`: what she does to the lock.
    // C: lock.c lock_action
    pub(super) fn lock_action(&self) -> LockAct {
        let x = &self.carry.xlock;
        let locked = |at: Coord| {
            let tile = self.level.get_tile(at);
            matches!(tile, Tile::Door { state, .. } if *state == DoorState::Locked)
        };
        let chest = self.otyp(x.container) == Some(K::CHEST);
        let shut = x.container.is_some_and(|b| self.arena.items[b].locked);
        let by_pick = [K::LOCK_PICK, K::CREDIT_CARD].map(|k| picktyp(Some(k)));
        match (x.door, x.container) {
            // if the target is currently unlocked, we're trying to lock it now
            (Some(at), _) if !locked(at) => LockAct::LockDoor,
            (_, Some(_)) if !shut && chest => LockAct::LockChest,
            (_, Some(_)) if !shut => LockAct::LockBox,
            // otherwise we're trying to unlock it
            _ if by_pick.contains(&x.picktyp) => LockAct::PickLock,
            (Some(_), _) => LockAct::UnlockDoor,
            (None, Some(_)) if chest => LockAct::UnlockChest,
            (None, Some(_)) => LockAct::UnlockBox,
            (None, None) => LockAct::PickLock,
        }
    }

    /// C `reset_pick()`: no lock is worked on.
    // C: lock.c reset_pick
    pub(crate) fn reset_pick(&mut self) {
        self.carry.xlock = Xlock::default();
    }

    /// C `reset_occupations()`: she has moved, or dropped something, and what
    /// she had begun cannot go on: the `A` command's list, a lock.
    // not modelled: reset_trapset, with apply.c's set_trap (M7)
    // C: cmd.c reset_occupations
    pub(crate) fn reset_occupations(&mut self) {
        self.worn.reset_remarm();
        self.reset_pick();
    }

    /// C `maybe_reset_pick(container)`: the context goes with a container that
    /// is deleted; with `None`, a change of level, unless she carries the box.
    // C: lock.c maybe_reset_pick
    pub(crate) fn maybe_reset_pick(&mut self, container: Option<ItemId>) {
        let worked_on = self.carry.xlock.container;
        let carried = |b: ItemId| {
            let item = self.arena.items.get(b);
            item.is_some_and(|i| i.location == ItemLocation::CarriedBy(self.player_id))
        };
        let stale = match container {
            Some(_) => container == worked_on,
            None => !worked_on.is_some_and(carried),
        };
        if stale {
            self.reset_pick();
        }
    }

    /// The lock of a saved world: C saves no `gx.xlock`, so an attempt that was
    /// interrupted starts afresh. The engine also saves a question and an
    /// occupation, in which C cannot save; those keep their lock.
    // C: lock.c, `gx.xlock`; save.c has nothing of it
    pub(crate) fn forget_lock_in_save(&mut self) {
        let asks = matches!(self.pending, Some(PendingQuestion::Lock(_)));
        let works = matches!(
            self.moveloop.occupation,
            Some(Occupation::PickingLock(_) | Occupation::ForcingLock)
        );
        if !asks && !works {
            self.reset_pick();
        }
    }

    /// C `is_magic_key(&gy.youmonst, obj)`.
    // C: artifact.c is_magic_key
    pub(super) fn is_magic_key(&self, obj: ItemId) -> bool {
        self.magic_key_for(self.role_is(RoleId::Rogue), obj)
    }

    /// C `autokey(opening)`: the tool of autounlock, a key before a lock pick
    /// before a credit card (which only opens); another role's quest artifact
    /// is the last choice.
    // C: lock.c autokey
    pub(crate) fn autokey(&mut self, opening: bool) -> Option<ItemId> {
        // mundane item or regular artifact or own role's quest artifact, then
        // the other roles' (Rogue's Key or Tourist's Credit Card)
        let (mut own, mut other) = ([None; 3], [None; 3]);
        for o in self.invent() {
            let kind = match self.otyp(o) {
                Some(K::SKELETON_KEY) => 0,
                Some(K::LOCK_PICK) => 1,
                Some(K::CREDIT_CARD) => 2,
                _ => continue,
            };
            if self.any_quest_artifact(o) && !self.is_quest_artifact(o) {
                other[kind] = other[kind].or(Some(o));
            } else if own[kind].is_none() || (kind == 0 && self.is_magic_key(o)) {
                own[kind] = Some(o);
            }
        }
        let ([mut key, mut pick, mut card], [akey, apick, mut acard]) = (own, other);
        if !opening {
            (card, acard) = (None, None);
        }
        // only resort to other role's quest artifact if no other choice
        if key.is_none() && pick.is_none() && card.is_none() {
            key = akey;
        }
        if pick.is_none() && card.is_none() {
            pick = apick;
        }
        card = card.or(acard);
        key.or(pick).or(card)
    }
}
