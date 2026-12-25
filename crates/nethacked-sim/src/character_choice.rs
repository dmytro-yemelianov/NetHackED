//! The choice of a character, which waits before there is a world: the four
//! picks, the filter, the question that is asked, and the random stream that
//! the new game goes on with. [`CharacterChoice::genl_player_setup`] starts it (role.c);
//! `nethacked_data::choice_ok` says which picks go together.

mod draws;
mod menu;
mod setup;

use nethacked_data::choice::{CharacterPicks, Pick};
use nethacked_data::choice_ok::{str2align, str2gend, str2race, str2role};
use nethacked_data::{CharacterConfig, PetType};
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

use crate::question::{QuestionKind, QuestionView};
use crate::world::{SimulationWorld, Stream};
use crate::{Ruleset, RulesetRef};

/// What the choice asks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChoiceAsk {
    /// "Shall I pick a character for you?"
    PickForMe,
    Role,
    Race,
    Gender,
    Alignment,
    /// Which choices to filter out.
    Filter,
    /// "Is this ok?"
    Confirm,
}

impl ChoiceAsk {
    fn kind(self) -> QuestionKind {
        match self {
            // "a", all of it without a last question, is the text "a"
            ChoiceAsk::PickForMe => QuestionKind::YesNoQuit,
            _ => QuestionKind::Menu,
        }
    }
}

/// The question asked, with C's words and, for a menu, its rows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChoiceQuestion {
    pub ask: ChoiceAsk,
    pub prompt: String,
    pub rows: Vec<String>,
    /// C's letter of each row; empty: from `a`.
    #[serde(default)]
    pub letters: Vec<char>,
    /// The unseen second key of each row, if it has one.
    #[serde(default)]
    pub accels: Vec<Option<char>>,
    /// The lines of the menu that are no rows, each with the row it stands before.
    #[serde(default)]
    pub heads: Vec<(usize, String)>,
    /// The rows that are picked from the start (C `MENU_ITEMFLAGS_SELECTED`).
    #[serde(default)]
    pub on: Vec<usize>,
}

/// A character being chosen.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CharacterChoice {
    pub name: String,
    pub pettype: PetType,
    /// C `flags.initrole`, `initrace`, `initgend`, `initalign` and the filter.
    pub picks: CharacterPicks,
    pub seed: u64,
    pub rng: ChaCha8Rng,
    pub question: Option<ChoiceQuestion>,
    /// C `picksomething`: she had something to choose, so what she picked is confirmed.
    #[serde(default)]
    pub(crate) picksomething: bool,
    /// The menu that led to the filter, which C goes back to.
    #[serde(default)]
    pub(crate) filter_from: Option<ChoiceAsk>,
    /// The lines C says during the choice, not yet taken.
    #[serde(default)]
    pub(crate) messages: Vec<String>,
    /// C's draws, in a replay.
    #[cfg(feature = "oracle")]
    #[serde(skip)]
    pub(crate) tape: crate::oracle::Tape,
}

impl CharacterChoice {
    pub fn new(seed: u64, name: String, pettype: PetType, picks: CharacterPicks) -> Self {
        CharacterChoice {
            name,
            pettype,
            picks,
            seed,
            rng: ChaCha8Rng::seed_from_u64(seed),
            question: None,
            picksomething: true,
            filter_from: None,
            messages: Vec::new(),
            #[cfg(feature = "oracle")]
            tape: Default::default(),
        }
    }

    /// A character already chosen: nothing is asked and nothing drawn.
    pub fn from_config(seed: u64, config: CharacterConfig) -> Self {
        let picks = CharacterPicks {
            initrole: Pick::Is(config.role),
            initrace: Pick::Is(config.race),
            initgend: Pick::Is(config.gender),
            initalign: Pick::Is(config.alignment),
            filter: Default::default(),
        };
        Self::new(seed, config.name, config.pettype, picks)
    }

    /// The character, once all four are picked.
    pub fn config(&self) -> Option<CharacterConfig> {
        let p = &self.picks;
        let (Pick::Is(role), Pick::Is(race), Pick::Is(gender), Pick::Is(alignment)) =
            (p.initrole, p.initrace, p.initgend, p.initalign)
        else {
            return None;
        };
        Some(CharacterConfig {
            name: self.name.clone(),
            role,
            race,
            gender,
            alignment,
            pettype: self.pettype,
        })
    }

    /// Asks `ask` with C's words.
    pub fn ask(&mut self, ask: ChoiceAsk, prompt: String, rows: Vec<String>) {
        debug_assert!(self.question.is_none(), "a question waits already");
        self.question = Some(ChoiceQuestion {
            ask,
            prompt,
            rows,
            letters: Vec::new(),
            accels: Vec::new(),
            heads: Vec::new(),
            on: Vec::new(),
        });
    }

    /// The rows of the question that are picked from the start: the one Enter takes, or, in
    /// the filter, those it has now.
    pub fn preselected(&self) -> &[usize] {
        self.question.as_ref().map_or(&[], |q| &q.on)
    }

    /// The lines the choice has said since they were last taken.
    pub fn take_messages(&mut self) -> Vec<String> {
        std::mem::take(&mut self.messages)
    }

    /// The question to show, if any.
    pub fn pending_question(&self) -> Option<QuestionView> {
        let q = self.question.as_ref()?;
        let mut rows = SimulationWorld::text_rows(q.rows.iter().cloned());
        for (row, letter) in rows.iter_mut().zip(&q.letters) {
            row.letter = *letter;
        }
        Some(QuestionView {
            text: q.prompt.clone(),
            kind: q.ask.kind(),
            rows,
            heads: q.heads.clone(),
            browse: None,
        })
    }

    /// Takes the role, race, gender and alignment off the end of her name: "Bilbo-Rog-orc".
    // not modelled: `sysopt.genericusers`, `askname` for a name that is empty, and a login name
    // with a dash of its own (`gp.plnamelen`), which are the start of the game's (M8)
    // C: role.c plnamesuffix
    pub fn plnamesuffix(&mut self) {
        let whole = std::mem::take(&mut self.name);
        let mut words = whole.split('-');
        // commas confuse the record file
        self.name = words.next().unwrap_or_default().replace(',', " ");
        for word in words {
            let (role, race) = (str2role(word), str2race(word));
            let (gend, align) = (str2gend(word), str2align(word));
            if role != Pick::None {
                self.picks.initrole = role;
            } else if race != Pick::None {
                self.picks.initrace = race;
            } else if gend != Pick::None {
                self.picks.initgend = gend;
            } else if align != Pick::None {
                self.picks.initalign = align;
            }
        }
    }

    /// C `newgame` of the chosen character, on the stream the choice has left;
    /// `None` while a pick is open.
    pub fn newgame(self) -> Option<SimulationWorld> {
        self.newgame_with_ruleset(Ruleset::vanilla(), RulesetRef::vanilla())
    }

    /// [`newgame`](Self::newgame) on a rule pack's ruleset.
    pub fn newgame_with_ruleset(
        self,
        ruleset: Arc<Ruleset>,
        ruleset_ref: RulesetRef,
    ) -> Option<SimulationWorld> {
        let config = self.config()?;
        let stream = Stream {
            seed: self.seed,
            rng: self.rng,
        };
        Some(SimulationWorld::new_with_character_and_ruleset(
            stream,
            config,
            ruleset,
            ruleset_ref,
        ))
    }
}
