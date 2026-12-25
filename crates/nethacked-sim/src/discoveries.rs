//! The discoveries lists (C `o_init.c` `dodiscovered`, `doclassdisco`; D1).
//! Reading them takes no time and draws nothing.

mod loot_classify;
mod number;

use nethacked_data::object_tables::{DEF_INV_ORDER, UNIQ_OBJS};
use nethacked_data::{ItemKindId as K, ObjIdx};
pub use nethacked_i18n::DiscoClass;
use nethacked_i18n::{objnam, Messages};
use nethacked_types::{ItemClass, BUFSZ};

use crate::o_init::japanese_item_name;
use crate::world::SimulationWorld;
pub(crate) use loot_classify::LootClass;

/// One line of a discoveries list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiscoLine {
    Title(String),
    /// A line C prints with `iflags.menu_headings.attr`.
    Heading(String),
    Blank,
    /// An artifact, which is no type to give a name to.
    Artifact(String),
    /// A type; its text starts with C's "* " (known, never met) or "  ".
    /// `idx` is the type and stays in the engine; `number` is what a client
    /// gets (C's `disco[]` index, see [`SimulationWorld::disco_number`]).
    Row {
        text: String,
        idx: ObjIdx,
        number: usize,
    },
}

impl DiscoLine {
    /// The line as C prints it.
    pub fn text(&self) -> &str {
        match self {
            Self::Title(text)
            | Self::Heading(text)
            | Self::Artifact(text)
            | Self::Row { text, .. } => text,
            Self::Blank => "",
        }
    }
}

/// A row that waits to be sorted: the text C compares, without the mark.
struct SortedLine {
    key: String,
    line: DiscoLine,
}

impl SimulationWorld {
    /// `\`: every type the hero has discovered, in the order of
    /// `flags.discosort`. Empty when there is none: C then says
    /// [`Messages::havent_discovered_anything`].
    ///
    /// The sortloot order marks the types it lists as encountered, so their
    /// "* " is gone the next time (`sortloot_descr` is only meant to ask
    /// `loot_classify` for numbers, but that observes the object it is given).
    // not modelled here: the `m` prefix's menu of the orders
    // (`choose_disco_sort`): the interface sets it (`set_discosort`) (M8)
    // C: o_init.c dodiscovered
    pub fn dodiscovered(&mut self) -> Vec<DiscoLine> {
        let order = self.disco_order();
        let orders = Messages::disco_orders(self.locale);
        let descr = orders.iter().find(|(letter, _)| *letter == order);
        let descr = descr.map_or("", |(_, descr)| descr);
        let mut lines = vec![
            DiscoLine::Title(Messages::discoveries_title(descr, self.locale)),
            DiscoLine::Blank,
        ];
        let relics = self.disco_relics();
        let artifacts = self.disp_artifact_discoveries();
        let apart = !relics.is_empty() || !artifacts.is_empty();
        if !relics.is_empty() {
            let heading = Messages::unique_items_or_relics(self.locale);
            lines.push(DiscoLine::Heading(heading.into()));
            lines.extend(relics);
        }
        lines.extend(artifacts);
        let mut across = Vec::new();
        for class in disco_classes() {
            let types = self.disco_types(class);
            if types.is_empty() {
                continue;
            }
            if order != 'a' {
                let heading = Messages::class_name(class, self.locale);
                lines.push(DiscoLine::Heading(heading.into()));
            }
            let rows = self.disco_rows(types, order == 's');
            match order {
                'a' => across.extend(rows),
                _ => lines.extend(disco_output(rows, order)),
            }
        }
        if !across.is_empty() {
            if apart {
                let heading = Messages::discovered_items(self.locale);
                lines.push(DiscoLine::Heading(heading.into()));
            }
            lines.extend(disco_output(across, order));
        }
        match lines.len() {
            0..=2 => Vec::new(), // the title alone
            _ => lines,
        }
    }

    /// The rows of the class menu of `` ` ``: the relics, then the classes
    /// with a discovery in pack order, then venom. Empty when there is none:
    /// C then says [`Messages::havent_discovered_any_items`].
    // C: part of `doclassdisco` (o_init.c)
    pub fn discovered_classes(&self) -> Vec<DiscoClass> {
        let relics = !self.disco_relics().is_empty();
        let artifacts = !self.arena.artiexist.discovered().is_empty();
        let classes = disco_classes().filter(|class| !self.disco_types(*class).is_empty());
        let relics = relics.then_some(DiscoClass::Relics);
        let artifacts = artifacts.then_some(DiscoClass::Artifacts);
        relics
            .into_iter()
            .chain(artifacts)
            .chain(classes.map(DiscoClass::Class))
            .collect()
    }

    /// `` ` ``: the discoveries of one class. Empty when there is none: C then
    /// says [`Messages::havent_discovered_any`].
    // not modelled here: the `m` prefix's menu of the orders
    // (`choose_disco_sort`): the interface sets it (`set_discosort`) (M8)
    // C: o_init.c doclassdisco
    pub fn doclassdisco(&mut self, class: DiscoClass) -> Vec<DiscoLine> {
        let order = self.disco_order();
        let (title, rows) = match class {
            DiscoClass::Relics => {
                let title = Messages::relics_title(self.locale);
                (DiscoLine::Heading(title.into()), self.disco_relics())
            }
            DiscoClass::Artifacts => return self.disp_artifact_discoveries(),
            DiscoClass::Class(class) => {
                let title = Messages::discovered_in_order(class, order, self.locale);
                let rows = self.disco_rows(self.disco_types(class), order == 's');
                (DiscoLine::Title(title), disco_output(rows, order))
            }
        };
        if rows.is_empty() {
            return rows;
        }
        std::iter::once(title).chain(rows).collect()
    }

    /// The artifacts that the hero knows of, in the order she met them, under
    /// their heading.
    // C: artifact.c disp_artifact_discoveries
    fn disp_artifact_discoveries(&self) -> Vec<DiscoLine> {
        let known = self.arena.artiexist.discovered().iter();
        let known = known.filter_map(|id| self.ruleset.artifacts.iter().find(|a| a.id == *id));
        let row = |a: &nethacked_data::artifacts::ArtifactDef| {
            let align = Messages::artifact_alignment(self.arti_alignment(a), self.locale);
            let of = self.simple_typename(a.base.obj_index());
            DiscoLine::Artifact(format!("  {} [{align} {of}]", self.artiname(a)))
        };
        let mut lines: Vec<DiscoLine> = known.map(row).collect();
        if !lines.is_empty() {
            let heading = Messages::artifacts_heading(self.locale);
            lines.insert(0, DiscoLine::Heading(heading.into()));
        }
        lines
    }

    /// Sets `flags.discosort`, the order of both lists, to one of the letters
    /// of [`Messages::disco_orders`]; another letter changes nothing.
    // C: o_init.c choose_disco_sort
    pub fn set_discosort(&mut self, order: char) {
        if is_disco_order(order) {
            self.discosort = order;
        }
    }

    /// `flags.discosort`, set back to C's default when it is no order
    /// (o_init.c:776).
    fn disco_order(&mut self) -> char {
        if !is_disco_order(self.discosort) {
            self.discosort = 'o';
        }
        self.discosort
    }

    /// The types of `class` that the lists show, in the order of discovery.
    pub(crate) fn disco_types(&self, class: ItemClass) -> Vec<ObjIdx> {
        let types = self.disco(class).iter().copied();
        types
            .filter(|idx| self.interesting_to_discover(*idx))
            .collect()
    }

    /// The unique items the hero knows or has met. The Amulet of Yendor looks
    /// like its imitations, so it must be known.
    fn disco_relics(&self) -> Vec<DiscoLine> {
        let shown = |kind: &&K| {
            let met = self.oc_encountered(**kind) && **kind != K::AMULET_OF_YENDOR;
            self.oc_name_known(**kind) || met
        };
        let relics = UNIQ_OBJS.iter().filter(shown);
        let line = |kind: &K| DiscoLine::Row {
            text: self.disco_fmt_uniq(*kind),
            idx: kind.obj_index(),
            number: self.disco_number(kind.obj_index()),
        };
        relics.map(line).collect()
    }

    /// The line of a unique item: its name, or its look.
    // C: o_init.c disco_fmt_uniq
    fn disco_fmt_uniq(&self, kind: K) -> String {
        let look = self.oc_descr(kind).filter(|_| !self.oc_name_known(kind));
        let name = match look {
            Some(look) => {
                let class = self.objects.row(kind.obj_index()).class;
                Messages::relic_by_look(look, class, self.locale)
            }
            None => {
                let actual = self.type_view(kind.obj_index()).actual;
                nethacked_i18n::t_item(&actual.unwrap_or_default(), self.locale)
            }
        };
        format!("  {name}")
    }

    /// The rows of `types`, with what C sorts them by.
    fn disco_rows(&mut self, types: Vec<ObjIdx>, lootsort: bool) -> Vec<SortedLine> {
        let mut rows = Vec::new();
        for idx in types {
            let mark = if self.oc_encountered_at(idx) {
                "  "
            } else {
                "* "
            };
            let code = match lootsort {
                true => self.sortloot_descr(idx),
                false => String::new(),
            };
            let room = BUFSZ - 1 - mark.len() - code.len();
            let name = self.disco_priced_typename(idx, room);
            rows.push(SortedLine {
                key: (code + &name).to_lowercase(),
                line: DiscoLine::Row {
                    text: format!("{mark}{name}"),
                    idx,
                    number: self.disco_number(idx),
                },
            });
        }
        rows
    }

    /// C `obj_typename(otyp)`, with the usual name after a Samurai's.
    // C: o_init.c disco_typename
    pub(crate) fn disco_typename(&self, idx: ObjIdx) -> String {
        let typ = self.type_view(idx);
        let samurai =
            self.role_is(nethacked_data::RoleId::Samurai) && japanese_item_name(idx).is_some();
        let name = objnam::obj_typename(&typ, samurai, self.locale);
        if !samurai {
            return name;
        }
        let harp = [K::MAGIC_HARP, K::WOODEN_HARP].map(K::obj_index);
        let actual = match typ.actual {
            // an undiscovered harp is only a harp
            _ if harp.contains(&idx) && !typ.name_known => "harp".into(),
            actual => actual.unwrap_or_default(),
        };
        Messages::with_actual_name(
            &name,
            &nethacked_i18n::t_item(&actual, self.locale),
            self.locale,
        )
    }
}

/// C `disco_order_let[]`.
fn is_disco_order(order: char) -> bool {
    Messages::disco_orders(nethacked_types::Locale::En)
        .iter()
        .any(|(letter, _)| *letter == order)
}

/// `flags.inv_order` and the one class it leaves out that is of interest.
pub(crate) fn disco_classes() -> impl Iterator<Item = ItemClass> {
    // not modelled: the option `packorder` (M8)
    let classes = DEF_INV_ORDER.iter().copied();
    classes.chain([ItemClass::Venom])
}

/// The lines of `rows`, sorted unless the order is the order of discovery. C
/// shows a sortloot line from its name on, with its mark moved there.
// C: o_init.c disco_output_sorted
// C: o_init.c discovered_cmp
fn disco_output(mut rows: Vec<SortedLine>, order: char) -> Vec<DiscoLine> {
    if order != 'o' {
        rows.sort_by(|a, b| a.key.cmp(&b.key));
    }
    rows.into_iter().map(|row| row.line).collect()
}

/// `typename` cut to `room` characters: the hero's name for the type goes
/// short, not the look in parentheses behind it.
// C: o_init.c disco_append_typename
impl SimulationWorld {
    /// The line's name of the type `idx`, cut to `room` and with its price quote (o_init.c:720).
    pub(crate) fn disco_priced_typename(&self, idx: ObjIdx, room: usize) -> String {
        let mut name = disco_append_typename(&self.disco_typename(idx), room);
        self.append_price_quote(&mut name, idx.c_otyp() as i32);
        name
    }
}

// C: o_init.c disco_append_typename
pub(crate) fn disco_append_typename(typename: &str, room: usize) -> String {
    let len = typename.chars().count();
    if len <= room {
        return typename.to_string();
    }
    let cut = |s: &str, n: usize| s.chars().take(n).collect::<String>();
    let look = typename.rfind('(').filter(|at| *at > 0);
    match look.filter(|at| typename[..*at].ends_with(' ')) {
        Some(at) if typename[at..].contains(')') => {
            let at = at - 1; // the space in front of it
            let look = &typename[at..];
            let room = room.saturating_sub(look.chars().count());
            cut(&typename[..at], room) + look
        }
        _ => cut(typename, room),
    }
}

#[cfg(test)]
mod tests {
    use super::disco_append_typename;

    #[test]
    fn a_long_name_keeps_the_look_behind_it() {
        let name = format!("ring called {} (ruby)", "x".repeat(300));
        let short = disco_append_typename(&name, 253);
        assert_eq!(short.len(), 253);
        assert!(short.starts_with("ring called xxx") && short.ends_with("xxx (ruby)"));
        let bare = disco_append_typename(&"y".repeat(300), 253);
        assert_eq!(bare, "y".repeat(253));
        assert_eq!(disco_append_typename("ring (ruby)", 253), "ring (ruby)");
    }
}
