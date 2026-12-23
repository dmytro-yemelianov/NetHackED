//! C end.c `done_in_by`'s killer: how a monster that killed the hero is
//! named. The forms the engine can mark are the unique monster, the
//! temple priest and the minion (C `ispriest`, `isminion`, by
//! `priestname`), the shopkeeper by his name, the ghost of a bones file (its name "ghost of
//! `<hero>`"), an invisible, a hallucinogen-distorted and a named monster.
//! Not modelled: the imitators ("imitating", "disguised as", "in bat form", text, M8) and the bones file's "of"
//! (`has_ebones`, M8).

use nethacked_arena::{ActorId, ActorRecord, ActorSex};
use nethacked_core::peace::A_NONE;
use nethacked_data::mondata::type_is_pname;
use nethacked_data::{get_pantheon_for_role, MonsterDef, MonsterSpeciesId as M};
use nethacked_i18n::monnam::{m_monnam, Holy};
use nethacked_types::{Alignment, BranchId, Locale};

use crate::end::Killer;
use crate::props::effects::dist2;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `done_in_by`'s `svk.killer`: "the X" (`KILLED_BY`) for a unique
    /// monster unless its name is a proper name, "the ghost of <name>"
    /// (`KILLED_BY`) for a named ghost, "priest of <god>" for a temple
    /// priest, else the species name and "called <name>" (`KILLED_BY_AN`);
    /// "invisible " and "hallucinogen-distorted " before the name.
    // C: end.c done_in_by
    pub(crate) fn done_in_by_killer(&self, mon: &ActorRecord) -> Killer {
        let def = self.ruleset.monster_for_actor(mon);
        let ghost = def.is_some_and(|d| d.id == Some(M::GHOST));
        // the bones file's ghost keeps its hero's name in its own
        let bones = mon.name.strip_prefix("ghost of ").filter(|_| ghost);
        let given = mon.mon.mgivenname.as_deref().or(bones);
        let priest = mon.mon.ispriest || mon.mon.isminion;
        let mut buf = String::new();
        // "killed by the high priest" alone isn't
        let lone_high_priest = |d: &&MonsterDef| d.id == Some(M::HIGH_CLERIC) && !mon.mon.ispriest;
        let unique = def.filter(|d| d.is_unique && !lone_high_priest(d));
        if unique.is_some_and(|d| !type_is_pname(d)) || (ghost && given.is_some()) {
            buf.push_str("the ");
        }
        let mut by = unique.is_some() || (ghost && given.is_some());
        if mon.mon.minvis {
            buf.push_str("invisible ");
        }
        if self.hallucination() && self.canspotmon(mon) {
            buf.push_str("hallucinogen-distorted ");
        }
        if ghost {
            buf.push_str("ghost");
            given.inspect(|n| buf.push_str(&format!(" of {n}")));
        } else if let Some(shk) = self.shkp_of(mon) {
            let honorific = match mon.sex {
                _ if self.shkname_is_pname(shk) => "",
                Some(ActorSex::Female) => "Ms. ",
                _ => "Mr. ",
            };
            let shknm = self.shkname(shk);
            buf.push_str(&format!("{honorific}{shknm}, the shopkeeper"));
            by = true;
        } else if priest {
            // m_monnam suppresses "the" plus "invisible", and it overrides
            // the effect of Hallucination on priestname
            buf.push_str(&m_monnam(&self.view_of_record(mon), Locale::En));
        } else {
            buf.push_str(&def.map_or_else(|| mon.name.clone(), |d| d.name.clone()));
            given.inspect(|n| buf.push_str(&format!(" called {n}")));
        }
        if by {
            Killer::by(buf)
        } else {
            Killer::an(buf)
        }
    }

    /// The shopkeeper this record is of; `None` for any other monster.
    fn shkp_of(&self, mon: &ActorRecord) -> Option<ActorId> {
        let same = |a: &ActorRecord| a.mon.isshk && a.mon.m_id == mon.mon.m_id;
        let mut actors = self.arena.actors.iter();
        actors
            .find(|(_, a)| mon.mon.isshk && same(a))
            .map(|(id, _)| id)
    }

    /// What `priestname` reads of `mon`, a priest or a minion; `None` for any
    /// other monster.
    // C: priest.c priestname
    pub(crate) fn holy_of(&self, mon: &ActorRecord) -> Option<Holy> {
        if !mon.mon.ispriest && !mon.mon.isminion {
            return None;
        }
        let id = self.ruleset.monster_for_actor(mon).and_then(|d| d.id);
        let high_priest = id == Some(M::HIGH_CLERIC);
        // same as distant_monnam(), more or less...
        let astral = self.current_branch == BranchId::ElementalPlanes;
        let next2u = dist2(mon.coord, self.hero_coord()) <= 2; // C m_next2u
        let gameover = self.game_end().is_some();
        let emin = mon.mon.emin.as_ref().filter(|_| mon.mon.isminion);
        Some(Holy {
            ispriest: mon.mon.ispriest,
            aligned_priest: id == Some(M::ALIGNED_CLERIC),
            high_priest,
            renegade: emin.is_some_and(|e| e.renegade),
            god: self.priest_gname(mon),
            concealed: high_priest && astral && !next2u && !gameover,
        })
    }

    /// C `halu_gname(mon_aligntyp(mon))` of `priestname`: the god of the
    /// priest's shrine or the minion's.
    // C: priest.c priestname
    fn priest_gname(&self, mon: &ActorRecord) -> String {
        // not modelled: halu_gname's random god of a hallucination (M7)
        let god = match self.mon_aligntyp(mon) {
            A_NONE => None,
            a if a > 0 => Some(Alignment::Lawful),
            0 => Some(Alignment::Neutral),
            _ => Some(Alignment::Chaotic),
        };
        self.align_gname(god)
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
