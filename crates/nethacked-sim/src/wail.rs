//! What a hero near her death is told (C hack.c `maybe_wail`).

use nethacked_data::props::intrinsic::INTRINSIC;
use nethacked_data::{Prop, RaceId, RoleId};
use nethacked_i18n::{Messages, Wail};

use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

/// C's `powers`: what a Wizard, a Valkyrie or an elf would lose.
// C: hack.c maybe_wail
const POWERS: [Prop; 12] = [
    Prop::Teleport,
    Prop::SeeInvis,
    Prop::PoisonRes,
    Prop::ColdRes,
    Prop::ShockRes,
    Prop::FireRes,
    Prop::SleepRes,
    Prop::DisintRes,
    Prop::TeleportControl,
    Prop::Stealth,
    Prop::Fast,
    Prop::Invis,
];

impl SimulationWorld {
    /// The end of `losehp`: `form` when the loss was her form's points. Few
    /// are left, and she is told so.
    // C: part of hack.c losehp
    pub(crate) fn wails_when_low(&mut self, form: bool, events: &mut Vec<GameEvent>) {
        let (hp, max) = if form {
            if !self.hero.upolyd() || !self.h_or_e(Prop::Unchanging) {
                return; // she is human again, or can be
            }
            let you = self.arena.actors.get(self.player_id);
            you.map_or((0, 0), |p| (p.hp as i32, p.max_hp as i32))
        } else {
            self.uhp()
        };
        if hp * 10 < max {
            self.maybe_wail(events);
        }
    }

    /// C `maybe_wail()`: at most once in 50 turns.
    // C: hack.c maybe_wail
    fn maybe_wail(&mut self, events: &mut Vec<GameEvent>) {
        let turn = self.scheduler.turn;
        if turn <= self.progress.wailmsg + 50 {
            return;
        }
        self.progress.wailmsg = turn;
        let last = self.uhp().0 == 1;
        let role = self.role_is_any(&[RoleId::Wizard, RoleId::Valkyrie]);
        if !role && self.hero_race != RaceId::Elf {
            let what = if last { Wail::Banshee } else { Wail::CwnAnnwn };
            if let Some(hears) = self.you_hear() {
                say(events, &Messages::wail(hears, what, self.locale));
            }
            return;
        }
        let has = |p: &&Prop| self.uprop(**p).intrinsic & INTRINSIC != 0;
        let what = if last {
            Wail::AboutToDie
        } else if POWERS.iter().filter(has).count() >= 4 {
            Wail::PowersLost
        } else {
            Wail::LifeForce
        };
        let who = if role { self.role_name() } else { "Elf" };
        say(events, &Messages::wail(who, what, self.locale));
    }
}

#[cfg(test)]
mod tests {
    use nethacked_data::RoleId;

    use crate::end::Killer;
    use crate::events::GameEvent;
    use crate::world::SimulationWorld;

    /// She loses one point and has `left` of 100.
    fn hurt(w: &mut SimulationWorld, left: u32) -> Vec<String> {
        let p = &mut w.arena.actors[w.player_id];
        (p.hp, p.max_hp) = (left + 1, 100);
        let mut events = Vec::new();
        w.losehp(1, Killer::by("strangulation"), &mut events);
        let line = |e: GameEvent| match e {
            GameEvent::LogMessage { text } => Some(text),
            _ => None,
        };
        events.into_iter().filter_map(line).collect()
    }

    // C: hack.c losehp and maybe_wail: below a tenth of her points, at most
    // once in 50 turns, by her role
    #[test]
    fn a_hero_near_death_is_told_so() {
        let mut w = SimulationWorld::new_with_seed(1);
        w.role_id = Some(RoleId::Tourist);
        w.scheduler.turn = 60;
        assert!(hurt(&mut w, 10).is_empty());
        assert_eq!(hurt(&mut w, 9), ["You hear the howling of the CwnAnnwn..."]);
        assert!(hurt(&mut w, 1).is_empty(), "once in 50 turns");
        w.scheduler.turn = 111;
        assert_eq!(hurt(&mut w, 1), ["You hear the wailing of the Banshee..."]);
        w.scheduler.turn = 200;
        w.role_id = Some(RoleId::Valkyrie);
        assert_eq!(hurt(&mut w, 1), ["Valkyrie is about to die."]);
    }
}
