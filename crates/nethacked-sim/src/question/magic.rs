//! The questions of magic (M7a): what each asks, with C's words, and its
//! state. The port of the asking function opens one and goes on from its
//! answer; until then an answer of the right kind ends the question.

use nethacked_arena::ItemId;
use nethacked_core::{energy::NORMAL_SPEED, Reply};
use nethacked_i18n::Messages;
use serde::{Deserialize, Serialize};

use super::{PendingQuestion, QuestionKind, QuestionRow, QuestionView};
use crate::engrave::Doengrave;
use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

/// What is asked, with what its answer needs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum MagicAsk {
    /// spell.c `spelleffects` -> `getdir`, of the spell at `spell`.
    CastDirection { spell: usize },
    /// spell.c `throwspell` -> `getpos`.
    CastWhere { spell: usize },
    /// apply.c `jump` -> `getpos`; `magic` is C `jumping_is_magic`.
    JumpWhere { magic: bool },
    /// read.c `do_stinking_cloud` -> `getpos`.
    CloudWhere { mention_stinking: bool },
    /// apply.c `use_mirror` -> `getdir`.
    MirrorDirection { mirror: ItemId },
    /// spell.c `study_book`: a spell she still remembers.
    RefreshSpell { book: ItemId },
    /// spell.c `study_book`: a book above her.
    DifficultBook { book: ItemId, very: bool },
    /// spell.c `dovspell`: the spell to move.
    SpellList,
    /// spell.c `dovspell`: what it swaps with.
    SwapSpell { from: usize },
    /// spell.c `spellsortmenu`.
    SortSpells,
    /// eat.c `floorfood("sacrifice")`: the corpse underfoot.
    Offer { corpse: ItemId },
    /// polyself.c `polyself`: the kind, as typed, with `tryct` tries left.
    BecomeKind { psflags: i32, tryct: i32 },
    /// polyself.c `polyself`: "Become %s?".
    Become { mnum: usize, psflags: i32 },
    /// were.c `you_were`.
    WereChange { mnum: usize },
    /// were.c `you_unwere`.
    RemainBeast,
    /// write.c `dowrite`: the marker's text.
    WriteWhat { pen: ItemId, paper: ItemId },
    /// apply.c `do_break_wand`.
    BreakWand { wand: ItemId },
    /// engrave.c `doengrave`: whether to add to what is there; the text comes
    /// with the command.
    AddToEngraving {
        writing: Box<Doengrave>,
        text: String,
    },
    /// zap.c `wish_history_menu`: the wishes, newest first.
    EarlierWishes { wishes: Vec<String> },
}

/// A question of magic.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MagicQuestion {
    pub ask: MagicAsk,
    /// C's `qbuf`, or the menu's title.
    pub prompt: String,
    /// A menu's rows; empty for the other kinds.
    pub rows: Vec<QuestionRow>,
    /// Energy the command spent before it asked.
    #[serde(default)]
    pub spent: u32,
}

impl MagicAsk {
    fn kind(&self) -> QuestionKind {
        use MagicAsk as A;
        match self {
            A::CastDirection { .. } | A::MirrorDirection { .. } => QuestionKind::Text,
            A::BecomeKind { .. } | A::WriteWhat { .. } => QuestionKind::Text,
            A::CastWhere { .. } | A::JumpWhere { .. } | A::CloudWhere { .. } => {
                QuestionKind::Position
            }
            A::SpellList | A::SwapSpell { .. } | A::SortSpells | A::EarlierWishes { .. } => {
                QuestionKind::Menu
            }
            A::Offer { .. } | A::AddToEngraving { .. } => QuestionKind::YesNoQuit,
            A::RefreshSpell { .. } | A::DifficultBook { .. } | A::Become { .. } => {
                QuestionKind::YesNo
            }
            A::WereChange { .. } | A::RemainBeast | A::BreakWand { .. } => QuestionKind::YesNo,
        }
    }

    /// Whether `reply` answers a question of this kind.
    fn takes(&self, reply: &Reply) -> bool {
        matches!(
            (self.kind(), reply),
            (_, Reply::Quit)
                | (QuestionKind::Text, Reply::Text(_))
                | (QuestionKind::Position, Reply::Position(_))
                | (QuestionKind::Menu, Reply::Picks(_))
                | (
                    QuestionKind::YesNo | QuestionKind::YesNoQuit,
                    Reply::Yes | Reply::No
                )
        )
    }
}

impl MagicQuestion {
    pub(crate) fn view(&self) -> QuestionView {
        QuestionView {
            text: self.prompt.clone(),
            kind: self.ask.kind(),
            rows: self.rows.clone(),
            heads: Vec::new(),
        }
    }
}

impl SimulationWorld {
    /// Asks `ask` with C's words `prompt` and, for a menu, its `rows`.
    pub fn ask_magic(&mut self, ask: MagicAsk, prompt: String, rows: Vec<QuestionRow>) {
        let q = MagicQuestion {
            ask,
            prompt,
            rows,
            spent: 0,
        };
        self.pending = Some(PendingQuestion::Magic(q));
    }

    /// The rows of a menu whose choices are no objects: letters from `a`.
    pub fn text_rows(texts: impl IntoIterator<Item = String>) -> Vec<QuestionRow> {
        let letters = ('a'..='z').chain('A'..='Z');
        let rows = letters.zip(texts).map(|(letter, text)| QuestionRow {
            item: ItemId::default(),
            letter,
            text,
        });
        rows.collect()
    }

    /// C `dovspell`'s menu: the spells, and "[sort spells]" where there are two.
    // C: part of spell.c dospellmenu
    pub fn ask_spell_list(&mut self) {
        let loc = self.locale;
        let name = |s: &crate::spell::Spell| Messages::spell_name(self.spell_name(s.sp_id), loc);
        let mut rows = Self::text_rows(self.spells.spl_book.iter().map(name));
        if rows.len() > 1 {
            rows.push(QuestionRow {
                item: ItemId::default(),
                letter: '+',
                text: Messages::sort_spells_row(loc).into(),
            });
        }
        let title = Messages::known_spells_title(loc).into();
        self.ask_magic(MagicAsk::SpellList, title, rows);
    }

    /// The answer: a wrong kind of reply shows the question again.
    // not ported: what follows each other answer (S1)
    pub(crate) fn answer_magic(&mut self, reply: Reply) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let Some(PendingQuestion::Magic(q)) = self.pending.take() else {
            return events;
        };
        if !q.ask.takes(&reply) {
            say(&mut events, &q.prompt);
            self.pending = Some(PendingQuestion::Magic(q));
            return events;
        }
        if let MagicAsk::Offer { corpse } = q.ask {
            self.answer_offer(corpse, &reply, &mut events);
            return events;
        }
        if let MagicAsk::AddToEngraving { writing, text } = q.ask {
            self.answer_add_to_engraving((*writing, &text), &reply, &mut events);
            return events;
        }
        self.answer_form(&q.ask, &reply, &mut events);
        match &q.ask {
            MagicAsk::BreakWand { wand } => self.answer_break_wand(*wand, &reply, &mut events),
            MagicAsk::MirrorDirection { mirror } => {
                if let Some(dir) = self.getdir_reply(reply, &mut events) {
                    self.mirror_towards(*mirror, dir, &mut events);
                    self.scheduler.hero_act(NORMAL_SPEED);
                }
            }
            MagicAsk::CloudWhere { .. } => {
                let at = match reply {
                    Reply::Position(at) => Some(at),
                    _ => None,
                };
                if let Some(row) = q.rows.first() {
                    self.stinking_cloud_at(row.item, at, &mut events);
                }
            }
            MagicAsk::EarlierWishes { wishes } => {
                self.answer_earlier_wish(wishes, &reply, &mut events);
            }
            MagicAsk::WriteWhat { pen, paper } => {
                if self.answer_write((*pen, *paper), &reply, &mut events) {
                    self.scheduler.hero_act(NORMAL_SPEED);
                    return events;
                }
            }
            _ => {}
        }
        if q.spent >= NORMAL_SPEED {
            self.scheduler.hero_act(q.spent);
        }
        events
    }
}
