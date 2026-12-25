//! Getting on (C steed.c `mount_steed`).

use nethacked_arena::{ActorId, ItemId, MApType};
use nethacked_core::inventory::EncumbranceTier;
use nethacked_data::mondata::{
    bigmonst, humanoid, is_floater, is_flyer, is_swimmer, slithy, touch_petrifies, verysmall,
};
use nethacked_data::{MonsterSpeciesId as M, Prop, RoleId, WornMask};
use nethacked_i18n::monnam::{
    a_monnam, mon_nam, monnam_cap, x_monnam, Article, SUPPRESS_HALLUCINATION, SUPPRESS_INVISIBLE,
    SUPPRESS_IT,
};
use nethacked_i18n::{an, LegWork, Messages, MountLine, SaddleLine};
use nethacked_types::{Coord, MountState};

use super::RIDER_ROLL;
use crate::end::Killer;
use crate::events::GameEvent;
use crate::memory::trapname;
use crate::trap::parts::Part;
use crate::travel::TEST_MOVE;
use crate::weapon::is_pole;
use crate::world::{maybe_half_phys, say, SimulationWorld};

impl SimulationWorld {
    fn mount_says(&self, line: MountLine, events: &mut Vec<GameEvent>) {
        say(events, &Messages::mount_line(line, self.locale));
    }

    /// C `mount_steed(mtmp, force)`, never forced: she gets on the monster
    /// at `at`; whether she did.
    // not modelled: the wizard's answer that heals her legs, `heal_legs` (M8)
    // C: steed.c mount_steed
    pub(super) fn mount_steed(
        &mut self,
        mtmp: Option<ActorId>,
        at: Coord,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        if let Some(steed) = self.usteed() {
            let who = mon_nam(&self.monster_view(steed), self.locale);
            self.mount_says(MountLine::Already(&who), events);
            return false;
        }
        if !self.rider_is_fit(events) {
            return false;
        }
        let Some(mtmp) = mtmp.filter(|&m| self.mount_in_view(m)) else {
            say(events, Messages::nobody_there(self.locale));
            return false;
        };
        if !self.reaches_the_back(mtmp, at, events) {
            return false;
        }
        let Some(saddle) = self.which_armor(mtmp, WornMask::W_SADDLE) else {
            let who = monnam_cap(&self.monster_view(mtmp), self.locale);
            self.mount_says(MountLine::NotSaddled(&who), events);
            return false;
        };
        if !self.steed_is_willing(mtmp, events) || self.slips_off(mtmp, saddle, events) {
            return false;
        }
        self.maybewakesteed(mtmp, events);
        self.sits_up(mtmp, events);
        true
    }

    /// Whether she could ride anything: her wits, legs, form and load.
    // C: part of steed.c mount_steed
    fn rider_is_fit(&mut self, events: &mut Vec<GameEvent>) -> bool {
        if self.hallucination() {
            self.mount_says(MountLine::DesignatedDriver, events);
            return false;
        }
        // riding, Wounded_legs are the steed's; so that dismounting does not
        // heal hers, one whose legs are wounded may not mount
        if self.wounded_legs() {
            self.legs_in_no_shape(LegWork::Riding, false, events);
            return false;
        }
        let unfit = |d| !humanoid(d) || verysmall(d) || bigmonst(d) || slithy(d);
        if self.hero.upolyd() && self.youmonst_data().is_some_and(unfit) {
            self.mount_says(MountLine::WontFit, events);
            return false;
        }
        if self.hero_encumbrance() > EncumbranceTier::Burdened {
            self.mount_says(MountLine::Burdened, events);
            return false;
        }
        true
    }

    /// Whether she can tell where `mtmp` is.
    // C: part of steed.c mount_steed
    fn mount_in_view(&self, mtmp: ActorId) -> bool {
        let m = &self.arena.actors[mtmp].mon;
        let posing = matches!(m.m_ap_type, MApType::Furniture | MApType::Object);
        !(self.blind() && !self.blind_telepat() || m.mundetected || posing)
    }

    /// Whether nothing keeps her from climbing on `mtmp`, of which `at` is
    /// the part she chose.
    // C: part of steed.c mount_steed
    fn reaches_the_back(&mut self, mtmp: ActorId, at: Coord, events: &mut Vec<GameEvent>) -> bool {
        let head = self.arena.actors[mtmp].coord;
        if self.mdat(mtmp).and_then(|d| d.id) == Some(M::LONG_WORM) && at != head {
            // test_move is for a step to its head
            let who = a_monnam(&self.monster_view(mtmp), self.locale);
            self.mount_says(MountLine::LetAloneTail(&who), events);
            return false;
        }
        let stuck = self.plight.uswallow || self.plight.ustuck.is_some() || self.plight.utrap != 0;
        let u = self.hero_coord();
        let way = (head.x as i32 - u.x as i32, head.y as i32 - u.y as i32);
        if !stuck && !self.punished() && self.test_move(u, way, TEST_MOVE, events) {
            return true;
        }
        if self.punished() || !stuck {
            let leg = self.body_part(self.player_id, Part::Leg);
            self.mount_says(MountLine::CannotSwing(leg), events);
        } else {
            self.mount_says(MountLine::StuckHere, events);
        }
        false
    }

    /// Whether `mtmp`, which wears a saddle, lets her on.
    // C: part of steed.c mount_steed
    fn steed_is_willing(&mut self, mtmp: ActorId, events: &mut Vec<GameEvent>) -> bool {
        let loc = self.locale;
        let who = mon_nam(&self.monster_view(mtmp), loc);
        let petrifies = self.mdat(mtmp).is_some_and(touch_petrifies);
        if petrifies && !self.stone_resistance() {
            self.saddle_says(SaddleLine::Touch(&who), events);
            let what = an(self.pmname_of(mtmp));
            self.instapetrify(&format!("attempting to ride {what}"), events);
            if self.ending.game.is_some() {
                return false;
            }
        }
        let m = &self.arena.actors[mtmp];
        let (at, tame) = (m.coord, m.tameness);
        if tame == 0 || m.mon.isminion {
            self.saddle_says(SaddleLine::WouldMind(&who), events);
            return false;
        }
        if m.mon.mtrapped {
            let trap = self.level.traps.get(&at).map(|t| t.trap_type);
            let (he, trap) = (self.mhe(mtmp), an(trap.map_or("", trapname)));
            self.mount_says(MountLine::Trapped(&who, he, &trap), events);
            return false;
        }
        if !self.role_is(RoleId::Knight) {
            self.set_mtame(mtmp, tame - 1);
            if tame == 1 {
                self.no_longer_tame(mtmp, events);
                return false;
            }
        }
        let swims = self.mdat(mtmp).is_some_and(is_swimmer);
        if self.plight.uinwater && !swims {
            self.mount_says(MountLine::UnderWater, events);
            return false;
        }
        if !self.can_saddle(mtmp) || !self.can_ride(mtmp) {
            self.mount_says(MountLine::NoSuchCreature, events);
            return false;
        }
        true
    }

    /// "It resists!", for good.
    // C: part of steed.c mount_steed
    fn no_longer_tame(&mut self, mtmp: ActorId, events: &mut Vec<GameEvent>) {
        let who = monnam_cap(&self.monster_view(mtmp), self.locale);
        let leash = self.arena.actors[mtmp].mon.mleashed;
        self.saddle_says(SaddleLine::Resists { who: &who, leash }, events);
        if leash {
            self.m_unleash(mtmp, false, events);
        }
    }

    /// Whether she does not get up: out of reach, in stiff armor, or by a slip.
    // C: part of steed.c mount_steed
    fn slips_off(&mut self, mtmp: ActorId, saddle: ItemId, events: &mut Vec<GameEvent>) -> bool {
        let loc = self.locale;
        let who = mon_nam(&self.monster_view(mtmp), loc);
        if !self.steed_in_air(mtmp) && self.levitation() && !self.lev_at_will() {
            self.mount_says(MountLine::CannotReach(&who), events);
            return true;
        }
        let stiff = |o: &ItemId| self.is_metallic(*o) && self.greatest_erosion(*o) != 0;
        if let Some(uarm) = self.worn.uarm.filter(stiff) {
            let rusty = self.arena.items[uarm].erosion != 0;
            self.mount_says(MountLine::StiffArmor { rusty, who: &who }, events);
            return true;
        }
        let clumsy = self.confusion()
            || self.fumbling()
            || self.h_or_e(Prop::Glib)
            || self.wounded_legs()
            || self.is_cursed(saddle)
            || self.arena.items[saddle].obj.greased;
        let odds = self.hero_level() + self.arena.actors[mtmp].tameness;
        if !clumsy && odds >= self.rnd(RIDER_ROLL) {
            return false;
        }
        let view = self.monster_view(mtmp);
        if self.levitation() {
            self.mount_says(MountLine::SlipsAway(&monnam_cap(&view, loc)), events);
            return true;
        }
        self.mount_says(MountLine::Slip(&who), events);
        // "a saddled mumak" or "a saddled pony called Dobbin"
        let suppress = SUPPRESS_IT | SUPPRESS_INVISIBLE | SUPPRESS_HALLUCINATION;
        let en = nethacked_i18n::Locale::En;
        let what = x_monnam(&view, Article::A, None, suppress, true, en);
        let dmg = maybe_half_phys(self.rn1(5, 10), self.half_physical_damage());
        let killer = Killer::bare(format!("slipped while mounting {what}"));
        self.losehp(dmg, killer, events);
        true
    }

    /// Whether `mtmp` is `is_floater` or `is_flyer`.
    fn steed_in_air(&self, mtmp: ActorId) -> bool {
        (self.mdat(mtmp)).is_some_and(|d| is_floater(d) || is_flyer(d))
    }

    /// She is up.
    // C: part of steed.c mount_steed
    fn sits_up(&mut self, mtmp: ActorId, events: &mut Vec<GameEvent>) {
        let (view, loc) = (self.monster_view(mtmp), self.locale);
        let who = mon_nam(&view, loc);
        if self.levitation() && !self.steed_in_air(mtmp) {
            // must have Lev_at_will at this point
            self.mount_says(MountLine::FloatsUp(&monnam_cap(&view, loc)), events);
        }
        self.mount_says(MountLine::Mounted(&who), events);
        if self.flying() {
            self.mount_says(MountLine::TakeFlight(&who), events);
        }
        // setuwep handles polearms differently when you're mounted
        if self.wields_pole() {
            self.marks.unweapon = false;
        }
        let was_stealthy = self.stealth();
        self.hero.mount = Some(MountState { steed_id: mtmp });
        self.steed_vs_stealth();
        if was_stealthy && !self.stealth() {
            self.mount_says(MountLine::NotStealthy, events);
        }
        let to = self.arena.actors[mtmp].coord;
        self.teleds_drag(to, events);
    }

    /// C `uwep && is_pole(uwep)`.
    pub(super) fn wields_pole(&self) -> bool {
        let uwep = self.uwep().and_then(|w| self.weapon_obj(w));
        uwep.is_some_and(|w| is_pole(&w))
    }
}
