//! Level and hit points of a new monster (C makemon.c `adj_lev`, `newmonhp`,
//! `monhp_per_lvl`, `golemhp`). The rule itself is in `nethacked_data`, which
//! makes the records of the tests with it.

use std::convert::Infallible;
use std::sync::Arc;

use nethacked_arena::ActorId;
use nethacked_data::mondata;
use nethacked_data::monsters::{
    golem_hp, ordinary_adjusted_level, random_monster_spawn_level, try_compute_monster_hp_at_level,
    MonsterDraw,
};
use nethacked_data::ruleset::MonsterDef;
use nethacked_data::MonsterSpeciesId as M;

use crate::mkobj::species::Mndx;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `adj_lev(ptr)`: the level of a new monster, by the difficulty of the
    /// place and the hero's level. The Wizard is stronger each time he died.
    // C: makemon.c adj_lev
    pub fn adj_lev(&self, def: &MonsterDef) -> u32 {
        if def.id == Some(M::WIZARD_OF_YENDOR) {
            let died = self.ending.died.get(&M::WIZARD_OF_YENDOR).copied();
            return (def.level + u32::from(died.unwrap_or(0))).min(49);
        }
        if def.level > 49 {
            return 50; // "special" demons/devils
        }
        let difficulty = self.hero_level_difficulty();
        ordinary_adjusted_level(def.level, difficulty.max(0) as u32, self.hero_level())
    }

    /// C `newmonhp(mon, mndx)`: the level and the hit points of `mon` as a
    /// new `mndx`; a new shape gets them too. A pack's species with fixed hit
    /// points keeps them and its level.
    // C: makemon.c newmonhp
    pub fn newmonhp(&mut self, mon: ActorId, mndx: Mndx) {
        let rules = Arc::clone(&self.ruleset);
        let def = &rules.monsters[mndx];
        let (hp, max_hp, level) = if def.sample_hp {
            let adjusted = self.adj_lev(def);
            let context = self.monster_spawn_context();
            let mut sample = |draw| Ok::<_, Infallible>(self.monster_draw(draw));
            let hp = match try_compute_monster_hp_at_level(def, adjusted, context, &mut sample) {
                Ok(hp) => hp,
                Err(never) => match never {},
            };
            (hp, hp, random_monster_spawn_level(def, hp, adjusted))
        } else {
            (def.base_hp, def.max_hp, def.level)
        };
        let m = &mut self.arena.actors[mon];
        (m.hp, m.max_hp, m.level) = (hp, max_hp, level);
    }

    /// The draw a record of `nethacked_data` asks for, on the world's stream.
    fn monster_draw(&mut self, draw: MonsterDraw) -> u32 {
        match draw {
            MonsterDraw::Below(n) => self.rn2(n),
            MonsterDraw::Die(n) => self.rnd(n),
            MonsterDraw::Dice(n, x) => self.d(n, x),
        }
    }

    /// C `monhp_per_lvl(mon)`: the hit points one level is worth, which a
    /// drained monster loses and a growing one gains. C draws the d8 first
    /// for every kind.
    // C: makemon.c monhp_per_lvl
    pub fn monhp_per_lvl(&mut self, mon: ActorId) -> u32 {
        let rules = Arc::clone(&self.ruleset);
        // C never sets the hero's own m_lev
        let is_you = mon == self.player_id;
        let m_lev = if is_you {
            0
        } else {
            self.arena.actors[mon].level
        };
        let def = match is_you {
            true => self.youmonst_data().cloned(),
            false => rules.monster_for_actor(&self.arena.actors[mon]).cloned(),
        };
        let def = def.as_ref();
        let hp = self.rnd(8);
        let Some(def) = def else {
            return hp;
        };
        let adult = def.id.is_some_and(|id| id >= M::GRAY_DRAGON);
        if mondata::is_golem(def) {
            golem_hp(def.id).unwrap_or(0) / def.level.max(1)
        } else if def.level > 49 {
            4 + self.rnd(4)
        } else if def.glyph == 'D' && adult {
            4 + self.rn2(5)
        } else if m_lev == 0 {
            self.rnd(4)
        } else {
            hp
        }
    }
}
