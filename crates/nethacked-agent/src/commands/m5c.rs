//! The talk, travel and bill actions (`mcp::M5C_STEP_ACTIONS`).

use nethacked_sim::{ActionAst, RunMode};

use super::{required_dir, target_coord, ActionArgs};

/// `n` is one of the names of `M5C_STEP_ACTIONS`.
pub(super) fn parse(n: &str, args: &ActionArgs) -> Result<ActionAst, String> {
    Ok(match n {
        "chat" => ActionAst::Chat(required_dir(args)?),
        "run" => ActionAst::Run(required_dir(args)?, RunMode::Run),
        "travel" => ActionAst::Travel(target_coord(args)?),
        "retravel" => ActionAst::Retravel,
        _ => ActionAst::InventoryBill,
    })
}
