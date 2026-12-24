//! The list of the spells she knows and its order (C spell.c `dovspell`).

use nethacked_arena::ItemId;
use nethacked_core::Reply;
use nethacked_data::{ItemKindId as K, ObjIdx};
use nethacked_i18n::{CasterLine, Messages};
use nethacked_types::SkillLevel;

use super::{spell_skilltype, KEEN};
use crate::events::GameEvent;
use crate::question::{MagicAsk, QuestionRow};
use crate::world::{say, SimulationWorld};

/// C `enum spl_sort_types` (spell.c:1841).
const SORTBY_LETTER: u8 = 0;
const SORTBY_ALPHA: u8 = 1;
const SORTBY_LVL_LO: u8 = 2;
const SORTBY_LVL_HI: u8 = 3;
const SORTBY_SKL_AL: u8 = 4;
const SORTBY_SKL_LO: u8 = 5;
const SORTBY_SKL_HI: u8 = 6;
const SORTBY_CURRENT: u8 = 7;
const SORTRETAINORDER: u8 = 8;

impl SimulationWorld {
    /// C `dovspell()`: she looks at her spells and may change their order.
    // C: spell.c dovspell
    pub(crate) fn dovspell(&mut self, events: &mut Vec<GameEvent>) {
        if self.spells.spl_book.is_empty() {
            let line = Messages::caster_line(CasterLine::NoSpells, self.locale);
            say(events, line);
            return self.dovspell_ends();
        }
        self.ask_spell_list();
    }

    /// The end of `dovspell`: the next list is in casting order again.
    // C: part of spell.c dovspell
    fn dovspell_ends(&mut self) {
        self.spells.spl_orderindx.clear();
        self.spells.spl_sortmode = SORTBY_LETTER;
    }

    /// The loop of `dovspell`, an answer at a time.
    // C: part of spell.c dovspell, dospellmenu, spellsortmenu
    pub(crate) fn answer_spell_menu(&mut self, ask: &MagicAsk, reply: &Reply) {
        let picked = match reply {
            Reply::Picks(picks) => picks.first().map(|p| p.0),
            _ => None,
        };
        let known = self.spells.spl_book.len();
        match (ask, picked) {
            // with one spell alone there is nothing to pick
            (MagicAsk::SpellList, Some(row)) if known > 1 => {
                return match row == known {
                    true => self.ask_spell_sort(),
                    false => self.ask_spell_swap(self.spell_of_row(row)),
                };
            }
            (MagicAsk::SwapSpell { from }, Some(row)) if self.spell_of_row(row) != *from => {
                let other = self.spell_of_row(row);
                self.spells.spl_book.swap(*from, other);
            }
            // given up: C goes on with the list
            (MagicAsk::SwapSpell { .. }, None) => {}
            (MagicAsk::SortSpells, Some(choice)) => {
                self.spells.spl_sortmode = choice as u8;
                self.sortspells();
            }
            (MagicAsk::SortSpells, None) => {}
            _ => return self.dovspell_ends(),
        }
        self.ask_spell_list();
    }

    /// The entry of the book the menu's `row` shows.
    fn spell_of_row(&self, row: usize) -> usize {
        self.spells.spl_orderindx.get(row).copied().unwrap_or(row)
    }

    /// C `dovspell`'s menu: the spells, and "[sort spells]" where there are two.
    // C: part of spell.c dospellmenu
    pub fn ask_spell_list(&mut self) {
        let mut rows = self.spell_rows();
        if rows.len() > 1 {
            rows.push(QuestionRow {
                item: ItemId::default(),
                letter: '+',
                text: Messages::sort_spells_row(self.locale).into(),
            });
        }
        let title = Messages::known_spells_title(self.locale).into();
        self.ask_spells(MagicAsk::SpellList, title, rows);
    }

    // C: part of spell.c dovspell
    fn ask_spell_swap(&mut self, from: usize) {
        let title = Messages::swap_spell_title(spellet(from), self.locale);
        let rows = self.spell_rows();
        self.ask_spells(MagicAsk::SwapSpell { from }, title, rows);
    }

    /// A menu of `dospellmenu` with the heading of its columns.
    fn ask_spells(&mut self, ask: MagicAsk, title: String, rows: Vec<QuestionRow>) {
        let heading = Messages::spell_menu_heading(self.locale);
        self.ask_magic(ask, title, rows);
        self.head_magic(heading);
    }

    /// C `spellsortmenu()`.
    // C: spell.c spellsortmenu
    fn ask_spell_sort(&mut self) {
        let choices = Messages::sort_spells_choices(self.locale);
        let mut rows = Self::text_rows(choices.map(String::from));
        rows[usize::from(SORTRETAINORDER)].letter = 'z';
        let title = Messages::sort_spells_title(self.locale).into();
        self.ask_magic(MagicAsk::SortSpells, title, rows);
    }

    /// The rows of `dospellmenu`.
    // not modelled: the column of turns (debug mode), menu_tab_sep, and the
    // list of the character's end (`SPELLMENU_DUMP`) (interface, M8)
    // C: spell.c dospellmenu
    pub fn spell_rows(&self) -> Vec<QuestionRow> {
        let row = |i| {
            let splnum = self.spell_of_row(i);
            let spell = &self.spells.spl_book[splnum];
            let skill = spell_skilltype(spell.sp_id);
            QuestionRow {
                item: ItemId::default(),
                letter: spellet(splnum),
                text: format!(
                    "{:<20}  {:2}   {:<12} {:3}% {:>9}",
                    Messages::spell_name(self.spell_name(spell.sp_id), self.locale),
                    spell.sp_lev,
                    skill.map_or("", |s| Messages::spell_type(s, self.locale)),
                    100 - self.percent_success(splnum),
                    self.spellretention(splnum),
                ),
            }
        };
        (0..self.spells.spl_book.len()).map(row).collect()
    }

    /// C `spellretention(idx)`: how much of the memory is left, as closely
    /// as her skill tells.
    // C: spell.c spellretention
    fn spellretention(&self, idx: usize) -> String {
        let spell = &self.spells.spl_book[idx];
        if spell.sp_know < 1 {
            return Messages::spell_gone(self.locale).into();
        }
        if spell.sp_know >= KEEN {
            return "100%".into();
        }
        let skill = spell_skilltype(spell.sp_id).map(|s| self.hero.skills.level(s));
        let accuracy = match skill {
            Some(SkillLevel::Expert) => 2,
            Some(SkillLevel::Skilled) => 5,
            Some(SkillLevel::Basic) => 10,
            _ => 25,
        };
        let percent = (spell.sp_know - 1) / (KEEN / 100) + 1;
        // the high end of this range
        let percent = accuracy * ((percent - 1) / accuracy + 1);
        format!("{}%-{percent}%", percent - accuracy + 1)
    }

    /// C `sortspells()`: puts the menu, or at `SORTRETAINORDER` the book, in
    /// order.
    // C: spell.c sortspells
    fn sortspells(&mut self) {
        let mode = self.spells.spl_sortmode;
        let known = self.spells.spl_book.len();
        if mode == SORTBY_CURRENT || known < 2 {
            return;
        }
        if self.spells.spl_orderindx.is_empty() {
            if mode == SORTBY_LETTER || mode == SORTRETAINORDER {
                return; // the list is in casting order
            }
            self.spells.spl_orderindx = (0..known).collect();
        }
        let mut order = std::mem::take(&mut self.spells.spl_orderindx);
        if mode == SORTRETAINORDER {
            let book = &self.spells.spl_book;
            self.spells.spl_book = order.iter().map(|&i| book[i].clone()).collect();
            order = (0..known).collect();
            self.spells.spl_sortmode = SORTBY_LETTER;
        } else {
            order.sort_by(|&a, &b| self.spell_cmp(a, b));
        }
        self.spells.spl_orderindx = order;
    }

    /// C `spell_cmp`: the order of two entries of the book.
    // C: spell.c spell_cmp
    fn spell_cmp(&self, a: usize, b: usize) -> std::cmp::Ordering {
        let (one, two) = (&self.spells.spl_book[a], &self.spells.spl_book[b]);
        let level = one.sp_lev.cmp(&two.sp_lev);
        let skill = spell_skilltype(one.sp_id).cmp(&spell_skilltype(two.sp_id));
        let name = |otyp| self.spell_name(otyp).to_ascii_lowercase();
        let by = match self.spells.spl_sortmode {
            SORTBY_LETTER => return a.cmp(&b),
            SORTBY_LVL_LO => level,
            SORTBY_LVL_HI => level.reverse(),
            SORTBY_SKL_AL => skill,
            SORTBY_SKL_LO => skill.then(level),
            SORTBY_SKL_HI => skill.then(level.reverse()),
            mode => {
                debug_assert_eq!(mode, SORTBY_ALPHA);
                std::cmp::Ordering::Equal
            }
        };
        by.then_with(|| name(one.sp_id).cmp(&name(two.sp_id)))
    }

    /// The spells `dowizcast` offers: all there are.
    // C: part of spell.c dowizcast
    #[allow(dead_code)] // the replay calls it; a player gets wizard mode in M8
    pub(crate) fn wizcast_rows(&self) -> impl Iterator<Item = (K, &str)> {
        let books = K::SPE_DIG.obj_index().c_otyp()..K::SPE_BLANK_PAPER.obj_index().c_otyp();
        let kinds = books.filter_map(|n| ObjIdx::from_c_otyp(n)?.kind());
        kinds.map(|otyp| (otyp, self.spell_name(otyp)))
    }

    /// C `dowizcast()` with the spell picked: a wizard casts what she does
    /// not know. Whether it took time.
    // C: spell.c dowizcast
    #[allow(dead_code)] // see `wizcast_rows`
    pub(crate) fn dowizcast(&mut self, otyp: K, events: &mut Vec<GameEvent>) -> bool {
        self.spelleffects(otyp, false, true, events) != 0
    }
}

/// C `spellet(spell)`: the letter of entry `spell`.
// C: spell.c spellet
fn spellet(spell: usize) -> char {
    let letters = ('a'..='z').chain('A'..='Z');
    letters.into_iter().nth(spell).unwrap_or('?')
}
