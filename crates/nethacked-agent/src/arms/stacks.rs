//! The commands that take a part of a pile or of a stack: `,` (C `hack.c
//! dopickup`, `pickup.c pickup`), `d` with a count (`do.c dodrop`) and
//! `#adjust` (`invent.c doorganize`).

use nethacked_arena::ItemId;
use nethacked_data::mondata::notake;
use nethacked_i18n::Messages;
use nethacked_sim::{ActionAst, AdjustSlot, GoldUse, InvRow, SimulationWorld};

use super::{nothing, Arm};
use crate::command::{refuse, Answer, MenuMode, Plan, Prompt, PromptKind, Reply};
use crate::filters;
use crate::getobj::{ask_item, carried_ids, Answers, ItemPick};
use crate::menus::{self, heading, line, MenuAsk, Obj, Objlist, ObjlistFlags};
use crate::screen::hero_form;
use crate::session::AgentSession;

/// C `\033`, which closes a menu or a question.
const ESC: char = '\x1b';

/// How often `#adjust` asks for a slot.
const ADJUST_TRIES: u32 = 5;

impl AgentSession {
    /// `,`: one object is picked up at once, of a pile the hero picks. With a
    /// count before the command, `n_or_more`: the stacks that have so many,
    /// and that many of one; inside an engulfer, of its belongings. The engine
    /// says what stops her. Not modelled: the old style interface
    /// (M8).
    // C: hack.c dopickup; pickup.c pickup, n_or_more
    pub(crate) fn pick_up(&mut self, answers: &mut Answers) -> Arm {
        let count = self.prefix;
        let w = self.world_mut();
        let pile = w.pickup_pile();
        let inside = w.engulfer().is_some(); // C pickup_checks, loot_mon
                                             // a form that cannot pick up only looks at what lies here
        let looks = hero_form(w).is_some_and(notake);
        if pile.is_empty() || (!inside && (looks || !w.can_reach_floor_here())) {
            return Ok(Plan::Act(ActionAst::PickUp));
        }
        let (title, how) = match count {
            0 => (Messages::pick_up_what(w.locale).into(), MenuMode::Any),
            n => (Messages::pick_count_of_what(n, w.locale), MenuMode::One),
        };
        let ask = MenuAsk {
            id: "pickup",
            title,
            how,
        };
        let flags = ObjlistFlags {
            autoselect_single: true,
            feel_cockatrice: count == 0,
            ..ObjlistFlags::default()
        };
        let enough = |w: &SimulationWorld, obj: Obj| obj.quan(w) >= count;
        let pile: Vec<Obj> = pile.into_iter().map(Obj::Item).collect();
        let picked = match menus::query_objlist(w, &pile, flags, ask, &enough, answers)? {
            Objlist::Picked(picked) => picked,
            Objlist::Nothing => Vec::new(),
            // C query_objlist's look_here: touching the corpse turns her to stone
            Objlist::Cockatrice => return Ok(self.look()),
        };
        if picked.is_empty() {
            return nothing();
        }
        let index = |(obj, n): (Obj, u32)| {
            let n = if count > 0 { count } else { n };
            Some((pile.iter().position(|p| *p == obj)?, n))
        };
        let picks = picked.into_iter().filter_map(index).collect();
        Ok(Plan::Act(ActionAst::PickUpSome { picks }))
    }

    /// `d`: the count typed at the prompt drops a part of the stack. In a shop the engine
    /// then asks the offer (`sellobj`).
    // C: do.c dodrop
    pub(super) fn drop_item(&self, answers: &mut Answers) -> Arm {
        Ok(Plan::Act(
            match ask_item(self, "drop", &filters::DROP, answers)? {
                ItemPick::Index(item) => ActionAst::Drop(item),
                ItemPick::Count(item, count) => ActionAst::DropCount { item, count },
                ItemPick::Purse(count) => ActionAst::Gold(GoldUse::Drop { count }),
                ItemPick::Hands => return Err(refuse("")),
            },
        ))
    }

    /// `#adjust`: which stack, or how many of it, then which letter. A wrong
    /// letter asks again, five times in all. The action goes to the engine
    /// when the hero gives up, too: it says the line, and by then C has split
    /// the stack, which takes an object's number. Not modelled: `reassign`
    /// (the option `fixinv` turned off, M8).
    // C: invent.c doorganize, doorganize_core
    pub(crate) fn adjust(&mut self, answers: &mut Answers) -> Arm {
        let w = self.world();
        if let Some(line) = w.nothing_to_adjust() {
            return Ok(Plan::Tell(vec![line.into()]));
        }
        let query = match w.check_invent_gold() {
            true => &filters::ADJUST_GOLD,
            false => &filters::ADJUST,
        };
        let (index, count) = match ask_item(self, "adjust", query, answers)? {
            ItemPick::Index(index) => (index, None),
            ItemPick::Count(index, count) => (index, Some(count)),
            ItemPick::Purse(count) => {
                let (from, to) = ('$', '$');
                return Ok(Plan::Act(ActionAst::Adjust { from, to, count }));
            }
            ItemPick::Hands => return Err(refuse("")),
        };
        let w = self.world_mut();
        let Some(&id) = carried_ids(w).get(index) else {
            return Err(refuse(""));
        };
        let from = w.inv_letter(id);
        // gold has one slot to go to, and no question
        let to = match filters::is_coin(w, id) {
            true => '$',
            // getobj (split_otmp) hands a stack that cannot be split on whole
            false => {
                let part = count.filter(|_| w.splittable(id));
                adjust_slot(w, id, part, answers)?
            }
        };
        Ok(Plan::Act(ActionAst::Adjust { from, to, count }))
    }
}

/// The slot the hero chooses for `id`, or for `count` of it; an escape when
/// she gives up. `?` and `*` list the letters in use, and the one she picks
/// there is the answer.
// C: part of `doorganize_core` (invent.c)
fn adjust_slot(
    w: &mut SimulationWorld,
    id: ItemId,
    count: Option<u32>,
    answers: &mut Answers,
) -> Result<char, Reply> {
    let split = count.is_some();
    let letters = w.adjust_letters(id, split);
    let question = Messages::adjust_prompt(count, &letters, w.locale);
    let mut trycnt = 1;
    loop {
        let mut to = any_key("adjust", &question, answers)?;
        if matches!(to, '?' | '*') {
            let avoid = split.then(|| w.inv_letter(id));
            match used_invlets(w, avoid, answers)? {
                Some(letter) => to = letter,
                None => {
                    trycnt += 1; // C `continue`: the list took a try
                    continue;
                }
            }
        }
        if w.adjust_slot(id, split, to) != AdjustSlot::Again {
            return Ok(to);
        }
        if trycnt == ADJUST_TRIES {
            return Ok(ESC);
        }
        answers.say(Messages::select_an_inventory_slot(w.locale));
        trycnt += 1;
    }
}

/// The list of the letters in use: the letter picked, an escape, or `None`
/// when it was closed without a pick.
// C: invent.c display_used_invlets
fn used_invlets(
    w: &mut SimulationWorld,
    avoid: Option<char>,
    answers: &mut Answers,
) -> Result<Option<char>, Reply> {
    let rows = w.display_used_invlets(avoid);
    w.observe_rows(&rows);
    let rows = rows.into_iter().map(|row| match row {
        InvRow::Heading(text) => (None, heading(text)),
        InvRow::Item { letter, text, .. } => (Some(letter), line(text, letter)),
    });
    let ask = MenuAsk {
        id: "used_invlets",
        title: Messages::inventory_letters_used(w.locale).into(),
        how: MenuMode::One,
    };
    Ok(match ask.select(rows.collect(), answers)? {
        None => Some(ESC),
        Some(picked) => picked.first().map(|(letter, _)| *letter),
    })
}

/// C `yn_function(query, NULL, '\0', TRUE)`: any key answers. The prompt has
/// no choices; a cancel is an escape. What was said before shows first.
// C: cmd.c yn_function
fn any_key(cmd: &str, question: &str, answers: &mut Answers) -> Result<char, Reply> {
    match answers.take() {
        None => {
            let said: String = answers.said().iter().map(|l| format!("{l}  ")).collect();
            Err(Reply::Ask(Prompt {
                id: format!("yn_function:{cmd}"),
                text: format!("{said}{question}"),
                kind: PromptKind::YesNo {
                    choices: String::new(),
                },
            }))
        }
        Some(Answer::YesNo(key)) => Ok(*key),
        Some(Answer::Cancel) => Ok(ESC),
        Some(_) => Err(refuse("")),
    }
}
