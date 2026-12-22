//! Talking, running and travel, and the list of a shop's bill: the direction or the goal is
//! asked, the engine does the rest.

use nethacked_i18n::Messages;
use nethacked_sim::{ActionAst, RunMode};
use nethacked_types::Direction;

use super::{Arm, Command};
use crate::command::{ask_direction_of, refuse, Plan};
use crate::getobj::Answers;
use crate::look::ask_position;
use crate::session::AgentSession;

impl AgentSession {
    // C: cmd.c do_run, dotravel, doretravel; sounds.c dotalk; invent.c dotypeinv
    pub(crate) fn talk_or_travel(&self, cmd: Command, answers: &mut Answers) -> Arm {
        let loc = self.world().locale;
        let act = |action| Ok(Plan::Act(action));
        match cmd {
            // not modelled: C asks no direction on goods in a shop or when the hero cannot
            // speak, which the engine decides after it (M8)
            Command::Chat => {
                match ask_direction_of("chat", Messages::talk_to_whom(loc), answers)? {
                    Some(dir) => act(ActionAst::Chat(dir)),
                    None => Err(refuse("")),
                }
            }
            Command::Run | Command::Rush => {
                let (name, mode) = match cmd {
                    Command::Rush => ("rush", RunMode::Rush),
                    _ => ("run", RunMode::Run),
                };
                let text = Messages::in_what_direction(loc);
                match ask_direction_of(name, text, answers)? {
                    Some(Direction::Up | Direction::Down | Direction::None) | None => {
                        Err(refuse(""))
                    }
                    Some(dir) => act(ActionAst::Run(dir, mode)),
                }
            }
            Command::ShiftMove(dir) => act(ActionAst::Run(dir, RunMode::Shift)),
            Command::Travel => {
                let at = ask_position("travel", Messages::travel_prompt(loc), answers)?;
                act(ActionAst::Travel(at))
            }
            Command::Retravel => act(ActionAst::Retravel),
            _ => act(ActionAst::InventoryBill),
        }
    }
}
