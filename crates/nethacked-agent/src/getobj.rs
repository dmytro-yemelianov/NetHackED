//! The item prompt of a command (C `invent.c getobj`).
//!
//! A command describes its prompt with an [`ItemQuery`]: the C word, the C
//! callback as a [`Fit`] per carried item, and the C flags. [`ask_item`]
//! builds the prompt, reads the next answer and returns the pick, or the
//! reply that ends the command (an `Ask` for the next answer or a refusal).
//! The hero's gold is the first object of C's pack, with the letter `$`; the
//! engine keeps it as a number, the purse, so it is a pick of its own.

use nethacked_arena::{ItemId, ItemRecord};
use nethacked_i18n::Messages;
use nethacked_sim::{compactify, SimulationWorld};
use nethacked_types::{ItemClass, Locale};

use crate::command::{refuse, Answer, ItemChoice, Prompt, PromptKind, Reply};
use crate::session::AgentSession;

/// C `GETOBJ_*` callback results.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fit {
    /// Listed in the prompt (C `GETOBJ_SUGGEST`).
    Suggest,
    /// Accepted but not listed; forces the prompt (C `GETOBJ_DOWNPLAY`).
    Downplay,
    /// Accepted; the command refuses it in its own words.
    ExcludeSelectable,
    /// Accepted but not listed; the command refuses it in its own words,
    /// and "else" joins "You don't have anything to `<verb>`." (C
    /// `GETOBJ_EXCLUDE_INACCESS`).
    Inaccess,
    /// "That is a silly thing to `<verb>`." (C `GETOBJ_EXCLUDE`).
    Exclude,
}

/// One command's item prompt.
#[derive(Debug, Clone, Copy)]
pub struct ItemQuery<'v> {
    /// The C `getobj` word ("zap", "drink", ...).
    pub verb: &'v str,
    /// The C callback, by carried index, for what is not gold.
    pub fit: fn(&SimulationWorld, usize) -> Fit,
    /// The C callback for gold (`COIN_CLASS`).
    pub gold: Fit,
    /// C `GETOBJ_PROMPT`: ask even with no candidate.
    pub prompt_always: bool,
    /// The C callback for `-` (bare hands, self): `Suggest` lists it,
    /// `Downplay` accepts it unlisted, `Exclude` mimes.
    pub hands: Fit,
    /// C `GETOBJ_ALLOWCNT`: [`Answer::ItemCount`] may pick part of a stack.
    pub allow_count: bool,
}

/// What the item prompt picked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemPick {
    /// A carried item, by carried index.
    Index(usize),
    /// `-` where [`ItemQuery::hands`] is not `Exclude`.
    Hands,
    /// A carried item and a count below its quantity (C getobj's
    /// `splitobj`), where [`ItemQuery::allow_count`] is set.
    Count(usize, u32),
    /// The hero's gold, or a count below all of it.
    Purse(Option<u32>),
}

/// A cursor over the answers passed to [`AgentSession::command`].
#[derive(Debug, Clone)]
pub struct Answers<'a> {
    list: &'a [Answer],
    next: usize,
    /// What C printed since the last answer was taken: the reply shows it.
    said: Vec<String>,
}

impl<'a> Answers<'a> {
    pub fn new(list: &'a [Answer]) -> Self {
        Self {
            list,
            next: 0,
            said: Vec::new(),
        }
    }

    /// No answer came with the command.
    pub(crate) fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    /// The next answer, consumed.
    pub fn take(&mut self) -> Option<&'a Answer> {
        let answer = self.list.get(self.next)?;
        self.next += 1;
        self.said.clear();
        Some(answer)
    }

    /// A line C prints between two prompts.
    pub(crate) fn say(&mut self, line: impl Into<String>) {
        self.said.push(line.into());
    }

    /// The lines printed since the last answer was taken.
    pub(crate) fn said(&self) -> &[String] {
        &self.said
    }

    /// True when every answer was consumed.
    pub fn is_spent(&self) -> bool {
        self.next >= self.list.len()
    }
}

/// The hero's carried items in inventory order.
pub(crate) fn carried_ids(w: &SimulationWorld) -> Vec<ItemId> {
    w.invent()
}

/// The carried item at `index`.
pub(crate) fn carried(w: &SimulationWorld, index: usize) -> Option<&ItemRecord> {
    let id = *carried_ids(w).get(index)?;
    w.arena.items.get(id)
}

/// C `invent.c getobj`: the pick, or the `Ask` / `Refused` reply.
// The error is an Ask or a Refused reply, never the large Done.
#[allow(clippy::result_large_err)]
pub fn ask_item(
    s: &AgentSession,
    cmd: &str,
    q: &ItemQuery,
    answers: &mut Answers,
) -> Result<ItemPick, Reply> {
    let world = s.world();
    let loc = world.locale;
    let all = s.pack_choices();
    let fits: Vec<Fit> = all.iter().map(|c| fit_of(world, q, c)).collect();
    let prompt = item_prompt(cmd, q, all.clone(), &fits, loc)?;
    loop {
        let (letter, count) = match answers.take() {
            None => {
                let said: String = answers.said().iter().map(|l| format!("{l}  ")).collect();
                let text = format!("{said}{}", prompt.text);
                return Err(Reply::Ask(Prompt { text, ..prompt }));
            }
            Some(Answer::Item(letter)) => (*letter, 0),
            Some(Answer::ItemCount(letter, count)) => (*letter, *count),
            Some(Answer::Cancel) => return Err(refuse(Messages::never_mind(loc))),
            Some(_) => return Err(refuse("")),
        };
        if count > 0 && !q.allow_count {
            answers.say(Messages::no_count_allowed(loc));
            continue;
        }
        match letter {
            '-' if q.hands != Fit::Exclude => return Ok(ItemPick::Hands),
            '-' => return Err(refuse(Messages::mime(q.verb, loc))),
            // The menu is the frontend's; nothing picked there asks again.
            '?' | '*' => {}
            // the first `#` of several
            _ => match all.iter().position(|c| c.letter == letter) {
                // C: `throw` with a count and no such object returns NULL
                None if count > 0 && q.verb == "throw" => return Err(refuse("")),
                None => answers.say(Messages::no_such_object(loc)),
                Some(i) => match counted_pick(world, q, &all[i], fits[i], count) {
                    Picked::Pick(pick) => return Ok(pick),
                    Picked::Again(line) => answers.say(line),
                    Picked::End(reply) => return Err(reply),
                },
            },
        }
    }
}

/// What `getobj` makes of a picked letter.
enum Picked {
    Pick(ItemPick),
    /// Said, then asked again.
    Again(String),
    /// The command ends.
    End(Reply),
}

/// What the C callback of `q` says of `choice`.
fn fit_of(w: &SimulationWorld, q: &ItemQuery, choice: &ItemChoice) -> Fit {
    match choice.index {
        Some(i) if !carried(w, i).is_some_and(|o| o.class == ItemClass::Coin) => (q.fit)(w, i),
        _ => q.gold,
    }
}

/// C `getobj`'s checks of a picked letter, in its order: gold the callback
/// excludes, `throw`'s one-at-a-time rule, more than the stack holds, then
/// the callback's `GETOBJ_EXCLUDE`.
// C: invent.c getobj
fn counted_pick(
    w: &SimulationWorld,
    q: &ItemQuery,
    choice: &ItemChoice,
    fit: Fit,
    count: u32,
) -> Picked {
    let loc = w.locale;
    let item = choice.index.and_then(|i| carried(w, i));
    let coins = item.is_none_or(|item| item.class == ItemClass::Coin);
    let quan = item.map_or(w.player_gold, |item| item.quantity);
    if coins && fit == Fit::Exclude {
        return Picked::End(refuse(Messages::cannot_verb_gold(q.verb, loc)));
    }
    if q.verb == "throw" && count > 1 && (!coins || count > quan) {
        return Picked::Again(match count > quan {
            true => Messages::only_have(quan, !coins && quan > 1, loc),
            false => Messages::only_throw_one(loc).into(),
        });
    }
    if count > quan {
        return Picked::Again(Messages::not_that_many(quan, loc));
    }
    let part = (count > 0 && count < quan).then_some(count);
    Picked::Pick(match (choice.index, part) {
        (Some(i), _) if fit == Fit::Exclude => {
            return Picked::End(refuse(w.silly_thing(q.verb, carried_ids(w)[i])))
        }
        (Some(i), Some(count)) => ItemPick::Count(i, count),
        (Some(i), None) => ItemPick::Index(i),
        (None, part) => ItemPick::Purse(part),
    })
}

/// C `getobj` before its loop: the prompt, or the refusal when nothing fits.
/// `candidates` is what `?` lists: the suggested items, or the downplayed
/// ones when none is suggested (C `altlets`, invent.c:1969).
#[allow(clippy::result_large_err)]
pub(crate) fn item_prompt(
    cmd: &str,
    q: &ItemQuery,
    all: Vec<ItemChoice>,
    fits: &[Fit],
    loc: Locale,
) -> Result<Prompt, Reply> {
    let with = |fit: Fit| -> Vec<ItemChoice> {
        let both = all.iter().zip(fits);
        both.filter(|(_, f)| **f == fit)
            .map(|(c, _)| c.clone())
            .collect()
    };
    let suggested = with(Fit::Suggest);
    let forced = q.prompt_always || fits.contains(&Fit::Downplay);
    if suggested.is_empty() && !forced && q.hands == Fit::Exclude {
        let text = match fits.contains(&Fit::Inaccess) {
            true => Messages::nothing_else_to(q.verb, loc),
            false => Messages::nothing_to(q.verb, loc),
        };
        return Err(refuse(text));
    }
    let letters = prompt_letters(&suggested, q.hands == Fit::Suggest);
    let candidates = match suggested.is_empty() {
        true => with(Fit::Downplay),
        false => suggested,
    };
    Ok(Prompt {
        id: format!("getobj:{cmd}"),
        text: Messages::getobj_prompt(q.verb, &letters, loc),
        kind: PromptKind::Item {
            verb: q.verb.to_string(),
            candidates,
            all,
        },
    })
}

/// The letters between the brackets: `- ` first when hands are suggested,
/// compacted when more than five are suggested (`invent.c:1835`, `:1912`).
fn prompt_letters(candidates: &[ItemChoice], hands: bool) -> String {
    let letters: Vec<char> = candidates.iter().map(|c| c.letter).collect();
    let letters = if letters.len() > 5 {
        compactify(&letters)
    } else {
        letters.into_iter().collect()
    };
    match (hands, letters.is_empty()) {
        (true, true) => "-".into(),
        (true, false) => format!("- {letters}"),
        (false, _) => letters,
    }
}
