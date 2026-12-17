//! Levitation's start and end, C trap.c `float_up` and `float_down` (the
//! hero's part; traps, water and lava below move on with M6), and the
//! levitating hero's `>` (C do.c `dodown`).

use nethacked_core::energy::NORMAL_SPEED;
use nethacked_data::props::intrinsic::{I_SPECIAL, TIMEOUT};
use nethacked_data::symbols::cmap::S_dnstair;
use nethacked_data::{map_glyph, Prop};
use nethacked_i18n::Messages;
use nethacked_types::Tile;

use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `float_up()`: the hero starts to levitate.
    // C: trap.c float_up
    pub(crate) fn float_up(&mut self, events: &mut Vec<GameEvent>) {
        // not modelled: disp.botl (the frontends draw each step)
        // not modelled: u.utrap, the pit, lava, floor, buried ball, web and
        // bear trap lines (M6); u.uinwater's spoteffects (M6); u.uswallow,
        // floating away from an engulfer (M5b); the Plane of Air's "You gain
        // control over your movements." (M6)
        let text = Messages::start_to_float(self.hallucination(), self.locale);
        say(events, text);
        // not modelled: u.usteed, the steed floats or throws the hero (M7)
        if self.flying() {
            say(events, Messages::flight_uncontrolled(self.locale));
        }
        self.float_vs_flight();
        self.encumber_msg(events);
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
        // not modelled: u.uswallow, "You float down, but you are still
        // engulfed." (M5b); Punished, the ball's pool or pit (M7); u.ustuck
        // let go (M5b); drown() and lava_effects() below (M6)
        self.float_down_landing(emask, events);
        self.encumber_msg(events);
        // not modelled: the trap below (dotrap) and pickup(1) (M6)
        true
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
