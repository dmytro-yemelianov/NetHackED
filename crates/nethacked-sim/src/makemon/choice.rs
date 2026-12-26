//! Which monster (C makemon.c `rndmonst`, `mkclass`). The tables and the
//! arithmetic are in `nethacked_data::generation`.

use std::convert::Infallible;
use std::sync::Arc;

use nethacked_data::generation::{
    mclass_maxf, mk_gen_ok, mongen_order, reservoir, rndmonst_candidates, wrong_elem_type,
    DungeonAlign, MonsterGenContext,
};
use nethacked_data::ruleset::quest_enemies;
use nethacked_data::MonsterDef;
use nethacked_types::EndgamePlane;

use crate::dungeon::d_level;
use crate::mkobj::species::Mndx;
use crate::mkobj::Birthplace;
use crate::mvitals::G_GENOD;
use crate::world::SimulationWorld;

/// What C `mkclass(class, spc)` takes besides the common ones (`spc`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ClassPick {
    /// C `G_NOGEN`: also those that are never made at random.
    pub nogen: bool,
    /// C `G_UNIQ`: also the unique ones.
    pub uniq: bool,
    /// C `G_IGNORE`: also the genocided and the extinct.
    pub ignore: bool,
}

impl SimulationWorld {
    /// What `rndmonst` reads of the level: the alignment of the special level, else of the
    /// dungeon (which C's three bits lose, `init_dungeon_dungeons`). C keeps the special level
    /// it found first in the turn; here each call asks for it.
    // C: makemon.c align_shift, temperature_shift
    pub(crate) fn monster_context(&self, place: Birthplace) -> MonsterGenContext {
        let lev = d_level((place.branch, place.depth));
        let special = self.Is_special(lev);
        let align = special.map_or(self.dungeon.def(lev).flags.align, |lev| lev.flags.align);
        let hero_level = self.arena.actors.get(self.player_id).map_or(1, |p| p.level);
        MonsterGenContext {
            hero_level: hero_level.min(i32::MAX as u32) as i32,
            level_difficulty: self.level_difficulty(place.branch, place.depth),
            in_hell: self.in_hell(lev),
            align: match align {
                1 => DungeonAlign::Chaotic, // C align.h AM_CHAOTIC, AM_NEUTRAL, AM_LAWFUL
                2 => DungeonAlign::Neutral,
                4 => DungeonAlign::Lawful,
                _ => DungeonAlign::None,
            },
            temperature: i32::from(self.level.flags.temperature),
        }
    }

    /// C `rndmonst()`: a random species for the level, by difficulty,
    /// frequency, alignment and heat; `None` when the level has none.
    // C: makemon.c rndmonst
    pub fn rndmonst(&mut self) -> Option<Mndx> {
        let place = self.birthplace();
        self.rndmonst_adj(place, 0, 0)
    }

    /// C `rndmonst_adj(minadj, maxadj)`: the same with an adjusted
    /// difficulty.
    // C: makemon.c rndmonst_adj
    pub(crate) fn rndmonst_adj(
        &mut self,
        place: Birthplace,
        minadj: i32,
        maxadj: i32,
    ) -> Option<Mndx> {
        if self.In_quest(self.u_uz()) && self.rn2(7) != 0 {
            if let Some(enemy) = self.qt_montype() {
                return Some(enemy);
            }
        }
        let rules = Arc::clone(&self.ruleset);
        let ctx = self.monster_context(place);
        let plane = self.monster_spawn_context().endgame_plane;
        let elemental = plane.filter(|p| *p != EndgamePlane::Astral);
        let upper = self.is_rogue_level(); // only uppercase there
        let gone = |m: Mndx, d: &MonsterDef| {
            (upper && !d.glyph.is_ascii_uppercase())
                || self.is_gone(m)
                || (elemental.is_some() && wrong_elem_type(d, elemental))
        };
        let candidates = rndmonst_candidates(&rules, &ctx, minadj, maxadj, gone);
        let chosen = reservoir(&candidates, |n| Ok::<_, Infallible>(self.rn2(n)));
        let Ok(chosen) = chosen;
        chosen
    }

    /// C `qt_montype()`: a monster of the hero's quest: one of her role's two
    /// enemies, the first four times in five, or one of that enemy's class.
    // C: questpgr.c qt_montype
    fn qt_montype(&mut self) -> Option<Mndx> {
        let [enemy1, enemy2] = quest_enemies(self.role_id?);
        let (qpm, class) = if self.rn2(5) != 0 { enemy1 } else { enemy2 };
        if let Some(qpm) = qpm {
            if self.rn2(5) != 0 && self.mvflags(qpm) & G_GENOD == 0 {
                return self.species_index(qpm);
            }
        }
        self.mkclass(class, ClassPick::default())
    }

    /// C `mkclass(class, spc)`: a species of the class with this letter by
    /// chance, the weaker ones first; `None` when none can be made.
    // C: makemon.c mkclass
    pub fn mkclass(&mut self, class: char, spc: ClassPick) -> Option<Mndx> {
        self.mkclass_aligned(class, spc, None)
    }

    /// C `mkclass_aligned(class, spc, atyp)`: the same, only of the
    /// alignment `atyp` unless `None` (C `A_NONE`).
    // C: makemon.c mkclass_aligned
    pub fn mkclass_aligned(
        &mut self,
        class: char,
        spc: ClassPick,
        atyp: Option<i8>,
    ) -> Option<Mndx> {
        let rules = Arc::clone(&self.ruleset);
        let maxmlev = self.hero_level_difficulty() >> 1;
        let (hell, hero_level) = (self.inhell(), self.hero_level());
        let never_random = mclass_maxf(&rules, class) == 0;
        let mut nums: Vec<(Mndx, u32)> = Vec::new();
        let mut before = 0;
        for m in mongen_order(&rules, class) {
            let def = &rules.monsters[m];
            let weaker = std::mem::replace(&mut before, def.difficulty);
            if atyp.is_some_and(|a| a.signum() != def.maligntyp.signum()) {
                continue;
            }
            // now and then one of Gehennom comes elsewhere, but never a lich
            let home = self.rn2(9) != 0 || class == 'L';
            let home = home.then_some(if hell { "nohell" } else { "hell" });
            let nogen = (!spc.nogen).then_some("nogen");
            let uniq = (!spc.uniq).then_some("uniq");
            if (!spc.ignore && self.is_gone(m)) || !mk_gen_ok(def, [home, nogen, uniq]) {
                continue;
            }
            // none much too strong, unless it is the first, or now and then
            let strong = def.difficulty as i32 > maxmlev && def.difficulty > weaker;
            if !nums.is_empty() && strong && self.rn2(2) != 0 {
                break;
            }
            let freq = if never_random { 1 } else { def.frequency };
            if freq > 0 {
                // the weaker ones are likelier for a beginner
                let strong = self.adj_lev(def) > hero_level * 2;
                nums.push((m, freq + 1 - u32::from(strong)));
            }
        }
        let total = nums.iter().map(|(_, n)| n).sum();
        if total == 0 {
            return None;
        }
        let mut num = self.rnd(total);
        let chosen = nums.iter().find(|(_, n)| {
            let here = num <= *n;
            num = num.saturating_sub(*n);
            here
        });
        chosen.map(|(m, _)| *m)
    }
}
