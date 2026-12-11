//! The arms of M3's new commands, and the ring-finger question of `W` and
//! `P`. Until their slices land, the commands whose prompts and menus are
//! not built yet answer the engine's "not yet" line and take no time.

use nethacked_i18n::Messages;
use nethacked_sim::ActionAst;
use nethacked_types::{Locale, RingHand};

use super::Arm;
use crate::command::{refuse, Answer, Command, Plan, Prompt, PromptKind, Reply};
use crate::getobj::Answers;
use crate::session::AgentSession;

impl AgentSession {
    /// The arm of an M3 command; any other command is not implemented.
    pub(super) fn m3_arm(&self, cmd: Command) -> Arm {
        let loc = self.world().locale;
        match cmd {
            // C: wield.c doswapweapon
            Command::Swap => Ok(Plan::Act(ActionAst::Swap)),
            // C: wield.c dotwoweapon
            Command::TwoWeapon => Ok(Plan::Act(ActionAst::TwoWeapon)),
            // C: do_wear.c doddoremarm's menu and invent.c's dopr* pages
            // (A1); dothrow.c dothrow's prompts and weapon.c
            // enhance_weapon_skill's menu (A2).
            Command::TakeOffAll
            | Command::Throw
            | Command::Enhance
            | Command::SeeAll
            | Command::SeeWeapon
            | Command::SeeArmor
            | Command::SeeRings
            | Command::SeeAmulet
            | Command::SeeTools => Err(refuse(Messages::not_yet(loc))),
            _ => Err(refuse(Messages::not_implemented(loc))),
        }
    }
}

/// The ring hand, asked as C asks it when both ring fingers are free:
/// `yn_function` over `rightleftchars` ("rl") with no default. `l`/`L` and
/// `r`/`R` answer; another letter asks again; a cancel ends the command
/// with nothing said and no time (C `ECMD_OK`).
// C: do_wear.c accessory_or_armor_on
#[allow(clippy::result_large_err)]
pub(super) fn ring_hand(cmd: &str, loc: Locale, answers: &mut Answers) -> Result<RingHand, Reply> {
    loop {
        match answers.take() {
            None => {
                return Err(Reply::Ask(Prompt {
                    id: format!("yn_function:{cmd}"),
                    text: Messages::which_ring_finger(loc).into(),
                    kind: PromptKind::YesNo {
                        choices: "rl".into(),
                    },
                }))
            }
            Some(Answer::YesNo('l' | 'L')) => return Ok(RingHand::Left),
            Some(Answer::YesNo('r' | 'R')) => return Ok(RingHand::Right),
            Some(Answer::YesNo(_)) => {}
            Some(_) => return Err(refuse("")),
        }
    }
}
