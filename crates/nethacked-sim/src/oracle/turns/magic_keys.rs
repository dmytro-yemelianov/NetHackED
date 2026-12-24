//! The keys of magic and of the gods (M7a) in [`super::replay_turns`]. A
//! command the engine does not have yet is [`Command::NotPorted`]: C's
//! function on its path, which no port calls yet, and the card that does.

use nethacked_core::ActionAst;
use nethacked_data::ItemKindId as K;
use nethacked_types::{Direction, ItemClass};

use super::keys::{direction, Command};
use crate::world::SimulationWorld;

/// `u.` of a direction C read: `.`, `<`, `>` or a letter.
pub(super) fn zap_direction(key: &str) -> Option<Direction> {
    match key {
        "." => Some(Direction::None), // at herself
        "<" => Some(Direction::Up),
        ">" => Some(Direction::Down),
        key => direction(key).map(|(dir, _)| dir),
    }
}

fn not_ported(function: &'static str, card: &'static str) -> Command {
    Command::NotPorted(function, card)
}

/// The index in the pack of the object of the answer `yn <letter>`.
fn index_of(answer: Option<&&str>, world: &SimulationWorld) -> Option<usize> {
    let letter = answer?.strip_prefix("yn ")?;
    (world.invent().iter()).position(|id| world.inv_letter(*id).to_string() == letter)
}

/// The commands of magic among the keys; `None` for the others.
// C: cmd.c extcmdlist
pub(super) fn magic_command(
    key: &str,
    answers: &[&str],
    world: &SimulationWorld,
) -> Option<Command> {
    Some(match key {
        "Z" => cast(answers, world),
        "+" => not_ported("dovspell", "S1"),
        "^E" => not_ported("wiz_detect", "W1"),
        "a" => return applied(answers, world),
        "E" => return engraving(answers, world),
        "#" => return extended_magic(answers, world),
        "i" => return dipped_into(answers, world),
        _ => return None,
    })
}

/// `#cast`: the spell's letter and, if it asks, the direction.
// C: spell.c docast
fn cast(answers: &[&str], world: &SimulationWorld) -> Command {
    // a menu (`pick`), or a letter typed at the prompt (`yn`)
    let letter =
        (answers.first()).and_then(|a| a.strip_prefix("pick ").or_else(|| a.strip_prefix("yn ")));
    let index = letter
        .and_then(|l| l.chars().next())
        .and_then(|l| ('a'..='z').chain('A'..='Z').position(|c| c == l));
    let Some(spell_index) = index else {
        return not_ported("docast", "S1");
    };
    if world.spells.castable(spell_index).is_none() {
        return not_ported("spelleffects", "S1");
    }
    let toward = answers.get(1).and_then(|a| a.strip_prefix("yn "));
    let dir = toward.and_then(zap_direction).unwrap_or(Direction::None);
    Command::Act(ActionAst::Cast { spell_index, dir })
}

/// `a` of a tool that acts by magic, or of a hero who was asked for none.
// C: apply.c doapply
fn applied(answers: &[&str], world: &SimulationWorld) -> Option<Command> {
    if !answers.iter().any(|a| a.starts_with("yn ")) {
        return Some(not_ported("doapply", "C1"));
    }
    let id = world.invent()[index_of(answers.first(), world)?];
    let item = world.arena.items.get(id)?;
    if item.class == ItemClass::Wand {
        return Some(not_ported("do_break_wand", "W1"));
    }
    match world.otyp(id)? {
        K::MIRROR => Some(not_ported("use_mirror", "W1")),
        _ => None,
    }
}

/// `E` with the fingers or an object, and the text C was given, if it asked
/// for one.
// C: engrave.c doengrave
fn engraving(answers: &[&str], world: &SimulationWorld) -> Option<Command> {
    let text = answers.iter().find_map(|a| a.strip_prefix("line "));
    let text = text.unwrap_or_default().to_string();
    let medium = nethacked_core::EngravingMedium::Dust;
    Some(Command::Act(match answers.first() {
        // with no answer she was refused before the question
        Some(&"yn -") | None => ActionAst::Engrave { text, medium },
        letter => ActionAst::EngraveWith {
            item_index: index_of(letter, world)?,
            text,
        },
    }))
}

/// The commands of `#`.
fn extended_magic(answers: &[&str], world: &SimulationWorld) -> Option<Command> {
    Some(match *answers.first()? {
        "ext pray" => match answers.get(1) {
            // the confirmation alone: nothing is asked of the engine
            Some(&"yn y") => Command::Act(ActionAst::Pray),
            _ => Command::Inventory,
        },
        "ext turn" => not_ported("doturn", "P2"),
        "ext jump" => not_ported("dojump", "S1"),
        "ext polyself" => not_ported("polyself", "C1"),
        "ext monster" => not_ported("domonability", "C1"),
        "ext wizcast" => not_ported("spelleffects", "S1"),
        "ext offer" => return offered(answers, world),
        "ext dip" => return dipped(answers, world),
        _ => return None,
    })
}

/// `#offer`: of what lies here, or of a carried object.
// C: pray.c dosacrifice; eat.c floorfood
fn offered(answers: &[&str], world: &SimulationWorld) -> Option<Command> {
    let mut given = answers[1..].iter().filter(|a| **a != "yn n");
    match given.next() {
        None => Some(not_ported("dosacrifice", "P2")),
        Some(&"yn y") => Some(not_ported("floorfood", "P2")),
        letter => index_of(letter, world).map(|i| Command::Act(ActionAst::Sacrifice(i))),
    }
}

/// `i`, a potion and `a` of its menu, "Dip something into this potion": the
/// object is asked last.
// C: potion.c dip_into
fn dipped_into(answers: &[&str], world: &SimulationWorld) -> Option<Command> {
    let ["pick", letter] = answers.first()?.split(' ').collect::<Vec<_>>()[..] else {
        return None;
    };
    let potion = index_of(Some(&format!("yn {letter}").as_str()), world)?;
    let class = world.arena.items[world.invent()[potion]].class;
    if answers.get(1) != Some(&"pick a") || class != ItemClass::Potion {
        return None;
    }
    let item_index = Some(index_of(answers.get(2), world)?);
    let potion = Some(potion);
    Some(Command::Act(ActionAst::Dip { item_index, potion }))
}

/// `#dip`: into what lies here (`yn y`) or into a carried potion.
// C: potion.c dodip
fn dipped(answers: &[&str], world: &SimulationWorld) -> Option<Command> {
    let hands = answers.get(1) == Some(&"yn -");
    let item_index = match hands {
        true => None,
        false => Some(index_of(answers.get(1), world)?),
    };
    let potion = (answers.iter().skip(2))
        .find(|a| !["yn y", "yn n"].contains(*a))
        .and_then(|a| index_of(Some(a), world));
    Some(Command::Act(ActionAst::Dip { item_index, potion }))
}
