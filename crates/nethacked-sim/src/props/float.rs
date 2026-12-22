//! Levitation's start and end, C trap.c `float_up` and `float_down` (the
//! hero's part; traps, water and lava below move on with M6), and the
//! levitating hero's `>` (C do.c `dodown`).

use nethacked_arena::ActorId;
use nethacked_core::energy::NORMAL_SPEED;
use nethacked_data::mondata::is_animal;
use nethacked_data::props::intrinsic::{I_SPECIAL, TIMEOUT};
use nethacked_data::symbols::cmap::S_dnstair;
use nethacked_data::{map_glyph, Prop};
use nethacked_i18n::Messages;
use nethacked_types::Tile;

use crate::events::GameEvent;
use crate::mdeath::sticks;
use crate::pets::is_room;
use crate::sight::UTrapType;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `float_up()`: the hero starts to levitate.
    // C: trap.c float_up
    pub(crate) fn float_up(&mut self, events: &mut Vec<GameEvent>) {
        // not modelled: disp.botl (the frontends draw each step)
        // not modelled: u.uinwater's spoteffects (W1); the
        // Plane of Air's "You gain control over your movements." (M6c)
        if self.plight.utrap != 0 {
            self.float_up_held(events);
        } else if let Some(mon) = self.engulfer() {
            self.float_up_inside(mon, events);
        } else {
            let text = Messages::start_to_float(self.hallucination(), self.locale);
            say(events, text);
        }
        // not modelled: u.usteed, the steed floats or throws the hero (M7)
        if self.flying() {
            say(events, Messages::flight_uncontrolled(self.locale));
        }
        self.float_vs_flight();
        self.encumber_msg(events);
    }

    /// `float_up` of a hero in a trap: she leaves a pit, any other holds her
    /// (C's `float_vs_flight` blocks the levitation then). C compares
    /// `utraptype` with the trap type `WEB`, not with `TT_WEB`: a web has the
    /// line of the bear trap.
    // not modelled: body_part(LEG) of a changed hero (M7)
    // C: trap.c float_up
    fn float_up_held(&mut self, events: &mut Vec<GameEvent>) {
        let (here, locale) = (self.hero_coord(), self.locale);
        match self.plight.utraptype {
            UTrapType::Pit => {
                self.reset_utrap(false, events);
                say(events, Messages::float_out_of_the_pit(locale));
                self.vision.full_recalc = true; // vision limits change
                self.fill_pit(here, events);
            }
            UTrapType::Lava | UTrapType::InFloor => {
                say(events, Messages::body_pulls_upward(locale));
            }
            UTrapType::BuriedBall => {
                let cc = self.buried_ball(here).map_or(here, |(_, cc)| cc);
                let floor = is_room(self.level.get_tile(cc));
                say(events, Messages::lighter_but_chained(floor, locale));
            }
            _ => say(events, Messages::float_up_slightly(locale)),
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
        if self.uprop(Prop::Levitation).blocked != 0 {
            self.float_vs_flight();
            // not modelled: u.utrap, "You are no longer trying to float up
            // from the %s." (M6)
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
        // not modelled: Punished, the ball's pool or pit (M7)
        if !self.flying() {
            self.float_down_lets_go(events);
        }
        // not modelled: drown() and lava_effects() below (M6)
        self.float_down_landing(emask, events);
        self.encumber_msg(events);
        // not modelled: the trap below (dotrap) and pickup(1) (M6)
        true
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
        // not modelled: the Planes of Air and Water (M6)
        if emask & nethacked_data::WornMask::W_SADDLE.bits() != 0 {
            return;
        }
        let here = self.hero_coord();
        // not modelled: a Sokoban trap's fall, "You fall over." and
        // losehp(rnd(2), "dangerous winds") (M6); a flying steed (M7)
        if self.hallucination() {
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
        // not modelled: u_rooted, forms that cannot move (M7); stucksteed (M7)
        let w = self.uprop(Prop::Levitation);
        if w.intrinsic == 0 && w.extrinsic == 0 {
            return false;
        }
        let arti = nethacked_data::WornMask::W_ARTI.bits();
        if w.intrinsic & I_SPECIAL != 0 || w.extrinsic & arti != 0 {
            // not modelled: an artifact's invoked levitation, its age += rnz(100) (M7)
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
        let tile = self.level.get_tile(here);
        let mut stairs_down = matches!(
            tile,
            Tile::Stairs { up: false } | Tile::BranchStairs { up: false, .. }
        );
        // not modelled: ladders (M6)
        if self.uprop(Prop::Levitation).blocked == 0 && self.blind() {
            let remembered = self.remembered_glyph(here);
            stairs_down = stairs_down && remembered == Some(map_glyph(S_dnstair));
        }
        // not modelled: the Planes of Air and Water, "You are floating in
        // the %s." (M6); floating_above's "trapped in the %s" (M6)
        let what = if stairs_down {
            "stairs"
        } else {
            self.surface(here)
        };
        say(events, &Messages::floating_above(what, self.locale));
        true
    }
}
