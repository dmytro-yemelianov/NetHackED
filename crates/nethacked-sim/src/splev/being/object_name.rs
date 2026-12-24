//! The object type a level file names.

use nethacked_data::symbols::OBJECT_CLASS_SYMS;
use nethacked_data::{ItemClass, ItemKindId, ObjIdx};

use crate::world::SimulationWorld;

/// C `class_prefixes[]`: the classes whose names in `objects[]` go without their word.
const CLASS_PREFIXES: [(&str, ItemClass); 5] = [
    ("ring of ", ItemClass::Ring),
    ("potion of ", ItemClass::Potion),
    ("scroll of ", ItemClass::Scroll),
    ("spellbook of ", ItemClass::Spellbook),
    ("wand of ", ItemClass::Wand),
];

/// The class with the symbol `c`; `None` is C's `MAXOCLASSES`.
// C: drawing.c def_char_to_objclass
pub(super) fn def_char_to_objclass(c: char) -> Option<ItemClass> {
    let found = OBJECT_CLASS_SYMS.iter().find(|sym| sym.symbol == c);
    found.map(|sym| sym.class)
}

/// The text without the word of its class, and the class.
fn without_class_word(s: &str) -> (&str, Option<ItemClass>) {
    let found = CLASS_PREFIXES.iter().find_map(|&(prefix, class)| {
        let word = s.get(..prefix.len())?;
        // typed: C compares the prefix (sp_lev.c:3497)
        let same = word.eq_ignore_ascii_case(prefix);
        same.then(|| (&s[prefix.len()..], Some(class)))
    });
    found.unwrap_or((s, None))
}

/// The name in C's `objects[]` of the ruleset's name of an object.
fn oc_name(name: &str, class: ItemClass) -> &str {
    match without_class_word(name) {
        (bare, Some(of)) if of == class => bare,
        _ => name,
    }
}

impl SimulationWorld {
    /// C `OBJ_NAME(objects[otyp])`: the name of the type without the word of
    /// its class.
    pub(crate) fn oc_name(&self, otyp: ItemKindId) -> &str {
        let def = self.ruleset.item_by_id(otyp);
        def.map_or("", |def| oc_name(&def.name, def.class))
    }

    /// The first type of C's order whose `OBJ_NAME` is `s` by `same`.
    pub(super) fn object_named(
        &self,
        s: &str,
        class: Option<ItemClass>,
        same: fn(&str, &str) -> bool,
    ) -> Option<ItemKindId> {
        kind_named(&self.ruleset, s, class, same)
    }

    /// The type a level file names, of the class `oclass` if that is one: by its name, else by
    /// the look it has in this game. An error of the file when there is none.
    // C: sp_lev.c find_objtype
    pub(super) fn find_objtype(&self, s: &str, oclass: Option<char>) -> Option<ItemKindId> {
        let by_name = kind_by_name(&self.ruleset, s, oclass);
        by_name.or_else(|| {
            let (s, _) = without_class_word(s);
            let looks = |idx: &ObjIdx| {
                let descr = self.oc_descr_at(*idx);
                descr.is_some_and(|descr| descr.eq_ignore_ascii_case(s))
            };
            ObjIdx::all().filter(looks).find_map(ObjIdx::kind)
        })
    }
}

/// `find_objtype` by the name alone.
// C: part of find_objtype (sp_lev.c)
pub(super) fn kind_by_name(
    rules: &nethacked_data::Ruleset,
    s: &str,
    oclass: Option<char>,
) -> Option<ItemKindId> {
    let class = oclass.and_then(def_char_to_objclass);
    let (s, of) = without_class_word(s);
    kind_named(rules, s, of.or(class), str::eq_ignore_ascii_case)
}

fn kind_named(
    rules: &nethacked_data::Ruleset,
    s: &str,
    class: Option<ItemClass>,
    same: fn(&str, &str) -> bool,
) -> Option<ItemKindId> {
    let named = ItemKindId::all().filter(|kind| {
        let def = rules.item_by_id(*kind);
        def.is_some_and(|def| {
            class.is_none_or(|class| class == def.class) && same(oc_name(&def.name, def.class), s)
        })
    });
    // an artifact has the row of its base object and is no type
    let types = named.filter(|kind| kind.obj_index().kind() == Some(*kind));
    types.min_by_key(|kind| kind.obj_index())
}
