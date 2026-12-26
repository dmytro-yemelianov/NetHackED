//! Levitation's start and end, C trap.c `float_up` and `float_down` (the
//! hero's part, with what is below her), and the
//! levitating hero's `>` (C do.c `dodown`).

use nethacked_arena::ActorId;
use nethacked_core::energy::NORMAL_SPEED;
use nethacked_data::mondata::{is_animal, is_floater, is_flyer};
use nethacked_data::props::intrinsic::{I_SPECIAL, TIMEOUT};
use nethacked_data::symbols::cmap::{S_dnladder, S_dnstair};
use nethacked_data::{MonsterDef, Prop};
use nethacked_i18n::monnam::{mon_nam, monnam_cap};
use nethacked_i18n::{makeplural, LiquidLine, Messages, MountLine, RiderLine, SelfTouch, Sense};
use nethacked_types::TrapType;

use crate::end::Killer;
use crate::events::GameEvent;
use crate::mdeath::sticks;
use crate::mtrap::mintrapflags::NO_TRAP_FLAGS;
use crate::mtravel::is_pit;
use crate::pets::is_room;
use crate::sight::UTrapType;
use crate::steed::Dismount;
use crate::trap::parts::Part;
use crate::trap::pits::is_hole;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `float_up()`: the hero starts to levitate.
    // C: trap.c float_up
    pub(crate) fn float_up(&mut self, events: &mut Vec<GameEvent>) {
        // not modelled: disp.botl (the frontends draw each step)
        if self.plight.utrap != 0 {
            self.float_up_held(events);
        } else if self.plight.uinwater {
            self.spoteffects_here(true, events);
        } else if let Some(mon) = self.engulfer() {
            self.float_up_inside(mon, events);
        } else if !self.hallucination() && self.is_airlevel() {
            say(events, Messages::gain_control_of_movements(self.locale));
        } else {
            let text = Messages::start_to_float(self.hallucination(), self.locale);
            say(events, text);
        }
        self.steed_floats_up(events);
        if self.flying() {
            say(events, Messages::flight_uncontrolled(self.locale));
        }
        self.float_vs_flight();
        self.encumber_msg(events);
    }

    /// `float_up` of a rider: a steed that neither floats nor flies comes
    /// along by magic, or stays below.
    // C: part of trap.c float_up
    fn steed_floats_up(&mut self, events: &mut Vec<GameEvent>) {
        let airborne = |d: &MonsterDef| is_floater(d) || is_flyer(d);
        let steed = self.usteed();
        let Some(steed) = steed.filter(|&s| !self.mdat(s).is_some_and(airborne)) else {
            return;
        };
        let view = self.monster_view(steed);
        if self.lev_at_will() {
            let who = monnam_cap(&view, self.locale);
            say(
                events,
                &Messages::mount_line(MountLine::FloatsUp(&who), self.locale),
            );
        } else {
            let who = mon_nam(&view, self.locale);
            self.rider_says(RiderLine::CannotStayOn(&who), events);
            self.dismount_steed(Dismount::Generic, events);
        }
    }

    /// `float_up` of a hero in a trap: she leaves a pit, any other holds her
    /// (C's `float_vs_flight` blocks the levitation then). C compares
    /// `utraptype` with the trap type `WEB`, not with `TT_WEB`: a web has the
    /// line of the bear trap.
    // C: trap.c float_up
    fn float_up_held(&mut self, events: &mut Vec<GameEvent>) {
        let (here, locale) = (self.hero_coord(), self.locale);
        let leg = self.body_part(self.player_id, Part::Leg);
        match self.plight.utraptype {
            UTrapType::Pit => {
                self.reset_utrap(false, events);
                say(events, Messages::float_out_of_the_pit(locale));
                self.vision.full_recalc = true; // vision limits change
                self.fill_pit(here, events);
            }
            UTrapType::Lava | UTrapType::InFloor => {
                say(
                    events,
                    &Messages::body_pulls_upward(&makeplural(leg), locale),
                );
            }
            UTrapType::BuriedBall => {
                let cc = self.buried_ball(here).map_or(here, |(_, cc)| cc);
                let floor = is_room(self.level.get_tile(cc));
                say(events, &Messages::lighter_but_chained(floor, leg, locale));
            }
            _ => say(events, &Messages::float_up_slightly(leg, locale)),
        }
    }

    /// C `float_down(hmask, emask)`: the levitation from those sources ends
    /// and, unless the hero still levitates, she comes down. Returns C's 1
    /// when she did.
    // C: trap.c float_down
    pub(crate) fn float_down(
        &mut self,
        hmask: u32,
        emask: u32,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let w = self.hero_props.get_mut(Prop::Levitation);
        w.intrinsic &= !hmask;
        w.extrinsic &= !emask;
        if self.levitation() {
            return false;
        }
        let blocked = self.uprop(Prop::Levitation).blocked;
        if blocked != 0 {
            self.float_vs_flight();
            if blocked == I_SPECIAL && self.plight.utrap != 0 {
                let floor = match self.plight.utraptype {
                    UTrapType::BearTrap => "trap's jaws",
                    UTrapType::Web => "web",
                    UTrapType::BuriedBall => "chain",
                    UTrapType::Lava => "lava",
                    _ => "ground",
                };
                say(events, &Messages::no_longer_floats_up(floor, self.locale));
            }
            self.encumber_msg(events);
            return false;
        }
        self.nomul();
        if self.uprop(Prop::Flying).blocked != 0 {
            self.float_vs_flight();
            if self.flying() {
                say(events, Messages::now_flying(self.locale));
                self.encumber_msg(events);
                return true;
            }
        }
        if let Some(mon) = self.engulfer() {
            say(events, self.float_down_still(mon));
            self.encumber_msg(events);
            return true;
        }
        self.falls_after_ball(events);
        let mut no_msg = false;
        if !self.flying() {
            self.float_down_lets_go(events);
            no_msg = self.float_down_into_liquid(events);
        }
        if self.is_airlevel() {
            say(events, Messages::begin_to_tumble(self.locale));
        } else if self.is_waterlevel() && !no_msg {
            let you = Messages::you_sense(Sense::Feel, self.unaware(), false, self.locale);
            say(events, &Messages::feel_heavier(you, self.locale));
        } else if !self.plight.uinwater && !no_msg {
            self.float_down_landing(emask, events);
        }
        self.encumber_msg(events);
        self.float_down_meets(events);
        true
    }

    /// `float_down` of a punished hero whose ball lies in water, a pit or a
    /// hole: she comes down there, unless a monster is in it.
    // C: trap.c float_down
    fn falls_after_ball(&mut self, events: &mut Vec<GameEvent>) {
        let (Some(at), Some(chain)) = (self.ball_on_floor(), self.worn.uchain) else {
            return;
        };
        let trap = self.level.traps.get(&at).map(|t| t.trap_type);
        let drop = self.is_pool(at) || trap.is_some_and(|t| is_pit(t) || is_hole(t));
        if self.m_at(at).is_some() || !drop {
            return;
        }
        self.plight.set_u0(self.hero_coord());
        self.u_on_newpos(at);
        self.movobj(chain, at, events);
        self.vision.full_recalc = true; // in case the hero moved
    }

    /// `float_up` inside an engulfer: away from an animal's maw, or up into
    /// a vortex.
    // C: trap.c float_up
    fn float_up_inside(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        // FIXME: this isn't correct for trapper/lurker above
        if self.mdat(mon).is_some_and(is_animal) {
            let surface = self.surface(self.hero_coord());
            say(events, &Messages::float_away_from(surface, self.locale));
        } else {
            let view = self.monster_view(mon);
            say(events, &Messages::spiral_up_into(&view, self.locale));
        }
    }

    /// `float_down` over water or lava: she falls in. C's `no_msg`: the line
    /// of the landing would come too late.
    // C: trap.c float_down
    fn float_down_into_liquid(&mut self, events: &mut Vec<GameEvent>) -> bool {
        let mut no_msg = false;
        let dry = self.wwalking() || self.swimming() || self.plight.uinwater;
        if self.is_pool(self.hero_coord()) && !dry {
            no_msg = self.drown(events);
        }
        if self.level.get_tile(self.hero_coord()).is_lava() {
            self.lava_effects(events);
            no_msg = true;
        }
        no_msg
    }

    /// `float_down`'s end: the trap below takes her, and what lies there is
    /// picked up unless she left the level.
    // C: trap.c float_down
    fn float_down_meets(&mut self, events: &mut Vec<GameEvent>) {
        if self.drown_waits() {
            // not modelled: the second `pickup(1)` of trap.c:4177 after her answer (M8)
            return; // she looks around where the teleport puts her
        }
        let level = (self.current_branch, self.depth);
        let here = self.hero_coord();
        let springs = match self.level.traps.get(&here).map(|t| t.trap_type) {
            None | Some(TrapType::Statue) => false,
            Some(t) if is_hole(t) => self.can_fall_thru() && self.plight.ustuck.is_none(),
            Some(_) => true,
        };
        if springs && self.plight.utrap == 0 {
            self.dotrap(here, NO_TRAP_FLAGS, events);
        }
        let floor = !self.is_airlevel() && !self.is_waterlevel();
        if floor && !self.plight.uswallow && level == (self.current_branch, self.depth) {
            self.autopickup(events);
        }
    }

    /// `float_down` of a hero held, or who holds: the hold ends.
    // C: trap.c float_down
    fn float_down_lets_go(&mut self, events: &mut Vec<GameEvent>) {
        let Some(mon) = self.plight.ustuck.filter(|_| !self.plight.uswallow) else {
            return;
        };
        let view = self.monster_view(mon);
        let line = match self.youmonst_data().is_some_and(sticks) {
            true => Messages::cannot_maintain_hold(&view, self.locale),
            false => Messages::startled_lets_go(&view, self.locale),
        };
        say(events, &line);
        self.set_ustuck(None);
    }

    /// `float_down`'s landing line.
    fn float_down_landing(&mut self, emask: u32, events: &mut Vec<GameEvent>) {
        if emask & nethacked_data::WornMask::W_SADDLE.bits() != 0 {
            return;
        }
        let here = self.hero_coord();
        let airborne = |d: &MonsterDef| is_floater(d) || is_flyer(d);
        let steed = self.usteed().and_then(|s| self.mdat(s));
        let steed_flies = steed.is_some_and(airborne);
        if self.sokoban_rules() && self.level.traps.contains_key(&here) {
            // the air currents of Sokoban knock her off her feet
            let line = match self.hallucination() {
                true => LiquidLine::Crashed,
                false => LiquidLine::FallOver,
            };
            say(events, line.text(self.locale));
            let n = self.rnd(2) as i32;
            if self.losehp(n, Killer::by("dangerous winds"), events) {
                return;
            }
            if self.usteed().is_some() {
                self.dismount_steed(Dismount::Fell, events);
            }
            self.selftouch(SelfTouch::AsYouFall, events);
        } else if steed_flies {
            self.rider_says(RiderLine::SettlesInSaddle, events);
        } else if self.hallucination() {
            let pool = self.level.get_tile(here).is_pool();
            say(events, Messages::bummer_landed(pool, self.locale));
        } else {
            let surface = self.surface(here);
            say(events, &Messages::float_gently(surface, self.locale));
        }
    }

    /// C `dodown`'s levitation branch (do.c:1152-1202): a hero who may end
    /// her levitation comes down; one who floats is told so. True when `>`
    /// stops here (C's `ECMD_TIME` spends the move).
    // C: do.c dodown
    pub(crate) fn dodown_levitation(&mut self, events: &mut Vec<GameEvent>) -> bool {
        if self.stucksteed(true, events) {
            return true; // no time
        }
        let w = self.uprop(Prop::Levitation);
        if w.intrinsic == 0 && w.extrinsic == 0 {
            return false;
        }
        let arti = nethacked_data::WornMask::W_ARTI.bits();
        if w.intrinsic & I_SPECIAL != 0 || w.extrinsic & arti != 0 {
            self.invoked_levitation_tires();
            let landed = self.float_down(I_SPECIAL | TIMEOUT, arti, events);
            let w = self.uprop(Prop::Levitation);
            if !landed && w.intrinsic == 0 && w.extrinsic == 0 {
                say(events, Messages::latent_levitation_ceases(self.locale));
            }
            if landed || (w.intrinsic == 0 && w.extrinsic == 0) {
                self.scheduler.hero_act(NORMAL_SPEED);
                return true;
            }
        }
        let here = self.hero_coord();
        let mut stway = self.stairway_at(here).filter(|s| !s.up);
        if self.uprop(Prop::Levitation).blocked == 0 && self.blind() {
            let remembered = self.remembered_glyph(here);
            stway = stway.filter(|s| {
                let sym = if s.isladder { S_dnladder } else { S_dnstair };
                remembered == Some(self.cmap_glyph(sym))
            });
        }
        if self.is_airlevel() || self.is_waterlevel() {
            let place = match self.is_airlevel() {
                true => self.surface(here),
                false if self.is_pool(here) => "water",
                false => "bubble of air",
            };
            say(events, &Messages::floating_in(place, self.locale));
            return true;
        }
        let what = match stway {
            Some(s) if s.isladder => "ladder",
            Some(_) => "stairs",
            None => self.surface(here),
        };
        self.floating_above(what, events);
        true
    }
}
