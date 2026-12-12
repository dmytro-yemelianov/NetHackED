//! The command API: one call per player command, its prompts answered in order.
//!
//! [`AgentSession::command`] runs a command with the answers given so far. It
//! asks for the next answer it needs ([`Reply::Ask`], the world unchanged),
//! refuses ([`Reply::Refused`], no game time) or steps the world once
//! ([`Reply::Done`]). It builds the [`ActionAst`] that `parse_action` builds
//! for the same choice and adds no mechanics.

use nethacked_arena::{ItemId, ItemRecord};
use nethacked_data::WandDir;
use nethacked_i18n::{t, t_buc, t_item, Messages};
use nethacked_sim::{ActionAst, GameEvent, SimulationWorld};
use nethacked_types::{Buc, Coord, Direction, ItemClass, Locale};
use serde::{Deserialize, Serialize};

use crate::commands::ZAP_ENERGY;
use crate::count::repeats;
use crate::getobj::{ask_item, carried, carried_ids, Answers, Fit, ItemPick, ItemQuery};
use crate::naming::slot_suffix;
use crate::observation::GameObservation;
use crate::session::{observe_world, AgentSession};

/// A player command, as the keys of the C command table name them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Command {
    Move(Direction),
    Wait,
    Search,
    Pickup,
    Drop,
    Wield,
    /// C `doswapweapon`.
    Swap,
    /// C `dotwoweapon`.
    TwoWeapon,
    Wear,
    PutOn,
    TakeOff,
    /// C `doddoremarm`.
    TakeOffAll,
    Remove,
    Quaff,
    Read,
    Eat,
    Apply,
    Rub,
    Zap,
    Fire,
    /// C `dothrow`.
    Throw,
    Kick,
    Open,
    Close,
    Untrap,
    Engrave,
    Pray,
    Pay,
    Offer,
    Up,
    Down,
    Cast,
    Quiver,
    /// C `enhance_weapon_skill`.
    Enhance,
    Ride,
    Inventory,
    /// C `dodiscovered` (`\`, "known").
    Discoveries,
    /// C `doclassdisco` (`` ` ``, "knownclass").
    ClassDiscoveries,
    /// C `docallcmd` (`C`, "call").
    Call,
    /// C `docallcmd` (`#name`, M-n).
    Name,
    /// C `doorganize` (`#adjust`, M-a).
    Adjust,
    /// C `dotypeinv` (`I`, "inventtype").
    InventType,
    Look,
    Glance,
    WhatIs,
    PrevMsg,
    /// C `doprinuse`: everything worn or wielded.
    SeeAll,
    /// C `doprwep`.
    SeeWeapon,
    /// C `doprarm`.
    SeeArmor,
    /// C `doprring`.
    SeeRings,
    /// C `dopramulet`.
    SeeAmulet,
    /// C `doprtool`.
    SeeTools,
    /// C `dosave`.
    Save,
    /// C `#quit` (`end.c done2`).
    Quit,
    /// Continue the end flow (C `done` disclosure).
    Disclose,
    /// Answer the question the engine waits on (`pending_question`).
    Answer,
    /// A count digit, 0 to 9 (C `cmd.c parse`, number_pad off).
    Count(u8),
}

/// A carried item as a prompt offers it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ItemChoice {
    pub letter: char,
    /// Carried index, as `ActionAst` item actions take it.
    pub index: usize,
    /// The localized inventory line after `<letter> - `.
    pub name: String,
}

/// One line of a menu: `keys[0]` is shown; any key in `keys` selects it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct MenuItem {
    pub text: String,
    pub keys: String,
    /// A class heading: shown, never selected (C `add_menu` with no
    /// selector).
    #[serde(default)]
    pub heading: bool,
    /// C gave the row no letter of its own (`add_menu` with the selector 0):
    /// the window letters such rows. `keys[0]` counts them from the first row
    /// of the menu; a client that pages starts again from `a` on each page.
    #[serde(default)]
    pub auto: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum MenuMode {
    One,
    Any,
}

/// What a prompt asks for, after its C function.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum PromptKind {
    /// C `getobj`.
    Item {
        verb: String,
        candidates: Vec<ItemChoice>,
        all: Vec<ItemChoice>,
    },
    /// C `getdir`.
    Direction,
    /// C `getpos`.
    Position,
    /// C `yn_function`.
    YesNo { choices: String },
    /// C `getlin`.
    Text,
    /// C `select_menu`.
    Menu {
        items: Vec<MenuItem>,
        mode: MenuMode,
    },
    /// C text window (`NHW_TEXT`); any key answers [`Answer::Cancel`].
    Page { lines: Vec<String> },
}

/// A question to the player. `id` is `<C function>:<command>`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Prompt {
    pub id: String,
    pub text: String,
    pub kind: PromptKind,
}

/// The answer to one prompt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Answer {
    Item(char),
    Direction(Direction),
    Position(Coord),
    YesNo(char),
    Text(String),
    Menu(Vec<usize>),
    Cancel,
    /// An item letter with the count typed before it (C `getobj`'s
    /// digits); only an item prompt whose command allows a count takes it.
    ItemCount(char, u32),
    /// [`Answer::Menu`] with the count typed before each letter, 0 for none.
    MenuCounts(Vec<(usize, u32)>),
}

#[derive(Debug, Clone, Serialize)]
pub enum Reply {
    /// The world stepped once.
    Done {
        events: Vec<GameEvent>,
        messages: Vec<String>,
        observation: GameObservation,
    },
    /// The next answer is needed; nothing changed.
    Ask(Prompt),
    /// Nothing changed. `message` is empty when C says nothing.
    Refused { message: String },
    /// The game is saved; the session has ended (C `dosave`).
    Saved { bytes: Vec<u8> },
    /// The game is over (C `end.c done`).
    Ended(EndSummary),
}

/// How a game ended, as C `end.c done` tells it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EndSummary {
    /// C `killer` text: how the hero died or left.
    pub how: String,
    pub score: i64,
    /// The hero's line of the record (C `topten.c outentry`).
    pub record_line: String,
    /// C `dumplog` text.
    pub dumplog: String,
}

/// The inventory letter of a carried index: `a`-`z`, `A`-`Z`, then `#`
/// (C `NOINVSYM`).
pub fn inventory_letter(index: usize) -> char {
    match index {
        0..=25 => (b'a' + index as u8) as char,
        26..=51 => (b'A' + (index - 26) as u8) as char,
        _ => '#',
    }
}

pub(crate) fn refuse(message: impl Into<String>) -> Reply {
    Reply::Refused {
        message: message.into(),
    }
}

/// What a command comes to once its prompts are answered.
pub(crate) enum Plan {
    /// Step the world once.
    Act(ActionAst),
    /// Step the world once per action, in turn, in one `Done` (C's canned
    /// command queue, queue.rs); `shotlimit` is `f`'s count prefix.
    Queue {
        steps: Vec<ActionAst>,
        shotlimit: Option<u32>,
    },
    /// Pass no time; show these lines.
    Show(Vec<String>),
    /// Pass no time; show these lines and keep them in the ring.
    Tell(Vec<String>),
    /// Save the game and end the session.
    Save,
    /// End the game where it stands (C `done(QUIT)`).
    Quit,
}

impl AgentSession {
    /// Run `cmd` with `answers` to its prompts, in the order they are asked.
    /// A count typed before it ([`Command::Count`]) waits while it asks.
    pub fn command(&mut self, cmd: Command, answers: &[Answer]) -> Reply {
        if let Command::Count(digit) = cmd {
            return self.count_digit(digit);
        }
        // C is blocked inside the question: only its answer is read.
        if cmd != Command::Answer {
            if let Some(q) = self.pending_question() {
                return refuse(q.text);
            }
        }
        let count = std::mem::take(&mut self.count);
        let repeat = if repeats(&cmd, answers) { count } else { 0 };
        self.prefix = count;
        let reply = self.run(cmd, answers, repeat);
        self.prefix = 0;
        if matches!(reply, Reply::Ask(_)) {
            self.count = count;
        }
        reply
    }

    /// [`Self::command`] once its count is known (0: none).
    fn run(&mut self, cmd: Command, answers: &[Answer], count: u32) -> Reply {
        let mut cursor = Answers::new(answers);
        let plan = self.plan(cmd, &mut cursor);
        if !cursor.is_spent() {
            return refuse("");
        }
        match plan {
            Ok(Plan::Act(action)) => self.act_counted(action, count),
            Ok(Plan::Queue { steps, shotlimit }) => self.act_queue(steps, shotlimit),
            Ok(Plan::Tell(messages)) => {
                self.remember_lines(&messages);
                self.show(messages)
            }
            Ok(Plan::Show(messages)) => self.show(messages),
            Ok(Plan::Save) => Reply::Saved {
                bytes: self.save_bytes(),
            },
            Ok(Plan::Quit) => self.quit(),
            Err(reply) => self.remember(reply, cursor.said()),
        }
    }

    /// C `remember_topl` keeps every line it prints: what an `Ask` shows
    /// before its prompt and a refusal's text go to the ring.
    fn remember(&mut self, reply: Reply, said: &[String]) -> Reply {
        let mut lines = said.to_vec();
        if let Reply::Refused { message } = &reply {
            lines.extend((!message.is_empty()).then(|| message.clone()));
        }
        self.remember_lines(&lines);
        reply
    }

    fn show(&self, messages: Vec<String>) -> Reply {
        Reply::Done {
            events: Vec::new(),
            messages,
            observation: observe_world(self.world(), &[]),
        }
    }

    /// The carried items, lettered.
    pub fn inventory(&self) -> Vec<ItemChoice> {
        let w = self.world();
        carried_ids(w)
            .into_iter()
            .enumerate()
            .filter_map(|(index, id)| {
                let item = w.arena.items.get(id)?;
                let name = item_line(w, id, item);
                let letter = w.inv_letter(id);
                Some(ItemChoice {
                    letter,
                    index,
                    name,
                })
            })
            .collect()
    }

    /// The `^P` ring: the last top lines, oldest first, at most 20. Each is
    /// what one top line showed: a step's lines packed as C `update_topl`
    /// packs them for an 80-column tty.
    pub fn messages(&self) -> Vec<String> {
        self.ring.lines()
    }

    // The error is an Ask or a Refused reply, never the large Done.
    #[allow(clippy::result_large_err)]
    fn plan(&mut self, cmd: Command, answers: &mut Answers) -> Result<Plan, Reply> {
        let act = |action| Ok(Plan::Act(action));
        match cmd {
            Command::Move(dir) => act(ActionAst::Move(dir)),
            Command::Wait => act(ActionAst::Wait),
            Command::Search => act(ActionAst::Search),
            Command::Pickup => self.pick_up(answers),
            Command::TakeOffAll => self.take_off_all(answers),
            Command::Adjust => self.adjust(answers),
            Command::Up => self.climb(answers),
            Command::Down => act(ActionAst::Descend),
            Command::Pay => act(ActionAst::Pay),
            Command::Zap => self.zap(answers),
            Command::Inventory => Ok(Plan::Show(Vec::new())),
            // Wiring only (M4 A0): the engine says so until its cards land.
            Command::Discoveries
            | Command::ClassDiscoveries
            | Command::Call
            | Command::Name
            | Command::InventType => Ok(Plan::Show(vec![
                Messages::not_yet(self.world().locale).into()
            ])),
            Command::PrevMsg => Ok(Plan::Show(self.messages())),
            Command::Look => Ok(Plan::Tell(self.look_here())),
            Command::Glance => self.glance(answers),
            Command::WhatIs => self.what_is(answers),
            Command::Save => self.ask_save(answers),
            Command::Quit => self.ask_quit(answers),
            Command::Disclose => self.disclose(answers),
            Command::Answer => self.ask_answer(answers),
            // `command` takes the digits (count.rs).
            Command::Count(_) => Err(refuse("")),
            cmd => self.arm(cmd, answers),
        }
    }

    // C: zap.c dozap
    #[allow(clippy::result_large_err)]
    fn zap(&self, answers: &mut Answers) -> Result<Plan, Reply> {
        let ItemPick::Index(index) = ask_item(self, "zap", &ZAP, answers)? else {
            return Err(refuse(""));
        };
        let zap = |dir| {
            Plan::Act(ActionAst::ZapSelectedWand {
                item_index: index as u32,
                expected_item: None,
                dir,
                energy: ZAP_ENERGY,
            })
        };
        if wand_dir(self.world(), index) == Some(WandDir::NoDir) {
            return Ok(zap(Direction::East));
        }
        Ok(match ask_direction("zap", self.world().locale, answers)? {
            Some(dir) => zap(dir),
            None => Plan::Act(ActionAst::CancelZapSelection),
        })
    }
}

const ZAP: ItemQuery = ItemQuery {
    verb: "zap",
    fit: zap_ok,
    prompt_always: false,
    hands: Fit::Exclude,
    allow_count: false,
};

// C: zap.c zap_ok
fn zap_ok(w: &SimulationWorld, index: usize) -> Fit {
    match carried(w, index) {
        Some(item) if item.class == ItemClass::Wand => Fit::Suggest,
        _ => Fit::Exclude,
    }
}

/// C `oc_dir` of the carried wand at `index`: the catalog's, or this game's
/// for the wand of nothing.
fn wand_dir(w: &SimulationWorld, index: usize) -> Option<WandDir> {
    let item = carried(w, index)?;
    w.wand_oc_dir(w.ruleset.item(&item.name)?)
}

// C: cmd.c getdir. `None` is a cancel.
#[allow(clippy::result_large_err)]
pub(crate) fn ask_direction(
    cmd: &str,
    locale: Locale,
    answers: &mut Answers,
) -> Result<Option<Direction>, Reply> {
    match answers.take() {
        None => Err(Reply::Ask(Prompt {
            id: format!("getdir:{cmd}"),
            text: Messages::in_what_direction(locale).into(),
            kind: PromptKind::Direction,
        })),
        Some(Answer::Direction(dir)) => Ok(Some(*dir)),
        Some(Answer::Cancel) => Ok(None),
        Some(_) => Err(refuse("")),
    }
}

/// The inventory line after the letter, in C `objnam.c doname` order: BUC,
/// signed enchantment, name, wielded, `doname`'s worn phrase (a ring's
/// hand), unpaid cost.
pub(crate) fn item_line(w: &SimulationWorld, id: ItemId, item: &ItemRecord) -> String {
    let loc = w.locale;
    let mut line = String::new();
    if item.buc != Buc::Uncursed {
        line.push_str(t_buc(item.buc, loc));
        line.push(' ');
    }
    if item.enchantment != 0 {
        line.push_str(&format!("{:+} ", item.enchantment));
    }
    line.push_str(&t_item(&item.name, loc));
    if w.uwep() == Some(id) {
        line.push_str(t("tui.in_hand", loc));
    }
    line.push_str(slot_suffix(w, id));
    if let Some(cost) = w.get_unpaid_cost(id) {
        line.push_str(&Messages::unpaid_cost(cost, loc));
    }
    line
}
