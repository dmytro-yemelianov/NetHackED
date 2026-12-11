//! The item prompt of a command (C `invent.c getobj`).
//!
//! A command describes its prompt with an [`ItemQuery`]: the C word, the C
//! callback as a [`Fit`] per carried item, and the C flags. [`ask_item`]
//! builds the prompt, reads the next answer and returns the pick, or the
//! reply that ends the command (an `Ask` for the next answer or a refusal).

use nethacked_arena::{ItemId, ItemRecord};
use nethacked_i18n::Messages;
use nethacked_sim::SimulationWorld;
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
    /// and "else" joins "You don't have anything to <verb>." (C
    /// `GETOBJ_EXCLUDE_INACCESS`).
    Inaccess,
    /// "That is a silly thing to <verb>." (C `GETOBJ_EXCLUDE`).
    Exclude,
}

/// One command's item prompt.
#[derive(Debug, Clone, Copy)]
pub struct ItemQuery {
    /// The C `getobj` word ("zap", "drink", ...).
    pub verb: &'static str,
    /// The C callback, by carried index.
    pub fit: fn(&SimulationWorld, usize) -> Fit,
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
    w.arena.items_carried_by(w.player_id)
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
    let all = s.inventory();
    let fits: Vec<Fit> = (0..all.len()).map(|i| (q.fit)(world, i)).collect();
    let prompt = item_prompt(cmd, q, all, &fits, loc)?;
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
            _ => match letter_index(letter, fits.len()) {
                // C: `throw` with a count and no such object returns NULL
                None if count > 0 && q.verb == "throw" => return Err(refuse("")),
                None => answers.say(Messages::no_such_object(loc)),
                Some(i) => match counted_pick(world, q, i, fits[i], count) {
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

/// C `getobj`'s checks of a picked letter, in its order: gold the callback
/// excludes, `throw`'s one-at-a-time rule, more than the stack holds, then
/// the callback's `GETOBJ_EXCLUDE`.
// C: invent.c getobj
fn counted_pick(w: &SimulationWorld, q: &ItemQuery, i: usize, fit: Fit, count: u32) -> Picked {
    let loc = w.locale;
    let Some(item) = carried(w, i) else {
        return Picked::Again(Messages::no_such_object(loc).into());
    };
    let (coins, quan) = (item.class == ItemClass::Coin, item.quantity);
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
    match fit {
        Fit::Exclude => Picked::End(refuse(Messages::silly_thing(q.verb, loc))),
        _ if count > 0 && count < quan => Picked::Pick(ItemPick::Count(i, count)),
        _ => Picked::Pick(ItemPick::Index(i)),
    }
}

/// C `getobj` before its loop: the prompt, or the refusal when nothing fits.
/// `candidates` is what `?` lists: the suggested items, or the downplayed
/// ones when none is suggested (C `altlets`, invent.c:1969).
#[allow(clippy::result_large_err)]
fn item_prompt(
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

/// The carried index of `letter` among `count` items (`#` is the first `#`).
fn letter_index(letter: char, count: usize) -> Option<usize> {
    let index = match letter {
        'a'..='z' => letter as usize - 'a' as usize,
        'A'..='Z' => letter as usize - 'A' as usize + 26,
        '#' => 52,
        _ => return None,
    };
    (index < count).then_some(index)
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

/// C `invent.c compactify`: a run of three or more consecutive letters
/// becomes `x-y`, and three or more `#` become `#-#`.
fn compactify(letters: &[char]) -> String {
    let follows = |a: char, b: char| {
        if a == '#' {
            b == '#'
        } else {
            b as u32 == a as u32 + 1
        }
    };
    let mut out = String::new();
    let mut i = 0;
    while i < letters.len() {
        let mut j = i + 1;
        while j < letters.len() && follows(letters[j - 1], letters[j]) {
            j += 1;
        }
        if j - i >= 3 {
            out.extend([letters[i], '-', letters[j - 1]]);
        } else {
            out.extend(&letters[i..j]);
        }
        i = j;
    }
    out
}
