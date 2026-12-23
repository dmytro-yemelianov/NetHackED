//! A monster leaves play (D1; C mon.c `m_detach`, `mon_leaving_level`,
//! `relmon`, `dmonsfree`).

use nethacked_arena::{ActorId, MApType, MON_DETACH};
use nethacked_core::ArtifactLocation;
use nethacked_data::mondata;
use nethacked_data::monsters::MonsterSound;

use crate::events::GameEvent;
use crate::mkobj::species::Mndx;
use crate::mon_types::{MigratingMon, MonList};
use crate::world::SimulationWorld;

/// C `MON_ENDGAME_FREE` (monst.h:64).
const MON_ENDGAME_FREE: i64 = 0x20;

impl SimulationWorld {
    /// C `mon_leaving_level(mon)`: `mon` leaves the map, by migration or by
    /// death. It keeps its square in `coord`, as C keeps `mx`, `my`.
    /// The caller decides whether the monster is dead (m_detach) or migrating (relmon).
    // C: mon.c mon_leaving_level
    pub fn mon_leaving_level(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        let at = self.arena.actors[mon].coord;
        let onmap = !self.arena.actors[mon].is_dead && self.actor_at(at) == Some(mon);
        // to prevent an infinite relobj-flooreffects-hmon-killed loop
        self.arena.actors[mon].mon.mtrapped = false;
        self.unstuck(mon, events); // mon is not swallowing or holding you
        if onmap {
            if self.arena.actors[mon].mon.wormno != 0 {
                self.remove_worm(mon); // C: mon.c mon_leaving_level
            }
            self.arena.actors[mon].mon.mundetected = false; // for migration
                                                            // unhide mimic in case its shape has been blocking line of sight
            let ap = self.arena.actors[mon].mon.m_ap_type;
            if !matches!(ap, MApType::Nothing | MApType::Monster) {
                self.seemimic(mon, events);
            }
            // if mon is pinned by a boulder, removing mon lets boulder drop
            self.fill_pit(at, events);
        }
        // not modelled: the polearm's remembered target (M7)
    }

    /// C `m_detach(mon, mptr, due_to_death)`: `mon` goes away, and what it
    /// was part of forgets it; `mptr` is its species before it died. It stays
    /// in [`Self::fmon`] until [`Self::dmonsfree`].
    // C: mon.c m_detach
    pub(crate) fn m_detach(
        &mut self,
        mon: ActorId,
        mptr: Option<Mndx>,
        due_to_death: bool,
        events: &mut Vec<GameEvent>,
    ) {
        // not modelled: m_unleash, the leash (M7)
        let lit = mptr.is_some_and(|m| mondata::emits_light(&self.ruleset.monsters[m]) > 0);
        if lit {
            self.vision.full_recalc = true; // C del_light_source
        }
        self.mon_leaving_level(mon, events);
        self.arena.actors[mon].hp = 0; // simplify some tests: force mhp to 0
        self.arena.actors[mon].is_dead = true;
        if self.arena.actors[mon].mon.iswiz {
            self.wizdeadorgone(); // mon.c:2762
        }
        if due_to_death {
            if self.is_nemesis(mon) {
                self.nemdead(events);
            }
            // not modelled: leaddead, which the engine does in xkilled (M7)
            self.relobj(mon, 1, false, events);
        }
        if self.arena.actors[mon].mon.m_id == self.attack.stealmid {
            self.thiefdead(); // mon.c:2783
        }
        if self.arena.actors[mon].mon.isshk {
            self.shkgone(mon); // mon.c:2784
        }
        if self.arena.actors[mon].mon.wormno != 0 {
            self.wormgone(mon); // C: mon.c m_detach
        }
        if self.in_endgame() {
            self.arena.actors[mon].mon.mstate |= MON_ENDGAME_FREE;
        }
        // C impossible() if it is already detached
        debug_assert_eq!(self.arena.actors[mon].mon.mstate & MON_DETACH, 0);
        self.arena.actors[mon].mon.mstate |= MON_DETACH;
        // not modelled: dismount_steed (M7)
    }

    /// C `mtmp->data->msound == MS_NEMESIS`; the engine also knows the
    /// quest's nemesis by name (the Tourist's is an `MS_LEADER`).
    fn is_nemesis(&self, mon: ActorId) -> bool {
        let quest = nethacked_core::get_role_quest_config_or_default(&self.role_name);
        let m = &self.arena.actors[mon];
        m.name.eq_ignore_ascii_case(quest.nemesis_name)
            || self
                .mon_data(mon)
                .is_some_and(|d| d.msound == MonsterSound::Nemesis)
    }

    /// C `nemdead()`: the first time her nemesis dies she is told.
    // C: quest.c nemdead
    fn nemdead(&mut self, events: &mut Vec<GameEvent>) {
        let first = !self.killed_nemesis();
        let held = self.quest_state.artifact_location;
        nethacked_core::attack_nemesis(&mut self.quest_state, 9999);
        if held == ArtifactLocation::CarriedByHero {
            self.quest_state.artifact_location = held; // she stole it first
        }
        if first {
            self.qt_pager("killed_nemesis", events);
        }
    }

    /// C `relmon(mon, monst_list)`: `mon` leaves the map and the level; with
    /// `MonList::Migrating` it waits in [`Self::migrating`] with its pack,
    /// for the level its caller names (`to` is this level until then).
    // C: mon.c relmon
    pub fn relmon(&mut self, mon: ActorId, list: Option<MonList>) {
        self.relmon_staying(mon, list, false);
    }

    /// [`Self::relmon`]; with `stays` the actor is still in the arena, off the map and without
    /// its pack, beside its record in [`Self::migrating`].
    // C: mon.c relmon
    pub(crate) fn relmon_staying(&mut self, mon: ActorId, list: Option<MonList>, stays: bool) {
        let mut events = Vec::new(); // unstuck and seemimic say nothing here
        self.mon_leaving_level(mon, &mut events);
        if list != Some(MonList::Migrating) {
            // not modelled: gm.mydogs, the engine's pets go with the stairs
            // (V1); an orphan is replmon's (no caller)
            return;
        }
        // C: the monster goes on `migrating_mons` with its pack, at its head;
        // `to` is this level until `migrate_to_level` names the one it goes to
        let here = (self.current_branch, self.depth);
        let left = if stays {
            let pack = self.unlink_pack(mon);
            let m = &mut self.arena.actors[mon];
            m.coord = nethacked_types::Coord::new_unchecked(0, 0);
            Some((m.clone(), pack))
        } else {
            self.unlink_mon(mon)
        };
        let Some((actor, pack)) = left else {
            return;
        };
        let nowhere = nethacked_arena::MCoord { x: 0, y: 0 };
        self.migrating.insert(
            0,
            MigratingMon {
                actor,
                pack,
                mux: here.0,
                muy: here.1,
                mtrack2: here,
                mtrack1: nowhere,
                mtrack0: nowhere,
                stays: None,
            },
        );
    }

    /// C `dmonsfree()`: the monsters that died this round leave
    /// [`Self::fmon`]; a vault guard stays until his corridor is gone.
    // C: mon.c dmonsfree
    pub fn dmonsfree(&mut self) {
        self.migrants_leave();
        for mon in self.fmon() {
            let m = &self.arena.actors[mon];
            if m.hp == 0 && !m.mon.isgd {
                for obj in self.arena.items_carried_by(mon) {
                    self.dealloc_obj(obj); // relobj or discard_minvent left none
                }
                self.arena.destroy_actor(mon);
            }
        }
    }
}

/// The artifact of a role's quest, C `gu.urole.questarti`.
// C: role.c roles
pub(super) fn nemesis_artifact(role: &str) -> nethacked_data::ItemKindId {
    use nethacked_data::ItemKindId as K;
    match role.to_lowercase().as_str() {
        "valkyrie" => K::ART_ORB_OF_FATE,
        "wizard" => K::ART_EYE_OF_THE_AETHIOPICA,
        "barbarian" => K::ART_HEART_OF_AHRIMAN,
        "caveman" => K::ART_SCEPTRE_OF_MIGHT,
        "priest" => K::ART_MITRE_OF_HOLINESS,
        "ranger" => K::ART_LONGBOW_OF_DIANA,
        "samurai" => K::ART_TSURUGI_OF_MURAMASA,
        "knight" => K::ART_MAGIC_MIRROR_OF_MERLIN,
        "monk" => K::ART_EYES_OF_THE_OVERWORLD,
        "rogue" => K::ART_MASTER_KEY_OF_THIEVERY,
        "tourist" => K::ART_YENDORIAN_EXPRESS_CARD,
        "healer" => K::ART_STAFF_OF_AESCULAPIUS,
        _ => K::ART_ORB_OF_DETECTION,
    }
}
