//! The choice of a character, which waits before there is a world: the four
//! picks, the filter, the question that is asked, and the random stream that
//! the new game goes on with. What C's menus ask and which picks they allow
//! (role.c `genl_player_setup`, `rigid_role_checks`, `ok_role` and the rest) is
//! card R1's port; this is what it works on.

use nethacked_core::Reply;
use nethacked_data::choice::{CharacterPicks, Pick};
use nethacked_data::{CharacterConfig, PetType};
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;
use serde::{Deserialize, Serialize};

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
            ChoiceAsk::PickForMe | ChoiceAsk::Confirm => QuestionKind::YesNoQuit,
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
        self.question = Some(ChoiceQuestion { ask, prompt, rows });
    }

    /// The question to show, if any.
    pub fn pending_question(&self) -> Option<QuestionView> {
        let q = self.question.as_ref()?;
        Some(QuestionView {
            text: q.prompt.clone(),
            kind: q.ask.kind(),
            rows: SimulationWorld::text_rows(q.rows.iter().cloned()),
            heads: Vec::new(),
            browse: None,
        })
    }

    /// The answer to the question asked; a reply of another kind leaves it.
    // not ported: what the answer picks, genl_player_setup's (R1)
    pub fn answer(&mut self, reply: &Reply) {
        let Some(kind) = self.question.as_ref().map(|q| q.ask.kind()) else {
            return;
        };
        let takes = matches!(
            (kind, reply),
            (_, Reply::Quit)
                | (QuestionKind::Menu, Reply::Picks(_))
                | (QuestionKind::YesNoQuit, Reply::Yes | Reply::No)
        );
        if takes {
            self.question = None;
            self.randrole(false);
        }
    }

    /// C `newgame` of the chosen character, on the stream the choice has left;
    /// `None` while a pick is open.
    pub fn newgame(self) -> Option<SimulationWorld> {
        let config = self.config()?;
        let stream = Stream {
            seed: self.seed,
            rng: self.rng,
        };
        Some(SimulationWorld::new_with_character_and_ruleset(
            stream,
            config,
            Ruleset::vanilla(),
            RulesetRef::vanilla(),
        ))
    }
}
