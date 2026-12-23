//! The menu of kinds of objects (C `pickup.c query_category`) and the filter
//! its picks make (`allow_category`).

// Every error is an Ask or a Refused reply, never the large Done.
#![allow(clippy::result_large_err)]

use nethacked_data::object_tables::DEF_INV_ORDER;
use nethacked_i18n::{Category, Messages};
use nethacked_sim::SimulationWorld;
use nethacked_types::ItemClass;

use super::{line, MenuAsk, Obj, Row};
use crate::command::{inventory_letter, MenuItem, Reply};
use crate::getobj::Answers;

/// What a category menu lists besides the classes (C's `qflags` of
/// `query_category`).
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct CategoryFlags {
    /// `WORN_TYPES`: only what is worn, wielded or readied counts.
    pub worn: bool,
    /// `ALL_TYPES`.
    pub all_types: bool,
    /// `BILLED_TYPES`: something used up is still on the shop's bill.
    pub billed: bool,
    /// `JUSTPICKED`.
    pub justpicked: bool,
    /// `INCLUDE_VENOM`.
    pub venom: bool,
    /// `CHOOSE_ALL`.
    pub choose_all: bool,
}

/// One pick of the category menu (C `menu_item.item.a_int`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Pick {
    /// `A`: every object the other picks let through, without a second menu.
    Auto,
    /// `ALL_TYPES_SELECTED`.
    All,
    Class(ItemClass),
    /// `u`.
    Unpaid,
    /// `x`.
    UsedUp,
    /// `B`, `U`, `C` or `X`.
    Bucx(char),
    /// `P`.
    JustPicked,
}

impl Pick {
    /// Whether `I` lists `obj` after this pick.
    // C: invent.c this_type_only
    pub(crate) fn this_type_only(self, w: &SimulationWorld, obj: Obj) -> bool {
        match self {
            Self::Class(c) => obj.class(w) == c,
            Self::Bucx(state) => obj.bucx(w) == state,
            Self::JustPicked => obj.justpicked(w),
            Self::Auto | Self::All | Self::Unpaid | Self::UsedUp => false,
        }
    }
}

/// Asks which kinds of the objects `objs` the hero means: the classes there
/// are, then what is unpaid, the states of curse and what was just picked up
/// (C's `UNPAID_TYPES | BUCX_TYPES`, which every caller passes). One class
/// with one state is picked without asking. Empty: nothing picked.
// C: pickup.c query_category, count_categories
pub(crate) fn query_category(
    w: &mut SimulationWorld,
    objs: &[Obj],
    flags: CategoryFlags,
    ask: MenuAsk,
    answers: &mut Answers,
) -> Result<Vec<Pick>, Reply> {
    let mut listed = objs.to_vec();
    listed.retain(|obj| !flags.worn || obj.is_worn(w));
    let present = |c: &ItemClass| listed.iter().any(|obj| obj.class(w) == *c);
    let mut classes: Vec<ItemClass> = DEF_INV_ORDER.iter().copied().filter(present).collect();
    let ccount = classes.len();
    if flags.venom && present(&ItemClass::Venom) {
        classes.push(ItemClass::Venom); // not in inv_order, so not counted
    }
    let unpaid = objs.iter().any(|obj| obj.count_unpaid(w) > 0);
    let of_state = |b: &char| listed.iter().any(|obj| obj.bucx(w) == *b);
    let states: Vec<char> = ['B', 'C', 'U', 'X'].into_iter().filter(of_state).collect();
    if ccount == 1 && !unpaid && !flags.billed && states.len() <= 1 {
        let only = listed.first().map(|obj| Pick::Class(obj.class(w)));
        return Ok(only.into_iter().collect());
    }
    let mut rows = match flags.choose_all {
        true => auto_rows(w),
        false => Vec::new(),
    };
    rows.extend(class_rows(w, &classes, flags, ccount > 1));
    let mut others = Vec::new();
    others.extend(unpaid.then_some(Pick::Unpaid));
    others.extend(flags.billed.then_some(Pick::UsedUp));
    others.extend(states.into_iter().map(Pick::Bucx));
    let mut others: Vec<Row<Pick>> = others.into_iter().map(|p| other_row(w, p)).collect();
    others.extend(flags.justpicked.then(|| justpicked_row(w, objs)).flatten());
    if !others.is_empty() {
        rows.push((None, MenuItem::default()));
    }
    rows.append(&mut others);
    let picked = ask.select(rows, answers)?.unwrap_or_default();
    let picked: Vec<Pick> = picked.into_iter().map(|(pick, _)| pick).collect();
    // `A` is ignored unless some other choices are also picked
    Ok(match picked.as_slice() {
        [Pick::Auto] => Vec::new(),
        _ => picked,
    })
}

/// The row `A`, C's hint on it and the blank line. Not modelled: the hint of
/// the option `paranoid_confirm:AutoAll`, and that it comes once only without
/// `cmdassist` (M8).
// C: part of `query_category` (pickup.c)
fn auto_rows(w: &SimulationWorld) -> Vec<Row<Pick>> {
    let [all, hint] = Messages::auto_select_all(w.locale);
    vec![
        (Some(Pick::Auto), line(all, "A")),
        (None, line(hint, "")),
        (None, MenuItem::default()),
    ]
}

/// The rows of the classes: C gives them `a`, `b` and so on itself, after the
/// row for all of them, and the symbol of the class as the second key.
// C: part of `query_category` (pickup.c)
fn class_rows(
    w: &SimulationWorld,
    classes: &[ItemClass],
    flags: CategoryFlags,
    several: bool,
) -> Vec<Row<Pick>> {
    let mut letters = (0..).map(|i| inventory_letter(i).to_string());
    let mut rows = Vec::new();
    if flags.all_types && several {
        let all = match flags.worn {
            true => Category::AllWorn,
            false => Category::All,
        };
        let text = Messages::category_row(all, w.locale);
        rows.push((
            Some(Pick::All),
            line(text, letters.next().unwrap_or_default()),
        ));
    }
    rows.extend(classes.iter().zip(letters).map(|(c, letter)| {
        let text = Messages::let_to_name(Some(*c), false, w.locale);
        (
            Some(Pick::Class(*c)),
            line(text, format!("{letter}{}", c.symbol())),
        )
    }));
    rows
}

/// A row below the classes: unpaid, used up, or a state of curse.
// C: part of `query_category` (pickup.c)
fn other_row(w: &SimulationWorld, pick: Pick) -> Row<Pick> {
    let (category, key) = match pick {
        Pick::Unpaid => (Category::Unpaid, 'u'),
        Pick::UsedUp => (Category::UsedUp, 'x'),
        Pick::Bucx('B') => (Category::Blessed, 'B'),
        Pick::Bucx('C') => (Category::Cursed, 'C'),
        Pick::Bucx('U') => (Category::Uncursed, 'U'),
        _ => (Category::Unknown, 'X'),
    };
    let text = Messages::category_row(category, w.locale);
    (Some(pick), line(text, key))
}

/// The row of what was just picked up, which names the object when it is one.
// C: pickup.c count_justpicked, find_justpicked; part of `query_category`
fn justpicked_row(w: &mut SimulationWorld, objs: &[Obj]) -> Option<Row<Pick>> {
    let mut picked = objs.to_vec();
    picked.retain(|obj| obj.justpicked(w));
    let text = match picked.as_slice() {
        [] => return None,
        [one] => {
            let name = one.doname(w);
            Messages::just_picked_up(&name, w.locale)
        }
        _ => Messages::category_row(Category::JustPicked, w.locale).into(),
    };
    Some((Some(Pick::JustPicked), line(text, 'P')))
}

/// What the picked categories let through (C `gv.valid_menu_classes` and the
/// filters that `add_valid_menu_class` sets).
#[derive(Debug, Default)]
pub(crate) struct Filter {
    classes: Vec<ItemClass>,
    unpaid: bool,
    bucx: Vec<char>,
    picked: bool,
}

impl Filter {
    /// The filter of some picks. [`Pick::Auto`], [`Pick::All`] and [`Pick::UsedUp`] are the
    /// caller's.
    // C: pickup.c add_valid_menu_class
    pub(crate) fn of(picks: &[Pick]) -> Self {
        let mut f = Self::default();
        for pick in picks {
            match pick {
                Pick::Class(c) => f.classes.push(*c),
                Pick::Unpaid => f.unpaid = true,
                Pick::Bucx(b) => f.bucx.push(*b),
                Pick::JustPicked => f.picked = true,
                Pick::Auto | Pick::All | Pick::UsedUp => {}
            }
        }
        f
    }

    /// Whether a row other than a class was picked.
    pub(crate) fn beyond_classes(&self) -> bool {
        self.unpaid || !self.bucx.is_empty()
    }

    /// Whether the object fits one pick of each sort there is. Not modelled:
    /// the option `paranoid_confirm:AutoAll`, with which no filter lets
    /// everything through (M8).
    // C: pickup.c allow_category
    pub(crate) fn allows(&self, w: &SimulationWorld, obj: Obj) -> bool {
        let by_class = !self.classes.is_empty();
        if !by_class && !self.beyond_classes() && !self.picked {
            return false;
        }
        let c = obj.class(w);
        if c == ItemClass::Coin && by_class {
            return self.classes.contains(&c);
        }
        (!by_class || self.classes.contains(&c))
            && (!self.unpaid || obj.count_unpaid(w) > 0)
            && (self.bucx.is_empty() || self.bucx.contains(&obj.bucx(w)))
            && (!self.picked || obj.justpicked(w))
    }
}
