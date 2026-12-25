//! The table of keys of [`super::replay_turns`]: a trace's keys and the
//! answers C was given, as the engine's action.

use nethacked_core::{ActionAst, GoldUse, RunMode};
use nethacked_data::object_tables::DEF_INV_ORDER;
use nethacked_data::{ItemKindId, WornMask};
use nethacked_types::{Coord, Direction, ItemClass, RingHand, Tile, COLNO, ROWNO};

use super::magic_keys::{magic_command, zap_direction};
use crate::world::SimulationWorld;

/// The step of the hero's key in C's direction letters.
pub(super) fn direction(key: &str) -> Option<(Direction, (i64, i64))> {
    Some(match key {
        "h" => (Direction::West, (-1, 0)),
        "j" => (Direction::South, (0, 1)),
        "k" => (Direction::North, (0, -1)),
        "l" => (Direction::East, (1, 0)),
        "y" => (Direction::NorthWest, (-1, -1)),
        "u" => (Direction::NorthEast, (1, -1)),
        "b" => (Direction::SouthWest, (-1, 1)),
        "n" => (Direction::SouthEast, (1, 1)),
        _ => return None,
    })
}

/// The prefix keys: `m` (move without fighting), `F` (fight), `G` and `g` (run and rush) and
/// the digits of a count.
pub(super) fn is_prefix(key: &str) -> bool {
    ["m", "F", "G", "g"].contains(&key) || key.len() == 1 && key.as_bytes()[0].is_ascii_digit()
}

/// The commands of the driver, not of the hero: the world takes the lines.
pub(super) fn is_setup(cmd: &str) -> bool {
    // ^F is the debug mode's map of the level
    [
        "mkmon ",
        "monset ",
        "set ",
        "maketrap ",
        "hungry ",
        "alone",
        "key ^F",
    ]
    .iter()
    .any(|p| cmd.starts_with(p))
}

pub(super) fn is_answer(cmd: &str) -> bool {
    // an empty line is one without a space after it; Return ends a `--More--`
    cmd == "line"
        || cmd == "key \\\\n"
        || ["yn ", "pick ", "pickrow ", "line ", "ext "]
            .iter()
            .any(|p| cmd.starts_with(p))
}

/// What a command of the trace is to the engine.
pub(super) enum Command {
    Act(ActionAst),
    /// `:` (C `dolook`), which takes no time and so has no action.
    Look,
    /// `i` (C `ddoinv`): a window and no time.
    Inventory,
    /// `^E` (C `wiz_detect`): `findit`, and no time.
    WizDetect,
    /// `^W` (C `wiz_wish`), which takes no time.
    WizWish,
    /// `^V` to the Astral Plane, picked in the debug mode's menu of levels.
    ToAstral,
    /// `#polyself` of the debug mode, which takes no time.
    Polyself,
    /// `#wizcast` (C `dowizcast`) of the spell picked in its menu.
    WizCast(ItemKindId),
    /// A command the engine does not have: C's function and the card that
    /// calls it ([`super::magic_keys`]).
    #[allow(dead_code)] // every command C was given has its action now
    NotPorted(&'static str, &'static str),
}

/// The answers C was given in the group beside the first `yn`, which picks a command's object
/// or its direction.
pub(super) fn asked_replies(group: &[String]) -> Vec<String> {
    const TAKES_ONE: [&str; 12] = [
        "ext ride",
        "ext rub",
        "ext wizcast",
        "key Z",
        "key d",
        "key a",
        "key o",
        "key c",
        "key r",
        "key ^D",
        "ext dip",
        "ext untrap",
    ];
    // `#invoke`'s object comes after the command's name
    let invoke = usize::from(group.iter().any(|g| g == "ext invoke"));
    let object = match group.iter().any(|g| g == "key z") {
        true => 2, // the wand and its direction
        false => usize::from(group.iter().any(|g| TAKES_ONE.contains(&g.as_str()))),
    };
    // the rows of `+`'s menus are picked by their words
    let by_row = group.iter().any(|g| g == "key +" || g == "ext wizcast");
    let answers = group.iter().filter(|g| {
        let answers = ["yn ", "pick ", "line "].iter().any(|p| g.starts_with(p));
        answers || *g == "line" || by_row && g.starts_with("pickrow ")
    });
    answers.skip(object + invoke).cloned().collect()
}

/// "Kick your steed?": a rider who says no takes no time.
// C: dokick.c dokick
fn kick_from_the_saddle(key: &str, answers: &[&str], world: &SimulationWorld) -> Option<Command> {
    let kick = Command::Act(ActionAst::Kick(world.hero_coord()));
    let asked = key == "^D" && world.hero.mount.is_some();
    asked.then(|| {
        if answers == ["yn y"] {
            kick
        } else {
            Command::Inventory
        }
    })
}

/// The recorded keys of one command as the engine's action; the count (digits) is returned too.
fn action_of(
    keys: &[&str],
    answers: &[&str],
    world: &SimulationWorld,
) -> Result<(Command, u32), String> {
    let hero = world.hero_coord();
    let digit = |k: &&&str| k.len() == 1 && k.as_bytes()[0].is_ascii_digit();
    let count: String = keys.iter().take_while(digit).copied().collect();
    let rest: Vec<&str> = keys.iter().skip_while(digit).copied().collect();
    let count = count.parse().unwrap_or(0);
    let (prefix, rest) = match rest.split_first() {
        Some((&p, r)) if ["F", "m", "G", "g"].contains(&p) => (p, r),
        _ => ("", &rest[..]),
    };
    let Some(&key) = rest.last() else {
        return Err("no key".into());
    };
    if let Some((dir, (dx, dy))) = direction(key) {
        let at = Coord::new_unchecked((hero.x as i64 + dx) as usize, (hero.y as i64 + dy) as usize);
        let action = match prefix {
            "F" => ActionAst::MeleeAttack(at),
            "G" => ActionAst::Run(dir, RunMode::Run),
            "g" => ActionAst::Run(dir, RunMode::Rush),
            _ => ActionAst::Move(dir),
        };
        return Ok((Command::Act(action), count));
    }
    // C `do_run_<dir>`: the shifted way
    if let Some((dir, _)) = direction(&key.to_lowercase()).filter(|_| key != key.to_lowercase()) {
        return Ok((Command::Act(ActionAst::Run(dir, RunMode::Shift)), count));
    }
    let steed = kick_from_the_saddle(key, answers, world);
    if let Some(command) = steed.or_else(|| magic_command(key, answers, world)) {
        return Ok((command, count));
    }
    let action = match key {
        ":" => return Ok((Command::Look, count)),
        "i" => return Ok((Command::Inventory, count)),
        "^V" if answers == ["line ?", "pickrow  astral:"] => return Ok((Command::ToAstral, count)),
        "s" => ActionAst::Search,
        "." => ActionAst::Wait,
        ">" => ActionAst::Descend,
        "<" => ActionAst::Ascend,
        "," => pick_up(answers, world),
        // C `doddrop`: her coins alone from its menu are `d` and `$`
        "D" if answers == ["pick $"] => ActionAst::Gold(GoldUse::Drop { count: None }),
        "p" => ActionAst::Pay,
        "x" => ActionAst::Swap,
        "^T" => ActionAst::Teleport,
        "#" if !aimed(answers) => extended(answers)?,
        "o" | "c" | "#" | "^D" => at_direction(key, answers, hero)?,
        "q" if drinks_here(answers, world) => ActionAst::Quaff(None),
        "e" if eats_here(answers, world) => ActionAst::EatHere,
        "E" | "w" | "t" | "a" | "q" | "r" | "e" | "d" | "z" | "P" | "R" | "W" => {
            item_action(key, answers, world)?
        }
        other => return Err(format!("key {other:?} has no action in replay_turns")),
    };
    Ok((Command::Act(action), count))
}

/// `q` of a hero who was asked for no potion: she drank from where she stood, or has none.
// C: potion.c dodrink
fn drinks_here(answers: &[&str], world: &SimulationWorld) -> bool {
    let here = world.level.get_tile(world.hero_coord());
    let feature = matches!(here, Tile::Fountain { .. } | Tile::Sink { .. });
    answers.is_empty() || (feature && answers[0] == "yn y")
}

/// `e` of a hero who was asked about what lies here, or was asked nothing.
// C: eat.c doeat, floorfood
fn eats_here(answers: &[&str], world: &SimulationWorld) -> bool {
    let here = !world.arena.items_at_floor(world.hero_coord()).is_empty();
    match answers.first() {
        Some(&"yn y") | Some(&"yn n") | Some(&"yn q") => here,
        Some(&"yn $") => true,
        _ => answers.is_empty(),
    }
}

/// `,`, with the letters of its menu if C showed one, which go by the classes' order
/// (`sortloot`).
// C: pickup.c query_objlist
fn pick_up(answers: &[&str], world: &SimulationWorld) -> ActionAst {
    let Some(letters) = answers.iter().find_map(|a| a.strip_prefix("pick ")) else {
        return ActionAst::PickUp;
    };
    let pile = world.arena.items_at_floor(world.hero_coord());
    let mut rows: Vec<usize> = (0..pile.len()).collect();
    let place = |&i: &usize| {
        let class = world.arena.items[pile[i]].class;
        DEF_INV_ORDER.iter().position(|d| *d == class)
    };
    rows.sort_by_key(place);
    // gold is `$` in the menu and takes no other letter
    let mut others = 'a'..='z';
    let picked = rows.into_iter().filter(|&i| {
        let gold = world.arena.items[pile[i]].class == ItemClass::Coin;
        let letter = if gold { Some('$') } else { others.next() };
        letter.is_some_and(|l| letters.contains(l))
    });
    ActionAst::PickUpSome {
        picks: picked.map(|i| (i, 0)).collect(),
    }
}

/// The commands of `#` that ask for a direction.
fn aimed(answers: &[&str]) -> bool {
    matches!(answers.first(), Some(&"ext chat" | &"ext untrap"))
}

/// The commands of `#` that ask for no direction.
// C: sit.c dosit; lock.c doforce
fn extended(answers: &[&str]) -> Result<ActionAst, String> {
    match answers {
        ["ext sit", ..] => Ok(ActionAst::Sit),
        ["ext force", ..] => Ok(ActionAst::Force),
        ["ext loot", ..] => Ok(ActionAst::Loot),
        ["ext tip", ..] => Ok(ActionAst::Tip),
        other => Err(format!("key \"#\" {other:?} has no action in replay_turns")),
    }
}

/// The commands that ask for a direction: `o`, `c`, `^D`, and `#` with `ext chat` or
/// `ext untrap`.
// C: lock.c doopen, doclose; dokick.c dokick; sounds.c dochat; trap.c dountrap
fn at_direction(key: &str, answers: &[&str], hero: Coord) -> Result<ActionAst, String> {
    let asked = answers.iter().find_map(|a| a.strip_prefix("yn "));
    let toward = asked.and_then(direction);
    if let (Some(&"ext chat"), "#", Some((dir, _))) = (answers.first(), key, toward) {
        return Ok(ActionAst::Chat(dir));
    }
    let (dx, dy) = match toward {
        Some((_, step)) => step,
        None if asked == Some(".") => (0, 0),
        None => return Err("no direction".into()),
    };
    let at = Coord::new_unchecked((hero.x as i64 + dx) as usize, (hero.y as i64 + dy) as usize);
    match (key, answers.first()) {
        ("o", _) => Ok(ActionAst::OpenDoor(at)),
        ("^D", _) => Ok(ActionAst::Kick(at)),
        ("c", _) => Ok(ActionAst::CloseDoor(at)),
        (_, Some(&"ext untrap")) => Ok(ActionAst::Untrap(at)),
        (_, other) => Err(format!("key \"#\" {other:?} has no action in replay_turns")),
    }
}

/// The keys that pick the cursor's square (C `getpos`: `.`, `,`, `;`, `:`).
const PICK_KEYS: [&str; 4] = ["key .", "key ,", "key ;", "key :"];

/// A group of `_` (travel) whose cursor has not picked its square yet: the keys that move the
/// cursor are the command's.
pub(super) fn travel_picking(group: &[String]) -> bool {
    group.first().is_some_and(|g| g == "key _") && !picked(&group[1..])
}

/// One of the cursor's keys in `group` picked its square.
pub(super) fn picked(group: &[String]) -> bool {
    group
        .iter()
        .any(|g| escapes(g) || PICK_KEYS.contains(&g.as_str()))
}

/// Escape, by its name or as itself.
fn escapes(line: &str) -> bool {
    line == "key \\e" || line == "key \x1b"
}

/// The answers of a group whose cursor has picked its square, among its `keys`.
pub(super) fn answers_after(keys: Vec<String>) -> impl Iterator<Item = String> {
    let answers = ["yn ", "pick ", "pickrow "];
    let of_cursor = |k: &String| !(escapes(k) || PICK_KEYS.contains(&k.as_str()));
    let after = keys.into_iter().skip_while(of_cursor);
    after.filter(move |k| answers.iter().any(|a| k.starts_with(a)))
}

/// The square C's cursor picked to teleport to, as an answer: the hero's after the command (the
/// cursor's keys are the frontend's).
pub(super) fn cursor_reply(exp: &SimulationWorld) -> String {
    let at = exp.hero_coord();
    format!("at {} {}", at.x, at.y)
}

/// The square the cursor's `keys` bring it to from `from`: a letter is a step, a capital eight.
/// `None` when she gave it up.
// C: getpos.c getpos
pub(super) fn cursor_moved(from: Coord, keys: &[String]) -> Option<String> {
    let (mut x, mut y) = (from.x as i64, from.y as i64);
    for key in keys.iter().filter_map(|g| g.strip_prefix("key ")) {
        let far = if key == key.to_lowercase() { 1 } else { 8 };
        if key == "\\e" || key == "\x1b" {
            return None;
        }
        if let Some((_, (dx, dy))) = direction(&key.to_lowercase()) {
            x = (x + dx * far).clamp(1, COLNO as i64 - 1);
            y = (y + dy * far).clamp(0, ROWNO as i64 - 1);
        }
    }
    Some(format!("at {x} {y}"))
}

/// The action of a group of `_`: travel to the square C's cursor picked, the hero's `u.tx`,
/// `u.ty` after it (the cursor's keys are the frontend's).
pub(super) fn travel_action(group: &[String], exp: &SimulationWorld) -> Option<ActionAst> {
    if group.first().is_none_or(|g| g != "key _") {
        return None;
    }
    let (tx, ty) = (exp.hero_rooms.tx, exp.hero_rooms.ty);
    Some(ActionAst::Travel(Coord::new_unchecked(
        tx.max(0) as usize,
        ty.max(0) as usize,
    )))
}

/// The action of a group of recorded lines: its keys and the answers C was given.
pub(super) fn group_action(
    group: &[String],
    world: &SimulationWorld,
) -> Result<(Command, u32), String> {
    let keys: Vec<&str> = (group.iter())
        .filter(|g| !is_answer(g))
        .filter_map(|g| g.strip_prefix("key "))
        .collect();
    let answers: Vec<&str> = (group.iter())
        .filter(|g| is_answer(g))
        .map(String::as_str)
        .collect();
    action_of(&keys, &answers, world)
}

/// The answer to "Which ring-finger, Right or Left?".
// C: do_wear.c accessory_or_armor_on
fn ring_finger(answer: Option<char>) -> Option<RingHand> {
    match answer {
        Some('l') => Some(RingHand::Left),
        Some('r') => Some(RingHand::Right),
        _ => None,
    }
}

/// The item commands (`w`, `t`, `a`, `q`, `r`, `e`, `d`, `z`, `P`) with the answers C was given.
// C: wield.c dowield; dothrow.c dothrow; apply.c doapply; potion.c dodrink; zap.c dozap
fn item_action(key: &str, answers: &[&str], world: &SimulationWorld) -> Result<ActionAst, String> {
    let letter = |a: Option<&&str>| {
        a.and_then(|a| a.strip_prefix("yn "))
            .and_then(|l| l.chars().next())
    };
    let item = |l: Option<char>| {
        let l = l.ok_or("the item has no letter")?;
        (world.invent().iter())
            .position(|id| world.inv_letter(*id) == l)
            .ok_or(format!("no item {l:?}"))
    };
    Ok(match key {
        "w" if letter(answers.first()) == Some('-') => ActionAst::WieldHands,
        "w" => ActionAst::Wield(item(letter(answers.first()))?),
        "W" => ActionAst::Wear(item(letter(answers.first()))?),
        "a" => ActionAst::Apply(item(letter(answers.first()))?),
        "q" => ActionAst::Quaff(Some(item(letter(answers.first()))?)),
        "r" => ActionAst::Read(item(letter(answers.first()))?),
        "e" => ActionAst::Eat(item(letter(answers.first()))?),
        "d" if letter(answers.first()) == Some('$') => {
            ActionAst::Gold(GoldUse::Drop { count: None })
        }
        "P" => ActionAst::PutOn {
            item: item(letter(answers.first()))?,
            hand: ring_finger(letter(answers.get(1))),
        },
        // C asks for the accessory only of a hero with more than one on
        "R" => ActionAst::Remove(match letter(answers.first()) {
            None => (world.invent().iter())
                .position(|id| world.worn.owornmask(*id).intersects(WornMask::W_ACCESSORY))
                .ok_or("she wears no accessory")?,
            one => item(one)?,
        }),
        "d" => ActionAst::Drop(item(letter(answers.first()))?),
        "z" => ActionAst::ZapSelectedWand {
            item_index: item(letter(answers.first()))? as u32,
            expected_item: None,
            // a wand that asks no direction acts where she is
            dir: (answers.get(1).and_then(|a| a.strip_prefix("yn ")))
                .and_then(zap_direction)
                .unwrap_or(Direction::None),
            energy: nethacked_core::energy::NORMAL_SPEED,
        },
        "t" => ActionAst::Throw {
            item: item(letter(answers.first()))?,
            count: None,
            shotlimit: None,
            dir: (answers.get(1).and_then(|a| a.strip_prefix("yn ")))
                .and_then(zap_direction)
                .filter(|d| *d != Direction::None),
        },
        other => {
            return Err(format!(
                "key {other:?} with these answers has no action in replay_turns"
            ))
        }
    })
}
