//! The choice of a character as a tty plays it, for every frontend with keys: the engine's
//! [`CharacterChoice`] asks, this reads a key as C's `yn_function` and `select_menu` do, and
//! keeps the ticks of the menu where more than one row can be picked. What fits together is
//! the engine's.

use std::sync::Arc;

use nethacked_core::Reply;
use nethacked_data::choice::CharacterPicks;
use nethacked_data::ruleset::{Ruleset, RulesetRef};
use nethacked_data::PetType;
use nethacked_sim::{CharacterChoice, ChoiceAsk};
use nethacked_types::Locale;
use serde::Serialize;

use crate::AgentSession;

/// Where the choice stands after a key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChooserStep {
    /// A question waits.
    Asking,
    /// The character is chosen: [`Chooser::into_session`] starts the game.
    Done,
    /// She left, and with it the game.
    Quit,
}

/// A line of the question's window: a row with its letter, or a line of text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ChooserLine {
    /// The key of a row; `None` for a line of text.
    pub key: Option<char>,
    pub text: String,
    /// The row is ticked (a menu of many) or preselected.
    pub on: bool,
}

/// What a frontend draws.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ChooserView {
    pub prompt: String,
    pub lines: Vec<ChooserLine>,
    /// Letters tick rows and Enter takes them, as in the filter.
    pub pick_any: bool,
}

/// A character being chosen, and the ticks of the menu that waits.
pub struct Chooser {
    choice: CharacterChoice,
    locale: Locale,
    ticked: Vec<usize>,
    said: Vec<String>,
}

impl Chooser {
    /// Starts the choice for `name`, whose `-Rog-orc` suffixes pick as C's do, with `picks`.
    // C: allmain.c newgame's start: role.c plnamesuffix, genl_player_setup
    pub fn new(
        seed: u64,
        name: &str,
        pettype: PetType,
        picks: CharacterPicks,
        locale: Locale,
    ) -> Self {
        let mut choice = CharacterChoice::new(seed, name.to_string(), pettype, picks);
        choice.plnamesuffix();
        choice.genl_player_setup(locale);
        let mut chooser = Chooser {
            choice,
            locale,
            ticked: Vec::new(),
            said: Vec::new(),
        };
        chooser.asked();
        chooser
    }

    /// The starting pet, which no question depends on.
    pub fn set_pet(&mut self, pettype: PetType) {
        self.choice.pettype = pettype;
    }

    /// Her name, without the suffixes.
    pub fn name(&self) -> &str {
        &self.choice.name
    }

    pub fn step(&self) -> ChooserStep {
        match (&self.choice.question, self.choice.config()) {
            (Some(_), _) => ChooserStep::Asking,
            (None, Some(_)) => ChooserStep::Done,
            (None, None) => ChooserStep::Quit,
        }
    }

    /// The lines the engine has said since they were last taken.
    pub fn take_messages(&mut self) -> Vec<String> {
        std::mem::take(&mut self.said)
    }

    /// The question to draw; `None` once the choice is over.
    pub fn view(&self) -> Option<ChooserView> {
        let question = self.choice.pending_question()?;
        let mut lines = Vec::new();
        for (i, row) in question.rows.iter().enumerate() {
            let heads = question.heads.iter().filter(|(at, _)| *at == i);
            lines.extend(heads.map(|(_, text)| text_line(text)));
            lines.push(ChooserLine {
                key: Some(row.letter),
                text: row.text.clone(),
                on: self.ticked.contains(&i)
                    || !self.asks(ChoiceAsk::Filter) && self.choice.preselected().contains(&i),
            });
        }
        let after = question.heads.iter();
        let after = after.filter(|(at, _)| *at >= question.rows.len());
        lines.extend(after.map(|(_, text)| text_line(text)));
        Some(ChooserView {
            prompt: question.text,
            lines,
            pick_any: self.asks(ChoiceAsk::Filter),
        })
    }

    /// One key: a character, `\n` or `\r` for Enter, `\x1b` for Escape. A key that answers
    /// nothing leaves the question.
    pub fn key(&mut self, key: char) -> ChooserStep {
        if let Some(reply) = self.reply_of(key) {
            self.choice.answer(&reply, self.locale);
            self.asked();
        }
        self.step()
    }

    /// The character's game, on `ruleset`; `None` unless the choice is done.
    pub fn into_session(
        self,
        ruleset: Arc<Ruleset>,
        ruleset_ref: RulesetRef,
    ) -> Option<Result<AgentSession, String>> {
        self.choice.config()?;
        Some(AgentSession::new_with_choice(
            self.choice,
            ruleset,
            ruleset_ref,
        ))
    }

    fn asks(&self, ask: ChoiceAsk) -> bool {
        self.choice.question.as_ref().is_some_and(|q| q.ask == ask)
    }

    /// A new question has its own ticks, and the engine may have said something.
    fn asked(&mut self) {
        self.ticked = match self.asks(ChoiceAsk::Filter) {
            true => self.choice.preselected().to_vec(),
            false => Vec::new(),
        };
        self.said.extend(self.choice.take_messages());
    }

    // C: role.c genl_player_setup (the answers to yn_function and the menus)
    fn reply_of(&mut self, key: char) -> Option<Reply> {
        let ask = self.choice.question.as_ref()?.ask;
        if key == '\x1b' {
            return Some(Reply::Quit);
        }
        let enter = matches!(key, '\n' | '\r' | ' ');
        if ask == ChoiceAsk::PickForMe {
            return match key.to_ascii_lowercase() {
                _ if enter => Some(Reply::Yes),
                'y' => Some(Reply::Yes),
                'n' => Some(Reply::No),
                'a' | '@' | '*' => Some(Reply::Text("a".into())),
                'q' => Some(Reply::Quit),
                _ => None,
            };
        }
        if ask == ChoiceAsk::Filter {
            return self.filter_key(key, enter);
        }
        let row = match enter {
            true => self.choice.preselected().first().copied(),
            false => self.row_of(key),
        };
        row.map(|row| Reply::Picks(vec![(row, 0)]))
    }

    /// Letters tick and untick; `.` ticks all and `-` none, and Enter takes them.
    fn filter_key(&mut self, key: char, enter: bool) -> Option<Reply> {
        if enter {
            let picks = self.ticked.iter().map(|&row| (row, 0)).collect();
            return Some(Reply::Picks(picks));
        }
        let rows = self.choice.question.as_ref().map_or(0, |q| q.rows.len());
        match key {
            '.' => self.ticked = (0..rows).collect(),
            '-' => self.ticked.clear(),
            _ => {
                let row = self.row_of(key)?;
                match self.ticked.iter().position(|&t| t == row) {
                    Some(at) => drop(self.ticked.remove(at)),
                    None => self.ticked.push(row),
                }
                self.ticked.sort_unstable();
            }
        }
        None
    }

    /// The row of `key`: its letter, else its unseen accelerator.
    fn row_of(&self, key: char) -> Option<usize> {
        let rows = self.choice.pending_question()?.rows;
        let accels = &self.choice.question.as_ref()?.accels;
        let by_letter = rows.iter().position(|row| row.letter == key);
        by_letter.or_else(|| accels.iter().position(|&a| a == Some(key)))
    }
}

fn text_line(text: &str) -> ChooserLine {
    ChooserLine {
        key: None,
        text: text.to_string(),
        on: false,
    }
}

#[cfg(test)]
#[path = "chooser_tests.rs"]
mod tests;
