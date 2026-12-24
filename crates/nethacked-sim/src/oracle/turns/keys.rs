//! The table of keys of [`super::replay_turns`]: a trace's keys and the
//! answers C was given, as the engine's action.

use nethacked_core::{ActionAst, GoldUse, Reply, RunMode};
use nethacked_types::{Coord, Direction, RingHand, Tile};

use nethacked_data::object_tables::DEF_INV_ORDER;

use crate::question::{
    LootQuestion, LootStage, LootStep, MonsterQuestion, MusicStage, PendingQuestion, QuestionKind,
    QuestionRow, TeleportQuestion, TeleportStage, TipQuestion, TipStage, UntrapStage,
};
use crate::world::SimulationWorld;

/// The step of the hero's key in C's direction letters.
fn direction(key: &str) -> Option<(Direction, (i64, i64))> {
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
    ["mkmon ", "monset ", "hungry ", "alone", "key ^F"]
        .iter()
        .any(|p| cmd.starts_with(p))
}

pub(super) fn is_answer(cmd: &str) -> bool {
    ["yn ", "pick ", "pickrow ", "line ", "ext "]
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
    /// `^V` to the Astral Plane, picked in the debug mode's menu of levels.
    ToAstral,
}

/// The answers C was given in the group beside the first `yn`, which picks a command's object
/// or its direction.
pub(super) fn asked_replies(group: &[String]) -> Vec<String> {
    const TAKES_ONE: [&str; 9] = [
        "key d",
        "key a",
        "key o",
        "key c",
        "key r",
        "key ^D",
        "ext dip",
        "ext offer",
        "ext untrap",
    ];
    let object = match group.iter().any(|g| g == "key z") {
        true => 2, // the wand and its direction
        false => usize::from(group.iter().any(|g| TAKES_ONE.contains(&g.as_str()))),
    };
    let answers = group
        .iter()
        .filter(|g| ["yn ", "pick ", "line "].iter().any(|p| g.starts_with(p)));
    answers.skip(object).cloned().collect()
}

/// The next of C's `answers` as the reply to a pending question of a shop, a dig or a lock; `None` when none is
/// pending. C read Escape where it was given no more.
pub(super) fn shop_reply<'a>(
    world: &SimulationWorld,
    answers: &mut impl Iterator<Item = &'a String>,
) -> Option<Reply> {
    let q = match &world.pending {
        Some(PendingQuestion::Pay(q)) => q,
        Some(PendingQuestion::Loot(q)) => return Some(loot_reply(q, world, answers)),
        Some(PendingQuestion::Tip(q)) => return Some(tip_reply(q, answers)),
        Some(
            PendingQuestion::Trap(_)
            | PendingQuestion::Feature(_)
            | PendingQuestion::Candle(_)
            | PendingQuestion::Climb(_)
            | PendingQuestion::Attack(_),
        ) => {
            return Some(match answers.next().map(String::as_str) {
                Some("yn y") => Reply::Yes,
                _ => Reply::No,
            });
        }
        // C takes `a` only where it offers "all"
        Some(q) if asks_ynq(q) => return yes_no_quit(answers),
        Some(PendingQuestion::Monster(MonsterQuestion {
            kind: QuestionKind::Text,
            ..
        }))
        | Some(
            PendingQuestion::Priest(_)
            | PendingQuestion::Call(_)
            | PendingQuestion::Annotate(_)
            | PendingQuestion::Music(_),
        )
        | Some(PendingQuestion::Teleport(TeleportQuestion {
            stage: TeleportStage::Level { .. },
            ..
        })) => {
            // C's getlin, after the direction of a #chat
            let typed = answers.find_map(|a| a.strip_prefix("line "));
            return Some(typed.map_or(Reply::Quit, |line| Reply::Text(line.into())));
        }
        Some(q) if asks_a_key(q) => {
            let key = answers.next().and_then(|a| a.strip_prefix("yn "));
            return Some(key.map_or(Reply::Quit, |k| Reply::Text(k.into())));
        }
        Some(PendingQuestion::Teleport(_)) => {
            let yes = answers.next().is_some_and(|a| a == "yn y");
            return Some(if yes { Reply::Yes } else { Reply::No });
        }
        Some(PendingQuestion::Position(_)) => return Some(position_reply(answers)),
        _ => return None,
    };
    let Some(letters) = answers.next().and_then(|a| a.strip_prefix("pick ")) else {
        return Some(Reply::Quit);
    };
    let picked = |(_, r): &(usize, &QuestionRow)| letters.contains(r.letter);
    let rows = q.rows.iter().enumerate().filter(picked);
    Some(Reply::Picks(rows.map(|(i, _)| (i, 0)).collect()))
}

/// C's getpos: the place it was given.
fn position_reply<'a>(answers: &mut impl Iterator<Item = &'a String>) -> Reply {
    let at = answers.find_map(|a| a.strip_prefix("at ")?.split_once(' '));
    let at = at.and_then(|(x, y)| Coord::new(x.parse().ok()?, y.parse().ok()?));
    at.map_or(Reply::Quit, Reply::Position)
}

/// Whether C reads one key for this: a direction, or a letter of the pack.
fn asks_a_key(q: &PendingQuestion) -> bool {
    matches!(
        q,
        PendingQuestion::Direction(_) | PendingQuestion::Untrap(_) | PendingQuestion::Charge(_)
    )
}

/// Whether C asks this with `ynq` or `ynaq`.
fn asks_ynq(q: &PendingQuestion) -> bool {
    match q {
        PendingQuestion::Lock(_) | PendingQuestion::Sell(_) | PendingQuestion::PayDamage(_) => true,
        PendingQuestion::Music(q) => q.stage != MusicStage::Tune,
        PendingQuestion::Untrap(q) => !matches!(q.stage, UntrapStage::Tool { .. }),
        _ => false,
    }
}

/// C's answers to a container's menu. A step's are two menus: of the kinds,
/// where only `a`, all of them, is known here, and of the objects, whose
/// letters go by `sortloot`.
// C: pickup.c in_or_out_menu, menu_loot
fn loot_reply<'a>(
    q: &LootQuestion,
    world: &SimulationWorld,
    answers: &mut impl Iterator<Item = &'a String>,
) -> Reply {
    let mut picked = || answers.next().and_then(|a| a.strip_prefix("pick "));
    let mut rows: Vec<usize> = (0..q.rows.len()).collect();
    let mut letters: Vec<char> = q.rows.iter().map(|r| r.letter).collect();
    if let LootStage::Step(run) = &q.stage {
        let classes: Vec<_> = q
            .rows
            .iter()
            .map(|r| world.arena.items.get(r.item).map(|i| i.class))
            .collect();
        if classes.iter().any(|c| *c != classes[0]) && picked() != Some("a") {
            return Reply::Quit;
        }
        if run.steps.first() == Some(&LootStep::Out) {
            let place = |c| DEF_INV_ORDER.iter().position(|d| Some(*d) == c);
            rows.sort_by_key(|&r| place(classes[r]));
            letters = ('a'..='z').take(rows.len()).collect();
        }
    }
    let Some(keys) = picked() else {
        return Reply::Quit;
    };
    let chosen = rows
        .iter()
        .zip(&letters)
        .filter(|(_, l)| keys.contains(**l));
    Reply::Picks(chosen.map(|(r, _)| (*r, 0)).collect())
}

/// C's answers to `#tip`. A menu closed as it was opened keeps the row C marks
/// beforehand: the floor, or what she carries.
// C: pickup.c dotip, choose_tip_container_menu, tipcontainer_gettarget
fn tip_reply<'a>(q: &TipQuestion, answers: &mut impl Iterator<Item = &'a String>) -> Reply {
    match &q.stage {
        TipStage::Here(_) => yes_no_quit(answers).unwrap_or(Reply::Quit),
        TipStage::What => {
            let key = answers.next().and_then(|a| a.strip_prefix("yn "));
            let row = q
                .rows
                .iter()
                .position(|r| key == Some(&*r.letter.to_string()));
            row.map_or(Reply::Quit, |row| Reply::Picks(vec![(row, 0)]))
        }
        TipStage::Which(_) | TipStage::Into(_) => {
            let keys = answers.next().and_then(|a| a.strip_prefix("pick "));
            let picked = |r: &QuestionRow| keys.is_some_and(|k| k.contains(r.letter));
            let row = q.rows.iter().position(picked);
            Reply::Picks(row.map(|row| (row, 0)).into_iter().collect())
        }
    }
}

/// C `ynq`'s answer, where `a` is "all".
fn yes_no_quit<'a>(answers: &mut impl Iterator<Item = &'a String>) -> Option<Reply> {
    Some(match answers.next().map(String::as_str) {
        Some("yn y" | "yn a") => Reply::Yes,
        Some("yn n") => Reply::No,
        _ => Reply::Quit,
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
    let action = match key {
        ":" => return Ok((Command::Look, count)),
        "i" => return Ok((Command::Inventory, count)),
        "^V" if answers == ["line ?", "pickrow  astral:"] => return Ok((Command::ToAstral, count)),
        "s" => ActionAst::Search,
        "." => ActionAst::Wait,
        ">" => ActionAst::Descend,
        "<" => ActionAst::Ascend,
        "," => ActionAst::PickUp,
        // C `doddrop`: her coins alone from its menu are `d` and `$`
        "D" if answers == ["pick $"] => ActionAst::Gold(GoldUse::Drop { count: None }),
        "p" => ActionAst::Pay,
        "^T" => ActionAst::Teleport,
        "#" if !aimed(answers) => extended(answers, world)?,
        "o" | "c" | "#" | "^D" => at_direction(key, answers, hero)?,
        "q" if drinks_here(answers, world) => ActionAst::Quaff(None),
        "E" | "w" | "t" | "a" | "q" | "r" | "e" | "d" | "z" | "P" => {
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

/// The commands of `#` that ask for a direction.
fn aimed(answers: &[&str]) -> bool {
    matches!(answers.first(), Some(&"ext chat" | &"ext untrap"))
}

/// The commands of `#` that ask for no direction.
// C: sit.c dosit; potion.c dodip; lock.c doforce; pray.c dosacrifice
fn extended(answers: &[&str], world: &SimulationWorld) -> Result<ActionAst, String> {
    let index = |object: &str| {
        let of = |id: &_| object.strip_prefix("yn ") == Some(&world.inv_letter(*id).to_string());
        let index = world.invent().iter().position(of);
        index.ok_or(format!("no item {object:?}"))
    };
    match answers {
        ["ext sit", ..] => Ok(ActionAst::Sit),
        ["ext force", ..] => Ok(ActionAst::Force),
        ["ext loot", ..] => Ok(ActionAst::Loot),
        ["ext tip", ..] => Ok(ActionAst::Tip),
        // her hands, `-`, have no index
        ["ext dip", object, ..] if *object != "yn -" => Ok(ActionAst::Dip {
            item_index: index(object)?,
            into_water: None,
        }),
        ["ext offer", object, ..] => Ok(ActionAst::Sacrifice(index(object)?)),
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
    group.iter().any(|g| PICK_KEYS.contains(&g.as_str()))
}

/// The square C's cursor picked to teleport to, as an answer: the hero's after the command (the
/// cursor's keys are the frontend's).
pub(super) fn cursor_reply(exp: &SimulationWorld) -> String {
    let at = exp.hero_coord();
    format!("at {} {}", at.x, at.y)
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

/// `E-`: the text C was given, written with the fingers.
// C: engrave.c doengrave
fn engrave_in_dust(answers: &[&str]) -> Result<ActionAst, String> {
    let text = (answers.iter())
        .find_map(|a| a.strip_prefix("line "))
        .ok_or("no text")?;
    Ok(ActionAst::Engrave {
        text: text.to_string(),
        medium: nethacked_core::EngravingMedium::Dust,
    })
}

/// The item commands (`E`, `w`, `t`, `a`, `q`, `r`, `e`, `d`, `z`, `P`) with the answers C was given.
// C: engrave.c doengrave; wield.c dowield; dothrow.c dothrow; apply.c doapply; potion.c dodrink; zap.c dozap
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
        "d" => ActionAst::Drop(item(letter(answers.first()))?),
        "z" => ActionAst::ZapSelectedWand {
            item_index: item(letter(answers.first()))? as u32,
            expected_item: None,
            dir: (answers.get(1).and_then(|a| a.strip_prefix("yn ")))
                .and_then(|key| match key {
                    "." => Some(Direction::None), // at herself
                    "<" => Some(Direction::Up),
                    ">" => Some(Direction::Down),
                    key => direction(key).map(|(dir, _)| dir),
                })
                .ok_or("key \"z\" without a direction")?,
            energy: nethacked_core::energy::NORMAL_SPEED,
        },
        "t" => ActionAst::Throw {
            item: item(letter(answers.first()))?,
            count: None,
            shotlimit: None,
            dir: (answers.get(1).and_then(|a| a.strip_prefix("yn ")))
                .and_then(direction)
                .map(|d| d.0),
        },
        "E" if letter(answers.first()) == Some('-') => engrave_in_dust(answers)?,
        other => {
            return Err(format!(
                "key {other:?} with these answers has no action in replay_turns"
            ))
        }
    })
}
