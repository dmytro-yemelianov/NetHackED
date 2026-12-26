//! Getting off (C steed.c `landing_spot`, `dismount_steed`).

use nethacked_arena::ActorId;
use nethacked_data::mondata::{cant_drown, likes_lava, throws_rocks};
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, WornMask};
use nethacked_i18n::monnam::{mon_nam, monnam_cap};
use nethacked_i18n::{DismountLine, Messages};
use nethacked_types::{Coord, DamageType, TrapType};

use crate::end::Killer;
use crate::events::GameEvent;
use crate::mdeath::KilledHow;
use crate::monmove::isok;
use crate::mtrap::mintrapflags::NO_TRAP_FLAGS;
use crate::props::accessible_at;
use crate::props::effects::dist2;
use crate::sight::UTrapType;
use crate::trap::pits::{xytodir, DIRS};
use crate::travel::TEST_MOVE;
use crate::world::{maybe_half_phys, say, SimulationWorld};

/// Why she gets off (C `enum dismount_types`).
// not modelled: DISMOUNT_BONES, of `savebones`, which the engine has not (M8)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Dismount {
    Generic,
    Fell,
    Thrown,
    Knocked,
    Poly,
    Engulfed,
    ByChoice,
}

/// The ways `landing_spot` tries: the one she was knocked in and the two
/// beside it come first.
struct Tries {
    ways: Vec<usize>,
    /// She was knocked off some way, C's `best_j != -1`.
    aimed: bool,
}

impl SimulationWorld {
    pub(crate) fn dismount_says(&self, line: DismountLine, events: &mut Vec<GameEvent>) {
        say(events, &Messages::dismount_line(line, self.locale));
    }

    // C: part of steed.c landing_spot
    fn landing_tries(&mut self, reason: Dismount) -> Tries {
        let knocked = xytodir(self.plight.udx.into(), self.plight.udy.into())
            .filter(|_| reason == Dismount::Knocked);
        let mut ways = Vec::with_capacity(8);
        if let Some(best) = knocked {
            let (right, left) = ((best + 1) % 8, (best + 7) % 8);
            // the two next best are checked second and third, in either order
            ways.extend(match self.rn2(2) {
                0 => [best, right, left],
                _ => [best, left, right],
            });
        }
        // C's test of NODIAG has `j % 1`, which never keeps a way out
        let rest: Vec<_> = (0..8).filter(|j| !ways.contains(j)).collect();
        ways.extend(rest);
        let aimed = knocked.is_some();
        Tries { ways, aimed }
    }

    /// C `landing_spot(spot, reason, forceit)`: a place next to the steed to
    /// stand on, or with `forceit` any near one.
    // C: steed.c landing_spot
    fn landing_spot(
        &mut self,
        reason: Dismount,
        forceit: bool,
        events: &mut Vec<GameEvent>,
    ) -> Option<Coord> {
        let tries = self.landing_tries(reason);
        let impaired = self.stunned() || self.confusion() || self.fumbling();
        // 0 avoids known traps and boulders, 1 boulders, 2 nothing
        let first = match reason {
            Dismount::ByChoice if !impaired => 0,
            Dismount::ByChoice | Dismount::Knocked => 1,
            _ => 2,
        };
        let here = self.hero_coord();
        let (mut viable, mut min_distance) = (0, None);
        for pass in first..=2 {
            let mut found = None;
            for (j, &way) in tries.ways.iter().enumerate() {
                let (dx, dy) = DIRS[way];
                let Some(at) = isok(here.x as i32 + dx, here.y as i32 + dy) else {
                    continue;
                };
                let free = accessible_at(self.level.get_tile(at)) && self.mon_at(at).is_none();
                if !free || !self.test_move(here, (dx, dy), TEST_MOVE, events) {
                    continue;
                }
                viable += 1;
                let distance = dist2(here, at);
                let better = match min_distance {
                    None => true,
                    Some(_) if tries.aimed && j < 3 => true,
                    Some(min) if !tries.aimed && distance < min => true,
                    Some(min) => distance == min && self.rn2(viable) == 0,
                };
                if better && !self.avoided_on(pass, at) {
                    found = Some(at);
                    min_distance = Some(distance);
                    if tries.aimed && j < 3 {
                        break;
                    }
                }
            }
            if found.is_some() {
                return found;
            }
        }
        let you = self.youmonst_data().cloned().filter(|_| forceit)?;
        self.enexto(here, &you)
    }

    /// Whether this pass of `landing_spot` leaves `at` out for its trap or
    /// its boulder.
    fn avoided_on(&self, pass: i32, at: Coord) -> bool {
        let trap = self.level.traps.get(&at);
        let known = trap.is_some_and(|t| t.tseen && t.trap_type != TrapType::VibratingSquare);
        let lifts = self.youmonst_data().is_some_and(throws_rocks);
        (pass == 0 && known) || (pass <= 1 && !lifts && self.sobj_at(K::BOULDER, at))
    }

    /// C `dismount_steed(reason)`: she stops riding, unless she chose to and
    /// cannot.
    // not modelled: for bones the steed goes elsewhere, `rloc` (M8)
    // C: steed.c dismount_steed
    pub(crate) fn dismount_steed(&mut self, reason: Dismount, events: &mut Vec<GameEvent>) {
        let save_utrap = self.plight.utrap != 0;
        let mut repair_legs = self.wounded_legs();
        let mut spot = self.landing_spot(reason, false, events);
        let Some(steed) = self.usteed() else {
            return;
        };
        match reason {
            Dismount::Thrown | Dismount::Knocked | Dismount::Fell => {
                let hurt = self.falls_off(steed, reason, &mut spot, events);
                if self.ending.game.is_some() {
                    return;
                }
                repair_legs &= !hurt;
            }
            Dismount::Poly => {
                let who = mon_nam(&self.monster_view(steed), self.locale);
                self.dismount_says(DismountLine::NoLongerRide(&who), events);
                spot = spot.or_else(|| self.landing_spot(reason, true, events));
            }
            // the caller says it, or there is nothing to say
            Dismount::Engulfed | Dismount::Generic => {}
            Dismount::ByChoice => {
                if !self.steps_down(steed, spot, events) {
                    return;
                }
            }
        }
        // she had the steed's wounded legs; now they are hers again
        if repair_legs {
            self.heal_legs(1, events);
        }
        self.releases_steed(steed, events);
        if !self.deadmonster(steed) {
            self.parts_with(steed, spot, reason, save_utrap, events);
            if self.ending.game.is_some() {
                return;
            }
        }
        if reason != Dismount::Engulfed {
            // usually return the hero to the surface
            self.marks.in_steed_dismounting = true;
            self.float_down(0, WornMask::W_SADDLE.bits(), events);
            self.marks.in_steed_dismounting = false;
            self.encumber_msg(events);
            self.vision.full_recalc = true;
        }
        // polearms behave differently when not mounted
        if self.wields_pole() {
            self.marks.unweapon = true;
        }
    }

    /// Thrown, knocked or fallen off: whether the fall wounded her legs.
    // C: part of steed.c dismount_steed
    fn falls_off(
        &mut self,
        steed: ActorId,
        reason: Dismount,
        spot: &mut Option<Coord>,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let who = mon_nam(&self.monster_view(steed), self.locale);
        // the steed's own flight does not count
        let mount = self.hero.mount.take();
        let floats = self.flying() || self.levitation();
        let verb = self.u_locomotion("fall");
        self.hero.mount = mount;
        let line = match reason {
            Dismount::Thrown => DismountLine::Thrown(&who),
            _ => DismountLine::OffOf(&verb, &who),
        };
        self.dismount_says(line, events);
        if spot.is_none() {
            *spot = self.landing_spot(reason, true, events);
        }
        if floats {
            return false;
        }
        let dmg = maybe_half_phys(self.rn1(10, 10), self.half_physical_damage());
        if self.losehp(dmg, Killer::an("riding accident"), events) {
            return false;
        }
        let legs = self.uprop(nethacked_data::Prop::WoundedLegs).intrinsic;
        let timex = legs + self.rn1(5, 5) as u32;
        self.set_wounded_legs(WornMask::W_RINGL | WornMask::W_RINGR, timex, events);
        true
    }

    /// `DISMOUNT_BYCHOICE`: whether she can.
    // C: part of steed.c dismount_steed
    fn steps_down(
        &mut self,
        steed: ActorId,
        spot: Option<Coord>,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let saddle = self.which_armor(steed, WornMask::W_SADDLE);
        if let Some(saddle) = saddle.filter(|&s| self.is_cursed(s)) {
            let known = std::mem::replace(&mut self.arena.items[saddle].obj.bknown, true);
            self.dismount_says(DismountLine::Cursed { known }, events);
            return false;
        }
        if spot.is_none() {
            self.dismount_says(DismountLine::NowhereToStand, events);
            return false;
        }
        if self.arena.actors[steed].mon.mgivenname.is_some() {
            let who = mon_nam(&self.monster_view(steed), self.locale);
            self.dismount_says(DismountLine::Dismounted(&who), events);
            return true;
        }
        self.dismount_says(DismountLine::NoName(self.pmname_of(steed)), events);
        if self.hallucination() {
            self.dismount_says(DismountLine::OutOfRain, events);
        }
        true
    }

    /// `u.usteed` is null from here on; the trap she is in is the steed's.
    // C: part of steed.c dismount_steed
    fn releases_steed(&mut self, steed: ActorId, events: &mut Vec<GameEvent>) {
        let was_stealthy = self.stealth();
        self.hero.mount = None;
        self.hero.ugallop = 0;
        self.steed_vs_stealth();
        if self.stealth() && !was_stealthy {
            self.dismount_says(DismountLine::LessNoisy, events);
        }
        let held = matches!(
            self.plight.utraptype,
            UTrapType::BearTrap | UTrapType::Pit | UTrapType::Web
        );
        if held {
            self.arena.actors[steed].mon.mtrapped = true;
        }
    }

    /// The steed gets a square, and she another.
    // C: part of steed.c dismount_steed
    fn parts_with(
        &mut self,
        steed: ActorId,
        spot: Option<Coord>,
        reason: Dismount,
        save_utrap: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let here = self.hero_coord();
        let mdat = self.mdat(steed).cloned();
        self.attack.off_map = Some(steed); // C has not placed it yet
        let mut steedcc = here;
        if self.m_at(here).is_some() {
            // an engulfer has moved into her square
            let as_a = [
                mdat.clone(),
                self.species_def(M::BAT),
                self.species_def(M::GHOST),
            ];
            let mut near = as_a.iter().flatten();
            steedcc = near.find_map(|d| self.enexto(here, d)).unwrap_or(here);
        }
        self.attack.off_map = None;
        self.place_monster(steed, steedcc);
        if let Some(to) = spot.filter(|_| !self.plight.uswallow && self.plight.ustuck.is_none()) {
            self.steed_meets_liquid(steed, events);
            // no need to move the player if the steed died
            if !self.arena.actors.contains_key(steed) || self.deadmonster(steed) {
                return;
            }
            // teleds() clears u.utrap; its pickup is left to `float_down`
            self.marks.in_steed_dismounting = true;
            self.teleds_drag(to, events);
            if self.sobj_at(K::BOULDER, to) {
                self.sokoban_guilt(events);
            }
            self.marks.in_steed_dismounting = false;
            if save_utrap && self.arena.actors.contains_key(steed) {
                self.mintrap(steed, NO_TRAP_FLAGS, events);
            }
        } else if let Some(cc) = mdat.and_then(|d| self.enexto(here, &d)) {
            // keep player here, move the steed
            self.rloc_to(steed, cc, events);
        } else if reason == Dismount::ByChoice {
            self.killed(steed, events);
            self.adjalign_now(-1);
        } else {
            // the damage type is just "neither AD_DGST nor -AD_RBRE"
            let how = KilledHow::Attack(DamageType::Phys);
            self.monkilled(steed, Some(""), how, events);
        }
    }

    fn species_def(&self, id: M) -> Option<nethacked_data::MonsterDef> {
        self.ruleset.monster_by_id(id).cloned()
    }

    /// The steed may drop into water or lava.
    // C: part of steed.c dismount_steed
    fn steed_meets_liquid(&mut self, steed: ActorId, events: &mut Vec<GameEvent>) {
        let here = self.hero_coord();
        let Some(mdat) = self.mdat(steed).cloned().filter(|d| self.grounded(d)) else {
            return;
        };
        let who = monnam_cap(&self.monster_view(steed), self.locale);
        let survives = if self.is_pool(here) {
            if !self.plight.uinwater {
                let surface = self.surface(here);
                self.dismount_says(DismountLine::FallsInto(&who, surface), events);
            }
            cant_drown(&mdat)
        } else if self.level.get_tile(here).is_lava() {
            self.dismount_says(DismountLine::PulledIntoLava(&who), events);
            likes_lava(&mdat)
        } else {
            true
        };
        if !survives {
            self.killed(steed, events);
            self.adjalign_now(-1);
        }
    }
}
