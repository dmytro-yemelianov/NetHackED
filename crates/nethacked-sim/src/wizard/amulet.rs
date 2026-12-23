//! The Amulet's pull and the finders of what the covetous want (C wizard.c
//! `amulet`, `mon_has_amulet`, `mon_has_special`, `which_arti`,
//! `mon_has_arti`, `other_mon_has_arti`, `on_ground`, `you_have`; obj.h
//! `any_quest_artifact`).

use nethacked_arena::{ActorId, ItemId};
use nethacked_data::mflags::{
    M3_WANTSAMUL, M3_WANTSARTI, M3_WANTSBELL, M3_WANTSBOOK, M3_WANTSCAND,
};
use nethacked_data::ItemKindId as K;
use nethacked_i18n::{Messages, Warmth};
use nethacked_types::{Coord, TrapType};

use crate::events::GameEvent;
use crate::props::effects::dist2;
use crate::world::{say, SimulationWorld};

/// C `which_arti(mask)`: the object a want names; `None` (C's 0) is the
/// quest artifact.
// C: wizard.c which_arti
pub(crate) fn which_arti(mask: u32) -> Option<K> {
    match mask {
        M3_WANTSAMUL => Some(K::AMULET_OF_YENDOR),
        M3_WANTSBELL => Some(K::BELL_OF_OPENING),
        M3_WANTSCAND => Some(K::CANDELABRUM_OF_INVOCATION),
        M3_WANTSBOOK => Some(K::SPE_BOOK_OF_THE_DEAD),
        _ => None, // 0 signifies quest artifact
    }
}

impl SimulationWorld {
    /// C `gf.ftrap`'s first MAGIC_PORTAL: at most one per level.
    pub(crate) fn magic_portal(&self) -> Option<Coord> {
        let mut traps = self.level.traps.iter();
        let portal = traps.find(|(_, t)| t.trap_type == TrapType::MagicPortal);
        portal.map(|(at, _)| *at)
    }

    /// The Amulet `amu` feels hot next to a magic portal, less so farther off.
    // C: wizard.c amulet
    fn amulet_feels_portal(&mut self, amu: Option<ItemId>, events: &mut Vec<GameEvent>) {
        let (Some(amu), Some(portal)) = (amu, self.magic_portal()) else {
            return;
        };
        let warmth = match dist2(portal, self.hero_coord()) {
            ..=9 => Warmth::Hot,
            10..=64 => Warmth::VeryWarm,
            65..=144 => Warmth::Warm,
            _ => return, // the amulet feels normal
        };
        let feels = self.tobjnam_observe(amu, Some("feel"));
        say(events, &Messages::amulet_feels(&feels, warmth, self.locale));
    }

    /// C `amulet()`: once a turn while the hero has the Amulet. Worn or
    /// wielded, it feels a magic portal one time in 15; a sleeping Wizard
    /// wakes one time in 40, and one not next to her lets her know.
    // C: wizard.c amulet
    pub fn amulet(&mut self, events: &mut Vec<GameEvent>) {
        let yendor = |w: &Self, o: Option<ItemId>| w.otyp(o) == Some(K::AMULET_OF_YENDOR);
        if (yendor(self, self.uamul()) || yendor(self, self.uwep())) && self.rn2(15) == 0 {
            let worn = self.uamul().filter(|_| yendor(self, self.uamul()));
            self.amulet_feels_portal(worn.or(self.uwep()), events);
        }
        if self.attack.no_of_wizards == 0 {
            return;
        }
        // find Wizard, and wake him if necessary
        for mon in self.fmon() {
            let m = &self.arena.actors[mon];
            if m.hp == 0 {
                continue;
            }
            if m.mon.iswiz && m.mon.msleeping && self.rn2(40) == 0 {
                self.arena.actors[mon].mon.msleeping = false;
                // C m_next2u: distu(mx, my) <= 2
                if dist2(self.arena.actors[mon].coord, self.hero_coord()) > 2 {
                    say(events, Messages::creepy_feeling(self.locale));
                }
                return;
            }
        }
    }

    /// C `mon_has_amulet(mtmp)`: `mon` carries the Amulet of Yendor.
    // C: wizard.c mon_has_amulet
    pub(crate) fn mon_has_amulet(&self, mon: ActorId) -> bool {
        let pack = self.arena.items_carried_by(mon).into_iter();
        pack.filter_map(|id| self.arena.items.get(id))
            .any(crate::actions::items::is_real_amulet)
    }

    /// C `mon_has_special(mon)`: it carries the Amulet, a quest artifact or
    /// an invocation item.
    // C: wizard.c mon_has_special
    pub(crate) fn mon_has_special(&self, mon: ActorId) -> bool {
        self.minvent(mon).into_iter().any(|o| {
            matches!(
                self.otyp(o),
                Some(K::AMULET_OF_YENDOR | K::BELL_OF_OPENING | K::CANDELABRUM_OF_INVOCATION)
                    | Some(K::SPE_BOOK_OF_THE_DEAD)
            ) || self.any_quest_artifact(o)
        })
    }

    /// C `any_quest_artifact(o)` (obj.h:271): `oartifact >=
    /// ART_ORB_OF_DETECTION`; the artifacts' kinds follow C's `artilist`,
    /// the quest artifacts last.
    pub(crate) fn any_quest_artifact(&self, o: ItemId) -> bool {
        let quest = K::ART_ORB_OF_DETECTION.0..=K::ART_EYE_OF_THE_AETHIOPICA.0;
        self.oartifact(o).is_some_and(|k| quest.contains(&k.0))
    }

    /// C `obj->oartifact`: a thing that became an artifact (`oname`) has its number beside its
    /// type; one the engine makes as an artifact has it as its type.
    pub(crate) fn oartifact(&self, o: ItemId) -> Option<K> {
        if let Some(id) = &self.arena.items.get(o)?.artifact_id {
            return K::from_c_name(id);
        }
        let of_artilist = K::ART_EXCALIBUR.0..=K::ART_EYE_OF_THE_AETHIOPICA.0;
        self.otyp(o).filter(|k| of_artilist.contains(&k.0))
    }

    /// `o` is of type `otyp`, or any quest artifact for `None` (C's 0).
    fn is_arti(&self, o: ItemId, otyp: Option<K>) -> bool {
        match otyp {
            Some(k) => self.otyp(o) == Some(k),
            None => self.any_quest_artifact(o),
        }
    }

    /// C `mon_has_arti(mtmp, otyp)`.
    // C: wizard.c mon_has_arti
    pub(super) fn mon_has_arti(&self, mon: ActorId, otyp: Option<K>) -> bool {
        self.minvent(mon).into_iter().any(|o| self.is_arti(o, otyp))
    }

    /// C `other_mon_has_arti(mtmp, otyp)`: the first other monster of `fmon`
    /// that has it.
    // C: wizard.c other_mon_has_arti
    pub(super) fn other_mon_has_arti(&self, mon: ActorId, otyp: Option<K>) -> Option<ActorId> {
        // no need for !DEADMONSTER check here since they have no inventory
        let others = self.fmon().into_iter().filter(|&m| m != mon);
        others.into_iter().find(|&m| self.mon_has_arti(m, otyp))
    }

    /// C `on_ground(otyp)`: the newest object of `fobj` of the type.
    // C: wizard.c on_ground
    pub(super) fn on_ground(&self, otyp: Option<K>) -> Option<(ItemId, Coord)> {
        self.fobj()
            .into_iter()
            .find(|&(o, _)| self.is_arti(o, otyp))
    }

    /// C `you_have(mask)`: `u.uhave`, read from the pack.
    // C: wizard.c you_have
    pub(super) fn you_have(&self, mask: u32) -> bool {
        let carries = |k: K| self.m_carrying(self.player_id, k).is_some();
        match mask {
            M3_WANTSAMUL => self.hero_has_amulet(),
            M3_WANTSBELL => carries(K::BELL_OF_OPENING),
            M3_WANTSCAND => carries(K::CANDELABRUM_OF_INVOCATION),
            M3_WANTSBOOK => carries(K::SPE_BOOK_OF_THE_DEAD),
            M3_WANTSARTI => self.invent().into_iter().any(|o| self.is_quest_artifact(o)),
            _ => false,
        }
    }
}
