//! C end.c `done`'s life-saving block and `savelife`.

use nethacked_data::props::intrinsic::TIMEOUT;
use nethacked_data::{ItemKindId as K, Prop};
use nethacked_i18n::Messages;

use super::{say, EndHow};
use crate::afflict::SICK_ALL;
use crate::helpless::{MultiReason, NoMoveMsg};
use crate::mdeath::sticks;
use crate::progress::A_CON;
use crate::sight::UTrapType;
use crate::world::SimulationWorld;
use crate::GameEvent;

impl SimulationWorld {
    /// C `done`'s life-saving block (end.c): the messages, the amulet made
    /// known and used up, Con down one (`adjattrib(A_CON, -1, TRUE)`),
    /// then `savelife`.
    // C: end.c done
    pub(super) fn use_up_lifesaver(&mut self, how: EndHow, events: &mut Vec<GameEvent>) {
        let blind = self.blind();
        // assumes that only one type of item confers LifeSaved property
        self.makeknown(K::AMULET_OF_LIFE_SAVING);
        for line in Messages::lifesaved(blind, how == EndHow::Choking, self.locale) {
            say(events, line);
        }
        if let Some(id) = self.uamul() {
            self.setnotworn(id);
            self.arena.destroy_item(id);
        }
        self.adjattrib_into(crate::attributes::Attr::Con, -1, 1, events);
        self.savelife(how, events);
    }

    /// C `savelife(how)` (end.c): HP back to `50 + 10 * (Con / 2)` within a
    /// maximum of at least `minuhpmax(10)`, both forms when polymorphed,
    /// `init_uhunger` below 500 nutrition or after choking, the last turn
    /// of a sickness cured, the hero helpless for the rest of the turn
    /// (`multi = -1`) with its `nomovemsg` and `multi_reason`, and out of
    /// her engulfer or holder.
    // not modelled: svc.context.move = 0 (no context.move; the moveloop, M8)
    // and u.ugrave_arise = NON_PM (bones, M8); disp.botl and curs_on_u
    // (display); endmultishot(FALSE) is the volley's (throw/volley.rs volley)
    // C: end.c savelife
    fn savelife(&mut self, how: EndHow, events: &mut Vec<GameEvent>) {
        let givehp = 50 + 10 * (self.hero_attr(A_CON) / 2);
        if let Some(p) = self.arena.actors.get_mut(self.player_id) {
            // life-drain/level-loss to experience level 0 kills without
            // actually reducing ulevel below 1, but include this for
            // bulletproofing
            p.level = p.level.max(1);
            p.is_dead = false;
        }
        let uhpmin = self.minuhpmax(10);
        if self.uhp().1 < uhpmin {
            self.setuhpmax(uhpmin, true);
        }
        let uhpmax = self.uhp().1;
        self.set_uhp(uhpmax.min(givehp), uhpmax);
        if let Some(poly) = &mut self.hero.polymorph {
            // Unchanging, or death which bypasses losing hit points
            poly.hp = poly.max_hp.min(givehp);
            let mh = poly.hp.max(0) as u32;
            self.arena.actors[self.player_id].hp = mh;
        }
        if self.player_nutrition < 500 || how == EndHow::Choking {
            self.init_uhunger(events);
        }
        // cure impending doom of sickness hero won't have time to fix
        if self.uprop(Prop::Sick).intrinsic & TIMEOUT == 1 {
            self.make_sick(0, None, false, SICK_ALL, events);
        }
        let why = if self.role_id == Some(nethacked_data::RoleId::Tourist) {
            MultiReason::ToyedWithByFate
        } else {
            MultiReason::CheatDeath
        };
        // can't move again during the current turn
        self.nomul_helpless(1, NoMoveMsg::Survived, why);
        if self.plight.utrap != 0 && self.plight.utraptype == UTrapType::Lava {
            // C reset_utrap(FALSE); not modelled: float_vs_flight (M6)
            (self.plight.utrap, self.plight.utraptype) = (0, UTrapType::None);
        }
        self.hero_props.get_mut(Prop::Unchanging).intrinsic = 0;
        self.savelife_frees(events);
    }

    /// The end of C `savelife`: a swallowed hero is expelled (which might
    /// drop her onto a trap that kills her all over again), a held one
    /// released.
    // C: end.c savelife
    fn savelife_frees(&mut self, events: &mut Vec<GameEvent>) {
        let Some(stuck) = self.plight.ustuck else {
            return;
        };
        if self.plight.uswallow {
            self.expels(stuck, None, true, events);
            return;
        }
        let view = self.monster_view(stuck);
        let line = match self.hero.polymorph.is_some() && self.youmonst_data().is_some_and(sticks) {
            true => Messages::you_release(&view, self.locale),
            false => Messages::savelife_releases_you(&view, self.locale),
        };
        say(events, &line);
        self.unstuck(stuck, events);
    }
}
