//! The command API: one call per player command, its prompts answered in order.
//!
//! [`AgentSession::command`] runs a command with the answers given so far. It
//! asks for the next answer it needs ([`Reply::Ask`], the world unchanged),
//! refuses ([`Reply::Refused`], no game time) or steps the world once
//! ([`Reply::Done`]). It builds the [`ActionAst`] that `parse_action` builds
//! for the same choice and adds no mechanics.

use nethacked_data::WandDir;
use nethacked_i18n::Messages;
use nethacked_sim::{invletter_value, ActionAst, GameEvent, SimulationWorld};
use nethacked_types::{Direction, ItemClass, Locale};
use serde::{Deserialize, Serialize};

use crate::commands::ZAP_ENERGY;
use crate::count::repeats;
use crate::getobj::{ask_item, carried, carried_ids, Answers, Fit, ItemPick, ItemQuery};
use crate::session::{observe_world, AgentSession};

mod prompt;
pub use prompt::{Answer, EndSummary, ItemChoice, MenuItem, MenuMode, Prompt, PromptKind, Reply};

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
    /// C `dodip`.
    Dip,
    /// C `dosit` (`#sit`, M-s).
    Sit,
    /// C `doforce` (`#force`, M-f).
    Force,
    /// C `doloot` (`#loot`, M-l).
    Loot,
    /// C `dotip` (`#tip`, M-T).
    Tip,
    /// C `dotelecmd` (`#teleport`, ^T).
    Teleport,
    Read,
    Eat,
    Apply,
    Rub,
    Zap,
    Fire,
    /// C `dothrow`.
    Throw,
    Kick,
    /// C `do_fight` (`F`): the way is asked, C takes it as the next key.
    Fight,
    Open,
    Close,
    Untrap,
    Engrave,
    Pray,
    Pay,
    /// C `dotalk` (M-c), `do_run` (`G`), `do_rush` (`g`), `do_run_<dir>` (a shifted walk key),
    /// `dotravel` (`_`), `doretravel` (`^_`) and `dotypeinv` with `u` (the shop's bill).
    Chat,
    Run,
    Rush,
    ShiftMove(Direction),
    Travel,
    Retravel,
    InventoryBill,
    Offer,
    /// C `doinvoke` (`#invoke`, M-i).
    Invoke,
    /// Eat what lies here (C `floorfood`).
    #[serde(rename = "eat_here")]
    EatHere,
    /// Tin what lies here.
    #[serde(rename = "tin_here")]
    TinHere,
    /// C `doterrain` (`#terrain`).
    Terrain,
    /// C `dogenocided` (`#genocided`).
    Genocided,
    Up,
    Down,
    Cast,
    /// C `dojump` (`#jump`, M-j): the engine asks where.
    Jump,
    /// C `doturn` (`#turn`, M-t).
    Turn,
    /// C `dovspell` (`+`, "showspells"): the known spells.
    KnownSpells,
    Quiver,
    /// C `enhance_weapon_skill`.
    Enhance,
    Ride,
    /// C `domonability` (`#monster`, M-m).
    Monster,
    Inventory,
    /// C `dodiscovered` (`\`, "known").
    Discoveries,
    /// C `doclassdisco` (`` ` ``, "knownclass").
    ClassDiscoveries,
    /// C `docallcmd` (`C`, "call").
    Call,
    /// C `docallcmd` (`#name`, M-n).
    Name,
    /// C `dooverview` (`^O`).
    Overview,
    /// C `donamelevel` (`#annotate`, M-A).
    Annotate,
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
    /// [`Plan::Tell`] with the events of a cockatrice corpse the look felt
    /// (C `look_here`'s `feel_cockatrice`), whose lines are in the look's.
    Felt(Vec<String>, Vec<GameEvent>),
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
        let mut reply = self.run(cmd, answers, repeat);
        self.drop_asked_line(&mut reply);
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
            Ok(Plan::Felt(messages, events)) => {
                self.remember_lines(&messages);
                self.set_last_events(events);
                Reply::Done {
                    events: self.last_events.clone(),
                    messages,
                    observation: self.get_observation(),
                }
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

    /// The carried items, lettered, in the order of `invent()`, each named
    /// as the hero sees it (C `doname`; nothing is stored).
    pub fn inventory(&self) -> Vec<ItemChoice> {
        let w = self.world();
        carried_ids(w)
            .into_iter()
            .enumerate()
            .map(|(index, id)| ItemChoice {
                letter: w.inv_letter(id),
                index: Some(index),
                name: w.doname(id),
            })
            .collect()
    }

    /// What C's pack holds, in the order of its letters: the gold (`$`), if
    /// she has any, and the carried items.
    // C: part of `getobj` (invent.c), sortedinvent
    pub(crate) fn pack_choices(&self) -> Vec<ItemChoice> {
        let purse = self.world().purse_name().map(|name| ItemChoice {
            letter: '$',
            index: None,
            name,
        });
        let mut pack: Vec<ItemChoice> = purse.into_iter().chain(self.inventory()).collect();
        pack.sort_by_key(|choice| invletter_value(choice.letter));
        pack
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
            Command::Up => Ok(Plan::Act(ActionAst::Ascend)),
            Command::Down => act(ActionAst::Descend),
            Command::Pay => act(ActionAst::Pay),
            Command::Chat
            | Command::Run
            | Command::Rush
            | Command::ShiftMove(_)
            | Command::Travel
            | Command::Retravel
            | Command::InventoryBill => self.talk_or_travel(cmd, answers),
            Command::Zap => self.zap(answers),
            Command::Inventory => self.inventory_menu(answers),
            Command::Discoveries => self.discoveries(answers),
            Command::ClassDiscoveries => self.class_discoveries(answers),
            Command::Call | Command::Name => self.call_or_name(answers),
            Command::Overview => self.overview(answers),
            Command::Annotate => act(ActionAst::Annotate),
            Command::InventType => self.type_inventory(answers),
            Command::PrevMsg => Ok(Plan::Show(self.messages())),
            Command::Look => Ok(self.look()),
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
        self.load_allows()?;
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
    gold: Fit::Exclude,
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
    ask_direction_of(cmd, Messages::in_what_direction(locale), answers)
}

/// [`ask_direction`] with C's own question.
#[allow(clippy::result_large_err)]
pub(crate) fn ask_direction_of(
    cmd: &str,
    text: &str,
    answers: &mut Answers,
) -> Result<Option<Direction>, Reply> {
    match answers.take() {
        None => Err(Reply::Ask(Prompt {
            id: format!("getdir:{cmd}"),
            text: text.into(),
            kind: PromptKind::Direction,
        })),
        Some(Answer::Direction(dir)) => Ok(Some(*dir)),
        Some(Answer::Cancel) => Ok(None),
        Some(_) => Err(refuse("")),
    }
}
