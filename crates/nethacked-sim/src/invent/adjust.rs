//! `#adjust` (C `invent.c`): a stack, or a part of it, takes another
//! inventory letter: it moves, merges, swaps, or collects what goes with it.
//!
//! C asks for the stack and then for the letter inside one command. Here the
//! agent asks, with the texts and rules below ([`SimulationWorld::adjust_letters`],
//! [`SimulationWorld::adjust_slot`]), and `ActionAst::Adjust` has both answers.

use nethacked_arena::{ItemId, ItemLocation};
use nethacked_i18n::{Adjusted, Messages};
use nethacked_types::ItemClass;

use super::letters::{GOLD_SYM, INVLET_BASIC, NOINVSYM};
use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

/// What `#adjust` makes of the letter typed at its "to what" prompt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdjustSlot {
    /// An inventory slot: the action runs.
    Take,
    /// Escape, space or return, or the own letter of the stack being split:
    /// "Never mind."
    Cancel,
    /// `$` for what is not gold, which ends the command in its own words.
    OnlyGold,
    /// No inventory letter: C says so and asks again, five times in all.
    Again,
}

/// What C's `adjust_split` makes of a stack and of the amount typed for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SplitAmount {
    /// A single object, or gold: there is nothing to split.
    Nothing,
    /// The question for the amount.
    Ask(String),
    /// So many go to the slot asked for next.
    Count(u32),
    /// Not an amount to split off: the line that ends the command.
    Refused(String),
}

/// A run of three or more letters in a prompt becomes `x-y`, and one of `#`
/// becomes `#-#`.
// C: invent.c compactify
pub fn compactify(letters: &[char]) -> String {
    let follows = |a: &char, b: &char| match *a {
        NOINVSYM => b == a,
        _ => *b as u32 == *a as u32 + 1,
    };
    let run = |run: &[char]| match run {
        [first, _, .., last] => format!("{first}-{last}"),
        short => short.iter().collect(),
    };
    letters.chunk_by(follows).map(run).collect()
}

impl SimulationWorld {
    /// The line `#adjust` says instead of asking when the hero carries nothing,
    /// or only gold in its slot: her purse is C's `$` stack.
    // C: invent.c doorganize
    pub fn nothing_to_adjust(&self) -> Option<&'static str> {
        let pack = self.invent();
        let purse = self.player_gold > 0;
        match pack.as_slice() {
            [] => Some(Messages::nothing_to_adjust(!purse, self.locale)),
            [gold] if !purse && self.is_gold(*gold) && self.inv_letter(*gold) == GOLD_SYM => {
                Some(Messages::nothing_to_adjust(false, self.locale))
            }
            _ => None,
        }
    }

    /// Whether the hero has more than one stack of gold, her purse among them,
    /// or gold in another slot than `$`. Only then can gold be adjusted.
    // C: invent.c check_invent_gold
    pub fn check_invent_gold(&self) -> bool {
        let mut gold = self.invent();
        gold.retain(|otmp| self.is_gold(*otmp));
        gold.len() + usize::from(self.player_gold > 0) > 1
            || gold.iter().any(|otmp| self.inv_letter(*otmp) != GOLD_SYM)
    }

    fn is_gold(&self, id: ItemId) -> bool {
        self.arena.items[id].class == ItemClass::Coin
    }

    /// The letters offered for `id`, or for a part of it (`split`): the free
    /// ones, its own and those of the stacks it merges with; `#` only when
    /// another object has it.
    // C: invent.c doorganize_core
    pub fn adjust_letters(&self, id: ItemId, split: bool) -> String {
        let mut pack = self.invent();
        pack.retain(|otmp| *otmp != id && !self.mergable(*otmp, id));
        // the rest of a split stack is another object in C's pack, with the
        // same letter
        if split && !self.part_mergable(id) {
            pack.push(id);
        }
        let used: Vec<char> = pack.iter().map(|otmp| self.inv_letter(*otmp)).collect();
        let free = ('a'..='z').chain('A'..='Z').filter(|c| !used.contains(c));
        let gold = self.is_gold(id).then_some(GOLD_SYM);
        let overflow = used.contains(&NOINVSYM).then_some(NOINVSYM);
        let letters: Vec<char> = gold.into_iter().chain(free).chain(overflow).collect();
        match letters.len() {
            0..=5 => letters.into_iter().collect(),
            _ => compactify(&letters),
        }
    }

    /// What the letter `to`, typed for `id` or for a part of it (`split`),
    /// means. `?` and `*` list the letters in use
    /// ([`Self::display_used_invlets`]) and are no answer.
    // C: invent.c doorganize_core
    pub fn adjust_slot(&self, id: ItemId, split: bool, to: char) -> AdjustSlot {
        let quit = matches!(to, ' ' | '\r' | '\n' | '\x1b' | '\0');
        if quit || (split && to == self.inv_letter(id)) {
            AdjustSlot::Cancel
        } else if to == GOLD_SYM && !self.is_gold(id) {
            AdjustSlot::OnlyGold
        } else if to.is_ascii_alphabetic()
            || (to != '-' && self.adjust_letters(id, split).contains(to))
        {
            AdjustSlot::Take
        } else {
            AdjustSlot::Again
        }
    }

    /// The amount to split off a stack, for the item menu's "split": a stack
    /// of two needs no question, and `amount` is what was typed at it. The
    /// split itself is `ActionAst::Adjust` with the count.
    // not modelled here: the item menu's queued split, `splitobj` and
    // `doorganize_core`: the interface sends `ActionAst::Adjust` with the
    // count, whose `doorganize` splits (M8)
    // C: invent.c adjust_split
    pub fn adjust_split(&self, obj: ItemId, amount: Option<u32>) -> SplitAmount {
        let quan = self.arena.items.get(obj).map_or(0, |item| item.quantity);
        if quan < 2 || self.is_gold(obj) {
            return SplitAmount::Nothing;
        }
        match amount {
            _ if quan == 2 => SplitAmount::Count(1),
            None => SplitAmount::Ask(Messages::split_off_how_many(self.locale).into()),
            Some(0) => SplitAmount::Refused(Messages::split_at_least_one(self.locale).into()),
            Some(n) if n >= quan => {
                SplitAmount::Refused(Messages::split_less_than(quan, self.locale))
            }
            Some(n) => SplitAmount::Count(n),
        }
    }

    /// `#adjust`: the stack with the letter `from`, or `count` of it, takes
    /// the letter `to`. It takes no time, but a split draws an object id,
    /// also when it is undone. Not modelled: `reassign` (the option `fixinv`
    /// turned off).
    // C: invent.c doorganize
    pub(crate) fn doorganize(
        &mut self,
        from: char,
        to: char,
        count: Option<u32>,
    ) -> Vec<GameEvent> {
        let mut events = Vec::new();
        if let Some(line) = self.nothing_to_adjust() {
            say(&mut events, line);
            return events;
        }
        match self.stack_to_adjust(from, count) {
            Err(line) => say(&mut events, &line),
            Ok(obj) => {
                if let Some((obj, split)) = self.getobj_split(obj, count) {
                    let splitting = split.map(|(_, rest)| rest);
                    self.doorganize_core(obj, splitting, to, &mut events);
                }
            }
        }
        events
    }

    /// The stack `getobj` picks for the letter `from` and a typed count, or
    /// the line it refuses them with. The purse has the letter `$`.
    // not modelled here: the hands `-`, which the command layer refuses with
    // `mime_action`'s line before a stack is looked for (M8)
    // C: invent.c getobj
    fn stack_to_adjust(&self, from: char, count: Option<u32>) -> Result<ItemId, String> {
        if from == GOLD_SYM && self.player_gold > 0 && !self.check_invent_gold() {
            return Err(Messages::cannot_verb_gold("adjust", self.locale));
        }
        let mut pack = self.invent().into_iter();
        let Some(otmp) = pack.find(|otmp| self.inv_letter(*otmp) == from) else {
            return Err(Messages::no_such_object(self.locale).into());
        };
        if self.is_gold(otmp) && !self.check_invent_gold() {
            return Err(Messages::cannot_verb_gold("adjust", self.locale));
        }
        let quan = self.arena.items[otmp].quantity;
        if count.is_some_and(|cnt| cnt > quan) {
            return Err(Messages::not_that_many(quan, self.locale));
        }
        Ok(otmp)
    }

    /// Puts `obj` into the slot `to`. With `splitting`, `obj` was just split
    /// off that stack and goes back to it when the slot is refused or the
    /// pack too full. A letter that is none ends the action; C asks again,
    /// which the agent does.
    // not modelled here: the list of the letters in use that the answer `?`
    // shows (`display_used_invlets`): the interface asks before the command
    // (M8)
    // C: invent.c doorganize_core
    fn doorganize_core(
        &mut self,
        obj: ItemId,
        splitting: Option<ItemId>,
        to: char,
        events: &mut Vec<GameEvent>,
    ) {
        // misplaced gold has one slot to go to
        let to = if self.is_gold(obj) { GOLD_SYM } else { to };
        let refusal = match self.adjust_slot(obj, splitting.is_some(), to) {
            AdjustSlot::Take => None,
            AdjustSlot::Cancel => Some(Messages::never_mind(self.locale)),
            AdjustSlot::OnlyGold => Some(Messages::only_gold_in_its_slot(self.locale)),
            AdjustSlot::Again => Some(Messages::select_an_inventory_slot(self.locale)),
        };
        if let Some(line) = refusal {
            self.rejoin_split(obj, splitting, events);
            say(events, line);
            return;
        }
        let Some((how, held, bumped)) = self.take_slot(obj, splitting, to, events) else {
            self.rejoin_split(obj, splitting, events);
            say(events, Messages::pack_is_too_full(self.locale));
            return;
        };
        let invent = ItemLocation::CarriedBy(self.player_id);
        self.arena.items[held].obj.invlet = to;
        self.arena.set_location(held, invent.clone());
        if let Some(bumped) = bumped {
            self.assigninvlet(bumped);
            self.arena.set_location(bumped, invent);
        }
        // the lines wait until the pack is whole again
        let moved = [Some((how, held)), bumped.map(|id| (Adjusted::Moving, id))];
        for (how, id) in moved.into_iter().flatten() {
            let prefix = Messages::adjusted(how, self.locale);
            let line = self.prinv(Some(prefix), id, None, 0);
            say(events, &line);
        }
    }

    /// Finds out what becomes of `obj` in the slot `to`: what the line calls
    /// it, the object that holds it and the one a split pushed out of the
    /// slot. Both are out of the pack then, for the caller to put in. `None`:
    /// a split found no free slot for the one it pushed out.
    // C: invent.c doorganize_core
    fn take_slot(
        &mut self,
        obj: ItemId,
        splitting: Option<ItemId>,
        to: char,
        events: &mut Vec<GameEvent>,
    ) -> Option<(Adjusted, ItemId, Option<ItemId>)> {
        let from = self.inv_letter(obj);
        // not freeinv and addinv: they touch artifacts, douse lamps, curse
        // loadstones
        self.take_out(obj);
        if to == from {
            return Some((Adjusted::Collecting, self.collect_stacks(obj, events), None));
        }
        let mut pack = self.invent().into_iter();
        let Some(otmp) = pack.find(|otmp| self.inv_letter(*otmp) == to) else {
            let how = match splitting {
                Some(_) => Adjusted::Splitting,
                None => Adjusted::Moving,
            };
            return Some((how, obj, None));
        };
        if self.merged_by_name(otmp, obj, events) {
            self.take_out(otmp);
            return Some((Adjusted::Merging, otmp, None));
        }
        if splitting.is_none() {
            self.arena.items[otmp].obj.invlet = from;
            return Some((Adjusted::Swapping, obj, None));
        }
        // a part leaves its name behind if it merges without it
        if self.arena.items[obj].artifact_id.is_none() {
            let name = self.arena.items[obj].obj.oname.take();
            if !self.mergable(otmp, obj) {
                self.arena.items[obj].obj.oname = name;
            }
        }
        if self.merged(otmp, obj, events) {
            self.take_out(otmp);
            return Some((Adjusted::SplittingAndMerging, otmp, None));
        }
        if self.inv_cnt(false) >= INVLET_BASIC {
            return None;
        }
        self.take_out(otmp);
        Some((Adjusted::Splitting, obj, Some(otmp)))
    }

    /// Every stack of the pack that goes with `obj` joins it; the one that
    /// holds them all, out of the pack.
    // C: invent.c doorganize_core
    fn collect_stacks(&mut self, mut obj: ItemId, events: &mut Vec<GameEvent>) -> ItemId {
        for otmp in self.invent() {
            if self.merged_by_name(otmp, obj, events) {
                obj = otmp;
                self.take_out(obj);
            }
        }
        obj
    }

    /// `merged`, but a named `otmp` takes in only its namesakes: else one
    /// named stack would give its name to all the others.
    // C: invent.c doorganize_core
    fn merged_by_name(&mut self, otmp: ItemId, obj: ItemId, events: &mut Vec<GameEvent>) -> bool {
        let name = &self.arena.items[otmp].obj.oname;
        (name.is_none() || *name == self.arena.items[obj].obj.oname)
            && self.merged(otmp, obj, events)
    }

    /// C `extract_nobj(obj, &gi.invent)`: out of the pack and nowhere, but
    /// with its letter and its worn slots.
    fn take_out(&mut self, obj: ItemId) {
        self.arena.items[obj].location = ItemLocation::Limbo;
    }

    /// The part `obj` goes back into the stack it was split from. One that
    /// does not merge with it (eggs that will hatch, trolls' corpses) stays
    /// beside it with the same letter, as C leaves it when the hero cancels.
    /// (C loses the part when the pack is too full.)
    // C: invent.c doorganize_core
    fn rejoin_split(
        &mut self,
        obj: ItemId,
        splitting: Option<ItemId>,
        events: &mut Vec<GameEvent>,
    ) {
        if splitting.is_some_and(|rest| !self.unsplitobj(obj, rest, events)) {
            self.arena
                .set_location(obj, ItemLocation::CarriedBy(self.player_id));
        }
    }
}
