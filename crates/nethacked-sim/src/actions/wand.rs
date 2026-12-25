//! The hero's zap (zap.c `dozap`, `zappable`, `backfire`): which wand, its
//! charge, whether it blows up, and where it is aimed. What it does then is
//! [`SimulationWorld::weffects`] or, at herself,
//! [`SimulationWorld::zapyourself`].

mod bhit;
mod bhitm;
mod bhitm_life;
mod break_wand;
mod bypass;
mod cancel;
mod flesh;
mod light;
mod mimics;
mod nodir;
mod polypile;
mod probe;
mod struck;
mod updown;
mod weffects;
mod yourself;
mod zap_map;

pub(crate) use weffects::{BridgeMagic, Way};

use nethacked_arena::ItemId;
use nethacked_core::energy::NORMAL_SPEED;
use nethacked_data::mondata::nohands;
use nethacked_data::{objclass, ItemKindId as K, WandDir};
use nethacked_i18n::Messages;
use nethacked_types::{Buc, Direction, ItemClass};

use super::equipment::resolve_item_def;
use crate::attributes::Attr;
use crate::end::Killer;
use crate::events::GameEvent;
use crate::question::PendingQuestion;
use crate::sight::way_of;
use crate::world::{maybe_half_phys, say, KillerFormat, SimulationWorld, EXPLODING_WAND_KILLER};

/// C `WAND_BACKFIRE_CHANCE` (hack.h).
pub(crate) const WAND_BACKFIRE_CHANCE: u32 = 100;
/// C `WAND_WREST_CHANCE` (hack.h).
const WAND_WREST_CHANCE: u32 = 121;

/// Which object the command zaps: C's `getobj`, answered beforehand.
#[derive(Debug, Clone, Copy)]
pub(super) enum Selection {
    /// The first wand of the pack.
    First,
    /// The object at `index` of the pack, still the `expected` one.
    Selected {
        index: u32,
        expected: Option<ItemId>,
    },
}

impl SimulationWorld {
    /// `z` with the object and the direction of the command.
    pub(super) fn handle_zap(&mut self, which: Selection, dir: Direction) -> Vec<GameEvent> {
        let mut events = Vec::new();
        if self.dozap(which, dir, &mut events) {
            self.scheduler.hero_act(NORMAL_SPEED); // ECMD_TIME
        }
        events
    }

    /// C `dozap`: whether the zap took time. A wish asked for by the wand
    /// takes it with the answer ([`Self::wish_for`]).
    // C: zap.c dozap
    fn dozap(&mut self, which: Selection, dir: Direction, events: &mut Vec<GameEvent>) -> bool {
        if self.youmonst_data().is_some_and(nohands) {
            say(events, Messages::cannot_zap_in_form(self.locale));
            return false;
        }
        if self.check_capacity(events) {
            return false;
        }
        let Some(obj) = self.wand_to_zap(which, events) else {
            return false;
        };
        self.check_unpaid(obj, events);
        let need_dir = self.otyp(obj).and_then(|k| self.oc_dir(k)) != Some(WandDir::NoDir);
        if !self.zappable(obj, events) {
            say(events, Messages::nothing_happens(self.locale));
        } else if self.arena.items[obj].buc == Buc::Cursed && self.rn2(WAND_BACKFIRE_CHANCE) == 0 {
            if self.backfire(obj, events) {
                return false; // C does not come back from her death
            }
            self.exercise(Attr::Str, false, events);
            return true;
        } else if need_dir {
            match self.getdir(dir, events) {
                None => self.glows_and_fades(obj, events),
                Some(Direction::None) => self.zap_at_self(obj, events),
                Some(dir) => self.zap_away(obj, dir, events),
            }
        } else {
            self.zap_away(obj, dir, events);
        }
        if matches!(self.pending, Some(PendingQuestion::Wish(_))) {
            return false; // wish_is_over goes on
        }
        if matches!(&self.pending, Some(PendingQuestion::PayDamage(q)) if q.zap.is_some()) {
            return true; // zap_after_payment goes on
        }
        // C does not come back from the hero's death
        if self.ending.game.is_none() {
            self.finalize_wand_lifetime(Some(obj), events);
        }
        true
    }

    /// The object of the command, with the engine's own refusals. A wand that
    /// only a data pack knows has its charges and does nothing.
    // C: zap.c zap_ok
    fn wand_to_zap(&self, which: Selection, events: &mut Vec<GameEvent>) -> Option<ItemId> {
        let invent = self.invent();
        let is_wand = |id: &ItemId| self.arena.items[*id].class == ItemClass::Wand;
        let (found, refusal) = match which {
            Selection::First => {
                let first = invent.iter().copied().find(is_wand);
                (first, "You have no wand to zap.")
            }
            Selection::Selected { index, expected } => {
                let at = invent.get(index as usize).copied();
                let there = at.filter(|id| expected.is_none_or(|e| e == *id));
                let refusal = match there {
                    None => "You don't have that object.",
                    Some(_) => "That is a silly thing to zap.",
                };
                (there.filter(is_wand), refusal)
            }
        };
        let Some(wand) = found else {
            say(events, refusal);
            return None;
        };
        // C has a kind for every object; a save may name one its pack lost
        if resolve_item_def(&self.arena.items[wand], &self.ruleset).is_none() {
            say(
                events,
                "You cannot zap that wand: its definition is unavailable.",
            );
            return None;
        }
        found
    }

    /// C `objects[otyp].oc_dir` of a wand or a spell in this game.
    // C: objclass.h oc_dir
    pub(crate) fn oc_dir(&self, otyp: K) -> Option<WandDir> {
        if otyp == K::WAN_NOTHING {
            return Some(self.wan_nothing_oc_dir());
        }
        match objclass(otyp.obj_index()).dir {
            1 => Some(WandDir::NoDir),
            2 => Some(WandDir::Immediate),
            3 => Some(WandDir::Ray),
            _ => None,
        }
    }

    /// C `zappable(wand)`: takes a charge, if there is one to take.
    // C: zap.c zappable
    pub(crate) fn zappable(&mut self, wand: ItemId, events: &mut Vec<GameEvent>) -> bool {
        let spe = self.arena.items[wand].enchantment;
        if spe < 0 || (spe == 0 && self.rn2(WAND_WREST_CHANCE) != 0) {
            return false;
        }
        if spe == 0 {
            say(events, Messages::wrest_last_charge(self.locale));
        }
        self.arena.items[wand].enchantment = spe - 1;
        true
    }

    /// C `backfire(otmp)`: the cursed wand blows up in her face. Whether the
    /// game ended.
    // C: zap.c backfire
    fn backfire(&mut self, otmp: ItemId, events: &mut Vec<GameEvent>) -> bool {
        self.arena.items[otmp].obj.in_use = true; // in case losehp() is fatal
        let line = self.suddenly_explodes(otmp);
        say(events, &line);
        let dice = i32::from(self.arena.items[otmp].enchantment) + 2;
        let dmg = self.d(dice.max(0) as u32, 6) as i32;
        let dmg = maybe_half_phys(dmg, self.half_physical_damage());
        if self.losehp(dmg, Killer::an(EXPLODING_WAND_KILLER), events) {
            return true;
        }
        self.useupall(otmp);
        false
    }

    /// `dozap` without a direction: she pays for knowing that it wants one.
    // C: part of zap.c dozap
    fn glows_and_fades(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        if !self.blind() {
            let name = self.xname_observe(obj);
            say(events, &Messages::glows_and_fades(&name, self.locale));
        }
    }

    /// `dozap` at herself.
    // C: part of zap.c dozap
    fn zap_at_self(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        let damage = self.zapyourself(obj, true, events);
        if damage == 0 || self.ending.game.is_some() {
            return;
        }
        let name = format!(
            "zapped {}self with {}",
            self.uhim(),
            self.killer_xname_observe(obj)
        );
        let format = KillerFormat::NoKillerPrefix;
        let damage = maybe_half_phys(damage, self.half_physical_damage());
        self.losehp(damage, Killer { format, name }, events);
    }

    /// `dozap` anywhere else. A wand that its own ray destroyed is gone from
    /// `gc.current_wand`, and from the pack with it.
    // C: part of zap.c dozap
    fn zap_away(&mut self, obj: ItemId, dir: Direction, events: &mut Vec<GameEvent>) {
        self.attack.current_wand = Some(obj);
        self.weffects(obj, way_of(dir), events);
        self.attack.current_wand = None;
    }

    /// C `uhim()`: the hero's sex as "zapped himself" says it, in English as
    /// every name of [`Killer`].
    // C: you.h uhim
    pub(crate) fn uhim(&self) -> &'static str {
        match self.flags_female() {
            false => "him",
            true => "her",
        }
    }
}
