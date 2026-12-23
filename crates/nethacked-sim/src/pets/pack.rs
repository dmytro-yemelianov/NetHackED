//! What a pet carries and fetches (P2; C dogmove.c `droppables`,
//! `dog_invent`).

use nethacked_arena::{ActorId, ItemId, ItemLocation};
use nethacked_data::mondata::{is_animal, mindless, needspick, nohands, tunnels, verysmall};
use nethacked_data::{ItemKindId as K, WornMask};
use nethacked_i18n::{objnam, Messages};
use nethacked_types::{AttackType, Buc, ItemClass};

use crate::events::GameEvent;
use crate::mgear::species::attacktype;
use crate::mgear::{NEED_HTH_WEAPON, NEED_WEAPON};
use crate::mon_types::DogFood;
use crate::world::{say, SimulationWorld};

/// A tool of a kind the pet keeps: none yet, C's `&dummy` (one it cannot use,
/// so that any of the kind is a duplicate), or one of its pack.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kept {
    None,
    /// C's `dummy`: a gold piece that counts as an artifact.
    Dummy,
    Obj(ItemId),
}

impl SimulationWorld {
    /// `kept` is of the type `otyp`; the dummy is a gold piece.
    fn kept_is(&self, kept: Kept, otyp: K) -> bool {
        match kept {
            Kept::Obj(o) => self.otyp(o) == Some(otyp),
            Kept::Dummy => otyp == K::GOLD_PIECE,
            Kept::None => false,
        }
    }

    /// `kept->oartifact`; the dummy is one, so a real artifact does not
    /// override "don't keep it".
    fn kept_artifact(&self, kept: Kept) -> bool {
        match kept {
            Kept::Obj(o) => self.arena.items[o].artifact_id.is_some(),
            Kept::Dummy => true,
            Kept::None => false,
        }
    }

    /// `obj` replaces `kept` as the one to keep (C's `!kept || (obj->oartifact
    /// && !kept->oartifact)`).
    fn better_kept(&self, kept: Kept, obj: ItemId) -> bool {
        kept == Kept::None
            || (self.arena.items[obj].artifact_id.is_some() && !self.kept_artifact(kept))
    }

    /// The tools `mon` keeps before it looks at its pack: none, the dummy for
    /// those it cannot use, or the pick or the horn it wields.
    // C: dogmove.c droppables
    fn kept_at_start(&self, mon: ActorId) -> Option<(Kept, Kept, Kept)> {
        let ptr = self.mdat(mon)?;
        let (mut pickaxe, mut unihorn, mut key) = (Kept::None, Kept::None, Kept::None);
        if is_animal(ptr) || mindless(ptr) {
            // won't hang on to any objects of these types
            (pickaxe, unihorn, key) = (Kept::Dummy, Kept::Dummy, Kept::Dummy);
        } else {
            if !tunnels(ptr) || !needspick(ptr) {
                pickaxe = Kept::Dummy;
            }
            if nohands(ptr) || verysmall(ptr) {
                key = Kept::Dummy; // it can't open doors
            }
        }
        if let Some(w) = self.arena.actors[mon].mon.mw {
            if matches!(self.otyp(w), Some(K::PICK_AXE | K::DWARVISH_MATTOCK)) {
                pickaxe = Kept::Obj(w);
            }
            if self.otyp(w) == Some(K::UNICORN_HORN) {
                unihorn = Kept::Obj(w);
            }
        }
        Some((pickaxe, unihorn, key))
    }

    /// C `droppables(mon)`: the object a pet would drop, if any: not what it
    /// wears or wields, nor the one digging tool, unicorn horn and unlocking
    /// tool it can use.
    // C: dogmove.c droppables
    pub fn droppables(&self, mon: ActorId) -> Option<ItemId> {
        let wep = self.arena.actors[mon].mon.mw;
        let (mut pickaxe, mut unihorn, mut key) = self.kept_at_start(mon)?;
        for obj in self.minvent(mon) {
            let art = self.arena.items[obj].artifact_id.is_some();
            let worse = |k: Kept, t: K| self.kept_is(k, t) && (!self.kept_artifact(k) || art);
            let unwielded = |k: Kept| k != wep.map_or(Kept::None, Kept::Obj);
            let slot = match self.otyp(obj) {
                Some(K::DWARVISH_MATTOCK) if self.which_armor(mon, WornMask::W_ARMS).is_some() => {
                    None
                }
                // keep a mattock rather than a pick, unless the pick is
                // wielded or an artifact and the mattock isn't
                Some(K::DWARVISH_MATTOCK) if worse(pickaxe, K::PICK_AXE) && unwielded(pickaxe) => {
                    return kept(pickaxe)
                }
                Some(K::DWARVISH_MATTOCK | K::PICK_AXE) => Some(&mut pickaxe),
                Some(K::UNICORN_HORN) if self.arena.items[obj].buc == Buc::Cursed => None,
                Some(K::UNICORN_HORN) => Some(&mut unihorn),
                // a key rather than a lock pick, a lock pick rather than a card
                Some(K::SKELETON_KEY) if worse(key, K::LOCK_PICK) => return kept(key),
                Some(K::SKELETON_KEY | K::LOCK_PICK) if worse(key, K::CREDIT_CARD) => {
                    return kept(key)
                }
                Some(K::SKELETON_KEY | K::LOCK_PICK | K::CREDIT_CARD) => Some(&mut key),
                _ => None,
            };
            if let Some(slot) = slot {
                if self.better_kept(*slot, obj) {
                    if *slot != Kept::None {
                        return kept(*slot);
                    }
                    *slot = Kept::Obj(obj); // keep this one
                    continue;
                }
            }
            if self.arena.items[obj].obj.owornmask == 0 && Some(obj) != wep {
                return Some(obj);
            }
        }
        None // don't drop anything
    }

    /// C `dog_invent(mtmp, edog, udist)`: a pet that carries something may
    /// drop it near the hero; one that carries nothing eats or picks up what
    /// lies where it stands. 1 when it ate, 2 when it died of it.
    // C: dogmove.c dog_invent
    pub fn dog_invent(&mut self, mon: ActorId, udist: i64, events: &mut Vec<GameEvent>) -> i32 {
        if self.mon_helpless(mon) || self.arena.actors[mon].mon.meating != 0 {
            return 0;
        }
        let apport = self.arena.actors[mon]
            .mon
            .edog
            .as_ref()
            .map_or(1, |e| e.apport);
        if self.droppables(mon).is_some() {
            self.drops(mon, udist, apport, events);
            return 0;
        }
        let here = self.arena.actors[mon].coord;
        let Some(obj) = self.arena.items_at_floor(here).first().copied() else {
            return 0;
        };
        let item = &self.arena.items[obj];
        let nofetch = matches!(
            item.class,
            ItemClass::Ball | ItemClass::Chain | ItemClass::Rock
        );
        // avoid special items; once hero picks them up, they'll cease being special
        if nofetch || self.otyp(obj) == Some(K::SCR_MAIL) || self.is_achievement_prize(obj) {
            return 0;
        }
        let edible = self.dogfood(mon, obj);
        let starving = self.arena.actors[mon]
            .mon
            .edog
            .as_ref()
            .is_some_and(|e| e.mhpmax_penalty != 0);
        // a starving pet is more aggressive about eating
        if (edible <= DogFood::Cadaver || (starving && edible == DogFood::Accfood))
            && self.could_reach_item(mon, here)
        {
            return self.dog_eat(mon, obj, here, false, true, events);
        }
        let carryamt = self.can_carry(mon, obj);
        let cursed = self.arena.items[obj].buc == Buc::Cursed;
        if carryamt > 0 && !cursed && self.could_reach_item(mon, here) {
            let apport = apport.max(1);
            if (self.rn2(20) as i32) < apport + 3
                && (self.rn2(udist as u32) != 0 || self.rn2(apport as u32) == 0)
            {
                self.fetches(mon, obj, carryamt as u32, events);
            }
        }
        0
    }

    /// A pet that carries something drops it, perhaps near the hero; with
    /// apport 1 it does not matter where. Each drop makes it less eager.
    // C: dogmove.c dog_invent
    fn drops(&mut self, mon: ActorId, udist: i64, apport: i32, events: &mut Vec<GameEvent>) {
        if (self.rn2(udist as u32 + 1) == 0 || self.rn2(apport.max(1) as u32) == 0)
            && (self.rn2(10) as i32) < apport
        {
            let minvis = i32::from(self.arena.actors[mon].mon.minvis);
            self.relobj(mon, minvis, true, events);
            let moves = self.scheduler.turn as i64;
            if let Some(edog) = self.arena.actors[mon].mon.edog.as_mut() {
                if edog.apport > 1 {
                    edog.apport -= 1;
                }
                (edog.dropdist, edog.droptime) = (udist as u32, moves);
            }
        }
    }

    /// The pet picks up `carryamt` of `obj`, and wields it if it has a use for
    /// a weapon.
    // C: dogmove.c dog_invent
    fn fetches(&mut self, mon: ActorId, obj: ItemId, carryamt: u32, events: &mut Vec<GameEvent>) {
        let here = self.arena.actors[mon].coord;
        let otmp = if carryamt != self.arena.items[obj].quantity {
            self.splitobj(obj, carryamt)
        } else {
            obj
        };
        if self.cansee(here) {
            // distant_name for its side effects even if not printed, while
            // otmp is still on the floor; not modelled: flags.verbose (on)
            let name = self.distant_name(otmp, objnam::doname);
            let view = self.monster_view(mon);
            say(events, &Messages::mon_picks_up(&view, &name, self.locale));
        }
        self.arena.set_location(otmp, ItemLocation::Limbo);
        self.mpickobj(mon, otmp, events);
        let armed = self
            .mdat(mon)
            .is_some_and(|d| attacktype(d, AttackType::Weapon));
        if armed && self.arena.actors[mon].mon.weapon_check == NEED_WEAPON {
            self.arena.actors[mon].mon.weapon_check = NEED_HTH_WEAPON;
            self.mon_wield_item(mon, events);
        }
        self.check_gear_next_turn(mon);
    }
}

/// The object of a [`Kept`] to drop.
fn kept(k: Kept) -> Option<ItemId> {
    match k {
        Kept::Obj(o) => Some(o),
        _ => None,
    }
}
