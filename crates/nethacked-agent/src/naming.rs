//! C `objnam.c doname` of a carried object as the see-worn and `A` menus
//! show it, with its inventory letter: the names are
//! `nethacked_i18n::objnam`'s, of the engine's view of the object.

use nethacked_arena::ItemId;
use nethacked_data::item_skill_id;
use nethacked_i18n::Messages;
use nethacked_sim::{DiscoClass, DiscoLine, InvRow, InvView, SimulationWorld};
use nethacked_types::{ItemClass, Skill};
use serde::Serialize;

use crate::command::{MenuItem, MenuMode, Plan, Prompt, PromptKind, Reply};
use crate::filters::otyp;
use crate::getobj::{carried_ids, Answers};
use crate::session::AgentSession;

/// An object for the stack questions: its name and count.
pub(crate) struct Named {
    name: String,
    quan: u32,
}

/// What [`Named::obj`] lends.
pub(crate) struct NamedObj<'a> {
    pub(crate) name: &'a str,
    pub(crate) quan: u32,
}

impl Named {
    pub(crate) fn obj(&self) -> NamedObj<'_> {
        NamedObj {
            name: &self.name,
            quan: self.quan,
        }
    }
}

/// C `objects[otyp].oc_skill` of `id`, with whether C negates it.
fn skill(w: &SimulationWorld, id: ItemId) -> Option<(Skill, bool)> {
    otyp(w, id).and_then(item_skill_id)
}

fn class(w: &SimulationWorld, id: ItemId) -> ItemClass {
    w.arena
        .items
        .get(id)
        .map_or(ItemClass::Illegal, |i| i.class)
}

/// C `is_ammo`.
pub(crate) fn is_ammo(w: &SimulationWorld, id: ItemId) -> bool {
    matches!(class(w, id), ItemClass::Weapon | ItemClass::Gem)
        && matches!(
            skill(w, id),
            Some((Skill::Bow | Skill::Sling | Skill::Crossbow, true))
        )
}

/// The name and count of `id` for the stack questions: C's `simpleonames`
/// (objnam.c:2428), which never observes the object.
pub(crate) fn obj_name(w: &SimulationWorld, id: ItemId) -> Named {
    Named {
        name: w.simpleonames(id),
        quan: w.arena.items.get(id).map_or(0, |i| i.quantity),
    }
}

/// The inventory letter of a carried `id`.
pub(crate) fn letter(w: &SimulationWorld, id: ItemId) -> char {
    w.inv_letter(id)
}

/// C `xprname(obj, NULL, let, dot, 0, 0)`: "x - <doname>", with C's
/// period when `dot` (`prinv`'s line).
// not modelled: doname's `currency()` draw of an unpaid price, behind
// `&SimulationWorld`: the interface's lists (M8)
pub(crate) fn xprname(w: &SimulationWorld, id: ItemId, dot: bool) -> String {
    Messages::in_use_line(letter(w, id), &w.obj_view(id), dot, w.locale)
}

/// C `doname(obj)` of a carried `id`.
pub(crate) fn doname(w: &SimulationWorld, id: ItemId) -> String {
    w.doname(id)
}

/// A row of the inventory as every client draws it: a class heading, or an
/// object as the hero sees it. The object's kind is not in it: the glyph is
/// the class symbol and colour of its look (C `object_glyph`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct InventoryRow {
    /// Carried index, as `ActionAst` item actions take it; none for a heading
    /// and for the purse (`$`), which no item action takes.
    pub index: Option<usize>,
    /// The inventory letter; none for a heading.
    pub letter: Option<String>,
    /// The heading, or `doname`.
    pub text: String,
    pub heading: bool,
    /// The class symbol of the object's look; none for a heading.
    pub glyph: Option<String>,
    /// The C colour index of its glyph.
    pub color: u8,
    /// The class every object shows (`Weapon`, `Potion`, ...); none for a heading.
    pub class: Option<String>,
    /// The blessing, once the hero knows it (`bknown`); none otherwise.
    pub buc: Option<String>,
    /// The number `doname` prints (a `+n`, a ring's, a wand's charges): none
    /// when `doname` prints none, whatever the object holds.
    pub enchantment: Option<i32>,
}

impl AgentSession {
    /// The rows of `display_inventory` with the class headings, as C shows
    /// them; stores nothing (what the hero saw is stored by `Command::Inventory`).
    /// Empty when nothing is carried.
    pub fn inventory_rows(&self) -> Vec<InventoryRow> {
        let w = self.world();
        let pack = carried_ids(w);
        match w.display_pickinv(None, None) {
            InvView::Menu(rows) => rows.iter().map(|row| row_of(w, &pack, row)).collect(),
            _ => Vec::new(),
        }
    }

    // C: invent.c display_inventory (the menu is PICK_NONE: no answer picks
    // a row, any answer ends it); what the hero saw is stored when it shows
    #[allow(clippy::result_large_err)]
    pub(crate) fn inventory_menu(&mut self, answers: &mut Answers) -> Result<Plan, Reply> {
        if answers.take().is_some() {
            return Ok(Plan::Show(Vec::new()));
        }
        match self.world_mut().display_inventory(None) {
            InvView::Empty(line) | InvView::Line(line) => Ok(Plan::Tell(vec![line])),
            InvView::Menu(rows) => {
                let w = self.world();
                let pack = carried_ids(w);
                let items = rows.iter().map(|row| menu_item(&row_of(w, &pack, row)));
                Err(Reply::Ask(Prompt {
                    id: "display_inventory:inventory".into(),
                    text: String::new(),
                    kind: PromptKind::Menu {
                        items: items.collect(),
                        mode: MenuMode::None,
                    },
                }))
            }
        }
    }
}

/// A menu line of an inventory row: a heading is shown and never picked.
fn menu_item(row: &InventoryRow) -> MenuItem {
    MenuItem {
        text: row.text.clone(),
        keys: row.letter.clone().unwrap_or_default(),
        heading: row.heading,
        ..MenuItem::default()
    }
}

/// A line of a discoveries list as every client gets it: `number` is, on a
/// row, the type's place in C's `disco[]` (its class's base and the order in
/// which the hero met it), the number `rename_discovery` takes; no other line
/// has one. It tells no type: the engine alone turns it back.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DiscoveryRow {
    /// `title`, `heading`, `blank` or `row`.
    pub kind: &'static str,
    pub text: String,
    pub number: Option<usize>,
}

impl AgentSession {
    /// The list of `\` (`class` none) or of `` ` `` for the class with
    /// the symbol `class` (`u` or `r`: the unique items; `a`: the artifacts), as C prints it and
    /// the hero's order sorts it. Empty when she has discovered nothing
    /// there. Seeing a list stores what the hero saw, as in C.
    pub fn discovery_rows(&mut self, class: Option<char>) -> Vec<DiscoveryRow> {
        let w = self.world_mut();
        let lines = match class {
            None => w.dodiscovered(),
            Some(ch) => {
                let found = w.discovered_classes().into_iter();
                let pick = |c: &DiscoClass| match c {
                    DiscoClass::Relics => matches!(ch, 'u' | 'r'),
                    DiscoClass::Artifacts => ch == 'a',
                    DiscoClass::Class(c) => c.symbol() == ch,
                };
                let class = found.into_iter().find(pick);
                class.map_or_else(Vec::new, |c| w.doclassdisco(c))
            }
        };
        lines.iter().map(disco_row).collect()
    }
}

fn disco_row(line: &DiscoLine) -> DiscoveryRow {
    let (kind, number) = match line {
        DiscoLine::Title(_) => ("title", None),
        DiscoLine::Heading(_) => ("heading", None),
        DiscoLine::Blank => ("blank", None),
        DiscoLine::Artifact(_) => ("row", None),
        DiscoLine::Row { number, .. } => ("row", Some(*number)),
    };
    DiscoveryRow {
        kind,
        text: line.text().to_string(),
        number,
    }
}

fn row_of(w: &SimulationWorld, pack: &[ItemId], row: &InvRow) -> InventoryRow {
    match row {
        InvRow::Heading(text) => InventoryRow {
            index: None,
            letter: None,
            text: text.clone(),
            heading: true,
            glyph: None,
            color: 0,
            class: None,
            buc: None,
            enchantment: None,
        },
        InvRow::Item {
            id,
            letter,
            text,
            color,
        } => InventoryRow {
            index: id.and_then(|id| pack.iter().position(|p| *p == id)),
            letter: Some(letter.to_string()),
            text: text.clone(),
            heading: false,
            glyph: class_of(w, *id).map(|class| class.symbol().to_string()),
            color: *color,
            class: class_of(w, *id).map(|class| format!("{class:?}")),
            buc: item_of(w, *id)
                .filter(|i| i.obj.bknown)
                .map(|i| format!("{:?}", i.buc)),
            enchantment: id.and_then(|id| w.doname_number(id)),
        },
    }
}

/// The class of a row's object. The purse is C's `$` stack and has no id.
fn class_of(w: &SimulationWorld, id: Option<ItemId>) -> Option<ItemClass> {
    match id {
        None => Some(ItemClass::Coin),
        Some(_) => item_of(w, id).map(|item| item.class),
    }
}

fn item_of(w: &SimulationWorld, id: Option<ItemId>) -> Option<&nethacked_arena::ItemRecord> {
    id.and_then(|id| w.arena.items.get(id))
}
