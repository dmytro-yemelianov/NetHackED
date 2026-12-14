//! C end.c `done_in_by`'s killer: how a monster that killed the hero is
//! named. The forms the engine can mark are the unique monster, the
//! temple priest (C `ispriest`: the aligned cleric) and the ghost of a
//! bones file (its name "ghost of <hero>"). Not modelled: the shopkeeper
//! (no shopkeeper names, M5c), invisible and named monsters (M5b),
//! imitators and the hallucinated form.

use nethacked_arena::{ActorRecord, ActorSex};
use nethacked_data::{get_pantheon_for_role, MonsterSpeciesId};
use nethacked_dungeon::room::RoomType;
use nethacked_types::{Alignment, BranchId};

use crate::actions::stairs::SANCTUM_DEPTH;

use crate::end::Killer;
use crate::peace::is_temple_priest;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `done_in_by`'s `svk.killer`: "the X" (`KILLED_BY`) for a unique
    /// monster unless its name is a proper name, "the ghost of <name>"
    /// (`KILLED_BY`) for a named ghost, "priest of <god>" for a temple
    /// priest, else the species name (`KILLED_BY_AN`).
    // C: end.c done_in_by
    pub(crate) fn done_in_by_killer(&self, mon: &ActorRecord) -> Killer {
        let def = self.ruleset.monster_for_actor(mon);
        let name = def.map_or_else(|| mon.name.clone(), |d| d.name.clone());
        let ghost = def.is_some_and(|d| d.id == Some(MonsterSpeciesId::GHOST));
        if let Some(who) = mon.name.strip_prefix("ghost of ").filter(|_| ghost) {
            return Killer::by(format!("the ghost of {who}"));
        }
        if is_temple_priest(&self.ruleset, mon) {
            return Killer::an(self.priestname(mon));
        }
        match def {
            Some(d) if d.is_unique && !nethacked_data::mondata::type_is_pname(d) => {
                Killer::by(format!("the {name}"))
            }
            Some(d) if d.is_unique => Killer::by(name),
            _ => Killer::an(name),
        }
    }

    /// C `priestname(mon, ARTICLE_NONE, ...)` for a temple priest:
    /// "priest of <god>" (or "priestess"). C's god is the shrine's
    /// (`EPRI->shralign`); the engine keeps it as the level's temple, and
    /// Moloch's Sanctum, whose shrine C leaves unaligned (`A_NONE`), is
    /// Moloch's. The hallucinated "poohbah" is not modelled.
    // C: priest.c priestname
    fn priestname(&self, mon: &ActorRecord) -> String {
        let what = match mon.sex {
            Some(ActorSex::Female) => "priestess",
            _ => "priest",
        };
        let sanctum = (self.current_branch, self.depth) == (BranchId::Gehennom, SANCTUM_DEPTH);
        let shrine = self.level.rooms.iter().find_map(|r| match r.room_type {
            RoomType::Temple { alignment } if !sanctum => Some(alignment),
            _ => None,
        });
        format!("{what} of {}", self.align_gname(shrine))
    }

    /// C `align_gname`: the hero's pantheon's god of `align`; Moloch for
    /// none (C `A_NONE`).
    // C: pray.c align_gname
    pub(crate) fn align_gname(&self, align: Option<Alignment>) -> String {
        let (Some(role), Some(align)) = (self.role_id, align) else {
            return "Moloch".into();
        };
        let p = get_pantheon_for_role(role);
        match align {
            Alignment::Lawful => p.lawful.name,
            Alignment::Neutral => p.neutral.name,
            Alignment::Chaotic => p.chaotic.name,
            Alignment::Unaligned => "Moloch".into(),
        }
    }
}
