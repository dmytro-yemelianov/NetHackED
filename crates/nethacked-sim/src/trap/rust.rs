//! The rust trap (C trap.c `trapeffect_rust_trap`), card T1.

use nethacked_arena::{ActorId, ItemId};
use nethacked_data::mondata::completelyrusts;
use nethacked_data::{MonsterSpeciesId as M, WornMask};
use nethacked_i18n::{Gush, Messages};
use nethacked_types::{Coord, DamageType};

use super::parts::Part;
use crate::end::Killer;
use crate::events::GameEvent;
use crate::mdeath::KilledHow;
use crate::mon_types::MTrap;
use crate::terrain::damage::ER_NOTHING;
use crate::world::{maybe_half_phys, say, SimulationWorld};

impl SimulationWorld {
    /// C `trapeffect_rust_trap(mtmp, trap, trflags)`.
    // C: trap.c trapeffect_rust_trap
    pub(super) fn trapeffect_rust_trap(
        &mut self,
        mon: ActorId,
        trap: Coord,
        events: &mut Vec<GameEvent>,
    ) -> MTrap {
        let hero = mon == self.player_id;
        let in_sight = hero || self.trap_in_sight(mon);
        if in_sight {
            self.seetrap(trap);
        }
        // Unlike monsters, traps cannot aim their rust attacks at you, so
        // instead of looping through and taking either the first rustable one
        // or the body, we take whatever we get, even if it is not rustable.
        let at = match self.rn2(5) {
            0 => Gush::Head(self.body_part(mon, Part::Head)),
            1 => Gush::Left(self.body_part(mon, Part::Arm)),
            2 => Gush::Right(self.body_part(mon, Part::Arm)),
            _ => Gush::Body,
        };
        if in_sight {
            let line = match hero {
                true => Messages::gush_hits_you(at, self.locale),
                false => Messages::gush_hits_mon(&self.monster_view(mon), at, self.locale),
            };
            say(events, &line);
        }
        self.gush_wets(mon, at, events);
        if hero {
            self.rusting_hero(events);
            return MTrap::NotCaught;
        }
        let killed = self.rusting_mon(mon, in_sight, events);
        self.mtrap_result(mon, killed)
    }

    /// What the gush of water spoils of `who`'s.
    // C: trap.c trapeffect_rust_trap
    fn gush_wets(&mut self, who: ActorId, at: Gush, events: &mut Vec<GameEvent>) {
        match at {
            Gush::Head(_) => {
                let helm = self.which_armor(who, WornMask::W_ARMH);
                let name = helm.map(|h| self.helm_simple_name(h));
                self.water_damage(helm, name, true, events);
            }
            Gush::Left(_) => {
                let shield = self.which_armor(who, WornMask::W_ARMS);
                if self.water_damage(shield, Some("shield"), true, events) != ER_NOTHING {
                    return;
                }
                if let Some(wep) = self.left_hand_weapon(who) {
                    self.water_damage(Some(wep), None, true, events);
                }
                self.gush_wets_gloves(who, events);
            }
            Gush::Right(_) => {
                let wep = self.weapon_of(who);
                self.water_damage(wep, None, true, events);
                self.gush_wets_gloves(who, events);
            }
            Gush::Body => self.gush_wets_body(who, events),
        }
    }

    /// C `uwep` or `MON_WEP(mtmp)`.
    fn weapon_of(&self, who: ActorId) -> Option<ItemId> {
        match who == self.player_id {
            true => self.uwep(),
            false => self.arena.actors[who].mon.mw,
        }
    }

    /// What a rust trap wets in the left hand: the second weapon of two, or a
    /// two-handed one.
    // C: trap.c trapeffect_rust_trap
    fn left_hand_weapon(&self, who: ActorId) -> Option<ItemId> {
        if who == self.player_id && self.worn.twoweap {
            return self.uswapwep();
        }
        self.weapon_of(who).filter(|w| self.bimanual(Some(*w)))
    }

    /// C's label `uglovecheck` (`mglovecheck`).
    // C: trap.c trapeffect_rust_trap
    fn gush_wets_gloves(&mut self, who: ActorId, events: &mut Vec<GameEvent>) {
        let gloves = self.which_armor(who, WornMask::W_ARMG);
        let name = self.gloves_simple_name(gloves);
        self.water_damage(gloves, Some(name), true, events);
    }

    /// C's `default`: the lamps that are lit, then the cloak, else the suit,
    /// else the shirt.
    // C: trap.c trapeffect_rust_trap
    fn gush_wets_body(&mut self, who: ActorId, events: &mut Vec<GameEvent>) {
        // exclude the weapons: cases 1 and 2 target them
        for otmp in self.arena.items_carried_by(who) {
            let item = &self.arena.items[otmp];
            let wielded = match who == self.player_id {
                true => {
                    let second = self.uswapwep().filter(|_| self.worn.twoweap);
                    [self.uwep(), second].contains(&Some(otmp))
                }
                false => {
                    let hands = WornMask::W_WEP.bits() | WornMask::W_SWAPWEP.bits();
                    self.owornmask(otmp).bits() & hands != 0
                }
            };
            if item.obj.lamplit && !wielded {
                self.splash_lit(otmp, events);
            }
        }
        let (item, name) = if let Some(cloak) = self.which_armor(who, WornMask::W_ARMC) {
            (cloak, self.cloak_simple_name(Some(cloak)))
        } else if let Some(suit) = self.which_armor(who, WornMask::W_ARM) {
            (suit, self.suit_simple_name(suit))
        } else if let Some(shirt) = self.which_armor(who, WornMask::W_ARMU) {
            (shirt, "shirt")
        } else {
            return;
        };
        self.water_damage(Some(item), Some(name), true, events);
    }

    /// An iron golem the hero became rusts away; a gremlin divides.
    // C: trap.c trapeffect_rust_trap
    fn rusting_hero(&mut self, events: &mut Vec<GameEvent>) {
        if !self.hero.upolyd() {
            return; // u.umonnum is her role's
        }
        let umonnum = self.youmonst_data().and_then(|d| d.id);
        if umonnum == Some(M::IRON_GOLEM) {
            let mhmax = self.arena.actors[self.player_id].max_hp as i32;
            say(events, Messages::covered_with_rust(self.locale));
            let dam = maybe_half_phys(mhmax, self.half_physical_damage());
            self.losehp(dam, Killer::by("rusting away"), events);
        } else if umonnum == Some(M::GREMLIN) && self.rn2(3) != 0 {
            // not modelled: split_mon(&youmonst) (M7)
        }
    }

    /// `trapeffect_rust_trap`'s golem and gremlin; whether the monster died.
    // C: trap.c trapeffect_rust_trap
    fn rusting_mon(&mut self, mon: ActorId, in_sight: bool, events: &mut Vec<GameEvent>) -> bool {
        let ptr = self.mdat(mon);
        let gremlin = ptr.and_then(|d| d.id) == Some(M::GREMLIN);
        if ptr.is_some_and(completelyrusts) {
            if in_sight {
                let (who, saved) = (self.monster_view(mon), self.mlifesaver(mon).is_some());
                let line = Messages::mon_falls_to_pieces(&who, saved, self.locale);
                say(events, &line);
            }
            let how = KilledHow::Attack(DamageType::Rust);
            self.monkilled(mon, None, how, events);
            return self.deadmonster(mon);
        }
        if gremlin && self.rn2(3) != 0 {
            let mon_moving = self.attack.mon_moving;
            self.split_mon(mon, mon_moving, events);
        }
        false
    }
}
