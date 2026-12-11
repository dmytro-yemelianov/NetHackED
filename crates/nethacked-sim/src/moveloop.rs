//! The hero's side of C's turn loop (allmain.c moveloop_core): the steps
//! that run once per turn after the turn counter moves, and those that run
//! once per hero action after the turns it took. The monsters' side stays
//! in `turns.rs`.

use nethacked_core::inventory::EncumbranceTier as Cap;
use nethacked_i18n::Messages;
use serde::{Deserialize, Serialize};

use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::progress::MAXULEV;
use crate::world::{say, SimulationWorld};

/// The context of C's turn loop that the hero's steps read.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MoveLoop {
    /// C `svc.context.seer_turn`: the turn random clairvoyance is next due.
    pub seer_turn: u64,
    /// C `gm.multi` while positive: the repeats a count has left. The caller
    /// of a counted command sets it; `interrupt_multi` clears it.
    pub multi: u32,
    /// C `iflags.debug_mongen`: no random monsters (oracle traces; off in play).
    pub debug_mongen: bool,
    /// C `iflags.debug_hunger`: no hunger (oracle traces; off in play).
    pub debug_hunger: bool,
    /// C `go.occupation` and its `occtxt`.
    pub occupation: Option<crate::occupation::Occupation>,
    /// C `svc.context.victual`: the meal under way or left off.
    pub victual: crate::eat::Victual,
    /// `stop_occupation` or `nomul(0)` ran during the last step.
    pub interrupted: bool,
    /// C `gn.nomovemsg` is `You_can_move_again` for the helplessness under
    /// way (`fall_asleep(n, FALSE)`), not "You wake up.".
    pub can_move_again: bool,
    /// C `gn.nomovemsg` when life saving or fainting set it.
    pub nomovemsg: Option<crate::helpless::NoMoveMsg>,
    /// C `gm.multi_reason` when life saving, fainting or sleep set it.
    pub multi_reason: Option<crate::helpless::MultiReason>,
    /// C `u.uhs == FAINTED`: fainted from hunger, until `unfaint`.
    pub fainted: bool,
    /// C `u.uhs == STARVED`: starved to death, until life saving's
    /// `init_uhunger`.
    pub starved: bool,
    /// C `newuhs`'s `save_hs` while `saved_hs`: the hunger state a meal
    /// began in, compared at its end.
    pub save_hs: Option<nethacked_core::HungerState>,
    /// C `u.usleep != 0`: put to sleep (`fall_asleep`), until `unmul`.
    pub usleep: bool,
}

impl SimulationWorld {
    /// C `moveloop_preamble` for a new game: the first random clairvoyance
    /// is due on turn `rnd(30)`.
    // C: allmain.c moveloop_preamble
    pub(crate) fn moveloop_preamble(&mut self) {
        self.moveloop.seer_turn = u64::from(self.rnd(30));
    }

    /// C `moveloop_core` once per turn after `nh_timeout`, the hero's side,
    /// in C's order: the prayer timeout, `regen_hp`, `overexert_hp`,
    /// `regen_pw`, `gethungry`, `exerchk` and the engraving wipe. `wtcap` is
    /// the burden after the monsters moved. Stops when the game ends.
    // C: allmain.c moveloop_core
    pub(crate) fn hero_turn(&mut self, wtcap: Cap, moved: bool, events: &mut Vec<GameEvent>) {
        let timeout = &mut self.divine_state.prayer_timeout;
        *timeout = nethacked_core::religion::tick_prayer_timeout(*timeout);
        self.regen_hp(wtcap, moved, events);
        if wtcap > Cap::Stressed && moved {
            let period = if wtcap < Cap::Overtaxed { 30 } else { 10 };
            if self.scheduler.turn % period == 0 {
                self.overexert_hp(events);
            }
        }
        self.regen_pw(wtcap, events);
        self.gethungry(events);
        if self.ending.game.is_some() {
            return;
        }
        events.extend(self.exerchk());
        let dex = self.acurr(Attr::Dex).max(0) as u32;
        if self.rn2(40 + dex * 3) == 0 {
            let cnt = self.rnd(3);
            events.extend(self.u_wipe_engr(cnt));
        }
    }

    /// C `moveloop_core` once per hero action, after the turns it took: the
    /// burden report, then the timer of random clairvoyance (its vicinity
    /// map needs Clairvoyant or the Amulet, which Rust does not have yet).
    // C: allmain.c moveloop_core
    pub(crate) fn after_hero_turns(&mut self, events: &mut Vec<GameEvent>) {
        self.encumber_msg(events);
        if self.scheduler.turn >= self.moveloop.seer_turn {
            self.moveloop.seer_turn = self.scheduler.turn + self.rn1(31, 15) as u64;
        }
    }

    /// C `regen_hp`: below full HP, unless the hero moved while Stressed or
    /// worse, `ulevel + Con > rn2(100)` heals one point; a polymorphed hero
    /// heals one point every 20 turns. Regeneration, sleep and an eel out
    /// of water are not modelled.
    // C: allmain.c regen_hp
    pub(crate) fn regen_hp(&mut self, wtcap: Cap, moved: bool, events: &mut Vec<GameEvent>) {
        let encumbrance_ok = wtcap < Cap::Stressed || !moved;
        let Some(hero) = self.arena.actors.get(self.player_id) else {
            return;
        };
        if hero.is_dead || hero.hp == 0 || hero.hp >= hero.max_hp || !encumbrance_ok {
            return;
        }
        let heal = if self.hero.polymorph.is_some() {
            u32::from(self.scheduler.turn % 20 == 0)
        } else {
            let (level, con) = (hero.level, self.acurr(Attr::Con));
            crate::turns::natural_hp_heal(level, con, |bound| self.rn2(bound))
        };
        if heal == 0 {
            return;
        }
        let hero = &mut self.arena.actors[self.player_id];
        hero.hp = (hero.hp + heal).min(hero.max_hp);
        if hero.hp == hero.max_hp {
            self.interrupt_multi(Messages::full_health(self.locale), events);
        }
    }

    /// C `regen_pw`: below full Pw and not Stressed or worse, every
    /// `(MAXULEV + 8 - ulevel) * (Wizard ? 3 : 4) / 6` turns the hero gains
    /// `rn1((Wis + Int) / 15 + 1, 1)`. Energy regeneration and magical
    /// breathing are not modelled.
    // C: allmain.c regen_pw
    fn regen_pw(&mut self, wtcap: Cap, events: &mut Vec<GameEvent>) {
        let level = self.arena.actors.get(self.player_id).map_or(1, |p| p.level);
        let wizard = self.role_name.eq_ignore_ascii_case("wizard");
        let period = u64::from((MAXULEV + 8 - level.min(MAXULEV)) * if wizard { 3 } else { 4 } / 6);
        let due = wtcap < Cap::Stressed && self.scheduler.turn % period == 0;
        if self.player_pw >= self.player_max_pw || !due {
            return;
        }
        let upper = (self.acurr(Attr::Wis) + self.acurr(Attr::Int)) / 15 + 1;
        let gain = self.rn1(upper.max(1) as u32, 1) as u32;
        self.player_pw = (self.player_pw + gain).min(self.player_max_pw);
        if self.player_pw == self.player_max_pw {
            self.interrupt_multi(Messages::full_of_energy(self.locale), events);
        }
    }

    /// C `overexert_hp`: one hit point, or at 1 HP the hero passes out for
    /// ten turns.
    // C: hack.c overexert_hp
    fn overexert_hp(&mut self, events: &mut Vec<GameEvent>) {
        let Some(hero) = self.arena.actors.get_mut(self.player_id) else {
            return;
        };
        if hero.hp > 1 {
            hero.hp -= 1;
            return;
        }
        say(events, Messages::pass_out_from_exertion(self.locale));
        self.exercise(Attr::Con, false, events);
        self.fall_asleep(10, false, events);
    }

    /// The line the hero comes round with (C `gn.nomovemsg`), forgotten
    /// once the helplessness ends this turn.
    pub(crate) fn wake_line(&mut self) -> &'static str {
        let can_move = self.moveloop.can_move_again;
        if self.hero.afflictions.transient.helpless <= 1 {
            self.moveloop.can_move_again = false;
        }
        match self.moveloop.nomovemsg {
            Some(msg) => msg.text(self.locale),
            None if can_move => Messages::can_move_again(self.locale),
            None => "You wake up.",
        }
    }

    /// C `interrupt_multi`: a running count stops (`nomul(0)`), with `msg`.
    // C: allmain.c interrupt_multi
    fn interrupt_multi(&mut self, msg: &str, events: &mut Vec<GameEvent>) {
        if self.moveloop.multi > 0 {
            self.nomul();
            say(events, msg);
        }
    }
}
