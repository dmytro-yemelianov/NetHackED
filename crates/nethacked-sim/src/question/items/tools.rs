//! Where the answer of a question of a tool or of `#monster` goes.

use nethacked_core::Reply;
use nethacked_types::Coord;

use super::{ItemsAsk, ItemsQuestion};
use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// `false`: C asks again.
    pub(super) fn give_tool_answer(
        &mut self,
        q: &ItemsQuestion,
        reply: &Reply,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        use ItemsAsk as A;
        let (yes, at) = (*reply == Reply::Yes, square_of(reply));
        match &q.ask {
            A::GreaseWhat { can } => return self.grease_picked(*can, reply, events),
            A::StoneWhat { stone } => return self.stone_picked(*stone, reply, events),
            A::JellyWhat { jelly, split_from } => {
                return self.jelly_picked(*jelly, *split_from, reply, events)
            }
            A::TrapContinue { trap, chance } => self.trap_continued(*trap, *chance, yes, events),
            A::WieldOpener { opener } => {
                if yes {
                    self.wield_opener(*opener, events);
                }
            }
            A::HideOrWeb => return self.hide_or_web(reply, events),
            A::GazeAt { target, rest } => self.gaze_answered(*target, rest, yes, events),
            A::RemoveSaddle { mon } => self.loot_mon_answered(*mon, reply, events),
            A::PoleWhere { pole, .. } => self.pole_aimed(*pole, at, events),
            A::GrappleWhere { hook, .. } => self.grapple_aimed(*hook, at, events),
            A::GrappleMenu { hook, at, tohit } => {
                let choice = match reply {
                    Reply::Picks(picks) => picks.first().map(|p| p.0),
                    _ => None,
                };
                self.grapple_chosen(*hook, *at, *tohit, choice, events);
            }
            _ => {} // `give_answer` takes the others
        }
        true
    }
}

fn square_of(reply: &Reply) -> Option<Coord> {
    match reply {
        Reply::Position(at) => Some(*at),
        _ => None,
    }
}
