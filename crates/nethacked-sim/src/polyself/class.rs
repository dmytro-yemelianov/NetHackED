//! The kinds that a name, a class or a race tells (C mondata.c
//! `name_to_monclass`, makemon.c `mkclass_poly`).

use nethacked_data::generation::mk_gen_ok;
use nethacked_data::mondata::{is_dwarf, is_elf, is_gnome, is_human, is_orc};
use nethacked_data::roles::RaceId;
use nethacked_data::ruleset::MonsterDef;
use nethacked_data::symbols::MONSTER_CLASS_SYMS;
use nethacked_data::MonsterSpeciesId as M;
use nethacked_i18n::grammar::makesingular;

use crate::mkobj::species::Mndx;
use crate::wish::names::name_to_mon;
use crate::wish::text::strstri;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `your_race(ptr)`: `ptr` is of the hero's race.
    // C: mondata.h your_race
    pub(crate) fn your_race(&self, ptr: &MonsterDef) -> bool {
        match self.hero_race {
            RaceId::Human => is_human(ptr),
            RaceId::Elf => is_elf(ptr),
            RaceId::Dwarf => is_dwarf(ptr),
            RaceId::Gnome => is_gnome(ptr),
            RaceId::Orc => is_orc(ptr),
        }
    }

    /// C `mkclass_poly(class)`: a species of the class for the hero to
    /// become, by its frequency alone.
    // C: makemon.c mkclass_poly
    pub(super) fn mkclass_poly(&mut self, class: char) -> Option<Mndx> {
        let rules = std::sync::Arc::clone(&self.ruleset);
        let special = usize::from(M::LONG_WORM_TAIL.0);
        let first = rules.monsters[..special]
            .iter()
            .position(|d| d.glyph == class)?;
        // now and then one of Gehennom comes elsewhere, but never a lich
        let home = self.rn2(9) != 0 || class == 'L';
        let home = home.then_some(if self.inhell() { "nohell" } else { "hell" });
        let of_class = rules.monsters[first..special]
            .iter()
            .take_while(|d| d.glyph == class);
        let able: Vec<(Mndx, u32)> = (first..)
            .zip(of_class)
            .filter(|(m, d)| {
                !self.is_genod(*m) && mk_gen_ok(d, [Some("nogen"), Some("uniq"), home])
            })
            .map(|(m, d)| (m, d.frequency))
            .collect();
        let total = able.iter().map(|(_, freq)| freq).sum();
        if total == 0 {
            return None;
        }
        let mut num = self.rnd(total) as i32;
        let picked = able.iter().find(|(_, freq)| {
            num -= *freq as i32;
            num <= 0
        });
        picked.map(|(m, _)| *m)
    }
}

/// C `name_to_monclass(in_str, mndx_p)`: the symbol of the class that a
/// letter or a class's description tells, or the species that is named; the
/// class of a species is the caller's to look up.
// C: mondata.c name_to_monclass
pub(crate) fn name_to_monclass(in_str: &str) -> (Option<char>, Option<M>) {
    /// What must not match a part of a description.
    const FALSE: [&str; 5] = ["an", "the", "or", "other", "or other"];
    /// C's `truematch[]` of classes; "long worm" is a species.
    const TRUE: [(&str, char); 4] = [("demon", '&'), ("devil", '&'), ("bug", 'x'), ("fish", ';')];
    let mut letters = in_str.chars();
    let (first, rest) = (letters.next(), letters.next());
    let Some(letter) = first else {
        return (None, None); // empty input
    };
    if rest.is_none() {
        return match letter {
            ']' => (Some('m'), None),
            '~' => (Some('w'), Some(M::LONG_WORM)),
            _ => {
                let known = MONSTER_CLASS_SYMS.iter().any(|s| s.symbol == letter);
                (known.then_some(letter), None)
            }
        };
    }
    // not enough to match "long worm"
    // typed: mondata.c name_to_monclass compares what the player wrote
    if in_str.eq_ignore_ascii_case("long") {
        return (None, None);
    }
    let one = makesingular(in_str);
    let is = |word: &str| one.eq_ignore_ascii_case(word);
    if FALSE.into_iter().any(is) {
        return (None, None);
    }
    if is("long worm") {
        return (Some('w'), Some(M::LONG_WORM));
    }
    if let Some((_, class)) = TRUE.into_iter().find(|(word, _)| is(word)) {
        return (Some(class), None);
    }
    let described = MONSTER_CLASS_SYMS.iter().find(|s| {
        let text = s.explain.as_bytes();
        strstri(text, &one).is_some_and(|p| {
            let end = text.get(p + one.len());
            (p == 0 || text[p - 1] == b' ') && matches!(end, None | Some(b' '))
        })
    });
    if let Some(class) = described {
        return (Some(class.symbol), None);
    }
    (None, name_to_mon(one.as_bytes(), &mut None))
}
