//! The weapon commands' prompts: `w` and `Q` with C's stack questions
//! (wield.c `dowield`, `doquiver_core`), `t` with getobj's count (dothrow.c
//! `dothrow`) and `f` with its empty-quiver question and fire-assist
//! (dothrow.c `dofire`), whose steps run before its direction prompt. What C checks after the prompts (the wielded
//! weapon, a weld, worn armor, the split of a counted stack) the engine's
//! step says.

use nethacked_core::ac::ArmorSlot;
use nethacked_data::{item_skill_id, ItemKindId as K, MonsterDef, MonsterSize};
use nethacked_i18n::{Messages, Stack};
use nethacked_sim::{ActionAst, GoldUse, SimulationWorld, INVLET_BASIC};
use nethacked_types::{Buc, Direction, ItemClass, ItemId, Skill};

use super::Arm;
use crate::command::{ask_direction, refuse, Answer, Plan, Prompt, PromptKind, Reply};
use crate::filters::{self, is_worn, otyp, pair_of};
use crate::getobj::{ask_item, carried_ids, Answers, ItemPick};
use crate::naming::{is_ammo, obj_name};
use crate::queue::{ahead, Ahead};
use crate::session::AgentSession;

/// What getobj and `doquiver_core`'s stack questions picked: `-`, or
/// `count` of a carried item (0: the whole stack).
enum Ready {
    Hands,
    Item(ItemId, u32),
}

/// The answer to C's stack questions.
enum Choice {
    /// `y` to the first: split part of the stack off.
    Split,
    /// `y` to the second: the whole object.
    Whole,
    /// Anything else: the command ends here.
    Keep(Plan),
}

impl AgentSession {
    // C: wield.c dowield
    pub(super) fn wield(&self, answers: &mut Answers) -> Arm {
        let w = self.world();
        if cantwield(w) {
            return Err(refuse(Messages::dont_be_ridiculous(w.locale)));
        }
        let ids = carried_ids(w);
        let (index, count) = match ask_item(self, "wield", &filters::WIELD, answers)? {
            ItemPick::Hands if w.uwep().is_some() => return Ok(Plan::Act(ActionAst::WieldHands)),
            ItemPick::Hands => {
                let gloves = w.worn_in(ArmorSlot::Gloves).is_some();
                return Err(refuse(Messages::already_empty_handed(gloves, w.locale)));
            }
            ItemPick::Index(i) => (i, 0),
            ItemPick::Count(i, count) => (i, count),
            ItemPick::Purse(_) => return Err(refuse("")), // wield_ok excludes it
        };
        let id = ids[index];
        if count > 0 {
            return Ok(Plan::Act(ActionAst::WieldCount { item: index, count }));
        }
        if w.uquiver() != Some(id) || w.welded(w.uwep()) {
            return Ok(Plan::Act(ActionAst::Wield(index)));
        }
        Ok(
            match stack_question(w, Stack::Readied, id, "wield", answers)? {
                Choice::Split => Plan::Act(ActionAst::WieldCount {
                    item: index,
                    count: 1,
                }),
                Choice::Whole => Plan::Act(ActionAst::Wield(index)),
                Choice::Keep(plan) => plan,
            },
        )
    }

    // C: wield.c dowieldquiver -> doquiver_core("ready")
    pub(super) fn quiver(&self, answers: &mut Answers) -> Arm {
        Ok(match self.ready("ready", answers)? {
            Ok(Ready::Hands) => Plan::Act(ActionAst::QuiverEmpty),
            Ok(Ready::Item(id, 0)) => Plan::Act(ActionAst::Quiver(id)),
            Ok(Ready::Item(item, count)) => Plan::Act(ActionAst::QuiverCount { item, count }),
            Err(plan) => plan,
        })
    }

    /// C `doquiver_core(verb)`'s questions: `Ok` is what to ready, `Err`
    /// ends the command.
    // C: wield.c doquiver_core
    fn ready(
        &self,
        verb: &'static str,
        answers: &mut Answers,
    ) -> Result<Result<Ready, Plan>, Reply> {
        let w = self.world();
        if w.pack_is_empty() {
            return Err(refuse(Messages::nothing_to_ready(w.locale)));
        }
        let q = filters::ready_query(verb, w.uquiver().is_some());
        let cmd = if verb == "ready" { "quiver" } else { verb };
        let (index, count) = match ask_item(self, cmd, &q, answers)? {
            ItemPick::Hands if w.uquiver().is_some() => return Ok(Ok(Ready::Hands)),
            ItemPick::Hands => return Err(refuse(Messages::no_ammo_readied_already(w.locale))),
            ItemPick::Index(i) => (i, 0),
            ItemPick::Count(i, count) => (i, count),
            ItemPick::Purse(count) => {
                return Ok(Err(Plan::Act(ActionAst::Gold(GoldUse::Ready { count }))))
            }
        };
        let id = carried_ids(w)[index];
        if count > 0 {
            return Ok(Ok(Ready::Item(id, count)));
        }
        let quan = w.arena.items.get(id).map_or(1, |i| i.quantity);
        let stack = match () {
            _ if w.uquiver() == Some(id) => None,
            // The engine says "You cannot ready that!"; only `ready` is its verb.
            _ if is_worn(w, id) && verb != "ready" => {
                return Err(refuse(Messages::cannot_wield_that(verb, w.locale)))
            }
            _ if w.uwep() == Some(id) && !w.welded(Some(id)) => Some(Stack::Wielded),
            _ if w.uswapwep() == Some(id) => Some(Stack::Alternate(w.worn().twoweap())),
            _ => None,
        };
        let Some(stack) = stack else {
            return Ok(Ok(Ready::Item(id, 0)));
        };
        Ok(match stack_question(w, stack, id, "quiver", answers)? {
            Choice::Split => Ok(Ready::Item(id, quan - 1)),
            Choice::Whole => Ok(Ready::Item(id, 0)),
            Choice::Keep(plan) => Err(plan),
        })
    }

    /// `t`: getobj with `throw_ok`, a count allowed, then the direction.
    /// The count prefix is C's `shotlimit` (`ok_to_throw` reads only
    /// `command_count`); a count at the prompt only splits that many off
    /// the stack (getobj's `splitobj`), which the engine's step does, and
    /// undoes when the direction is cancelled. The engine says
    /// `canletgo`'s and `throw_obj`'s lines, the hero's own spot among them.
    // C: dothrow.c dothrow
    pub(super) fn throw(&self, answers: &mut Answers) -> Arm {
        let w = self.world();
        if !ok_to_throw(w) {
            return Ok(Plan::Act(engine_refusal()));
        }
        let (item, count) = match ask_item(self, "throw", &filters::THROW, answers)? {
            ItemPick::Index(i) => (Some(i), None),
            ItemPick::Count(i, count) => (Some(i), Some(count)),
            ItemPick::Purse(count) => (None, count),
            ItemPick::Hands => return Err(refuse("")),
        };
        let shotlimit = (self.prefix > 0).then_some(self.prefix);
        let dir = ask_direction("throw", w.locale, answers)?;
        if dir.is_none() && count.is_none() {
            // C throw_obj's cancel: nothing was split, nothing happens
            return Err(refuse(""));
        }
        Ok(Plan::Act(match item {
            Some(item) => ActionAst::Throw {
                item,
                count,
                shotlimit,
                dir,
            },
            None => ActionAst::Gold(GoldUse::Throw { count, dir }),
        }))
    }

    /// `f`: throw the quivered item, or the wielded aklys. With nothing
    /// quivered C says so and runs `doquiver_core("fire")`, which readies
    /// the pick at once ("You ready: ..."); fire-assist then queues its swap
    /// and wield and `f` again. All of them run before `throw_obj` asks the
    /// direction, so a cancel there keeps them, and a step that fails asks
    /// nothing ([`ahead`] runs them on a copy; [`Plan::Queue`] runs them).
    /// The refill is `FireRefill`, C's own `f`: with no fire-assist it
    /// throws too, as one command.
    // C: dothrow.c dofire
    pub(super) fn fire(&self, answers: &mut Answers) -> Arm {
        let w = self.world();
        let loc = w.locale;
        if !ok_to_throw(w) {
            return Ok(Plan::Act(engine_refusal()));
        }
        let shotlimit = (self.prefix > 0).then_some(self.prefix);
        let uwep = w.uwep();
        let returns = uwep.is_some_and(|u| w.throw_and_return(u));
        // C skip_fireassist: the wielded aklys or Mjollnir is thrown as is
        let assist = fired(w).is_none_or(|id| uwep != Some(id));
        let mut steps = Vec::new();
        if w.uquiver().is_none() && !returns {
            let applied = uwep.is_some_and(|u| applies(w, u));
            if applied {
                // not modelled: use_pole, use_whip (apply, M7)
                return Err(refuse(Messages::not_yet(loc)));
            }
            if w.fireassist(Direction::None).is_some() {
                // C queues `x`, then `f`, which applies the polearm (M7)
                return Ok(Plan::Act(ActionAst::Swap));
            }
            answers.say(Messages::have_no_ammunition(loc));
            match self.ready("fire", answers)? {
                Ok(Ready::Hands) => return Ok(Plan::Act(ActionAst::QuiverEmpty)),
                Ok(Ready::Item(item, count)) => steps.push(ActionAst::FireRefill {
                    item,
                    count,
                    shotlimit,
                    dir: None,
                }),
                Err(plan) => return Ok(plan),
            }
        }
        let Ahead { steps, lines, asks } = ahead(w, steps, assist);
        if !asks {
            // C rhack clears the queue: the queued `f` never runs
            return Ok(Plan::Queue { steps, shotlimit });
        }
        let dir = match ask_direction("fire", loc, answers) {
            Err(Reply::Ask(p)) => return Err(Reply::Ask(said_first(&lines, p))),
            dir => dir?,
        };
        let Some(dir) = dir else {
            // C throw_obj's cancel: what ran before it stays
            return match steps.is_empty() {
                true => Err(refuse("")),
                false => Ok(Plan::Queue { steps, shotlimit }),
            };
        };
        // C throw_obj: the hero's own spot, when nothing ran first
        if steps.is_empty() && dir == Direction::None {
            return Err(refuse(Messages::throw_at_yourself(loc)));
        }
        let steps = with_throw(steps, dir);
        Ok(Plan::Queue { steps, shotlimit })
    }
}

/// `f`'s `steps` with the throw toward `dir`: C `dofire`'s refill and its
/// throw are one `f` when no fire-assist step follows the refill; else the
/// throw is the queued `f`'s.
fn with_throw(mut steps: Vec<ActionAst>, dir: Direction) -> Vec<ActionAst> {
    match steps.as_mut_slice() {
        [ActionAst::FireRefill { dir: d, .. }] => *d = Some(dir),
        _ => steps.push(ActionAst::Fire(dir)),
    }
    steps
}

/// `p` after the lines C printed before it. They are not kept in the ring
/// here: the steps that print them have not run yet.
fn said_first(lines: &[String], p: Prompt) -> Prompt {
    let said: String = lines.iter().map(|l| format!("{l}  ")).collect();
    Prompt {
        text: format!("{said}{}", p.text),
        ..p
    }
}

/// C's stack questions (wield.c:410-438, 575-604, 612-644): split part off
/// a stack of more than one, else confirm the whole object; `q` ends with
/// nothing said, any other refusal says the object stays.
fn stack_question(
    w: &SimulationWorld,
    stack: Stack,
    id: ItemId,
    cmd: &str,
    answers: &mut Answers,
) -> Result<Choice, Reply> {
    let loc = w.locale;
    let named = obj_name(w, id);
    let (name, quan) = (named.obj().name, named.obj().quan);
    let question = if quan > 1 && room(w) && splittable(w, id) {
        match ynq(
            cmd,
            Messages::split_question(stack, name, quan, loc),
            answers,
        )? {
            'q' => return Ok(Choice::Keep(Plan::Show(Vec::new()))),
            'y' => return Ok(Choice::Split),
            _ => Messages::all_instead(stack, loc).to_string(),
        }
    } else {
        Messages::instead_question(stack, quan != 1 || pair_of(w, id), loc)
    };
    if ynq(cmd, question, answers)? != 'y' {
        // C `Shk_Your`: it observes, so an unpaid stack is named on a copy of the world
        let owner = w.is_unpaid(id).then(|| w.clone().shk_your_cap(id));
        let line = Messages::stack_stays(stack, owner.as_deref(), name, quan, loc);
        return Ok(Choice::Keep(Plan::Tell(vec![line])));
    }
    Ok(Choice::Whole)
}

/// C `ynq(qbuf)`; a cancel is `q`. What was said before shows first.
pub(super) fn ynq(cmd: &str, text: String, answers: &mut Answers) -> Result<char, Reply> {
    match answers.take() {
        None => {
            let said: String = answers.said().iter().map(|l| format!("{l}  ")).collect();
            Err(Reply::Ask(Prompt {
                id: format!("yn_function:{cmd}"),
                text: format!("{said}{text}"),
                kind: PromptKind::YesNo {
                    choices: "ynq".into(),
                },
            }))
        }
        Some(Answer::YesNo(c)) => Ok(*c),
        Some(Answer::Cancel) => Ok('q'),
        Some(_) => Err(refuse("")),
    }
}

/// C `inv_cnt(FALSE) < invlet_basic`: a letter is free for a split part.
fn room(w: &SimulationWorld) -> bool {
    let ids = carried_ids(w);
    let coin = |id: &&ItemId| {
        w.arena
            .items
            .get(**id)
            .is_some_and(|i| i.class == ItemClass::Coin)
    };
    ids.iter().filter(|id| !coin(id)).count() < INVLET_BASIC
}

/// C `splittable(obj)`.
// C: invent.c splittable
fn splittable(w: &SimulationWorld, id: ItemId) -> bool {
    let cursed = w.arena.items.get(id).is_some_and(|i| i.buc == Buc::Cursed);
    let loadstone = otyp(w, id) == Some(K::LOADSTONE) && cursed;
    let welded = w.uwep() == Some(id) && w.welded(Some(id));
    !loadstone && !welded
}

/// C `gy.youmonst.data` while polymorphed; the hero's own form has hands.
fn form(w: &SimulationWorld) -> Option<&MonsterDef> {
    let mnum = w.hero.upolyd().then_some(w.hero.umonnum)?;
    let mut defs = w.ruleset.monsters.iter();
    defs.find(|d| d.id.is_some_and(|i| usize::from(i.0) == mnum))
}

/// C `cantwield(gy.youmonst.data)`: no hands, or very small.
fn cantwield(w: &SimulationWorld) -> bool {
    form(w).is_some_and(|d| nethacked_data::mondata::nohands(d) || d.size < MonsterSize::Small)
}

/// C `ok_to_throw` before any prompt. Not modelled: `notake` forms (M7).
// C: dothrow.c ok_to_throw
fn ok_to_throw(w: &SimulationWorld) -> bool {
    let nohands = form(w).is_some_and(nethacked_data::mondata::nohands);
    !nohands && !w.loaded_too_much()
}

/// The step whose `ok_to_throw` says C's refusal and takes no time.
fn engine_refusal() -> ActionAst {
    ActionAst::Fire(Direction::None)
}

/// A wielded polearm or bullwhip: C's `f` applies it.
// C: dothrow.c dofire (is_pole)
fn applies(w: &SimulationWorld, id: ItemId) -> bool {
    let kind = otyp(w, id);
    let pole = |s| s == Skill::Polearms || s == Skill::Lance;
    let skill = kind.and_then(item_skill_id);
    let snickersnee = (w.arena.items.get(id))
        .is_some_and(|i| i.artifact_id.as_deref() == Some("ART_SNICKERSNEE"));
    kind == Some(K::BULLWHIP) || snickersnee || matches!(skill, Some((s, false)) if pole(s))
}

/// What `f` throws now: the wielded weapon that returns when the quiver is empty or holds
/// ammunition, else the quivered item (C `dofire`'s `obj`).
pub(crate) fn fired(w: &SimulationWorld) -> Option<ItemId> {
    let uwep = w.uwep();
    let returns = uwep.is_some_and(|u| w.throw_and_return(u));
    let quiver = w.uquiver();
    match quiver {
        _ if returns && quiver.is_none_or(|q| is_ammo(w, q)) => uwep,
        q => q,
    }
}
