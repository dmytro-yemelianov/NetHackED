//! What a level file's mimic or shapechanger looks like (`appear_as`).

use nethacked_arena::{ActorId, ActorSex, MApType};
use nethacked_data::symbols::MAP_SYMS;
use nethacked_data::{mondata, ItemKindId as K, MonGender, MonsterSpeciesId as M};
use nethacked_types::Coord;

use super::monster::DRY;
use crate::mkobj::species::Mndx;
use crate::splev::lua::location::square;
use crate::wish::names::name_to_mon;
use crate::world::SimulationWorld;

/// C `S_MIMIC`.
const S_MIMIC: char = 'm';
/// C `S_HUMAN`.
const S_HUMAN: char = '@';

impl SimulationWorld {
    /// Whether a mimic posing as a boulder should not be here.
    // C: sp_lev.c m_bad_boulder_spot
    fn m_bad_boulder_spot(&self, at: Coord) -> bool {
        self.trap_at(at).is_some()
            || self.sobj_at(K::BOULDER, at)
            || crate::throw::flight::closed_door(self.level.get_tile(at))
    }

    /// The monster takes the look the file asks for, if it is a mimic, or a shapechanger and
    /// the look a monster.
    // C: part of create_monster (sp_lev.c)
    pub(super) fn file_appearance(&mut self, mtmp: ActorId, appear: MApType, appear_as: &str) {
        let mimic = self.mdat(mtmp).is_some_and(|d| d.glyph == S_MIMIC);
        let shifts = self.cham_of(mtmp).is_some() && appear == MApType::Monster;
        if !(mimic || shifts) || self.protection_from_shape_changers() {
            return;
        }
        // not modelled: C's impossible() for a look that is not found (interface, M8)
        match appear {
            MApType::Nothing => {}
            MApType::Furniture => {
                let i = MAP_SYMS.iter().position(|sym| sym.explain == appear_as);
                if let Some(i) = i {
                    let m = &mut self.arena.actors[mtmp].mon;
                    m.pose(MApType::Furniture, i as u32);
                }
            }
            MApType::Object => self.appear_as_object(mtmp, appear_as),
            MApType::Monster => self.appear_as_monster(mtmp, appear_as),
        }
        let at = self.arena.actors[mtmp].coord;
        if self.does_block(at) {
            self.block_point(at);
        }
    }

    // C: part of create_monster (sp_lev.c)
    fn appear_as_object(&mut self, mtmp: ActorId, appear_as: &str) {
        let Some(kind) = self.object_named(appear_as, None, str::eq) else {
            return;
        };
        let look = kind.obj_index().c_otyp().into();
        let m = &mut self.arena.actors[mtmp].mon;
        m.pose(MApType::Object, look);
        // C moves a boulder off a trap here only for `m->x < 0`, but it has just set `m->x`
        // to the monster's own column: its loop never runs, and `m_bad_boulder_spot` is not
        // asked. The same test stands here.
        let at = self.arena.actors[mtmp].coord;
        let x = at.x as i32;
        if kind == K::BOULDER && x < 0 && self.m_bad_boulder_spot(at) {
            self.find_boulder_spot(mtmp, (x, at.y as i32));
        }
    }

    // C: part of create_monster (sp_lev.c)
    fn find_boulder_spot(&mut self, mtmp: ActorId, place: (i32, i32)) {
        let croom = self.coder_croom();
        let pm = self.monsndx(mtmp);
        let mut retrylimit = 10;
        let at = loop {
            let (x, y) = self.get_location(place, DRY, croom);
            let Some(mut at) = square(x, y) else { return };
            if self.mon_at(at).is_some_and(|there| there != mtmp) {
                at = self.close_place(at, pm).unwrap_or(at);
            }
            if !self.m_bad_boulder_spot(at) {
                break at;
            }
            retrylimit -= 1;
            if retrylimit == 0 {
                break at;
            }
        };
        self.place_monster(mtmp, at);
        if retrylimit == 0 {
            self.set_mimic_sym(mtmp); // no good spot: mimic something else
        }
    }

    // C: part of create_monster (sp_lev.c)
    fn appear_as_monster(&mut self, mtmp: ActorId, appear_as: &str) {
        let mut gender = Some(MonGender::Neutral);
        // typed: C compares the word (sp_lev.c:2059)
        let mut mndx = if appear_as.eq_ignore_ascii_case("random") {
            self.select_newcham_form(mtmp)
        } else {
            let id = name_to_mon(appear_as.as_bytes(), &mut gender);
            id.and_then(|id| self.species_index(id))
        };
        if mndx.is_none()
            || (self.is_vampshifter(mtmp) && !self.validvamp(mtmp, &mut mndx, S_HUMAN))
        {
            return;
        }
        let Some(mndx) = mndx else { return };
        let rules = std::sync::Arc::clone(&self.ruleset);
        let olddata = self.monsndx(mtmp);
        let old = olddata.map(|old| &rules.monsters[old]);
        let wizard = old.is_some_and(|d| d.id == Some(M::WIZARD_OF_YENDOR));
        let m = &mut self.arena.actors[mtmp].mon;
        if olddata == Some(mndx) {
            m.pose(MApType::Nothing, 0); // a mimic that appears as itself
        } else if wizard || old.is_some_and(|d| d.glyph == S_MIMIC) {
            m.pose(MApType::Monster, mndx as u32);
        } else {
            self.shift_shape(mtmp, mndx, gender);
        }
    }

    /// A chameleon or vampire takes the shape `mndx`.
    // C: part of create_monster (sp_lev.c)
    fn shift_shape(&mut self, mtmp: ActorId, mndx: Mndx, gender: Option<MonGender>) {
        let rules = std::sync::Arc::clone(&self.ruleset);
        let mdat = &rules.monsters[mndx];
        let old = self.monsndx(mtmp).map(|old| &rules.monsters[old]);
        self.mgender_from_permonst(mtmp, mndx);
        let actor = &mut self.arena.actors[mtmp];
        match gender {
            Some(MonGender::Female) => actor.sex = Some(ActorSex::Female),
            Some(MonGender::Male) => actor.sex = Some(ActorSex::Male),
            Some(MonGender::Neutral) | None => {}
        }
        self.set_mon_data(mtmp, mndx);
        if old.map(mondata::emits_light) != Some(mondata::emits_light(mdat)) {
            self.vision.full_recalc = true; // C del_light_source, new_light_source
        }
        let m = &mut self.arena.actors[mtmp].mon;
        if !m.perminvis || old.is_some_and(mondata::pm_invisible) {
            m.perminvis = mondata::pm_invisible(mdat);
        }
    }
}
