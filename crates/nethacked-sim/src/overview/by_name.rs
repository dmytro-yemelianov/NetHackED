//! A level by what the player calls it (dungeon.c `lev_by_name`).

use nethacked_arena::DLevel;

use crate::dungeon::d_level;
use crate::world::SimulationWorld;

/// Where C's `strstri(text, part)` finds `part`, in any case.
fn strstri(text: &str, part: &str) -> Option<usize> {
    let mut starts = text.char_indices().map(|(at, _)| at);
    starts.find(|&at| {
        let here = text.as_bytes()[at..].get(..part.len());
        here.is_some_and(|here| here.eq_ignore_ascii_case(part.as_bytes()))
    })
}

impl SimulationWorld {
    /// C `lev_by_name(nam)`: the depth of the level that the hero named, of
    /// the special level or of the branch `nam`, if she has been there and it
    /// is in the hero's dungeon; else 0.
    // C: dungeon.c lev_by_name
    pub fn lev_by_name(&self, nam: &str) -> i32 {
        let named = self.find_mapseen_by_str(nam).map(|m| m.lev);
        let nam = self.known_level_name(nam);
        let dlev = named.or_else(|| self.find_level(nam).map(|slev| slev.dlevel));
        if let Some(dlev) = dlev {
            let ok = self.dlev_in_current_branch(dlev)
                && (self.wizard() || self.level_visited(self.ledger_no(dlev)));
            return if ok { self.dungeon.depth(dlev) } else { 0 };
        }
        // not a specific level; try branch names, and "<branch> to Xyzzy"
        let to = || strstri(nam, " to ").and_then(|p| self.dungeon.find_branch(&nam[p + 4..]));
        let Some((idxtoo, idx)) = self.dungeon.find_branch(nam).or_else(to) else {
            return 0;
        };
        // either wizard mode, or else both sides of the branch seen
        if !(self.wizard() || self.level_visited(idx) && self.level_visited(idxtoo)) {
            return 0;
        }
        let ends = self.dungeon.branches.iter().find(|br| {
            let (from, to) = (br.end1, br.end2);
            self.dungeon.dungeons.get(from.dnum as usize).is_some()
                && (self.ledger_no(from), self.ledger_no(to)) == (idxtoo, idx)
        });
        let dlev = match ends {
            Some(br) if br.end1.dnum == self.u_uz().dnum => br.end1,
            Some(br) => br.end2,
            None => return 0, // a branch without a place
        };
        match self.dlev_in_current_branch(dlev) {
            true => self.dungeon.depth(dlev),
            false => 0,
        }
    }

    /// `lev_by_name`: "the oracle level" is "oracle", and some places have
    /// another name than their file.
    // C: part of dungeon.c lev_by_name
    pub(crate) fn known_level_name<'a>(&self, nam: &'a str) -> &'a str {
        let the = nam.get(..4).is_some_and(|s| s.eq_ignore_ascii_case("the "));
        let nam = if the { &nam[4..] } else { nam };
        let nam = match strstri(nam, " level") {
            Some(p) if p + 6 == nam.len() => &nam[..p],
            _ => nam,
        };
        // typed: C compares what the player wrote
        if nam.eq_ignore_ascii_case("gehennom") || nam.eq_ignore_ascii_case("hell") {
            // gehennom would match its branch, and give the castle
            return match self.In_V_tower(self.u_uz()) {
                true => " to Vlad's tower",
                false => "valley",
            };
        }
        // typed: the Oracle says "welcome to Delphi"
        if nam.eq_ignore_ascii_case("delphi") {
            return "oracle";
        }
        nam
    }

    /// C `dlev_in_current_branch(dlev)`: within the hero's dungeon, or the
    /// main dungeon and Gehennom.
    // C: dungeon.c dlev_in_current_branch
    fn dlev_in_current_branch(&self, dlev: DLevel) -> bool {
        let uz = self.u_uz();
        let top = &self.dungeon.topology;
        let (valley, medusa) = (top.valley_level.dnum, top.medusa_level.dnum);
        dlev.dnum == uz.dnum
            || (uz.dnum == valley && dlev.dnum == medusa)
            || (uz.dnum == medusa && dlev.dnum == valley)
    }

    /// C `(svl.level_info[ledger].flags & VISITED)`: a level is so once it is
    /// saved, when the hero leaves it.
    // not modelled: the flag of the level the hero is on, if she came back to
    // it: the teleport would lead to where she stands (M8)
    fn level_visited(&self, ledger: i32) -> bool {
        let mut stored = self.stored_levels.iter();
        stored.any(|(key, _)| self.ledger_no(d_level(*key)) == ledger)
    }
}
