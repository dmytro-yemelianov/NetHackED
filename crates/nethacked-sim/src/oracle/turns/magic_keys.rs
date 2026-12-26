//! The keys of magic and of the gods (M7a) in [`super::replay_turns`]. A
//! command the engine does not have yet is [`Command::NotPorted`]: C's
//! function on its path, which no port calls yet, and the card that does.

use nethacked_arena::DLevel;
use nethacked_core::{ActionAst, Reply};
use nethacked_i18n::{Locale, Messages};
use nethacked_types::{Coord, Direction, ItemClass};

use super::keys::{direction, Command};
use crate::events::GameEvent;
use crate::question::{TeleportAfter, TeleportStage};
use crate::weapon::is_pole;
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
        "Z" => cast(answers),
        "+" => Command::Act(ActionAst::KnownSpells),
        "^E" => Command::WizDetect,
        "^W" => Command::WizWish,
        "a" => return applied(answers, world),
        "E" => return engraving(answers, world),
        "#" => return extended_magic(answers, world),
        "i" => return dipped_into(answers, world),
        _ => return None,
    })
}

/// `#cast`: the spell's letter; what it asks is answered later. None is picked where C
/// refuses before its menu.
// C: spell.c docast
fn cast(answers: &[&str]) -> Command {
    // a menu (`pick`), or a letter typed at the prompt (`yn`)
    let letter =
        (answers.first()).and_then(|a| a.strip_prefix("pick ").or_else(|| a.strip_prefix("yn ")));
    let index = letter
        .and_then(|l| l.chars().next())
        .and_then(|l| ('a'..='z').chain('A'..='Z').position(|c| c == l));
    Command::Act(ActionAst::CastAsk(index.unwrap_or(0)))
}

/// `#wizcast`: the row of its menu.
// C: spell.c dowizcast
fn wizcast(answers: &[&str], world: &SimulationWorld) -> Command {
    let row = answers.get(1).and_then(|a| a.strip_prefix("pickrow "));
    let spell = world.wizcast_rows().find(|(_, name)| Some(*name) == row);
    spell.map_or(Command::Inventory, |(otyp, _)| Command::WizCast(otyp))
}

/// `a` of a tool that acts by magic, or of a hero who was asked for none.
// C: apply.c doapply
fn applied(answers: &[&str], world: &SimulationWorld) -> Option<Command> {
    if !answers.iter().any(|a| a.starts_with("yn ")) {
        return Some(Command::Act(ActionAst::Apply(0))); // refused before it asks
    }
    let index = index_of(answers.first(), world)?;
    let item = world.arena.items.get(world.invent()[index])?;
    (item.class == ItemClass::Wand).then_some(Command::Act(ActionAst::Apply(index)))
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
        "ext turn" => Command::Act(ActionAst::TurnUndead),
        "ext jump" => Command::Act(ActionAst::Jump),
        "ext polyself" => Command::Polyself,
        "ext monster" => Command::Act(ActionAst::Monster),
        "ext ride" => ridden(answers),
        "ext rub" => Command::Act(ActionAst::Rub(index_of(answers.get(1), world)?)),
        "ext wizcast" => wizcast(answers, world),
        "ext offer" => return offered(answers, world),
        "ext dip" => return dipped(answers, world),
        "ext invoke" => Command::Act(ActionAst::Invoke(index_of(answers.get(1), world)?)),
        "ext terrain" => Command::Act(ActionAst::Terrain),
        "ext genocided" => Command::Act(ActionAst::ListGenocided),
        _ => return None,
    })
}

/// `#ride`: towards the direction C read, or off the steed when it asked
/// for none. A further `yn` answers the debug mode's questions.
// C: steed.c doride
fn ridden(answers: &[&str]) -> Command {
    let Some(key) = answers.iter().find_map(|a| a.strip_prefix("yn ")) else {
        return Command::Act(ActionAst::Ride(None));
    };
    match zap_direction(key) {
        Some(dir) => Command::Act(ActionAst::Ride(Some(dir))),
        None => Command::Inventory, // the direction was refused: nothing is asked
    }
}

/// `#offer`: of what lies here, or of a carried object.
// C: pray.c dosacrifice; eat.c floorfood
fn offered(answers: &[&str], world: &SimulationWorld) -> Option<Command> {
    let mut given = answers[1..].iter().filter(|a| **a != "yn n");
    match given.next() {
        None | Some(&"yn y") => Some(Command::Act(ActionAst::OfferHere)),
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

/// C's debug mode comes to the Astral Plane from the main dungeon, past the Plane of Earth
/// (do.c goto_level, `if (!wizard)`). The engine's `goto_level` knows no debug mode: for this
/// one command the number of the endgame's first level is that of the Astral Plane, in a dungeon
/// that is none, so that no level passes for the Plane of Earth.
pub(super) fn to_astral(actual: &mut SimulationWorld) -> Vec<GameEvent> {
    let top = &mut actual.dungeon.topology;
    let (astral, earth) = (top.astral_level, top.earth_level);
    top.earth_level = DLevel {
        dnum: i16::MIN,
        ..astral
    };
    let post = Messages::materialize_on_level(actual.locale); // flags.verbose
    actual.schedule_goto((astral.dnum, astral.dlevel), 0, None, Some(post));
    actual.ask_teleport(TeleportStage::Level { trycnt: 1 }, TeleportAfter::Nothing);
    let events = actual.step_player_action(ActionAst::Answer(Reply::Quit));
    actual.dungeon.topology.earth_level = earth;
    events
}

/// Whether `m` is the prompt of a look about the map, which the engine asks
/// and which C's trace shows as a message.
// C: detect.c browse_map
pub(super) fn browses(m: &str) -> bool {
    use nethacked_i18n::BrowseGoal as G;
    let goals = [
        G::Gold,
        G::Food,
        G::Object,
        G::Monster,
        G::Trap,
        G::Location,
    ];
    let goals = goals.map(|goal| goal.text(Locale::En));
    let any = Messages::anything_of_interest(Locale::En);
    m.strip_prefix("Move cursor to ").is_some_and(|goal| {
        let mut goals = goals.iter().chain([&any]);
        goals.any(|known| goal.starts_with(known))
    })
}

/// Where the cursor starts: on what a wielded polearm can hit, else on her.
// C: apply.c use_pole
pub(super) fn cursor_start(w: &SimulationWorld, said: &[String]) -> Coord {
    let hits = said.iter().any(|m| m == Messages::where_to_hit(Locale::En));
    let uwep = w.uwep().and_then(|id| w.weapon_obj(id));
    match hits && uwep.as_ref().is_some_and(is_pole) {
        true => w.pole_starts_at(),
        false => w.hero_coord(),
    }
}
