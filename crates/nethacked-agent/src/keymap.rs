//! The default key map and the command names, after C `cmd.c`:
//! `extcmdlist[]` and the walk keys of `sdir` with number_pad off. Both
//! tables are generated (`nethacked_data::commands`).

use nethacked_data::commands::{DIRECTION_KEYS, EXT_COMMANDS, SELF_DIRECTION_KEYS};
use nethacked_i18n::Messages;
use nethacked_types::{Direction, Locale};

use crate::command::Command;

/// The command bound to `key` (C `reset_commands`, number_pad off): a walk
/// key of `sdir`, its capital (C `highc`, `do_run_<dir>`), a count digit (C `parse`), else the `extcmdlist[]` key.
/// C `C('x')` is `x & 0x1f`, `M('x')` is `x | 0x80`.
pub fn command_for_key(key: char) -> Option<Command> {
    if let Some(dir) = walk_dir(key) {
        return Some(Command::Move(dir));
    }
    if let Some(dir) = shift_dir(key) {
        return Some(Command::ShiftMove(dir));
    }
    if let Some(digit) = key.to_digit(10) {
        return Some(Command::Count(digit as u8));
    }
    let row = EXT_COMMANDS
        .iter()
        .find(|c| c.key.map(char::from) == Some(key))?;
    command_for_name(row.name)
}

/// The `Command` of a C extended-command name; `None` for the names the
/// command API does not run (`conduct`, ...).
pub fn command_for_name(name: &str) -> Option<Command> {
    use Command::*;
    Some(match name {
        "wait" => Wait,
        "search" => Search,
        "pickup" => Pickup,
        "drop" => Drop,
        "wield" => Wield,
        "swap" => Swap,
        "twoweapon" => TwoWeapon,
        "wear" => Wear,
        "puton" => PutOn,
        "takeoff" => TakeOff,
        "takeoffall" => TakeOffAll,
        "remove" => Remove,
        "read" => Read,
        "eat" => Eat,
        "apply" => Apply,
        "rub" => Rub,
        "zap" => Zap,
        "fire" => Fire,
        "throw" => Throw,
        "kick" => Kick,
        "open" => Open,
        "close" => Close,
        "untrap" => Untrap,
        "engrave" => Engrave,
        "pray" => Pray,
        "pay" => Pay,
        "offer" => Offer,
        "up" => Up,
        "down" => Down,
        "cast" => Cast,
        "quiver" => Quiver,
        "enhance" => Enhance,
        "ride" => Ride,
        "monster" => Monster,
        "inventory" => Inventory,
        "known" => Discoveries,
        "knownclass" => ClassDiscoveries,
        "call" => Call,
        "name" => Name,
        "adjust" => Adjust,
        "inventtype" => InventType,
        "look" => Look,
        "glance" => Glance,
        "whatis" => WhatIs,
        "prevmsg" => PrevMsg,
        "seeall" => SeeAll,
        "seeweapon" => SeeWeapon,
        "seearmor" => SeeArmor,
        "seerings" => SeeRings,
        "seeamulet" => SeeAmulet,
        "seetools" => SeeTools,
        "save" => Save,
        "quit" => Quit,
        _ => return underfoot_name(name).or_else(|| other_name(name)),
    })
}

/// [`command_for_name`] of what is done to or at the square underfoot.
fn underfoot_name(name: &str) -> Option<Command> {
    // typed: a command name a player or a client gives
    Some(match name {
        "quaff" => Command::Quaff,
        "dip" => Command::Dip,
        "sit" => Command::Sit,
        "force" => Command::Force,
        "loot" => Command::Loot,
        "tip" => Command::Tip,
        "teleport" => Command::Teleport,
        _ => return None,
    })
}

/// [`command_for_name`] of the rest.
fn other_name(name: &str) -> Option<Command> {
    talk_or_travel_name(name)
        .or_else(|| magic_name(name))
        .or_else(|| dir_command(name))
}

/// [`command_for_name`] of talk, rush, travel, the bill and the overview.
fn talk_or_travel_name(name: &str) -> Option<Command> {
    // typed: a command name a player or a client gives
    Some(match name {
        "fight" => Command::Fight,
        "chat" => Command::Chat,
        "run" => Command::Run,
        "rush" => Command::Rush,
        "travel" => Command::Travel,
        "retravel" => Command::Retravel,
        "inventorybill" => Command::InventoryBill,
        "overview" => Command::Overview,
        "annotate" => Command::Annotate,
        _ => return None,
    })
}

/// [`command_for_name`] of magic and items: the jump, the turning, the spell
/// list, `#invoke`, `#terrain`, `#genocided`.
fn magic_name(name: &str) -> Option<Command> {
    // typed: a command name a player or a client gives
    Some(match name {
        "jump" => Command::Jump,
        "turn" => Command::Turn,
        "showspells" => Command::KnownSpells,
        "invoke" => Command::Invoke,
        "terrain" => Command::Terrain,
        "genocided" => Command::Genocided,
        _ => return None,
    })
}

/// Every `(key, command)` C binds by default; the count digits are a
/// prefix in C, not a binding, and are left out.
pub fn default_keymap() -> Vec<(char, Command)> {
    let walk = DIRECTION_KEYS
        .iter()
        .filter_map(|&(key, _)| Some((key, Command::Move(walk_dir(key)?))));
    let shifted = DIRECTION_KEYS.iter().filter_map(|&(key, _)| {
        let key = key.to_ascii_uppercase();
        Some((key, Command::ShiftMove(shift_dir(key)?)))
    });
    let table = EXT_COMMANDS.iter().filter_map(|c| {
        let key = char::from(c.key?);
        let cmd = command_for_name(c.name).filter(|_| walk_dir(key).is_none())?;
        Some((key, cmd))
    });
    walk.chain(shifted).chain(table).collect()
}

/// C's description of `cmd` (`extcmdlist[]`), localized.
pub fn command_help(cmd: &Command, locale: Locale) -> String {
    let row = EXT_COMMANDS
        .iter()
        .find(|c| command_for_name(c.name).as_ref() == Some(cmd));
    row.map_or_else(String::new, |c| {
        Messages::command_help(c.name, c.description, locale)
    })
}

/// C's text for an unknown `#name` (tty `tty_get_ext_cmd`).
pub fn unknown_command_text(name: &str, locale: Locale) -> String {
    Messages::unknown_extended_command(name, locale)
}

/// The answer `key` gives at a direction prompt (C `getdir`): a key of
/// `sdir`, or `.` and `s` for the hero's own spot ([`Direction::None`]).
/// Outside a prompt `.` rests and `s` searches ([`command_for_key`]).
pub fn direction_for_key(key: char) -> Option<Direction> {
    let keys = DIRECTION_KEYS.iter().chain(SELF_DIRECTION_KEYS);
    keys.into_iter()
        .find(|(k, _)| *k == key)
        .map(|&(_, dir)| dir)
}

/// The walk direction of `key`: C binds the first `N_DIRS` keys of `sdir`.
fn walk_dir(key: char) -> Option<Direction> {
    let &(_, dir) = DIRECTION_KEYS.iter().find(|(k, _)| *k == key)?;
    (!matches!(dir, Direction::Up | Direction::Down)).then_some(dir)
}

/// The direction of a C `move<dir>` command name.
fn dir_suffix(suffix: &str) -> Option<Direction> {
    Some(match suffix {
        "west" => Direction::West,
        "northwest" => Direction::NorthWest,
        "north" => Direction::North,
        "northeast" => Direction::NorthEast,
        "east" => Direction::East,
        "southeast" => Direction::SouthEast,
        "south" => Direction::South,
        "southwest" => Direction::SouthWest,
        _ => return None,
    })
}

/// C `move<dir>` and `run<dir>`, the movement rows of `extcmdlist[]`.
fn dir_command(name: &str) -> Option<Command> {
    let moved = name.strip_prefix("move").and_then(dir_suffix);
    let run = || name.strip_prefix("run").and_then(dir_suffix);
    moved
        .map(Command::Move)
        .or_else(|| run().map(Command::ShiftMove))
}

/// The direction of a capital of `sdir`.
fn shift_dir(key: char) -> Option<Direction> {
    key.is_ascii_uppercase()
        .then(|| walk_dir(key.to_ascii_lowercase()))
        .flatten()
}
