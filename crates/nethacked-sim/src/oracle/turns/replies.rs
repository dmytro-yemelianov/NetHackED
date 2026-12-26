//! The answers C was given, as the engine's replies to its pending questions.

use nethacked_arena::ItemId;
use nethacked_core::Reply;
use nethacked_data::object_tables::DEF_INV_ORDER;
use nethacked_types::Coord;

use crate::question::{
    ItemsAsk, ItemsQuestion, LootQuestion, LootStage, LootStep, MagicAsk, MagicQuestion,
    MonsterQuestion, MusicStage, PendingQuestion, QuestionKind, QuestionRow, TeleportQuestion,
    TeleportStage, TipQuestion, TipStage, UntrapStage,
};
use crate::world::SimulationWorld;

/// The next of C's `answers` as the reply to a pending question of a shop, a dig or a lock; `None` when none is
/// pending. C read Escape where it was given no more.
pub(super) fn shop_reply<'a>(
    world: &SimulationWorld,
    answers: &mut impl Iterator<Item = &'a String>,
) -> Option<Reply> {
    let q = match &world.pending {
        Some(PendingQuestion::Items(q)) => return Some(items_reply(q, answers)),
        Some(PendingQuestion::Pay(q)) => q,
        Some(PendingQuestion::Loot(q)) => return Some(loot_reply(q, world, answers)),
        Some(PendingQuestion::Tip(q)) => return Some(tip_reply(q, answers)),
        Some(PendingQuestion::Magic(MagicQuestion {
            ask: MagicAsk::AddToEngraving { .. },
            ..
        })) => {
            answers.next(); // what she writes with
            return yes_no_quit(answers);
        }
        Some(q) if asks_ynq(q) => return yes_no_quit(answers),
        Some(q) if asks_a_line(q) => {
            // C's getlin, after the direction of a #chat
            let typed = answers.find_map(|a| a.strip_prefix("line "));
            return Some(typed.map_or(Reply::Quit, typed_line));
        }
        Some(q) if asks_a_key(q) => {
            let key = answers.next().and_then(|a| a.strip_prefix("yn "));
            return Some(key.map_or(Reply::Quit, |k| Reply::Text(k.into())));
        }
        Some(
            PendingQuestion::Trap(_)
            | PendingQuestion::Feature(_)
            | PendingQuestion::Candle(_)
            | PendingQuestion::Climb(_)
            | PendingQuestion::Attack(_)
            | PendingQuestion::Teleport(_)
            | PendingQuestion::Magic(MagicQuestion {
                ask: MagicAsk::Become { .. } | MagicAsk::WereChange { .. } | MagicAsk::RemainBeast,
                ..
            }),
        ) => {
            return Some(match answers.next().map(String::as_str) {
                Some("yn y") => Reply::Yes,
                _ => Reply::No,
            });
        }
        Some(PendingQuestion::Magic(MagicQuestion {
            ask: MagicAsk::WriteWhat { paper, .. },
            ..
        })) => return Some(write_reply(*paper == ItemId::default(), answers)),
        Some(PendingQuestion::Magic(q)) => return Some(magic_reply(q, answers)),
        Some(PendingQuestion::Position(_)) => return Some(position_reply(answers)),
        // a menu C left with nothing chosen
        Some(PendingQuestion::Identify(q)) => return Some(picked_rows(&q.rows, answers)),
        _ => return None,
    };
    let Some(letters) = answers.next().and_then(|a| a.strip_prefix("pick ")) else {
        return Some(Reply::Quit);
    };
    let picked = |(_, r): &(usize, &QuestionRow)| letters.contains(r.letter);
    let rows = q.rows.iter().enumerate().filter(picked);
    Some(Reply::Picks(rows.map(|(i, _)| (i, 0)).collect()))
}

/// The answer to a question of M7b's commands and items, by its kind: C's
/// `yn`, `getlin`, `getobj`, `getdir`, menu or cursor.
fn items_reply<'a>(q: &ItemsQuestion, answers: &mut impl Iterator<Item = &'a String>) -> Reply {
    match q.view().kind {
        QuestionKind::Menu => match picked_rows(&q.rows, answers) {
            // a row of explore or debug mode, which the engine does not offer
            Reply::Picks(none) if none.is_empty() => Reply::Quit,
            picks => picks,
        },
        QuestionKind::Position => position_reply(answers),
        QuestionKind::Text => {
            // a symbol of the crystal ball may be typed as a line
            let typed = answers.next();
            let typed = typed.and_then(|a| a.strip_prefix("yn ").or(a.strip_prefix("line ")));
            typed.map_or(Reply::Quit, typed_line)
        }
        // "Continue eating?" and the like take no `q`: C reads it as no
        _ if !matches!(q.ask, ItemsAsk::Floor { .. }) => match answers.next() {
            Some(a) if a == "yn y" => Reply::Yes,
            _ => Reply::No,
        },
        _ => yes_no_quit(answers).unwrap_or(Reply::Quit),
    }
}

/// The rows of a menu whose letters, or words, C was given: none when it was left.
fn picked_rows<'a>(rows: &[QuestionRow], answers: &mut impl Iterator<Item = &'a String>) -> Reply {
    let answer = answers.next().map_or("", String::as_str);
    let words = answer.strip_prefix("pickrow ");
    let keys = answer.strip_prefix("pick ");
    let picked = rows.iter().enumerate().filter(|(_, r)| {
        keys.is_some_and(|k| k.contains(r.letter)) || words.is_some_and(|w| r.text.contains(w))
    });
    Reply::Picks(picked.map(|(i, _)| (i, 0)).collect())
}

/// Whether C's `getlin` asks `q`.
fn asks_a_line(q: &PendingQuestion) -> bool {
    matches!(
        q,
        PendingQuestion::Monster(MonsterQuestion {
            kind: QuestionKind::Text,
            ..
        }) | PendingQuestion::Magic(MagicQuestion {
            ask: MagicAsk::BecomeKind { .. },
            ..
        }) | PendingQuestion::Priest(_)
            | PendingQuestion::Call(_)
            | PendingQuestion::Wish(_)
            | PendingQuestion::Annotate(_)
            | PendingQuestion::Music(_)
            | PendingQuestion::Teleport(TeleportQuestion {
                stage: TeleportStage::Level { .. },
                ..
            })
    )
}

/// The line C was given; its Escape is one that starts with that character.
fn typed_line(line: &str) -> Reply {
    match line.strip_prefix('\u{1b}') {
        Some(_) => Reply::Quit,
        None => Reply::Text(line.into()),
    }
}

/// The answer to a question of magic, by its kind.
fn magic_reply<'a>(q: &MagicQuestion, answers: &mut impl Iterator<Item = &'a String>) -> Reply {
    match q.view().kind {
        QuestionKind::Position => position_reply(answers),
        QuestionKind::Text => {
            let key = answers.next();
            let key = key.and_then(|a| a.strip_prefix("yn ").or(a.strip_prefix("line ")));
            key.map_or(Reply::Quit, typed_line)
        }
        QuestionKind::Menu => match picked_rows(&q.rows, answers) {
            // a row of explore or debug mode, which the engine does not offer
            Reply::Picks(none) if none.is_empty() => Reply::Quit,
            picks => picks,
        },
        _ => yes_no_quit(answers).unwrap_or(Reply::Quit),
    }
}

/// The paper by its letter, then what to write on it.
fn write_reply<'a>(paper: bool, answers: &mut impl Iterator<Item = &'a String>) -> Reply {
    let prefix = if paper { "yn " } else { "line " };
    let typed = answers.next().and_then(|a| a.strip_prefix(prefix));
    typed.map_or(Reply::Quit, |t| Reply::Text(t.into()))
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
        PendingQuestion::Magic(MagicQuestion { ask, .. }) => matches!(ask, MagicAsk::Offer { .. }),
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

/// C `ynq`'s answer, where `a` is "all": C takes it only where it offers it.
fn yes_no_quit<'a>(answers: &mut impl Iterator<Item = &'a String>) -> Option<Reply> {
    Some(match answers.next().map(String::as_str) {
        Some("yn y" | "yn a") => Reply::Yes,
        Some("yn n") => Reply::No,
        _ => Reply::Quit,
    })
}

/// C's line without what its debug mode adds (the kit's C has it, the engine has not):
/// priest.c:649's " (base %ld)" and insight.c:3284's " (%d; hungry %ld; apport %d)". And
/// eat.c:2184's line of an apple on macOS where the engine says UNIX's "Core dumped.".
pub(super) fn without_debug(msg: &str) -> String {
    if msg == "Delicious!  Must be a Macintosh!" {
        return "Core dumped.".into();
    }
    if let Some((who, rest)) = msg.split_once(", tame (") {
        if let Some((_, rest)) = rest
            .split_once(')')
            .filter(|_| who.starts_with("Status of "))
        {
            return format!("{who}, tame{rest}");
        }
    }
    match msg.split_once(" (base ") {
        Some((line, _)) if msg.ends_with(").") => format!("{line}."),
        _ => msg.to_string(),
    }
}
