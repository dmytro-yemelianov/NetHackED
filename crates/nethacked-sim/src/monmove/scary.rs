//! What a monster fears (W1; C monmove.c `onscary`).

use nethacked_arena::{ActorId, ActorRecord};
use nethacked_data::mondata::*;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M};
use nethacked_dungeon::RoomType;
use nethacked_types::{BranchId, Coord, Tile};

use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `*in_rooms(x, y, typewanted)`: whether `c` is in a room of a wanted
    /// type, its walls included. Two rooms may share a wall.
    // not modelled: levl[][].roomno of an irregular room, whose squares are
    // not its rectangle (M6)
    // C: hack.c in_rooms
    pub(crate) fn in_rooms(&self, c: Coord, wanted: impl Fn(RoomType) -> bool) -> bool {
        self.level.rooms.iter().any(|r| {
            (r.x1..=r.x2).contains(&c.x) && (r.y1..=r.y2).contains(&c.y) && wanted(r.room_type)
        })
    }

    /// C `onscary(x, y, mon)`: the square scares `mon`: a vampire an altar,
    /// most the scroll of scare monster, fewer an engraved Elbereth under the
    /// hero or her image. The square (0, 0) is a frightening sound.
    // C: monmove.c onscary
    pub fn onscary(&self, c: Coord, mon: ActorId) -> bool {
        let m = &self.arena.actors[mon];
        let Some(mdat) = self.mdat(mon) else {
            return false;
        };
        let auditory_scare = c.x == 0 && c.y == 0;
        // resistant to any scaring
        if m.mon.iswiz || self.is_lminion(mon) || mdat.id == Some(M::ANGEL) || is_rider(mdat) {
            return false;
        }
        // to the magical sort
        if !auditory_scare && (mdat.glyph == '@' || unique_corpstat(mdat)) {
            return false;
        }
        if self.keeps_its_room(m) {
            return false;
        }
        if auditory_scare {
            return true;
        }
        let altar = matches!(
            self.level.get_tile(c),
            Tile::Altar { .. } | Tile::HighAltar { .. }
        );
        (altar && (mdat.glyph == 'V' || self.is_vampshifter(mon)))
            || self.sobj_at(K::SCR_SCARE_MONSTER, c)
            || (self.elbereth_guards(c, m) && mdat.id != Some(M::MINOTAUR))
    }

    /// A shopkeeper in his shop, a priest in his temple (C `inhishop`,
    /// `inhistemple`).
    // not modelled: which shop or temple is his, and the altar that must
    // still be there (ESHK, EPRI, has_shrine; M5c)
    // C: monmove.c onscary
    fn keeps_its_room(&self, m: &ActorRecord) -> bool {
        self.in_rooms(m.coord, |t| match t {
            RoomType::Shop => m.mon.isshk,
            RoomType::Temple { .. } => m.mon.ispriest,
            RoomType::Normal => false,
        })
    }

    /// The Elbereth part of `onscary`: it is engraved at `c`, the hero or her
    /// image stands on it, and `m` is none of those who do not care.
    // C: monmove.c onscary
    fn elbereth_guards(&self, c: Coord, m: &ActorRecord) -> bool {
        // sengr_at is strict here: the whole text, in any letter case
        // not modelled: a headstone (make_grave, M7; mkgrave, M6), and an
        // engraving not finished yet (engr_time, M7)
        let written =
            (self.level.get_engraving(c)).is_some_and(|e| e.text.eq_ignore_ascii_case("Elbereth"));
        // not modelled: ep->guardobjects, the Elbereth that guards what lies
        // on it (the engine's engravings do not have it; M6)
        let guarded = c == self.hero_coord()
            || (self.displaced() && (m.mon.mux, m.mon.muy) == (c.x as i16, c.y as i16));
        // C Inhell and In_endgame: Vlad's Tower is not hellish (dungeon.lua)
        let too_far = matches!(
            self.current_branch,
            BranchId::Gehennom | BranchId::WizardsTower | BranchId::AstralPlane
        );
        written
            && guarded
            && !too_far
            && !(m.mon.isshk || m.mon.isgd || !m.mon.mcansee || m.is_peaceful)
    }
}
