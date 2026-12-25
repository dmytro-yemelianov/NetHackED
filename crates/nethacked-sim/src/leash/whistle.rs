//! The tin whistle and the magic whistle (C apply.c).

use nethacked_arena::{ActorId, ItemId, MApType};
use nethacked_i18n::{monnam, MagicSound, Messages, WhistleLine, Whistled};

use crate::attack_state::PlnMsg;
use crate::events::GameEvent;
use crate::mon_types::MTrap;
use crate::monmove::wants::can_blow;
use crate::mtravel::RLOC_MSG;
use crate::trap::parts::Part;
use crate::world::{say, SimulationWorld};

/// What a pet did that a magic whistle called.
enum Came {
    /// It stayed, or came and went unseen.
    Unnoticed,
    /// Its trap gave a line.
    Trapped,
    Shifted(String),
    Appeared(String),
    Disappeared(String),
}

impl SimulationWorld {
    fn whistle_says(&self, line: WhistleLine, events: &mut Vec<GameEvent>) {
        say(events, &Messages::whistle_line(line, self.locale));
    }

    /// C `use_whistle(obj)`: a tin whistle.
    // C: apply.c use_whistle
    pub(crate) fn use_whistle(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        let cursed = self.is_cursed(obj);
        if !self.youmonst_data().is_some_and(can_blow) {
            return self.whistle_says(WhistleLine::Incapable, events);
        }
        if self.plight.uinwater {
            let whistle = self.yname_observe(obj);
            return self.whistle_says(WhistleLine::Bubbles(&whistle), events);
        }
        if self.deaf() {
            let nose = self.body_part(self.player_id, Part::Nose);
            self.whistle_says(WhistleLine::Tickles(nose), events);
        } else {
            self.whistle_says(WhistleLine::Tin { shrill: cursed }, events);
        }
        self.wake_nearby(true, events);
        if cursed {
            self.vault_summon_gd();
        }
    }

    /// C `use_magic_whistle(obj)`.
    // C: apply.c use_magic_whistle
    pub(crate) fn use_magic_whistle(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        let (underwater, deaf) = (self.plight.uinwater, self.deaf());
        if !self.youmonst_data().is_some_and(can_blow) {
            self.whistle_says(WhistleLine::Incapable, events);
        } else if self.is_cursed(obj) && self.rn2(2) == 0 {
            self.whistle_says(WhistleLine::CursedMagic { underwater, deaf }, events);
            self.wake_nearby(true, events);
            if self.rn2(2) == 0 && !self.noteleport_level(self.player_id) {
                self.tele_to_rnd_pet(events);
            }
        } else {
            // it's magic!  it works underwater too (at a higher pitch)
            let sound = if self.hallucination() {
                MagicSound::Normal
            } else if underwater && !deaf {
                MagicSound::HighPitched
            } else {
                MagicSound::Strange
            };
            self.whistle_says(WhistleLine::Magic { sound, deaf }, events);
            self.magic_whistled(obj, events);
        }
    }

    /// C `magic_whistled(obj)`: her pets come next to her.
    // C: apply.c magic_whistled
    fn magic_whistled(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        let Some(otyp) = self.otyp(obj) else {
            return;
        };
        let already_discovered = self.oc_name_known(otyp);
        // stasis prevents magic-whistling
        if self.level.flags.stasis_until >= self.scheduler.turn as i64 {
            return;
        }
        let mut whistled = Whistled::default();
        let mut trapped = false;
        for mtmp in self.fmon() {
            // the steed is already at her place
            if self.deadmonster(mtmp) || !self.arena.actors[mtmp].is_tame || self.is_usteed(mtmp) {
                continue;
            }
            let (group, name) = match self.whistled_over(mtmp, already_discovered, events) {
                Came::Unnoticed => continue,
                Came::Trapped => {
                    trapped = true;
                    continue;
                }
                Came::Shifted(name) => (&mut whistled.shift, name),
                Came::Appeared(name) => (&mut whistled.appear, name),
                Came::Disappeared(name) => (&mut whistled.disappear, name),
            };
            group.0 += 1;
            if group.0 == 1 {
                group.1 = name;
            }
        }
        if already_discovered {
            // one line for them all, as rloc() gave none
            if let Some(line) = Messages::whistled_pets(&whistled, self.locale) {
                say(events, &line);
            }
        } else if trapped || whistled.shift.0 + whistled.appear.0 > 0 {
            // seeing pets only disappear does not tell what it is
            self.makeknown(otyp);
        }
    }

    /// One pet comes next to the hero, into whatever trap is there.
    // C: part of magic_whistled (apply.c)
    fn whistled_over(
        &mut self,
        mtmp: ActorId,
        already_discovered: bool,
        events: &mut Vec<GameEvent>,
    ) -> Came {
        let om = self.arena.actors[mtmp].coord;
        if std::mem::take(&mut self.arena.actors[mtmp].mon.mtrapped) {
            // no longer in previous trap (affects mintrap)
            self.fill_pit(om, events);
        }
        let oseen = self.canspotmon(&self.arena.actors[mtmp]);
        // the name before mnexto(); it might disappear
        let old_name = monnam::y_monnam(&self.monster_view(mtmp), self.locale);
        // a mimic must be revealed first because line of sight may change
        if self.arena.actors[mtmp].mon.m_ap_type != MApType::Nothing {
            self.seemimic(mtmp, events);
        }
        self.mnexto(mtmp, if already_discovered { 0 } else { RLOC_MSG }, events);
        if self.arena.actors[mtmp].coord == om {
            return Came::Unnoticed;
        }
        self.arena.actors[mtmp].mon.mundetected = false;
        // 'last_msg' becomes PLNMSG_UNKNOWN if the trap gives any line
        self.attack.last_msg = PlnMsg::Enum;
        let said = events.len();
        if self.mintrap(mtmp, 0, events) == MTrap::Killed {
            self.change_luck(-1);
        }
        let line = |e: &GameEvent| matches!(e, GameEvent::LogMessage { .. });
        if events[said..].iter().any(line) {
            self.attack.last_msg = PlnMsg::Unknown; // as C's pline sets it
        }
        if self.attack.last_msg != PlnMsg::Enum {
            return Came::Trapped;
        }
        // one that died in an unseen place is among those that disappeared
        let nseen = !self.deadmonster(mtmp) && self.canspotmon(&self.arena.actors[mtmp]);
        let name = || monnam::y_monnam(&self.monster_view(mtmp), self.locale);
        match (oseen, nseen) {
            (true, true) => Came::Shifted(name()),
            (false, true) => Came::Appeared(name()),
            (true, false) => Came::Disappeared(old_name),
            (false, false) => Came::Unnoticed,
        }
    }
}
