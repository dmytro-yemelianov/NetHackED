//! The questions of magic (M7a): what each asks, with C's words, and its
//! state. The port of the asking function opens one and goes on from its
//! answer; until then an answer of the right kind ends the question.

use nethacked_arena::{ActorId, ItemId};
use nethacked_core::{energy::NORMAL_SPEED, Reply};
use nethacked_types::Coord;
use serde::{Deserialize, Serialize};

use super::{CallQuestion, PendingQuestion, QuestionKind, QuestionRow, QuestionView};
use crate::engrave::Doengrave;
use crate::events::GameEvent;
use crate::spell::cast::Casting;
use crate::world::{say, SimulationWorld};

/// What is asked, with what its answer needs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum MagicAsk {
    /// spell.c `spelleffects` -> `getdir`.
    CastDirection { casting: Casting },
    /// spell.c `throwspell` -> `getpos`.
    CastWhere { casting: Casting },
    /// apply.c `jump` -> `getpos`; `magic` is C `jumping_is_magic`, with
    /// the spell it belongs to.
    JumpWhere {
        magic: i32,
        casting: Option<Casting>,
    },
    /// detect.c `browse_map` -> `getpos`: a look about the map.
    Browse { view: BrowseView },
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
    WereChange {
        mnum: usize,
        /// The caller's exercise, which waits for the answer (potion.c
        /// `peffect_water`).
        #[serde(default)]
        exercise: Option<(crate::attributes::Attr, bool)>,
    },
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

/// What a `Browse` question shows (C `getpos` with `iflags.terrainmode`):
/// the layers of `ter_typ` and what was detected.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BrowseView {
    pub ter_typ: u32,
    /// Monsters detected, each at its square.
    pub monsters: Vec<(Coord, ActorId)>,
    /// Objects detected, each at its square.
    pub objects: Vec<(Coord, ItemId)>,
}

impl BrowseView {
    /// Magic detection, rather than `#terrain`.
    // C: flag.h TER_DETECT
    pub fn detects(&self) -> bool {
        self.ter_typ & crate::detect::TER_DETECT != 0
    }

    /// The map stays under what was found; the others begin with a clear screen.
    // C: flag.h TER_MAP; detect.c cls in the detections without it
    pub fn keeps_map(&self) -> bool {
        self.ter_typ & crate::detect::TER_MAP != 0
    }

    // C: flag.h TER_TRP
    pub fn keeps_traps(&self) -> bool {
        self.ter_typ & crate::detect::TER_TRP != 0
    }
}

/// A question of magic.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MagicQuestion {
    pub ask: MagicAsk,
    /// C's `qbuf`, or the menu's title.
    pub prompt: String,
    /// A menu's rows; empty for the other kinds.
    pub rows: Vec<QuestionRow>,
    /// A menu's headings, each with the row it stands before.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub heads: Vec<(usize, String)>,
    /// Energy the command spent before it asked.
    #[serde(default)]
    pub spent: u32,
    /// `trycall`'s question, which waits for the end of a look about the map.
    pub then_call: Option<CallQuestion>,
}

impl MagicAsk {
    fn kind(&self) -> QuestionKind {
        use MagicAsk as A;
        match self {
            A::CastDirection { .. } | A::MirrorDirection { .. } => QuestionKind::Text,
            A::BecomeKind { .. } | A::WriteWhat { .. } => QuestionKind::Text,
            A::CastWhere { .. } | A::JumpWhere { .. } | A::CloudWhere { .. } | A::Browse { .. } => {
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
            heads: self.heads.clone(),
            browse: match &self.ask {
                MagicAsk::Browse { view } => Some(view.clone()),
                _ => None,
            },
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
            heads: Vec::new(),
            spent: 0,
            then_call: None,
        };
        debug_assert!(self.pending.is_none(), "a question waits already");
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

    /// Puts `heading` over the rows of the menu just asked.
    pub(crate) fn head_magic(&mut self, heading: String) {
        if let Some(PendingQuestion::Magic(q)) = &mut self.pending {
            q.heads = vec![(0, heading)];
        }
    }

    /// The answer: a wrong kind of reply shows the question again.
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
        self.answer_form(&q.ask, &reply, &mut events);
        match &q.ask {
            MagicAsk::BreakWand { wand } => self.answer_break_wand(*wand, &reply, &mut events),
            MagicAsk::MirrorDirection { mirror } => {
                self.answer_mirror(*mirror, reply, &mut events);
            }
            MagicAsk::CastDirection { .. }
            | MagicAsk::CastWhere { .. }
            | MagicAsk::JumpWhere { .. } => self.answer_aim(&q.ask, reply, &mut events),
            MagicAsk::SpellList | MagicAsk::SwapSpell { .. } | MagicAsk::SortSpells => {
                self.answer_spell_menu(&q.ask, &reply);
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
            MagicAsk::AddToEngraving { writing, text } => {
                self.answer_add_to_engraving(((**writing).clone(), text), &reply, &mut events);
            }
            MagicAsk::EarlierWishes { wishes } => {
                self.answer_earlier_wish(wishes, &reply, &mut events);
            }
            MagicAsk::RefreshSpell { .. } | MagicAsk::DifficultBook { .. } => {
                self.answer_study(&q.ask, reply == Reply::Yes, &mut events);
            }
            MagicAsk::WriteWhat { pen, paper } => {
                if self.answer_write((*pen, *paper), &reply, &mut events) {
                    self.scheduler.hero_act(NORMAL_SPEED);
                    return events;
                }
            }
            _ => {}
        }
        self.magic_is_answered(q.then_call, q.spent);
        events
    }

    /// The command goes on with `trycall`'s question, and takes its time when
    /// that is answered; else it ends here.
    fn magic_is_answered(&mut self, then_call: Option<CallQuestion>, spent: u32) {
        if let Some(call) = then_call {
            self.pending = Some(PendingQuestion::Call(CallQuestion { spent, ..call }));
        } else if spent >= NORMAL_SPEED {
            self.scheduler.hero_act(spent);
        }
    }

    /// The answer to where the hero looks with the `mirror`.
    fn answer_mirror(&mut self, mirror: ItemId, reply: Reply, events: &mut Vec<GameEvent>) {
        let dir = self.getdir_reply(reply, events);
        if let Some(dir) = dir {
            self.mirror_towards(mirror, dir, events);
        }
        self.applied(mirror, dir.is_some(), events);
    }

    /// The answer to where a spell, or a jump, goes.
    fn answer_aim(&mut self, ask: &MagicAsk, reply: Reply, events: &mut Vec<GameEvent>) {
        let (casting, took) = match (ask, reply) {
            (MagicAsk::CastDirection { casting }, reply) => {
                let dir = self.getdir_reply(reply, events);
                self.cast_toward(casting.book, dir.is_some(), events);
                (Some(*casting), true)
            }
            (MagicAsk::CastWhere { casting }, reply) => {
                if let Reply::Position(at) = reply {
                    self.throwspell_at(*casting, at, events);
                }
                (Some(*casting), true)
            }
            (MagicAsk::JumpWhere { magic, casting }, reply) => {
                let took = match reply {
                    Reply::Position(at) => self.jump_to(at, *magic, events),
                    _ => false,
                };
                if casting.is_some() {
                    self.jump_is_cast(took, events);
                }
                (*casting, took)
            }
            _ => return,
        };
        if let Some(casting) = casting {
            self.spell_is_cast(casting, events);
        }
        if took || casting.is_some() {
            self.scheduler.hero_act(NORMAL_SPEED);
        }
    }
}
