//! The question the hero must answer before anything else (M4 seam, card X2).
//!
//! C asks in the middle of a command (`yn_function`, `getlin`, a menu) and
//! waits. The engine cannot wait inside a call, so a command that needs an
//! answer stores what its C loop still needs in [`PendingQuestion`] and
//! returns; [`SimulationWorld::pending`] stays set until an
//! [`nethacked_core::ActionAst::Answer`] settles it. While it is set no other
//! action takes time and the monsters do not move
//! (`SimulationWorld::refuse_while_pending`).
//!
//! The questions: `Lift` (K2, pickup.c `lift_object`), `Identify` (D3,
//! invent.c `identify_pack`), `Wish` (Q2, zap.c `makewish`), `Call` (D2,
//! do_name.c `docall`), `Climb` (do.c `doup`), `Attack` (V3, uhitm.c
//! `attack_checks`), `PayDamage` (S2, shk.c `pay_for_damage`), `Pay` (P1, shk.c
//! `menu_pick_pay_items`) and `Sell` (P2, shk.c `sellobj`), with `Priest` (Q4, minion.c `bribe`). Each card builds its own
//! variant with the text of its own i18n line and answers it.
//!
//! A question may come after the command spent its energy. C asks before the
//! monsters move, so the energy waits in the question (`spent`) and the
//! answer spends it (`SimulationWorld::hold_time_while_asked`).

use nethacked_arena::ItemId;
use nethacked_core::{ActionAst, Reply};
use serde::{Deserialize, Serialize};

use crate::events::GameEvent;
use crate::world::SimulationWorld;

mod annotate;
mod attack;
mod call;
mod candle;
pub(crate) mod charge;
mod climb;
mod direction;
mod feature;
mod getobj;
mod identify;
mod items;
mod lift;
mod lock;
mod loot;
mod magic;
mod monster;
mod music;
mod pay;
mod pay_damage;
mod position;
mod priest;
mod sell;
mod teleport;
mod tip;
mod trap;
pub(crate) mod untrap;
mod wish;
mod wish_history;

pub use crate::untrap::GetobjOk;
pub use annotate::AnnotateQuestion;
pub use attack::{Asker, AttackQuestion};
pub use call::CallQuestion;
pub use candle::CandleQuestion;
pub use charge::ChargeQuestion;
pub(crate) use charge::CHARGE;
pub use climb::ClimbQuestion;
pub use direction::{Aim, DirectionQuestion};
pub use feature::{FeatureAsked, FeatureQuestion};
pub(crate) use getobj::{Chosen, Getobj};
pub use identify::IdentifyQuestion;
pub(crate) use identify::Identifying;
pub(crate) use items::DESTROY_ARMOR;
pub use items::{FloorStep, ItemsAsk, ItemsQuestion};
pub(crate) use items::{FLOOR_EAT, FLOOR_TIN, OPEN_TIN};
pub use lift::LiftQuestion;
pub use lock::{LockQuestion, LockStage};
pub use loot::{LootQuestion, LootRun, LootStage, LootStep, StashRest};
pub use magic::{BrowseView, MagicAsk, MagicQuestion};
pub use monster::{MonsterQuestion, MonsterStage, Resume, Seduction, Undress};
pub use music::{MusicQuestion, MusicStage};
pub use pay::PayQuestion;
pub(crate) use pay::{BillStatus, SortBillItem};
pub use pay_damage::{PayDamageQuestion, ZapRest};
pub use position::{PositionPurpose, PositionQuestion};
pub use priest::PriestQuestion;
pub(crate) use sell::Sale;
pub use sell::SellQuestion;
pub use teleport::{TeleportAfter, TeleportQuestion, TeleportStage};
pub use tip::{TipQuestion, TipStage};
pub use trap::{TrapQuestion, TrapStage};
pub use untrap::{UntrapQuestion, UntrapStage};
pub use wish::{WishGiver, WishQuestion};

/// One offered object of a menu question.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuestionRow {
    /// The object offered.
    pub item: ItemId,
    /// Its inventory letter.
    pub letter: char,
    /// What the menu shows for it (`doname`).
    pub text: String,
}

/// What C's loop still needs after an answer comes in: one question, and its
/// state in a file of its own (`question/`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PendingQuestion {
    /// pickup.c `lift_object`.
    Lift(LiftQuestion),
    /// invent.c `identify_pack`.
    Identify(IdentifyQuestion),
    /// zap.c `makewish`.
    Wish(WishQuestion),
    /// do_name.c `docall`.
    Call(CallQuestion),
    /// do.c `doup` on the first level.
    Climb(ClimbQuestion),
    /// uhitm.c `attack_checks` before a peaceful monster.
    Attack(AttackQuestion),
    /// A question in the monsters' part of a turn: minion.c `bribe`, mhitu.c
    /// `doseduce` and `mayberem`, vault.c `invault`.
    Monster(MonsterQuestion),
    /// shk.c `pay_for_damage`.
    PayDamage(PayDamageQuestion),
    /// shk.c `menu_pick_pay_items`.
    Pay(PayQuestion),
    /// shk.c `sellobj`.
    Sell(SellQuestion),
    /// minion.c `bribe` of a priest.
    Priest(PriestQuestion),
    /// getpos.c `getpos`: a square.
    Position(PositionQuestion),
    /// cmd.c `getdir` for dig.c `use_pick_axe` and lock.c `pick_lock`: a movement key.
    Direction(DirectionQuestion),
    /// hack.c `avoid_trap_andor_region` before a known trap or a cloud.
    Trap(TrapQuestion),
    /// teleport.c `dotele`, `level_tele` (E1).
    Teleport(TeleportQuestion),
    /// potion.c `dodrink`, `dodip` at a fountain, a sink or water (F1).
    Feature(FeatureQuestion),
    /// lock.c `pick_lock`, `picklock`, `doforce` (L1).
    Lock(LockQuestion),
    /// trap.c `untrap`, `untrap_box`, `disarm_squeaky_board`.
    Untrap(UntrapQuestion),
    /// dungeon.c `query_annotation`.
    Annotate(AnnotateQuestion),
    /// music.c `do_play_instrument`.
    Music(MusicQuestion),
    /// apply.c `use_candle`.
    Candle(CandleQuestion),
    /// pickup.c `doloot`, `use_container`, `menu_loot`.
    Loot(LootQuestion),
    /// read.c `seffect_charging`.
    Charge(ChargeQuestion),
    /// pickup.c `dotip`, `tipcontainer_gettarget`.
    Tip(TipQuestion),
    /// The questions of M7a's magic.
    Magic(MagicQuestion),
    /// The questions of M7b's commands and items.
    Items(ItemsQuestion),
}

/// How a question is answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum QuestionKind {
    /// Yes or no (`y_n`: `yn_function` with "yn"); Escape is no.
    YesNo,
    /// Yes, no or quit (`yn_function` with "ynq").
    YesNoQuit,
    /// A line of text (`getlin`).
    Text,
    /// A menu of objects (`select_menu`).
    Menu,
    /// A square of the map (`getpos`).
    Position,
}

/// What a frontend shows for the pending question.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuestionView {
    pub text: String,
    pub kind: QuestionKind,
    /// The rows of a menu; empty for the other kinds.
    pub rows: Vec<QuestionRow>,
    /// The headings of a menu that groups its rows itself (C `add_menu_heading`), each with the
    /// row it stands before; empty where the frontend groups them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub heads: Vec<(usize, String)>,
    /// What a `Browse` question shows; `None` for every other question.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub browse: Option<BrowseView>,
}

impl SimulationWorld {
    /// The question the hero must answer, if any.
    pub fn pending_question(&self) -> Option<QuestionView> {
        Some(match self.pending.as_ref()? {
            PendingQuestion::Lift(q) => q.view(),
            PendingQuestion::Identify(q) => q.view(),
            PendingQuestion::Wish(q) => q.view(),
            PendingQuestion::Call(q) => q.view(),
            PendingQuestion::Climb(q) => q.view(),
            PendingQuestion::Attack(q) => q.view(),
            PendingQuestion::Monster(q) => q.view(),
            PendingQuestion::PayDamage(q) => q.view(),
            PendingQuestion::Pay(q) => q.view(),
            PendingQuestion::Sell(q) => q.view(),
            PendingQuestion::Priest(q) => q.view(),
            PendingQuestion::Position(q) => q.view(),
            PendingQuestion::Direction(q) => q.view(),
            PendingQuestion::Trap(q) => q.view(),
            PendingQuestion::Teleport(q) => q.view(),
            PendingQuestion::Feature(q) => q.view(),
            PendingQuestion::Lock(q) => q.view(),
            PendingQuestion::Untrap(q) => q.view(),
            PendingQuestion::Annotate(q) => q.view(),
            PendingQuestion::Music(q) => q.view(),
            PendingQuestion::Candle(q) => q.view(),
            PendingQuestion::Loot(q) => q.view(),
            PendingQuestion::Charge(q) => q.view(),
            PendingQuestion::Tip(q) => q.view(),
            PendingQuestion::Magic(q) => q.view(),
            PendingQuestion::Items(q) => q.view(),
        })
    }

    /// The ordering rule of a pending question, ahead of any state change
    /// of a step. C is blocked inside the question: nothing else is read,
    /// no time passes and the monsters do not move.
    ///
    /// - A question is pending and the action is not its answer: refused, and
    ///   the question is shown again.
    /// - Nothing is pending and the action is an answer: nobody asked, and it
    ///   says nothing.
    ///
    /// `Some(events)` is the whole step; `None` lets the action run.
    pub(crate) fn refuse_while_pending(&mut self, action: &ActionAst) -> Option<Vec<GameEvent>> {
        let answer = matches!(action, ActionAst::Answer(_));
        match (self.pending_question(), answer) {
            (Some(_), true) | (None, false) => None,
            (None, true) => Some(Vec::new()),
            (Some(view), false) => {
                let events = vec![GameEvent::LogMessage { text: view.text }];
                self.record_events(&events);
                Some(events)
            }
        }
    }

    /// The time of a command that C would still be in: the energy it spent
    /// since `energy_before` goes into the question, and no turn passes.
    pub(crate) fn hold_time_while_asked(&mut self, energy_before: u32) {
        if self.moveloop.turn_rest.is_some() {
            return; // the turn asks: her command is paid for
        }
        let (Some(PendingQuestion::Call(CallQuestion { spent, .. }))
        | Some(PendingQuestion::Identify(IdentifyQuestion { spent, .. }))
        | Some(PendingQuestion::Climb(ClimbQuestion { spent, .. }))
        | Some(PendingQuestion::Attack(AttackQuestion { spent, .. }))
        | Some(PendingQuestion::PayDamage(PayDamageQuestion { spent, .. }))
        | Some(PendingQuestion::Pay(PayQuestion { spent, .. }))
        | Some(PendingQuestion::Priest(PriestQuestion { spent, .. }))
        | Some(PendingQuestion::Position(PositionQuestion { spent, .. }))
        | Some(PendingQuestion::Teleport(TeleportQuestion { spent, .. }))
        | Some(PendingQuestion::Lock(LockQuestion { spent, .. }))
        | Some(PendingQuestion::Untrap(UntrapQuestion { spent, .. }))
        | Some(PendingQuestion::Charge(ChargeQuestion { spent, .. }))
        | Some(PendingQuestion::Magic(MagicQuestion { spent, .. }))
        | Some(PendingQuestion::Items(ItemsQuestion { spent, .. }))
        | Some(PendingQuestion::Sell(SellQuestion { spent, .. }))) = &mut self.pending
        else {
            return;
        };
        *spent += energy_before.saturating_sub(self.scheduler.hero_energy);
        self.scheduler.hero_energy = energy_before;
    }

    /// The answer to the pending question, taken by the card's own file.
    pub(crate) fn take_answer(&mut self, reply: Reply) -> Vec<GameEvent> {
        match self.pending {
            None => Vec::new(),
            Some(PendingQuestion::Wish(_)) => self.answer_wish(reply),
            Some(PendingQuestion::Lift(_)) => {
                let mut events = Vec::new();
                self.answer_lift(reply, &mut events);
                events
            }
            Some(PendingQuestion::Call(_)) => self.answer_call(reply),
            Some(PendingQuestion::Identify(_)) => self.answer_identify(reply),
            Some(PendingQuestion::Climb(_)) => self.answer_climb(reply),
            Some(PendingQuestion::Attack(_)) => self.answer_attack(reply),
            Some(PendingQuestion::Monster(_)) => self.answer_monster(reply),
            Some(PendingQuestion::PayDamage(_)) => self.answer_pay_damage(reply),
            Some(PendingQuestion::Pay(_)) => self.answer_pay(reply),
            Some(PendingQuestion::Sell(_)) => self.answer_sell(reply),
            Some(PendingQuestion::Priest(_)) => self.answer_priest(reply),
            Some(PendingQuestion::Position(_)) => self.answer_position(reply),
            Some(PendingQuestion::Direction(_)) => self.answer_direction(reply),
            Some(PendingQuestion::Trap(_)) => self.answer_trap(reply),
            Some(PendingQuestion::Teleport(_)) => self.answer_teleport(reply),
            Some(PendingQuestion::Feature(_)) => self.answer_feature(reply),
            Some(PendingQuestion::Lock(_)) => self.answer_lock(reply),
            Some(PendingQuestion::Untrap(_)) => self.answer_untrap(reply),
            Some(PendingQuestion::Annotate(_)) => self.answer_annotate(reply),
            Some(PendingQuestion::Music(_)) => self.answer_music(reply),
            Some(PendingQuestion::Candle(_)) => self.answer_candle(reply),
            Some(PendingQuestion::Loot(_)) => self.answer_loot(reply),
            Some(PendingQuestion::Charge(_)) => self.answer_charge(reply),
            Some(PendingQuestion::Tip(_)) => self.answer_tip(reply),
            Some(PendingQuestion::Magic(_)) => self.answer_magic(reply),
            Some(PendingQuestion::Items(_)) => self.answer_items(reply),
        }
    }
}
