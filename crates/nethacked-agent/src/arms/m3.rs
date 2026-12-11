//! The arms of M3's new commands, and the ring-finger question of `W` and
//! `P`. Until their slices land, the commands whose prompts and menus are
//! not built yet answer the engine's "not yet" line and take no time.

use nethacked_data::{ItemKindId as K, WornMask};
use nethacked_i18n::Messages;
use nethacked_sim::{ActionAst, SimulationWorld};
use nethacked_types::{Locale, RingHand};

use super::Arm;
use crate::command::{refuse, Answer, Command, Plan, Prompt, PromptKind, Reply};
use crate::filters::otyp;
use crate::getobj::Answers;
use crate::session::AgentSession;

impl AgentSession {
    /// The arm of an M3 command; any other command is not implemented.
    pub(super) fn m3_arm(&self, cmd: Command, answers: &mut Answers) -> Arm {
        let loc = self.world().locale;
        match cmd {
            // C: wield.c doswapweapon
            Command::Swap => Ok(Plan::Act(ActionAst::Swap)),
            // C: wield.c dotwoweapon
            Command::TwoWeapon => Ok(Plan::Act(ActionAst::TwoWeapon)),
            Command::TakeOffAll => self.take_off_all(answers),
            Command::SeeAll
            | Command::SeeWeapon
            | Command::SeeArmor
            | Command::SeeRings
            | Command::SeeAmulet
            | Command::SeeTools => self.see_worn(cmd, answers),
            // C: dothrow.c dothrow's prompts and weapon.c
            // enhance_weapon_skill's menu (A2).
            Command::Throw | Command::Enhance => Err(refuse(Messages::not_yet(loc))),
            _ => Err(refuse(Messages::not_implemented(loc))),
        }
    }
}

/// C `dowear`'s and `doputon`'s refusal before the prompt, when every slot
/// of armor and accessory is full. Not modelled: `verysmall` and `nohands`
/// forms, "Don't even bother." (M7).
// C: do_wear.c dowear, doputon
pub(super) fn all_slots_full(w: &SimulationWorld, cmd: &str) -> Option<String> {
    let worn = w.worn();
    let full = SLOTS.iter().all(|m| worn.slot(*m).is_some());
    let blindf = worn.slot(WornMask::W_TOOL)?;
    match (full, cmd) {
        (false, _) => None,
        (true, "wear") => Some(Messages::full_complement(w.locale).into()),
        (true, _) => {
            let lenses = otyp(w, blindf) == Some(K::LENSES);
            Some(Messages::puton_full(lenses, w.locale).into())
        }
    }
}

/// The slots `dowear` and `doputon` check, in C's order.
const SLOTS: [WornMask; 11] = [
    WornMask::W_ARM,
    WornMask::W_ARMU,
    WornMask::W_ARMC,
    WornMask::W_ARMH,
    WornMask::W_ARMS,
    WornMask::W_ARMG,
    WornMask::W_ARMF,
    WornMask::W_RINGL,
    WornMask::W_RINGR,
    WornMask::W_AMUL,
    WornMask::W_TOOL,
];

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
