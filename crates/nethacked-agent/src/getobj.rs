//! The item prompt of a command (C `invent.c getobj`).
//!
//! A command describes its prompt with an [`ItemQuery`]: the C word, the C
//! callback as a [`Fit`] per carried item, and the C flags. [`ask_item`]
//! builds the prompt, reads the next answer and returns the pick, or the
//! reply that ends the command (an `Ask` for the next answer or a refusal).

use nethacked_arena::{ItemId, ItemRecord};
use nethacked_i18n::Messages;
use nethacked_sim::SimulationWorld;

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
    /// `-` (bare hands, self) is a suggested choice.
    pub allow_hands: bool,
}

/// What the item prompt picked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemPick {
    /// A carried item, by carried index.
    Index(usize),
    /// `-` where [`ItemQuery::allow_hands`].
    Hands,
}

/// A cursor over the answers passed to [`AgentSession::command`].
#[derive(Debug, Clone)]
pub struct Answers<'a> {
    list: &'a [Answer],
    next: usize,
}

impl<'a> Answers<'a> {
    pub fn new(list: &'a [Answer]) -> Self {
        Self { list, next: 0 }
    }

    /// The next answer, consumed.
    pub fn take(&mut self) -> Option<&'a Answer> {
        let answer = self.list.get(self.next)?;
        self.next += 1;
        Some(answer)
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
    let candidates: Vec<ItemChoice> = all
        .iter()
        .zip(&fits)
        .filter(|(_, fit)| **fit == Fit::Suggest)
        .map(|(choice, _)| choice.clone())
        .collect();
    let forced = q.prompt_always || fits.contains(&Fit::Downplay);
    if candidates.is_empty() && !forced && !q.allow_hands {
        return Err(refuse(Messages::nothing_to(q.verb, loc)));
    }
    let line = Messages::getobj_prompt(q.verb, &prompt_letters(&candidates, q.allow_hands), loc);
    let kind = PromptKind::Item {
        verb: q.verb.to_string(),
        candidates,
        all,
    };
    let mut text = line.clone();
    loop {
        let letter = match answers.take() {
            None => {
                let id = format!("getobj:{cmd}");
                return Err(Reply::Ask(Prompt { id, text, kind }));
            }
            Some(Answer::Item(letter)) => *letter,
            Some(Answer::Cancel) => return Err(refuse(Messages::never_mind(loc))),
            Some(_) => return Err(refuse("")),
        };
        match letter {
            '-' if q.allow_hands => return Ok(ItemPick::Hands),
            '-' => return Err(refuse("")),
            // The menu is the frontend's; nothing picked there asks again.
            '?' | '*' => text = line.clone(),
            _ => match letter_index(letter, fits.len()) {
                None => text = format!("{}  {line}", Messages::no_such_object(loc)),
                Some(i) if fits[i] == Fit::Exclude => {
                    return Err(refuse(Messages::silly_thing(q.verb, loc)))
                }
                Some(i) => return Ok(ItemPick::Index(i)),
            },
        }
    }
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

/// The letters between the brackets: `- ` first when hands are a choice,
/// compacted when more than five are suggested (`invent.c:1835`, `:1912`).
fn prompt_letters(candidates: &[ItemChoice], allow_hands: bool) -> String {
    let letters: Vec<char> = candidates.iter().map(|c| c.letter).collect();
    let letters = if letters.len() > 5 {
        compactify(&letters)
    } else {
        letters.into_iter().collect()
    };
    match (allow_hands, letters.is_empty()) {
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
