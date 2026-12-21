//! The inventory list (C `invent.c`): the whole pack or the objects with given
//! letters, by class (`display_pickinv`), and the letters in use that
//! `#adjust` shows (`display_used_invlets`). The purse has the row of C's `$`
//! stack in both. The in-use list is the agent's.

use nethacked_arena::ItemId;
use nethacked_data::object_tables::DEF_INV_ORDER;
use nethacked_data::{ItemKindId as K, NO_COLOR};
use nethacked_i18n::{InUse, Messages};
use nethacked_types::ItemClass;

use super::letters::{GOLD_SYM, NOINVSYM};
use super::sortloot::SortLoot;
use crate::world::SimulationWorld;

/// C `HANDS_SYM`.
const HANDS_SYM: char = '-';

/// What C shows for a list of carried objects.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InvView {
    /// Nothing is carried: a message.
    Empty(String),
    /// One candidate: its line, a message and not a menu.
    Line(String),
    /// A menu; empty when no object has any of the letters.
    Menu(Vec<InvRow>),
}

/// A row of an inventory menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InvRow {
    /// The heading of a class.
    Heading(String),
    Item {
        /// The object; `None` for the purse (`$`) and for the extra choice
        /// ("your bare hands").
        id: Option<ItemId>,
        /// The letter that selects it. Several objects may have `#`.
        letter: char,
        /// `doname`.
        text: String,
        /// The C colour index of its glyph.
        color: u8,
    },
}

/// What a list shows beside the objects it is given.
#[derive(Debug, Clone, Copy)]
struct Shown {
    /// The hero's gold, if she has any.
    purse: bool,
    /// The hero saw all of them before their glyphs were taken.
    observed: bool,
}

/// The place of a letter in a list: gold, `a`-`z`, `A`-`Z`, `#`.
// C: invent.c invletter_value
pub fn invletter_value(letter: char) -> u32 {
    let from = |first: char, value: u32| letter as u32 - first as u32 + value;
    match letter {
        GOLD_SYM => 1,
        'a'..='z' => from('a', 2),
        'A'..='Z' => from('A', 28),
        NOINVSYM => 54,
        _ => 55,
    }
}

impl SimulationWorld {
    /// Sorts objects of the pack by letter, as C's menus with inventory
    /// letters list them (`SORTLOOT_INVLET`). Several `#` keep their order.
    // C: part of sortloot_cmp (invent.c)
    pub fn sort_by_invlet(&self, objs: &mut [ItemId]) {
        objs.sort_by_key(|otmp| invletter_value(self.inv_letter(*otmp)));
    }

    /// The objects of the pack with the letters `lets`, or all of them
    /// (`None` or no letter), after `xtra_choice`, which is no object ("your
    /// bare hands"). One letter gives the object's line; the whole pack is a
    /// menu even with one object in it. The names are what the hero sees once
    /// she looks; [`Self::display_pickinv_observe`] also stores that she did.
    ///
    /// Not modelled: the permanent inventory window, the wizard's `^I` list,
    /// the options `force_invmenu` (its "(list everything)" row), `sortloot`,
    /// `sortpack`, `fixinv` and `menu_head_objsym`, the in-use list (the
    /// agent's `see_worn`), and a hallucinated glyph (the display RNG).
    // not modelled: the wizard's `^I` list, its `identify` and
    // `identify_pack` (M8)
    // C: invent.c display_pickinv
    pub fn display_pickinv(&self, lets: Option<&str>, xtra_choice: Option<&str>) -> InvView {
        let lets = lets.filter(|lets| !lets.is_empty());
        let listed = lets.map_or(self.listed(), |lets| lets.chars().count());
        match (listed, xtra_choice) {
            (0, None) => InvView::Empty(Messages::not_carrying_anything(self.locale).into()),
            (0, Some(txt)) => InvView::Line(format!("{HANDS_SYM} - {txt}.")),
            (1, None) if lets.is_some() => {
                let gold = (lets == Some("$") && self.player_gold > 0)
                    .then(|| (GOLD_SYM, self.gold_view(self.player_gold)));
                let item = |otmp| (self.inv_letter(otmp), self.obj_view(otmp));
                match gold.or(self.lettered(lets).map(item)) {
                    Some((letter, obj)) => {
                        InvView::Line(Messages::in_use_line(letter, &obj, true, self.locale))
                    }
                    None => InvView::Menu(Vec::new()),
                }
            }
            _ => InvView::Menu(self.pickinv_menu(lets, xtra_choice)),
        }
    }

    /// The menu of [`Self::display_pickinv`]: by class, venom last, and by
    /// letter inside a class.
    // C: invent.c display_pickinv
    fn pickinv_menu(&self, lets: Option<&str>, xtra_choice: Option<&str>) -> Vec<InvRow> {
        let mut rows = Vec::new();
        if let Some(txt) = xtra_choice {
            let heading = Messages::in_use_heading(InUse::Miscellaneous, self.locale);
            rows.push(InvRow::Heading(heading.into()));
            rows.push(InvRow::Item {
                id: None,
                letter: HANDS_SYM,
                text: txt.into(),
                color: NO_COLOR,
            });
        }
        let mut invent = self.invent();
        invent.retain(|otmp| lets.is_none_or(|lets| lets.contains(self.inv_letter(*otmp))));
        self.sort_by_invlet(&mut invent);
        let shown = Shown {
            purse: lets.is_none_or(|lets| lets.contains(GOLD_SYM)),
            // sortloot classifies, and so observes, a pack of two or more
            observed: self.listed() > 1 && self.observes(),
        };
        let classes = DEF_INV_ORDER.iter().copied().chain([ItemClass::Venom]);
        self.rows_by_class(&invent, shown, classes, &mut rows);
        rows
    }

    /// [`Self::display_pickinv`] with what C does to the objects: sorting a
    /// pack of two or more observes each of them, and so does naming one.
    // C: invent.c display_pickinv
    pub fn display_pickinv_observe(
        &mut self,
        lets: Option<&str>,
        xtra_choice: Option<&str>,
    ) -> InvView {
        let mut view = self.display_pickinv(lets, xtra_choice);
        match &mut view {
            InvView::Empty(_) => {}
            InvView::Line(_) => {
                if let Some(otmp) = self.lettered(lets) {
                    self.observe_for_name(otmp);
                }
            }
            InvView::Menu(rows) => {
                if self.listed() > 1 {
                    let pack = self.invent();
                    let _ = self.sortloot(&pack, SortLoot::Invlet);
                }
                self.observe_rows(rows);
                self.price_rows(rows);
            }
        }
        view
    }

    /// The rows' `doname` again for each object whose price it prints, with
    /// C's `currency()` (objnam.c:1658): a hallucinating hero's draw.
    // C: objnam.c doname
    fn price_rows(&mut self, rows: &mut [InvRow]) {
        if !self.hallucination() {
            return;
        }
        for row in rows {
            if let InvRow::Item {
                id: Some(id), text, ..
            } = row
            {
                *text = self.doname_drawn(*id);
            }
        }
    }

    /// `i`: the objects with the letters `lets`, or the whole pack. Not
    /// modelled: a key C queued as the answer (`cmdq_pop`).
    // C: invent.c display_inventory
    pub fn display_inventory(&mut self, lets: Option<&str>) -> InvView {
        self.display_pickinv_observe(lets, None)
    }

    /// What `?` lists at `#adjust`'s "to what" prompt, under
    /// `Messages::inventory_letters_used`: the pack by class, without the
    /// object `avoid` (the stack being split). It goes by the order of the
    /// pack, where `#` comes first, and has no venom.
    // C: invent.c display_used_invlets
    pub fn display_used_invlets(&self, avoid: Option<char>) -> Vec<InvRow> {
        let mut invent = self.invent();
        invent.retain(|otmp| Some(self.inv_letter(*otmp)) != avoid);
        let mut rows = Vec::new();
        let shown = Shown {
            purse: avoid != Some(GOLD_SYM),
            observed: false,
        };
        self.rows_by_class(&invent, shown, DEF_INV_ORDER.iter().copied(), &mut rows);
        rows
    }

    /// Stores that the hero looked at the objects of `rows`, as `doname` does
    /// for each row C adds to a menu.
    pub fn observe_rows(&mut self, rows: &[InvRow]) {
        for row in rows {
            if let InvRow::Item { id: Some(id), .. } = row {
                self.observe_for_name(*id);
            }
        }
    }

    /// The first object of the pack with the first of the letters `lets`.
    fn lettered(&self, lets: Option<&str>) -> Option<ItemId> {
        let letter = lets?.chars().next()?;
        let mut invent = self.invent().into_iter();
        invent.find(|otmp| self.inv_letter(*otmp) == letter)
    }

    /// How many objects C's pack has: the purse is one while there is gold.
    fn listed(&self) -> usize {
        self.invent().len() + usize::from(self.player_gold > 0)
    }

    /// The purse as C's `$` stack; none while it is empty.
    fn purse_row(&self) -> Option<InvRow> {
        let row = |text| InvRow::Item {
            id: None,
            letter: GOLD_SYM,
            text,
            color: self.oc_color(K::GOLD_PIECE),
        };
        self.purse_name().map(row)
    }

    /// Adds a heading and the objects of `ids`, in their order, for each of
    /// `classes` that has any. C takes an object's glyph before `doname`
    /// observes it.
    fn rows_by_class(
        &self,
        ids: &[ItemId],
        shown: Shown,
        classes: impl Iterator<Item = ItemClass>,
        rows: &mut Vec<InvRow>,
    ) {
        for class in classes {
            let of_class = |id: &&ItemId| self.arena.items[**id].class == class;
            let mut of_class = ids.iter().filter(of_class).peekable();
            let gold = shown.purse && class == ItemClass::Coin;
            let gold = gold.then(|| self.purse_row()).flatten();
            if gold.is_some() || of_class.peek().is_some() {
                let heading = Messages::let_to_name(Some(class), false, self.locale);
                rows.push(InvRow::Heading(heading));
            }
            rows.extend(gold);
            rows.extend(of_class.map(|&id| {
                let item = &self.arena.items[id];
                let dknown = shown.observed || item.obj.dknown;
                InvRow::Item {
                    id: Some(id),
                    letter: self.inv_letter(id),
                    text: self.doname(id),
                    color: self.obj_to_glyph(item, dknown).1,
                }
            }));
        }
    }
}
