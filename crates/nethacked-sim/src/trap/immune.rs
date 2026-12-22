//! Whom a trap does nothing to (C trap.c `immune_to_trap`), card H0.
#![allow(dead_code)] // the callers are T1's and T2's

use nethacked_arena::ActorId;
use nethacked_data::mondata::{
    amorphous, breathless, flaming, is_clinger, is_floater, is_flyer, is_whirly, unsolid, webmaker,
};
use nethacked_data::monsters::MonsterSize;
use nethacked_data::ruleset::MonsterDef;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, Prop};
use nethacked_types::{AttackType, BranchId, ItemClass, TrapType};

use super::pits::is_hole;
use crate::mgear::species::attacktype;
use crate::mtravel::is_pit;
use crate::world::SimulationWorld;

/// C `enum trap_result`'s part for `immune_to_trap` (trap.h).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TrapImmune {
    /// `TRAP_NOT_IMMUNE`.
    Not,
    /// `TRAP_CLEARLY_IMMUNE`.
    Clearly,
    /// `TRAP_HIDDEN_IMMUNE`: she may not know.
    Hidden,
}

impl SimulationWorld {
    /// C `immune_to_trap(mon, ttype)`: whether a trap of type `ttype` would
    /// harm `mon`, the hero too.
    // C: trap.c immune_to_trap
    pub(crate) fn immune_to_trap(&self, mon: ActorId, ttype: TrapType) -> TrapImmune {
        use TrapType::*;
        let is_you = mon == self.player_id;
        let pm = if is_you {
            self.youmonst_data()
        } else {
            self.mdat(mon)
        };
        let Some(pm) = pm else {
            return TrapImmune::Not; // C's data is never null
        };
        let clearly = |immune: bool| match immune {
            true => TrapImmune::Clearly,
            false => TrapImmune::Not,
        };
        match ttype {
            // can hit anything; even noncorporeal monsters might get a
            // blessed projectile
            Arrow | Dart | RockFall => TrapImmune::Not,
            BearTrap
                if pm.size <= MonsterSize::Small
                    || amorphous(pm)
                    || is_whirly(pm)
                    || unsolid(pm) =>
            {
                TrapImmune::Clearly
            }
            BearTrap | SqueakyBoard | Landmine | RollingBoulder | Hole | TrapDoor | Pit
            | SpikedPit => clearly(self.over_ground_trap(pm, is_you, ttype)),
            SleepingGas if breathless(pm) => TrapImmune::Clearly,
            SleepingGas if is_you && self.sleep_resistance() => TrapImmune::Hidden,
            SleepingGas => clearly(!is_you && self.resists_elem(mon, Prop::SleepRes)),
            // consider unintended teleporting to be an adverse effect
            // C reads minvent, which youmonst has not: hers does not count
            LevelTeleport | Teleport => {
                clearly(self.in_endgame() || (!is_you && self.mon_has_amulet(mon)))
            }
            Polymorph if is_you && self.antimagic() => TrapImmune::Hidden,
            Polymorph => clearly(!is_you && self.resists_magm(mon)),
            // no effect on monsters, only affects players; a portal never
            // hurts anything, but she can be asked about entering it
            Statue | MagicPortal => clearly(!is_you),
            // most of this is lifted from mu_maybe_destroy_web
            Web => clearly(
                webmaker(pm)
                    || amorphous(pm)
                    || is_whirly(pm)
                    || flaming(pm)
                    || unsolid(pm)
                    || pm.id == Some(M::GELATINOUS_CUBE),
            ),
            AntiMagic => self.immune_to_anti_magic(mon, pm, is_you),
            // harmful if wearing anything rustable or if mon is an iron golem
            Rust => clearly(pm.id != Some(M::IRON_GOLEM) && !self.wears_rustprone(mon, is_you)),
            // for monsters, only replicates fire trap
            Magic if is_you => TrapImmune::Not,
            Magic | Fire => self.immune_to_fire_trap(mon, is_you),
            VibratingSquare => TrapImmune::Clearly, // no adverse effects
        }
    }

    /// The anti-magic field.
    // C: trap.c immune_to_trap
    fn immune_to_anti_magic(&self, mon: ActorId, pm: &MonsterDef, is_you: bool) -> TrapImmune {
        if is_you {
            // player won't lose HP and can't lose more Pw
            return match !self.antimagic() && self.player_max_pw == 0 {
                true => TrapImmune::Hidden,
                false => TrapImmune::Not,
            };
        }
        // doesn't hurt any non-magic-resistant monster with no magic
        let magic = attacktype(pm, AttackType::Magic) || attacktype(pm, AttackType::Breath);
        let idle = self.arena.actors[mon].is_cancelled || !magic;
        match !self.resists_magm(mon) && idle {
            true => TrapImmune::Clearly,
            false => TrapImmune::Not,
        }
    }

    /// The ground-based traps, which can be evaded by levitation, flying, or
    /// hanging to the ceiling.
    // C: trap.c immune_to_trap
    fn over_ground_trap(&self, pm: &MonsterDef, is_you: bool, ttype: TrapType) -> bool {
        if self.sokoban_rules() && (is_pit(ttype) || is_hole(ttype)) {
            return false;
        }
        if self.current_branch == BranchId::Sokoban && ttype == TrapType::RollingBoulder {
            return true; // not dangerous in Sokoban
        }
        is_floater(pm)
            || is_flyer(pm)
            || (is_clinger(pm) && self.has_ceiling())
            || (is_you && (self.levitation() || self.flying()))
    }

    /// Rust traps can currently hit only worn armor and weapons.
    // C: trap.c immune_to_trap
    fn wears_rustprone(&self, mon: ActorId, is_you: bool) -> bool {
        self.pack_of(mon, is_you).into_iter().any(|obj| {
            let item = &self.arena.items[obj];
            let rustprone = self.damageable(item.class, self.otyp(obj)).rustprone;
            let idle = is_you
                && (self.uquiver() == Some(obj)
                    || (self.uswapwep() == Some(obj) && !self.worn.twoweap));
            rustprone && item.obj.owornmask != 0 && !idle
        })
    }

    /// Harmful if not resistant or if carrying anything that could burn.
    // C: trap.c immune_to_trap
    fn immune_to_fire_trap(&self, mon: ActorId, is_you: bool) -> TrapImmune {
        let resists = match is_you {
            true => self.fire_resistance(),
            false => self.resists_elem(mon, Prop::FireRes),
        };
        if !resists {
            return TrapImmune::Not;
        }
        let burns = self.pack_of(mon, is_you).into_iter().any(|obj| {
            let item = &self.arena.items[obj];
            let otyp = self.otyp(obj);
            let paper = matches!(
                item.class,
                ItemClass::Scroll | ItemClass::Potion | ItemClass::Spellbook
            );
            let worn = item.obj.owornmask != 0 && self.damageable(item.class, otyp).flammable;
            // mon knows scroll of fire or spellbook of fireball won't be
            // affected; hero knows iff this one has been seen and its type
            // has been discovered
            let fiery = matches!(otyp, Some(K::SCR_FIRE | K::SPE_FIREBALL))
                && (!is_you
                    || (item.obj.dknown
                        && self.obj_idx(obj).is_some_and(|i| self.oc_name_known_at(i))));
            (paper || worn) && !fiery
        });
        match (burns, is_you) {
            (true, _) => TrapImmune::Not,
            (false, true) => TrapImmune::Hidden,
            (false, false) => TrapImmune::Clearly,
        }
    }

    fn pack_of(&self, mon: ActorId, is_you: bool) -> Vec<nethacked_arena::ItemId> {
        match is_you {
            true => self.invent(),
            false => self.minvent(mon),
        }
    }
}
