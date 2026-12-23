//! The `goto` of a stage: a level by C's name (`oracle`, `castle`, `minetn`,
//! `astral`, or a dungeon's name for its first level).

use crate::messages::step_messages;
use nethacked_sim::{normalize_wish_name, GameEvent, SimulationWorld};
use nethacked_types::BranchId;

/// The level `name` asks for, refused before anything changes. `staged` are
/// the names of the items the stage adds: the endgame needs the Amulet.
pub(crate) fn check_goto<'a>(
    w: &SimulationWorld,
    name: &str,
    mut staged: impl Iterator<Item = &'a str>,
) -> Result<(BranchId, usize), String> {
    let to = w
        .level_by_name(name)
        .ok_or_else(|| format!("unknown level '{name}'"))?;
    // typed: the item a client names in its stage JSON
    let amulet = |item: &str| normalize_wish_name(item).eq_ignore_ascii_case("Amulet of Yendor");
    if to.0 == BranchId::ElementalPlanes && !w.hero_has_amulet() && !staged.any(amulet) {
        return Err(format!("'{name}' needs the Amulet of Yendor"));
    }
    Ok(to)
}

/// Takes her there, after the rest of the stage. A refusal says the game's
/// own lines.
pub(crate) fn apply_goto(
    w: &mut SimulationWorld,
    to: (BranchId, usize),
    events: &mut Vec<GameEvent>,
) -> Result<(), String> {
    let from = events.len();
    if w.dev_goto(to, events) {
        return Ok(());
    }
    let said = step_messages(&events[from..], w.player_id, w.locale).join(" ");
    Err(match said.is_empty() {
        true => "the game did not let the hero arrive".into(),
        false => said,
    })
}
