//! C end.c `done`'s life-saving block and `savelife`.

use nethacked_i18n::Messages;

use super::{say, EndHow};
use crate::helpless::{MultiReason, NoMoveMsg};
use crate::progress::A_CON;
use crate::world::SimulationWorld;
use crate::GameEvent;

impl SimulationWorld {
    /// C `done`'s life-saving block (end.c): the messages, the amulet used
    /// up, Con down one (`adjattrib(A_CON, -1, TRUE)`), then `savelife`.
    pub(super) fn use_up_lifesaver(&mut self, how: EndHow, events: &mut Vec<GameEvent>) {
        let blind = self.blind();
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
    /// maximum of at least `max(level, 10)`, both forms when polymorphed,
    /// `init_uhunger` below 500 nutrition or after choking, and the hero
    /// helpless for the rest of the turn (`multi = -1`) with its
    /// `nomovemsg` and `multi_reason`. Not modelled: the sickness cure (no
    /// Sick, M7), `context.move = 0` and releasing a holder (no `u.ustuck`).
    fn savelife(&mut self, how: EndHow, events: &mut Vec<GameEvent>) {
        let givehp = 50 + 10 * (self.hero_attr(A_CON) / 2);
        let Some(p) = self.arena.actors.get_mut(self.player_id) else {
            return;
        };
        p.level = p.level.max(1);
        let h = &mut self.hero;
        if h.polymorph.is_none() {
            h.base_max_hp = i32::try_from(p.max_hp).unwrap_or(i32::MAX);
        }
        h.base_max_hp = h
            .base_max_hp
            .max(i32::try_from(p.level).unwrap_or(1).max(10));
        h.base_hp = h.base_max_hp.min(givehp);
        let (hp, max_hp) = match &mut h.polymorph {
            Some(poly) => {
                poly.hp = poly.max_hp.min(givehp);
                (poly.hp, poly.max_hp)
            }
            None => (h.base_hp, h.base_max_hp),
        };
        p.hp = hp.max(0) as u32;
        p.max_hp = max_hp.max(0) as u32;
        p.is_dead = false;
        if self.player_nutrition < 500 || how == EndHow::Choking {
            self.init_uhunger(events);
        }
        let why = if self.role_id == Some(nethacked_data::RoleId::Tourist) {
            MultiReason::ToyedWithByFate
        } else {
            MultiReason::CheatDeath
        };
        self.nomul_helpless(1, NoMoveMsg::Survived, why);
    }
}
