//! `A`, taking off several things (C `do_wear.c doddoremarm`,
//! `menu_remarm` with C's default `menustyle:full`): the category menu
//! (C `pickup.c query_category`), then the menu of what is worn in the
//! picked categories (C `query_objlist`, `is_worn_by_type`,
//! `allow_category`). The picks go to the engine as `TakeOffAll`, which
//! runs `select_off` on each and starts the taking off.
//!
//! Every object counts as known blessed or not (C `bknown`; the core keeps
//! no identification state, M4), so "Items of unknown Bless/Curse status"
//! never shows. Not modelled: a bag's unpaid contents.

use nethacked_arena::ItemId;
use nethacked_data::WornMask;
use nethacked_i18n::{Category, Messages};
use nethacked_sim::{ActionAst, SimulationWorld};
use nethacked_types::{Buc, ItemClass};

use super::Arm;
use crate::command::{refuse, Answer, MenuItem, MenuMode, Plan, Prompt, PromptKind, Reply};
use crate::getobj::{carried_ids, Answers};
use crate::naming::{doname, letter};
use crate::session::AgentSession;

/// C `def_inv_order[]`, `flags.inv_order`'s default.
const INV_ORDER: [ItemClass; 15] = [
    ItemClass::Coin,
    ItemClass::Amulet,
    ItemClass::Weapon,
    ItemClass::Armor,
    ItemClass::Food,
    ItemClass::Scroll,
    ItemClass::Spellbook,
    ItemClass::Potion,
    ItemClass::Ring,
    ItemClass::Wand,
    ItemClass::Tool,
    ItemClass::Gem,
    ItemClass::Rock,
    ItemClass::Ball,
    ItemClass::Chain,
];

/// One pick of the category menu (C `menu_item.item.a_int`).
#[derive(Clone, Copy, PartialEq)]
enum Pick {
    All,
    Class(ItemClass),
    Unpaid,
    Bucx(char),
}

/// What the picked categories let through (C `gv.valid_menu_classes` and
/// the filters `allow_category` reads).
#[derive(Default)]
struct Filter {
    all: bool,
    classes: Vec<ItemClass>,
    unpaid: bool,
    bucx: Vec<char>,
}

impl AgentSession {
    // C: do_wear.c doddoremarm, menu_remarm
    pub(super) fn take_off_all(&self, answers: &mut Answers) -> Arm {
        let w = self.world();
        if w.takeoff_under_way() {
            // C: takeoff.what || takeoff.mask -> the engine says "You
            // continue %s." and resumes; no menu is asked
            return Ok(Plan::Act(ActionAst::TakeOffAll(Vec::new())));
        }
        let worn: Vec<ItemId> = carried_ids(w)
            .into_iter()
            .filter(|id| is_worn(w, *id))
            .collect();
        if worn.is_empty() {
            // the engine says "You are not wearing anything."
            return Ok(Plan::Act(ActionAst::TakeOffAll(Vec::new())));
        }
        let Some(filter) = category_menu(w, &worn, answers)? else {
            return Ok(Plan::Show(Vec::new()));
        };
        let allowed: Vec<ItemId> = worn
            .into_iter()
            .filter(|id| filter.allows(w, *id))
            .collect();
        if allowed.is_empty() {
            let text = Messages::nothing_else_to_remove(w.locale);
            return Ok(Plan::Tell(vec![text.into()]));
        }
        let picked = objlist_menu(w, &allowed, answers)?;
        if picked.is_empty() {
            return Ok(Plan::Show(Vec::new()));
        }
        let ids = carried_ids(w);
        let items = picked
            .iter()
            .filter_map(|p| ids.iter().position(|id| id == p));
        Ok(Plan::Act(ActionAst::TakeOffAll(items.collect())))
    }
}

/// C `is_worn`: worn, wielded or readied.
fn is_worn(w: &SimulationWorld, id: ItemId) -> bool {
    let mask = WornMask(WornMask::W_ARMOR.0 | WornMask::W_ACCESSORY.0 | WornMask::W_WEAPONS.0);
    w.owornmask(id).intersects(mask)
}

fn class(w: &SimulationWorld, id: ItemId) -> ItemClass {
    w.arena
        .items
        .get(id)
        .map_or(ItemClass::Illegal, |i| i.class)
}

/// The bless/curse letter `allow_category` files an object under (C
/// `flags.goldX` off: coins are uncursed).
fn bucx(w: &SimulationWorld, id: ItemId) -> char {
    match w.arena.items.get(id) {
        Some(i) if i.class == ItemClass::Coin => 'U',
        Some(i) if i.buc == Buc::Blessed => 'B',
        Some(i) if i.buc == Buc::Cursed => 'C',
        _ => 'U',
    }
}

impl Filter {
    /// C `is_worn` for "All worn and wielded types", else
    /// `is_worn_by_type` (`allow_category`).
    // C: pickup.c is_worn_by_type, allow_category
    fn allows(&self, w: &SimulationWorld, id: ItemId) -> bool {
        if self.all {
            return true;
        }
        if self.classes.is_empty() && !self.unpaid && self.bucx.is_empty() {
            return false;
        }
        let c = class(w, id);
        if c == ItemClass::Coin && !self.classes.is_empty() {
            return self.classes.contains(&c);
        }
        if !self.classes.is_empty() && !self.classes.contains(&c) {
            return false;
        }
        if self.unpaid && w.get_unpaid_cost(id).is_none() {
            return false;
        }
        self.bucx.is_empty() || self.bucx.contains(&bucx(w, id))
    }
}

/// C `query_category(..., WORN_TYPES | ALL_TYPES | UNPAID_TYPES |
/// BUCX_TYPES, PICK_ANY)` and `menu_remarm`'s reading of the picks;
/// `None` when nothing was picked.
// C: pickup.c query_category; do_wear.c menu_remarm
fn category_menu(
    w: &SimulationWorld,
    worn: &[ItemId],
    answers: &mut Answers,
) -> Result<Option<Filter>, Reply> {
    let rows = category_rows(w, worn);
    let count = |f: fn(&Pick) -> bool| {
        rows.iter()
            .filter(|(p, _)| p.as_ref().is_some_and(f))
            .count()
    };
    let ccount = count(|p| matches!(p, Pick::Class(_)));
    let unpaid = count(|p| *p == Pick::Unpaid) > 0;
    let picks = if ccount == 1 && !unpaid && count(|p| matches!(p, Pick::Bucx(_))) <= 1 {
        // C: no menu for a single category
        rows.iter()
            .filter_map(|(p, _)| *p)
            .filter(|p| matches!(p, Pick::Class(_)))
            .collect()
    } else {
        let title = Messages::takeoff_what_type(w.locale);
        let picked = ask_menu(answers, "takeoff_category", title, &rows)?;
        picked
            .into_iter()
            .filter_map(|i| rows[i].0)
            .collect::<Vec<_>>()
    };
    if picks.is_empty() {
        return Ok(None);
    }
    let mut f = Filter::default();
    for p in picks {
        match p {
            Pick::All => f.all = true,
            Pick::Class(c) => f.classes.push(c),
            Pick::Unpaid => f.unpaid = true,
            Pick::Bucx(b) => f.bucx.push(b),
        }
    }
    f.all &= !f.unpaid && f.bucx.is_empty();
    Ok(Some(f))
}

/// The category menu's rows (`None` marks a line that is not a choice).
fn category_rows(w: &SimulationWorld, worn: &[ItemId]) -> Vec<(Option<Pick>, MenuItem)> {
    let loc = w.locale;
    let item = |text: &str, keys: String| MenuItem {
        text: text.into(),
        keys,
        heading: false,
    };
    let present: Vec<ItemClass> = INV_ORDER
        .into_iter()
        .filter(|c| worn.iter().any(|id| class(w, *id) == *c))
        .collect();
    let mut rows = Vec::new();
    let mut invlet = b'a';
    if present.len() > 1 {
        let text = Messages::takeoff_category(Category::All, loc);
        rows.push((Some(Pick::All), item(text, "a".into())));
        invlet += 1;
    }
    for c in present {
        let keys = format!("{}{}", invlet as char, c.symbol());
        rows.push((
            Some(Pick::Class(c)),
            item(Messages::class_name(c, loc), keys),
        ));
        invlet += 1;
    }
    let unpaid = carried_ids(w)
        .into_iter()
        .any(|id| w.get_unpaid_cost(id).is_some());
    let bucs: Vec<char> = ['B', 'C', 'U']
        .into_iter()
        .filter(|b| worn.iter().any(|id| bucx(w, *id) == *b))
        .collect();
    if unpaid || !bucs.is_empty() {
        rows.push((None, item("", String::new())));
    }
    if unpaid {
        let text = Messages::takeoff_category(Category::Unpaid, loc);
        rows.push((Some(Pick::Unpaid), item(text, "u".into())));
    }
    for b in bucs {
        let cat = match b {
            'B' => Category::Blessed,
            'C' => Category::Cursed,
            _ => Category::Uncursed,
        };
        let text = Messages::takeoff_category(cat, loc);
        rows.push((Some(Pick::Bucx(b)), item(text, b.to_string())));
    }
    rows
}

/// C `query_objlist("What do you want to take off?", ..., SIGNAL_NOMENU |
/// USE_INVLET | INVORDER_SORT, PICK_ANY, ...)`: the allowed objects under
/// their class headings, in pack order then by letter. The picks come
/// back in menu order.
// C: pickup.c query_objlist
fn objlist_menu(
    w: &SimulationWorld,
    allowed: &[ItemId],
    answers: &mut Answers,
) -> Result<Vec<ItemId>, Reply> {
    let loc = w.locale;
    let mut rows: Vec<(Option<ItemId>, MenuItem)> = Vec::new();
    for c in INV_ORDER {
        let mut ids: Vec<ItemId> = allowed
            .iter()
            .copied()
            .filter(|id| class(w, *id) == c)
            .collect();
        if ids.is_empty() {
            continue;
        }
        ids.sort_by_key(|id| letter(w, *id));
        let heading = MenuItem {
            text: Messages::class_name(c, loc).into(),
            keys: String::new(),
            heading: true,
        };
        rows.push((None, heading));
        for id in ids {
            let mut text = doname(w, id);
            if let Some(cost) = w.get_unpaid_cost(id) {
                text.push_str(&Messages::unpaid_cost(cost, loc));
            }
            let keys = format!("{}{}", letter(w, id), c.symbol());
            rows.push((
                Some(id),
                MenuItem {
                    text,
                    keys,
                    heading: false,
                },
            ));
        }
    }
    let title = Messages::takeoff_what(loc);
    let mut picked = ask_menu(answers, "takeoff_objlist", title, &rows)?;
    picked.sort_unstable();
    Ok(picked.into_iter().filter_map(|i| rows[i].0).collect())
}

/// Asks a pick-any menu; the picks are row indices of choices. A cancel
/// picks nothing.
fn ask_menu<T>(
    answers: &mut Answers,
    id: &str,
    title: &str,
    rows: &[(Option<T>, MenuItem)],
) -> Result<Vec<usize>, Reply> {
    match answers.take() {
        None => Err(Reply::Ask(Prompt {
            id: format!("select_menu:{id}"),
            text: title.into(),
            kind: PromptKind::Menu {
                items: rows.iter().map(|(_, m)| m.clone()).collect(),
                mode: MenuMode::Any,
            },
        })),
        Some(Answer::Menu(picks)) => {
            let ok = |i: &&usize| rows.get(**i).is_some_and(|(p, _)| p.is_some());
            Ok(picks.iter().filter(ok).copied().collect())
        }
        Some(Answer::Cancel) => Ok(Vec::new()),
        Some(_) => Err(refuse("")),
    }
}
