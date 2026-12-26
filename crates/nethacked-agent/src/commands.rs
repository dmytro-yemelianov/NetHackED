//! Shared action and character parsing for all frontends.

use nethacked_core::EngravingMedium;
use nethacked_data::{CharacterConfig, Gender};
use nethacked_sim::{ActionAst, Coord, Direction};
use nethacked_types::SlotId;
mod character;
pub(crate) mod m3;
pub(crate) mod m4;
mod m5c;
mod target;
use character::json_number;
pub use character::{action_args_from_json, parse_character, role_of};
pub(crate) use character::{choose_character, config_of};
#[cfg(not(target_arch = "wasm32"))]
pub(crate) use target::whole_square;

/// Energy used by the `zap` action.
pub const ZAP_ENERGY: u32 = 6;
/// Maximum wish length in characters.
pub const MAX_WISH_LEN: usize = 128;

/// Optional arguments accompanying an action name.
#[derive(Debug, Default, Clone)]
pub struct ActionArgs {
    pub index: Option<usize>,
    pub expected_item: Option<SlotId>,
    pub direction: Option<String>,
    pub target: Option<(usize, usize)>,
    pub text: Option<String>,
    pub player: Option<Coord>,
}

/// Parse a compass direction name or vi-key.
pub fn parse_direction(s: &str) -> Option<Direction> {
    match s.to_lowercase().as_str() {
        "north" | "k" => Some(Direction::North),
        "south" | "j" => Some(Direction::South),
        "east" | "l" => Some(Direction::East),
        "west" | "h" => Some(Direction::West),
        "northeast" | "u" => Some(Direction::NorthEast),
        "northwest" | "y" => Some(Direction::NorthWest),
        "southeast" | "n" => Some(Direction::SouthEast),
        "southwest" | "b" => Some(Direction::SouthWest),
        _ => None,
    }
}

fn dir_arg(s: &str) -> Result<Direction, String> {
    parse_direction(s).ok_or_else(|| format!("invalid direction '{s}'"))
}

fn required_dir(args: &ActionArgs) -> Result<Direction, String> {
    match &args.direction {
        Some(s) => dir_arg(s),
        None => Err("requires a direction".to_string()),
    }
}

fn compass_or(args: &ActionArgs, default: Direction) -> Result<Direction, String> {
    match &args.direction {
        Some(s) => dir_arg(s),
        None => Ok(default),
    }
}

fn step_from_player(args: &ActionArgs, dir: Direction) -> Result<Coord, String> {
    args.player
        .ok_or_else(|| "requires player position".to_string())?
        .step(dir)
        .ok_or_else(|| "target off the map".to_string())
}

fn target_coord(args: &ActionArgs) -> Result<Coord, String> {
    if let Some((x, y)) = args.target {
        return Coord::new(x, y).ok_or_else(|| "target off the map".to_string());
    }
    let dir = match &args.direction {
        Some(s) => dir_arg(s)?,
        None => return Err("requires a target or a direction".to_string()),
    };
    step_from_player(args, dir)
}

// C: potion.c dodip. `text` is the object's index, "-" for her hands, or
// "object:potion" to dip into a carried potion; "object:here" or the index
// alone is the fountain, sink or pool underfoot.
fn parse_dip(args: &ActionArgs) -> Result<ActionAst, String> {
    let index = |s: &str| {
        s.parse::<usize>()
            .map_err(|_| format!("invalid dip item index '{s}'"))
    };
    let (item_index, potion) = match &args.text {
        Some(text) => {
            let (item, into) = text.trim().split_once(':').unwrap_or((text.trim(), "here"));
            let item = match item.trim() {
                "-" => None,
                item => Some(index(item)?),
            };
            let potion = match into.trim() {
                "here" => None,
                potion => Some(index(potion)?),
            };
            (item, potion)
        }
        None => (Some(args.index.ok_or("dip requires index or text")?), None),
    };
    Ok(ActionAst::Dip { item_index, potion })
}

// C: spell.c spelleffects, apply.c dojump and do_break_wand, pray.c doturn and
// dosacrifice, engrave.c doengrave
fn magic_action(name: &str, args: &ActionArgs) -> Option<Result<ActionAst, String>> {
    let index = || args.index.ok_or_else(|| format!("{name} requires index"));
    // typed: a command name a client gives
    Some(match name {
        "cast_at" => target_coord(args).map(|at| ActionAst::CastAt {
            spell_index: args.index.unwrap_or(0),
            at,
        }),
        "cast_ask" => index().map(ActionAst::CastAsk),
        "turn" => Ok(ActionAst::TurnUndead),
        "jump" => Ok(ActionAst::Jump),
        "monster" => Ok(ActionAst::Monster),
        "ride" => (args.direction.as_deref().map(dir_arg).transpose()).map(ActionAst::Ride),
        "invoke" => index().map(ActionAst::Invoke),
        "eat_here" => Ok(ActionAst::EatHere),
        "tin_here" => Ok(ActionAst::TinHere),
        "terrain" => Ok(ActionAst::Terrain),
        "genocided" => Ok(ActionAst::ListGenocided),
        "spells" => Ok(ActionAst::KnownSpells),
        "offer" => Ok(ActionAst::OfferHere),
        "engrave_with" => index().map(|item_index| ActionAst::EngraveWith {
            item_index,
            text: args.text.clone().unwrap_or_default(),
        }),
        "break_wand" => index().map(ActionAst::BreakWand),
        _ => return None,
    })
}

/// The actions of one carried item, `idx`.
fn item_action(n: &str, index: Option<usize>) -> Option<ActionAst> {
    let idx = index.unwrap_or(0);
    Some(match n {
        "drop" => ActionAst::Drop(idx),
        "wield" => ActionAst::Wield(idx),
        "wear" => ActionAst::Wear(idx),
        "remove" => ActionAst::Remove(idx),
        // no item: the fountain or the sink underfoot
        "quaff" => ActionAst::Quaff(index),
        "read" => ActionAst::Read(idx),
        "eat" => ActionAst::Eat(idx),
        "sacrifice" => ActionAst::Sacrifice(idx),
        "rub" => ActionAst::Rub(idx),
        "apply" | "light" => ActionAst::Apply(idx),
        _ => return None,
    })
}

fn cancel_zap_selection(args: &ActionArgs) -> Result<ActionAst, String> {
    if args.index.is_some()
        || args.expected_item.is_some()
        || args.direction.is_some()
        || args.target.is_some()
        || args.text.is_some()
    {
        return Err("cancel_zap_selection takes no arguments".into());
    }
    Ok(ActionAst::CancelZapSelection)
}

/// Parse an action name plus arguments into an [`ActionAst`].
pub fn parse_action(name: &str, args: &ActionArgs) -> Result<ActionAst, String> {
    let n = name.trim().to_lowercase();
    let idx = args.index.unwrap_or(0);
    if let Some(d) = n.strip_prefix("move_") {
        return Ok(ActionAst::Move(dir_arg(d)?));
    }
    if let Some(d) = n.strip_prefix("kick_") {
        return Ok(ActionAst::Kick(step_from_player(args, dir_arg(d)?)?));
    }
    if let Some(d) = parse_direction(&n) {
        return Ok(ActionAst::Move(d));
    }
    if let Some(action) = item_action(&n, args.index) {
        return Ok(action);
    }
    match n.as_str() {
        "move" => Ok(ActionAst::Move(required_dir(args)?)),
        "kick" => Ok(ActionAst::Kick(target_coord(args)?)),
        "open_door" => Ok(ActionAst::OpenDoor(target_coord(args)?)),
        "close_door" => Ok(ActionAst::CloseDoor(target_coord(args)?)),
        "untrap" => Ok(ActionAst::Untrap(target_coord(args)?)),
        "cast" => Ok(ActionAst::Cast {
            spell_index: idx,
            dir: compass_or(args, Direction::East)?,
        }),
        "zap" => Ok(ActionAst::ZapWand {
            dir: compass_or(args, Direction::East)?,
            energy: ZAP_ENERGY,
        }),
        "zap_selected" => Ok(ActionAst::ZapSelectedWand {
            item_index: u32::try_from(args.index.ok_or("zap_selected requires index")?)
                .map_err(|_| "zap_selected index exceeds u32 range")?,
            expected_item: args.expected_item,
            dir: compass_or(args, Direction::East)?,
            energy: ZAP_ENERGY,
        }),
        "cancel_zap_selection" => cancel_zap_selection(args),
        "fire" => Ok(ActionAst::Fire(required_dir(args)?)),
        "wish" => {
            let text = args
                .text
                .as_ref()
                .ok_or_else(|| "wish requires text".to_string())?;
            if text.chars().count() > MAX_WISH_LEN {
                return Err(format!("wish text exceeds {MAX_WISH_LEN} characters"));
            }
            Ok(ActionAst::Wish(text.clone()))
        }
        "engrave" => Ok(ActionAst::Engrave {
            text: args.text.clone().unwrap_or_else(|| "Elbereth".to_string()),
            medium: EngravingMedium::Dust,
        }),
        "dip" => parse_dip(args),
        n if crate::mcp::M7_STEP_ACTIONS.contains(&n) => {
            magic_action(n, args).unwrap_or_else(|| Err(format!("unknown action '{n}'")))
        }
        "pickup" => Ok(ActionAst::PickUp),
        "search" => Ok(ActionAst::Search),
        "pay" => Ok(ActionAst::Pay),
        "pray" => Ok(ActionAst::Pray),
        "ascend" => Ok(ActionAst::Ascend),
        "descend" => Ok(ActionAst::Descend),
        "wait" => Ok(ActionAst::Wait),
        n if crate::mcp::M5C_STEP_ACTIONS.contains(&n) => m5c::parse(n, args),
        _ => plain(&n).map_or_else(|| m4::parse_m4_action(&n, name, args), Ok),
    }
}

#[cfg(test)]
mod selected_tests;
#[cfg(test)]
#[allow(clippy::bool_assert_comparison)]
mod tests;

/// The actions of M6 that take nothing.
fn plain(name: &str) -> Option<ActionAst> {
    // typed: a command name a client gives
    Some(match name {
        "sit" => ActionAst::Sit,
        "force" => ActionAst::Force,
        "loot" => ActionAst::Loot,
        "tip" => ActionAst::Tip,
        "teleport" => ActionAst::Teleport,
        "overview" => ActionAst::Overview,
        "annotate" => ActionAst::Annotate,
        _ => return None,
    })
}
