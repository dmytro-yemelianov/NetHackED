//! The line of a new monster the hero sees, "A jackal suddenly appears next
//! to you!" (makemon.c:1476-1505).

use nethacked_arena::MApType;
use nethacked_i18n::{monnam, Messages, Near};
use nethacked_types::BOLT_LIM;

use super::Birth;
use crate::events::GameEvent;
use crate::mon_types::MmFlags;
use crate::props::effects::dist2;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// Tells the hero of the new monster, and lets a threat interrupt her.
    // C: makemon.c makemon
    pub(super) fn appears(&mut self, birth: &Birth, events: &mut Vec<GameEvent>) {
        if self.in_mklev {
            return;
        }
        if !birth.mmflags.contains(MmFlags::NOMSG) {
            if let Some(text) = self.appears_line(birth) {
                self.norep(events, &text);
            }
        }
        if self.moveloop.occupation.is_some() {
            self.dochugw(birth.mon, false, events);
        }
    }

    /// The line, if she sees or senses the monster.
    // C: makemon.c makemon
    fn appears_line(&self, birth: &Birth) -> Option<String> {
        let m = &self.arena.actors[birth.mon];
        let itself = matches!(m.mon.m_ap_type, MApType::Nothing | MApType::Monster);
        let seen = self.canseemon(m);
        if !((seen && itself) || self.sensemon(m)) {
            return None;
        }
        let view = self.monster_view(birth.mon);
        let what = monnam::a_monnam(&view, self.locale);
        let exclaim =
            !birth.mmflags.contains(MmFlags::NOEXCLAM) || m.mon.m_ap_type == MApType::Monster;
        let distu = dist2(m.coord, self.hero_coord());
        let near = match distu {
            ..=2 => Near::NextToYou,
            d if d <= i64::from(BOLT_LIM * BOLT_LIM) => Near::CloseBy,
            _ => Near::Far,
        };
        Some(Messages::monster_appears(&what, exclaim, near, self.locale))
    }

    /// C `Norep(line)`: the line, unless it is the one shown last.
    // C: pline.c Norep
    pub(crate) fn norep(&self, events: &mut Vec<GameEvent>, text: &str) {
        let mut shown = events.iter().rev().chain(self.event_log.iter().rev());
        let last = shown.find_map(|e| match e {
            GameEvent::LogMessage { text } => Some(text),
            _ => None,
        });
        if last.is_none_or(|last| last != text) {
            say(events, text);
        }
    }
}
