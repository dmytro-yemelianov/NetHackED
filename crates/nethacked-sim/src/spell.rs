//! The hero's spells: C spell.c's book `spl_book`, its menu order, the book
//! being read and the clock of the protection spell.

use nethacked_arena::ItemId;
use nethacked_core::SpellKind;
use nethacked_data::{item_skill_id, ItemKindId};
use nethacked_types::Skill;
use serde::{Deserialize, Serialize};

use crate::world::SimulationWorld;

/// C `KEEN` (spell.c:17): the turns a spell just learned is remembered.
pub const KEEN: i32 = 20_000;

/// C `enum spellknowledge` (spell.h:20-25).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpellKnowledge {
    Forgotten = -1,
    Unknown = 0,
    Fresh = 1,
    GoingStale = 2,
}

/// C `struct spell` (spell.h:14-18).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Spell {
    /// C `sp_id`: the spellbook's `otyp`.
    pub sp_id: ItemKindId,
    /// C `sp_lev`.
    pub sp_lev: u32,
    /// C `sp_know`: the turns of memory left.
    pub sp_know: i32,
}

impl Spell {
    /// The engine's spell of this entry, if it casts it (S1 has the rest).
    pub fn kind(&self) -> Option<SpellKind> {
        book_spell(self.sp_id)
    }
}

/// The engine's spell of a spellbook, if it has one.
pub(crate) fn book_spell(otyp: ItemKindId) -> Option<SpellKind> {
    match otyp {
        ItemKindId::SPE_FORCE_BOLT => Some(SpellKind::ForceBolt),
        ItemKindId::SPE_MAGIC_MISSILE => Some(SpellKind::MagicMissile),
        ItemKindId::SPE_HEALING => Some(SpellKind::CureLightWounds),
        ItemKindId::SPE_EXTRA_HEALING => Some(SpellKind::ExtraHealing),
        _ => None,
    }
}

/// C `struct book_info` (context.h:45-49). C's `o_id` finds the book again
/// after a save; the id here survives one.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BookInfo {
    pub book: Option<ItemId>,
    pub delay: i8,
}

impl HeroSpells {
    /// The first entry that is one of the engine's spells `kinds`.
    pub fn position_of(&self, kinds: &[SpellKind]) -> Option<usize> {
        let wanted = |s: &Spell| s.kind().is_some_and(|k| kinds.contains(&k));
        self.spl_book.iter().position(wanted)
    }

    /// The engine's spell of entry `i` of the book.
    pub(crate) fn castable(&self, i: usize) -> Option<SpellKind> {
        self.spl_book.get(i).and_then(Spell::kind)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeroSpells {
    /// C `svs.spl_book` (decl.h:1208), without the `NO_SPELL` tail.
    pub spl_book: Vec<Spell>,
    /// C `gs.spl_orderindx` (decl.h:910): empty until the list is sorted.
    pub spl_orderindx: Vec<usize>,
    /// C `gs.spl_sortmode`.
    pub spl_sortmode: u8,
    /// C `svc.context.spbook` (context.h:176).
    pub spbook: BookInfo,
    /// C `u.usptime` (you.h:474): turns until `uspellprot` drops.
    pub usptime: u8,
    /// C `u.uspmtime` (you.h:475): turns between those drops.
    pub uspmtime: u8,
}

impl SimulationWorld {
    /// C `OBJ_NAME(objects[otyp])` of a spellbook: "force bolt".
    pub fn spell_name(&self, otyp: ItemKindId) -> &str {
        let name = self
            .ruleset
            .item_by_id(otyp)
            .map_or("", |d| d.name.as_str());
        name.strip_prefix("spellbook of ").unwrap_or(name)
    }

    /// Learn a spell during creation of the initial inventory.
    // C: spell.c initialspell
    pub(crate) fn initialspell(&mut self, otyp: ItemKindId) {
        if self.spells.spl_book.iter().any(|s| s.sp_id == otyp) {
            return;
        }
        let Some(def) = self.ruleset.item_by_id(otyp) else {
            return;
        };
        let sp_lev = crate::u_init::spell_level(def);
        self.spells.spl_book.push(Spell {
            sp_id: otyp,
            sp_lev,
            sp_know: KEEN,
        });
    }

    /// What the hero knows of the spell of spellbook `otyp`.
    // C: spell.c:2363 known_spell
    pub fn known_spell(&self, otyp: ItemKindId) -> SpellKnowledge {
        match self.spells.spl_book.iter().find(|s| s.sp_id == otyp) {
            Some(s) if s.sp_know > KEEN / 10 => SpellKnowledge::Fresh,
            Some(s) if s.sp_know > 0 => SpellKnowledge::GoingStale,
            Some(_) => SpellKnowledge::Forgotten,
            None => SpellKnowledge::Unknown,
        }
    }

    /// Learn or refresh the spell of `otyp`, if feasible: its casting letter.
    // C: spell.c force_learn_spell
    pub(crate) fn force_learn_spell(&mut self, otyp: ItemKindId) -> Option<char> {
        use ItemKindId as K;
        let spelless = matches!(otyp, K::SPE_BLANK_PAPER | K::SPE_BOOK_OF_THE_DEAD);
        if spelless || self.known_spell(otyp) == SpellKnowledge::Fresh {
            return None;
        }
        let sp_lev = crate::u_init::spell_level(self.ruleset.item_by_id(otyp)?);
        let spell = Spell {
            sp_id: otyp,
            sp_lev,
            sp_know: KEEN,
        };
        let book = &mut self.spells.spl_book;
        let i = book.iter().position(|s| s.sp_id == otyp);
        match i {
            Some(i) => book[i] = spell,
            None => book.push(spell),
        }
        Some(crate::identify::spellet(i.unwrap_or(book.len() - 1)))
    }
}

/// The skill of the spells of spellbook `booktype` (`objects[].oc_skill`).
// C: spell.c spell_skilltype
pub fn spell_skilltype(booktype: ItemKindId) -> Option<Skill> {
    item_skill_id(booktype).map(|(skill, _)| skill)
}
