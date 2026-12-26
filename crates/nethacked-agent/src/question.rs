//! The question the engine waits on (M4 A4): shown by every transport, answered
//! with [`Command::Answer`] or the `answer` text action. The engine gives every
//! word of the question ([`SimulationWorld::pending_question`]); nothing here
//! writes one.

use nethacked_arena::ItemId;
use nethacked_i18n::Messages;
use nethacked_sim::question::{
    GetobjOk, ItemsAsk, MagicAsk, MagicQuestion, PendingQuestion, QuestionKind, QuestionView,
    UntrapStage,
};
use nethacked_sim::{ActionAst, SimulationWorld};
use nethacked_types::{Coord, Direction};

use crate::command::{Answer, MenuMode, Plan, Prompt, PromptKind, Reply as CommandReply};
use crate::getobj::{carried_ids, item_prompt, Answers, Fit, ItemQuery};
use crate::menus::{heading, line, MenuAsk, Row};
use crate::session::AgentSession;
use nethacked_data::commands::{DIRECTION_KEYS, SELF_DIRECTION_KEYS};

/// Text actions that answer the pending question.
pub const QUESTION_STEP_ACTIONS: &[&str] = &["answer", "answer_quit"];

/// C `hidespinchars`: the question of `#monster` is one key of `yn_function`,
/// though the engine reads it as a text.
const HIDE_SPIN_CHARS: &str = "hsq";

/// The prompt a question comes to; `None` for a menu. `direction`: the line it
/// waits for is the one key of C `getdir`; `keys`: it is one of these keys.
fn prompt_of(q: &QuestionView, direction: bool, keys: Option<&str>) -> Option<Prompt> {
    let kind = match q.kind {
        _ if direction => PromptKind::Direction,
        _ if keys.is_some() => PromptKind::YesNo {
            choices: keys.unwrap_or_default().into(),
        },
        QuestionKind::YesNo => PromptKind::YesNo {
            choices: "yn".into(),
        },
        QuestionKind::YesNoQuit => PromptKind::YesNo {
            choices: "ynq".into(),
        },
        QuestionKind::Text => PromptKind::Text,
        QuestionKind::Position => PromptKind::Position,
        QuestionKind::Menu => return None,
    };
    Some(Prompt {
        id: "question:answer".into(),
        text: q.text.clone(),
        kind,
    })
}

/// What quiets a squeaky board.
const UNSQUEAK: ItemQuery = ItemQuery {
    verb: "untrap with",
    fit: unsqueak_ok,
    gold: Fit::Exclude,
    prompt_always: true,
    hands: Fit::Exclude,
    allow_count: false,
};

/// The scroll of charging's getobj.
// C: read.c seffect_charging
const CHARGE: ItemQuery = ItemQuery {
    verb: "charge",
    fit: charge_ok,
    gold: Fit::ExcludeSelectable,
    prompt_always: true,
    hands: Fit::Exclude,
    allow_count: true,
};

/// The paper of the magic marker's getobj.
// C: write.c dowrite
const WRITE_ON: ItemQuery = ItemQuery {
    verb: "write on",
    fit: write_ok,
    gold: Fit::Exclude,
    prompt_always: true,
    hands: Fit::Exclude,
    allow_count: false,
};

/// The armor the blessed scroll of destroy armor lets her choose.
// C: read.c seffect_destroy_armor
const DESTROY: ItemQuery = ItemQuery {
    verb: "destroy",
    fit: armor_ok,
    gold: Fit::Exclude,
    prompt_always: true,
    hands: Fit::Exclude,
    allow_count: false,
};

/// What the can greases; `-` is her fingers.
// C: apply.c use_grease
const GREASE: ItemQuery = ItemQuery {
    verb: "grease",
    fit: grease_ok,
    gold: Fit::Exclude,
    prompt_always: true,
    hands: Fit::Suggest,
    allow_count: false,
};

/// What the royal jelly is rubbed on: an egg.
// C: apply.c use_royal_jelly
const RUB_JELLY: ItemQuery = ItemQuery {
    verb: "rub the royal jelly on",
    fit: jelly_ok,
    gold: Fit::Exclude,
    prompt_always: true,
    hands: Fit::Exclude,
    allow_count: false,
};

/// What is rubbed on one gray stone.
// C: apply.c use_stone
const RUB_ON: ItemQuery = ItemQuery {
    verb: "rub on the stone",
    fit: crate::filters::any_obj_ok,
    gold: Fit::Suggest,
    prompt_always: true,
    hands: Fit::Exclude,
    allow_count: false,
};

const RUB_ON_STACK: ItemQuery = ItemQuery {
    verb: "rub on the stones",
    ..RUB_ON
};

/// The same of a touchstone she knows.
const RUB_ON_TOUCHSTONE: ItemQuery = ItemQuery {
    fit: touchstone_ok,
    ..RUB_ON
};

const RUB_ON_TOUCHSTONES: ItemQuery = ItemQuery {
    fit: touchstone_ok,
    ..RUB_ON_STACK
};

fn grease_ok(w: &SimulationWorld, index: usize) -> Fit {
    let id = carried_ids(w).get(index).copied();
    fit_of(id.map(|id| w.grease_ok(id)))
}

fn jelly_ok(w: &SimulationWorld, index: usize) -> Fit {
    let id = carried_ids(w).get(index).copied();
    fit_of(id.map(|id| w.jelly_ok(id)))
}

fn touchstone_ok(w: &SimulationWorld, index: usize) -> Fit {
    let id = carried_ids(w).get(index).copied();
    fit_of(id.map(|id| w.touchstone_ok(id)))
}

/// What the stone `id` asks for.
fn stone_query(w: &SimulationWorld, id: ItemId) -> &'static ItemQuery<'static> {
    let one = w.arena.items.get(id).is_none_or(|i| i.quantity == 1);
    match (w.rubs_on_touchstone(id), one) {
        (true, true) => &RUB_ON_TOUCHSTONE,
        (true, false) => &RUB_ON_TOUCHSTONES,
        (false, true) => &RUB_ON,
        (false, false) => &RUB_ON_STACK,
    }
}

/// What lies here refused, the pack's corpses.
// C: eat.c floorfood
const TIN_PICK: ItemQuery = ItemQuery {
    verb: "tin",
    fit: tin_ok,
    ..crate::filters::EAT
};

// C: eat.c use_tin_opener
const OPEN_PICK: ItemQuery = ItemQuery {
    verb: "open",
    fit: tinopen_ok,
    ..crate::filters::EAT
};

fn tin_ok(w: &SimulationWorld, index: usize) -> Fit {
    let id = carried_ids(w).get(index).copied();
    fit_of(id.map(|id| w.tin_ok(id)))
}

fn tinopen_ok(w: &SimulationWorld, index: usize) -> Fit {
    let id = carried_ids(w).get(index).copied();
    fit_of(id.map(|id| w.tinopen_ok(id)))
}

fn armor_ok(w: &SimulationWorld, index: usize) -> Fit {
    let id = carried_ids(w).get(index).copied();
    fit_of(id.map(|id| w.any_worn_armor_ok(id)))
}

fn write_ok(w: &SimulationWorld, index: usize) -> Fit {
    let id = carried_ids(w).get(index).copied();
    fit_of(id.map(|id| w.write_ok(id)))
}

fn unsqueak_ok(w: &SimulationWorld, index: usize) -> Fit {
    let id = carried_ids(w).get(index).copied();
    fit_of(id.map(|id| w.unsqueak_ok(id)))
}

fn charge_ok(w: &SimulationWorld, index: usize) -> Fit {
    let id = carried_ids(w).get(index).copied();
    fit_of(id.map(|id| w.charge_ok(id)))
}

pub(crate) fn fit_of(ok: Option<GetobjOk>) -> Fit {
    match ok {
        Some(GetobjOk::Suggest) => Fit::Suggest,
        Some(GetobjOk::Downplay) => Fit::Downplay,
        Some(GetobjOk::ExcludeSelectable) => Fit::ExcludeSelectable,
        Some(GetobjOk::Exclude) | None => Fit::Exclude,
    }
}

/// The key of `sdir`, or of self, that names `dir`: what a direction question
/// reads.
// C: cmd.c getdir
fn direction_text(dir: Direction) -> Option<Answer> {
    let keys = SELF_DIRECTION_KEYS.iter().chain(DIRECTION_KEYS);
    let (key, _) = keys.into_iter().find(|(_, d)| *d == dir)?;
    Some(Answer::Text(key.to_string()))
}

/// The rows of a menu question in the engine's order, each with its number in the
/// question, under the question's own headings (`heads`), else those of their classes.
// C: the headings of `query_objlist` (pickup.c) with INVORDER_SORT
pub(crate) fn menu_rows(w: &SimulationWorld, q: &QuestionView) -> Vec<Row<usize>> {
    let mut rows = Vec::new();
    let mut shown = None;
    for (i, row) in q.rows.iter().enumerate() {
        let class = w.arena.items.get(row.item).map(|item| item.class);
        let own = q.heads.iter().filter(|(at, _)| *at == i);
        rows.extend(own.map(|(_, text)| (None, heading(text.clone()))));
        if q.heads.is_empty() && class != shown {
            rows.push((None, heading(Messages::let_to_name(class, false, w.locale))));
            shown = class;
        }
        rows.push((Some(i), line(row.text.clone(), row.letter)));
    }
    rows
}

/// The line the engine reads for an answer to a prompt that is not one: a
/// direction, a letter of the pack, or one of the keys.
fn typed_answer(a: &Answer, direction: bool, keys: bool, counted: bool) -> Option<Answer> {
    match a {
        Answer::Direction(d) if direction => direction_text(*d),
        Answer::Item(letter) => Some(Answer::Text(letter.to_string())),
        Answer::ItemCount(letter, count) if counted => {
            Some(Answer::Text(format!("{count}{letter}")))
        }
        Answer::YesNo(key) if keys => Some(Answer::Text(key.to_string())),
        _ => None,
    }
}

/// The reply an answer to a prompt of `kind` stands for; `None` when the
/// answer does not fit the question, as no line answers a menu. Escape (`Cancel`) is `Quit`.
pub fn reply_of(kind: QuestionKind, answer: &Answer) -> Option<nethacked_core::Reply> {
    use nethacked_core::Reply;
    match (kind, answer) {
        (_, Answer::Cancel) => Some(Reply::Quit),
        (QuestionKind::YesNo | QuestionKind::YesNoQuit, Answer::YesNo('y')) => Some(Reply::Yes),
        (QuestionKind::YesNo | QuestionKind::YesNoQuit, Answer::YesNo('n')) => Some(Reply::No),
        (QuestionKind::YesNoQuit, Answer::YesNo('q')) => Some(Reply::Quit),
        (QuestionKind::Text, Answer::Text(s)) => Some(Reply::Text(s.clone())),
        (QuestionKind::Position, Answer::Position(c)) => Some(Reply::Position(*c)),
        _ => None,
    }
}

/// The `answer` text action's `text`, read for a question of `kind`: `y`,
/// `n` or, where the question has it, `q` (or the word); a line; `row[:count]`
/// words (row from 0, count 0 or none: all of it).
fn reply_from_text(kind: QuestionKind, text: &str) -> Result<nethacked_core::Reply, String> {
    use nethacked_core::Reply;
    match kind {
        QuestionKind::YesNo | QuestionKind::YesNoQuit => {
            let quits = kind == QuestionKind::YesNoQuit;
            match text.trim().to_ascii_lowercase().as_str() {
                "y" | "yes" => Ok(Reply::Yes),
                "n" | "no" => Ok(Reply::No),
                "q" | "quit" if quits => Ok(Reply::Quit),
                other if quits => Err(format!("answer y, n or q, not '{other}'")),
                other => Err(format!("answer y or n, not '{other}'")),
            }
        }
        QuestionKind::Text => Ok(Reply::Text(text.to_string())),
        QuestionKind::Position => text
            .split_once(',')
            .and_then(|(x, y)| Coord::new(x.trim().parse().ok()?, y.trim().parse().ok()?))
            .map(Reply::Position)
            .ok_or_else(|| format!("answer x,y, not '{text}'")),
        QuestionKind::Menu => {
            let mut picks = Vec::new();
            for word in text.split_whitespace() {
                let (row, count) = word.split_once(':').unwrap_or((word, "0"));
                let row = row.parse().map_err(|_| format!("bad row '{word}'"))?;
                let count = count.parse().map_err(|_| format!("bad count '{word}'"))?;
                picks.push((row, count));
            }
            Ok(Reply::Picks(picks))
        }
    }
}

impl AgentSession {
    /// The question that C reads with `getobj`, if it is one: the tool for a
    /// squeaky board, what to charge, what to write on. The engine checks
    /// the letter.
    // C: trap.c disarm_squeaky_board, read.c seffect_charging, write.c dowrite
    fn item_question(&self) -> Option<&'static ItemQuery<'static>> {
        match &self.world().pending {
            Some(PendingQuestion::Untrap(q)) => {
                matches!(q.stage, UntrapStage::Tool { .. }).then_some(&UNSQUEAK)
            }
            Some(PendingQuestion::Charge(_)) => Some(&CHARGE),
            Some(PendingQuestion::Items(q)) => match q.ask {
                ItemsAsk::InvokeCharge { .. } => Some(&CHARGE),
                ItemsAsk::DestroyArmor { .. } => Some(&DESTROY),
                ItemsAsk::GreaseWhat { .. } => Some(&GREASE),
                ItemsAsk::JellyWhat { .. } => Some(&RUB_JELLY),
                ItemsAsk::StoneWhat { stone } => Some(stone_query(self.world(), stone)),
                ItemsAsk::FloorPick { kit: None } => Some(crate::filters::eat_query(self.world())),
                ItemsAsk::FloorPick { kit } if self.world().is_tin_opener(kit) => Some(&OPEN_PICK),
                ItemsAsk::FloorPick { kit: Some(_) } => Some(&TIN_PICK),
                _ => None,
            },
            Some(PendingQuestion::Magic(MagicQuestion {
                ask: MagicAsk::WriteWhat { paper, .. },
                ..
            })) => (*paper == ItemId::default()).then_some(&WRITE_ON),
            _ => None,
        }
    }

    /// C `PICK_ONE` for the menus of places and maps: a letter answers at once.
    // C: cmd.c doterrain, artifact.c invoke_create_portal, apply.c use_grapple
    fn menu_mode(&self) -> MenuMode {
        use ItemsAsk as A;
        match &self.world().pending {
            Some(PendingQuestion::Items(q))
                if matches!(
                    q.ask,
                    A::Terrain | A::InvokePortal { .. } | A::GrappleMenu { .. }
                ) =>
            {
                MenuMode::One
            }
            _ => MenuMode::Any,
        }
    }

    /// The prompt of [`item_question`](Self::item_question).
    #[allow(clippy::result_large_err)]
    fn getobj_question(&self, query: &ItemQuery) -> Result<Prompt, CommandReply> {
        let w = self.world();
        let all = self.pack_choices();
        let fits: Vec<Fit> = all
            .iter()
            .map(|c| c.index.map_or(query.gold, |i| (query.fit)(w, i)))
            .collect();
        let prompt = item_prompt("question", query, all, &fits, w.locale)?;
        Ok(Prompt {
            id: "question:answer".into(),
            ..prompt
        })
    }

    /// The question the hero must answer before anything else, if any.
    pub fn pending_question(&self) -> Option<QuestionView> {
        self.world().pending_question()
    }

    /// The engine says some prompts as a line too (C `scrolltele`'s "Where do
    /// you want to be teleported?"). The question shows it, so it leaves the
    /// step's lines: a client would put it behind `--More--` and ask again.
    /// The ring and the events keep it.
    // C: teleport.c scrolltele
    pub(crate) fn drop_asked_line(&self, reply: &mut CommandReply) {
        let CommandReply::Done { messages, .. } = reply else {
            return;
        };
        let Some(q) = self.pending_question() else {
            return;
        };
        if let Some(at) = messages.iter().rposition(|line| *line == q.text) {
            messages.remove(at);
        }
    }

    /// The `answer` and `answer_quit` text actions. `None`: another name.
    pub(crate) fn answer_action(
        &self,
        name: &str,
        text: Option<&str>,
    ) -> Option<Result<ActionAst, String>> {
        let name = name.trim().to_ascii_lowercase();
        if !QUESTION_STEP_ACTIONS.contains(&name.as_str()) {
            return None;
        }
        // Nobody asked: the engine says nothing and spends nothing.
        let Some(q) = self.pending_question() else {
            return Some(Ok(ActionAst::Answer(nethacked_core::Reply::Quit)));
        };
        let reply = if name == "answer_quit" {
            Ok(nethacked_core::Reply::Quit)
        } else {
            reply_from_text(q.kind, text.unwrap_or(""))
        };
        Some(reply.map(ActionAst::Answer))
    }

    /// C `yn_function`, `getlin`, `select_menu` of the pending question
    /// ([`Command::Answer`](crate::Command::Answer)).
    #[allow(clippy::result_large_err)]
    pub(crate) fn ask_answer(&mut self, answers: &mut Answers) -> Result<Plan, CommandReply> {
        let Some(q) = self.pending_question() else {
            return Err(crate::command::refuse(""));
        };
        if let Some(PendingQuestion::Loot(q)) = &self.world().pending {
            let q = q.clone();
            return self.answer_loot(&q, answers);
        }
        if let Some(PendingQuestion::Tip(q)) = &self.world().pending {
            let q = q.clone();
            if let Some(plan) = self.answer_tip(&q, answers)? {
                return Ok(plan);
            }
        }
        let direction = match &self.world().pending {
            Some(PendingQuestion::Direction(_)) => true,
            Some(PendingQuestion::Items(q)) => q.ask.asks_direction(),
            _ => false,
        };
        let keys = matches!(
            &self.world().pending,
            Some(PendingQuestion::Items(q)) if q.ask == ItemsAsk::HideOrWeb
        )
        .then_some(HIDE_SPIN_CHARS);
        let query = self.item_question();
        let prompt = match query {
            Some(query) => Some(self.getobj_question(query)?),
            None => prompt_of(&q, direction, keys),
        };
        let Some(prompt) = prompt else {
            let menu = MenuAsk {
                id: "question",
                title: q.text.clone(),
                how: self.menu_mode(),
            };
            let picks = menu.select(menu_rows(self.world(), &q), answers)?;
            let reply = picks.map_or(nethacked_core::Reply::Quit, nethacked_core::Reply::Picks);
            return Ok(Plan::Act(ActionAst::Answer(reply)));
        };
        match self.take_answer(query, answers) {
            None => {
                let said: String = answers.said().iter().map(|l| format!("{l}  ")).collect();
                let text = format!("{said}{}", prompt.text);
                Err(CommandReply::Ask(Prompt { text, ..prompt }))
            }
            Some(a) => {
                let typed = typed_answer(a, direction, keys.is_some(), query.is_some());
                match reply_of(q.kind, typed.as_ref().unwrap_or(a)) {
                    Some(r) => Ok(Plan::Act(ActionAst::Answer(r))),
                    None => Err(crate::command::refuse("")),
                }
            }
        }
    }

    /// The next answer. At an item prompt that takes no count, one typed with
    /// a count is told so and passed over.
    // C: invent.c getobj, without GETOBJ_ALLOWCNT
    fn take_answer<'a>(
        &self,
        query: Option<&ItemQuery>,
        answers: &mut Answers<'a>,
    ) -> Option<&'a Answer> {
        let countless = query.is_some_and(|q| !q.allow_count);
        loop {
            match answers.take()? {
                Answer::ItemCount(_, count) if countless && *count > 0 => {
                    answers.say(Messages::no_count_allowed(self.world().locale));
                }
                answer => return Some(answer),
            }
        }
    }
}
