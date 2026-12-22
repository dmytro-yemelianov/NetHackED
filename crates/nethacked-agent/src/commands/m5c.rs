//! The talk, rush, travel and bill actions (`mcp::M5C_STEP_ACTIONS`).

use nethacked_sim::{ActionAst, RunMode};

use super::{required_dir, target_coord, ActionArgs};
use crate::{command_for_name, Command};

/// `n` is one of the names of `M5C_STEP_ACTIONS`.
pub(super) fn parse(n: &str, args: &ActionArgs) -> Result<ActionAst, String> {
    Ok(match n {
        "chat" => ActionAst::Chat(required_dir(args)?),
        "run" => ActionAst::Run(required_dir(args)?, RunMode::Run),
        "rush" => ActionAst::Run(required_dir(args)?, RunMode::Rush),
        "travel" => ActionAst::Travel(target_coord(args)?),
        "retravel" => ActionAst::Retravel,
        "inventorybill" => ActionAst::InventoryBill,
        // The rest of the list is C's `run<dir>` names.
        _ => match command_for_name(n) {
            Some(Command::ShiftMove(dir)) => ActionAst::Run(dir, RunMode::Shift),
            _ => return Err(format!("unknown action '{n}'")),
        },
    })
}
