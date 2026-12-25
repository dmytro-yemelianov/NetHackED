//! Fire, cold, shock, acid and rust on armor and pack (C trap.c, zap.c, uhitm.c), card D1:
//! `erode_obj` and `erode_armor` in `erode`, `destroy_items` in `destroy`, what the
//! handlers of the elements share in `effects`.

use crate::events::GameEvent;
use crate::shk::{COST_BURN, COST_CORRODE, COST_CRACK, COST_ROT, COST_RUST};
use crate::world::SimulationWorld;
use nethacked_arena::{ActorId, ItemId};
use nethacked_data::{ItemKindId as K, WornMask};
use nethacked_i18n::Erosion;

mod destroy;
mod effects;
mod erode;
mod hits;

pub(crate) use hits::{element, on_fire};

/// C `EF_GREASE` (obj.h:463): grease protects the object.
pub const EF_GREASE: u32 = 0x1;
/// C `EF_DESTROY` (obj.h:464): an object eroded to the end is destroyed.
pub const EF_DESTROY: u32 = 0x2;
/// C `EF_VERBOSE` (obj.h:465): say more.
pub const EF_VERBOSE: u32 = 0x4;
/// C `EF_PAY` (obj.h:466): what happens to a shop's object is on the bill.
pub const EF_PAY: u32 = 0x8;
/// C `MAX_ERODE` (obj.h:129).
pub const MAX_ERODE: u8 = 3;

/// C `ERODE_*` (hack.h): how an object is eroded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErodeType {
    /// `ERODE_BURN`.
    Burn,
    /// `ERODE_RUST`.
    Rust,
    /// `ERODE_ROT`.
    Rot,
    /// `ERODE_CORRODE`.
    Corrode,
    /// `ERODE_CRACK`.
    Crack,
}

impl ErodeType {
    /// The words of `erode_obj`'s lines.
    pub(crate) fn words(self) -> Erosion {
        match self {
            ErodeType::Burn => Erosion::Burn,
            ErodeType::Rust => Erosion::Rust,
            ErodeType::Rot => Erosion::Rot,
            ErodeType::Corrode => Erosion::Corrode,
            ErodeType::Crack => Erosion::Crack,
        }
    }

    /// C `erode_obj`'s `cost_type`, how a shop's object is altered.
    pub(crate) fn cost_type(self) -> i32 {
        match self {
            ErodeType::Burn => COST_BURN,
            ErodeType::Rust => COST_RUST,
            ErodeType::Rot => COST_ROT,
            ErodeType::Corrode => COST_CORRODE,
            ErodeType::Crack => COST_CRACK,
        }
    }
}

/// C `ER_NOTHING`, `ER_GREASED`, `ER_DAMAGED`, `ER_DESTROYED` (hack.h): what `erode_obj` did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErodeResult {
    /// `ER_NOTHING`.
    Nothing,
    /// `ER_GREASED`.
    Greased,
    /// `ER_DAMAGED`.
    Damaged,
    /// `ER_DESTROYED`.
    Destroyed,
}

impl SimulationWorld {
    /// C `burnarmor(victim)`: fire burns a piece of the victim's armor, a
    /// slot drawn (`rn2(5)`) until one burns: a helmet, shield, gloves or
    /// boots that does not burn sends it round again; the body burns the
    /// cloak, else the suit, else the shirt, and only it returns true.
    // C: trap.c burnarmor
    pub fn burnarmor(&mut self, victim: ActorId, events: &mut Vec<GameEvent>) -> bool {
        self.burn_dries_towel(victim, events);
        let slot = |w: &Self, mask| w.which_armor(victim, mask);
        loop {
            let (item, name) = match self.rn2(5) {
                0 => {
                    let item = slot(self, WornMask::W_ARMH);
                    (item, item.map(|i| self.helm_burn_name(i)))
                }
                1 => {
                    let body = [
                        (WornMask::W_ARMC, None),
                        (WornMask::W_ARM, None),
                        (WornMask::W_ARMU, Some("shirt")),
                    ];
                    let worn = body
                        .into_iter()
                        .find_map(|(m, n)| Some((slot(self, m)?, m, n)));
                    if let Some((item, mask, name)) = worn {
                        let name = match mask == WornMask::W_ARMC {
                            true => self.cloak_simple_name(Some(item)).to_string(),
                            false => name.map_or_else(|| self.xname_observe(item), str::to_string),
                        };
                        self.burn_dmg(Some(item), &name, events);
                    }
                    return true;
                }
                2 => (
                    slot(self, WornMask::W_ARMS),
                    Some("wooden shield".to_string()),
                ),
                3 => (slot(self, WornMask::W_ARMG), Some("gloves".to_string())),
                _ => (slot(self, WornMask::W_ARMF), Some("boots".to_string())),
            };
            let name = name.unwrap_or_else(|| "helmet".to_string());
            if self.burn_dmg(item, &name, events) != ErodeResult::Nothing {
                return false;
            }
        }
    }

    /// Burning damage may dry a wet towel: of the first towel and all behind it
    /// in the pack, each wet one until one has dried.
    // C: part of `burnarmor` (trap.c)
    fn burn_dries_towel(&mut self, victim: ActorId, events: &mut Vec<GameEvent>) {
        let pack = match victim == self.player_id {
            true => self.invent(),
            false => self.minvent(victim),
        };
        let from = pack.iter().position(|&o| self.otyp(o) == Some(K::TOWEL));
        for item in pack.into_iter().skip(from.unwrap_or(usize::MAX)) {
            if self.is_wet_towel(item) {
                let oldspe = self.arena.items[item].enchantment;
                let left = self.rn2(oldspe as u32 + 1) as i32;
                self.dry_a_towel(item, left, true, events);
                if self.arena.items[item].enchantment != oldspe {
                    break; // stop once one towel has been affected
                }
            }
        }
    }

    /// trap.c:118: "<material> <helm or hat>", burnarmor's name of a helmet.
    fn helm_burn_name(&self, item: ItemId) -> String {
        let kind = self.otyp(Some(item));
        // C: trap.c:117-118 `materialnm[objects[item->otyp].oc_material]`
        let material = kind.map_or("mysterious", |k| self.oc_material(k).name());
        format!("{material} {}", self.helm_simple_name(item))
    }

    /// C burnarmor's `burn_dmg(obj, descr)`: `erode_obj(obj, descr,
    /// ERODE_BURN, EF_GREASE)`, nothing for an empty slot.
    // C: trap.c burnarmor
    fn burn_dmg(
        &mut self,
        obj: Option<ItemId>,
        descr: &str,
        ev: &mut Vec<GameEvent>,
    ) -> ErodeResult {
        obj.map_or(ErodeResult::Nothing, |o| {
            self.erode_obj(o, Some(descr), ErodeType::Burn, EF_GREASE, ev)
        })
    }
}
