//! Making a monster (C makemon.c). Every monster of the game comes into being
//! through [`SimulationWorld::makemon`], in C's order of draws.
//!
//! - `place`: where; `choice`: which; `hp`: its level and hit points;
//! - `nature`: what its species and class bring at birth;
//! - `company`: the group it brings, and `create_critters`;
//! - `weapons`, `belongings`, `things`: what it carries, by way of its
//!   `outfit`; `rnd_items`: what it may have to use;
//! - `rooms`: the monsters a level is made with;
//! - `mimic`: what a mimic looks like; `clone`: one that becomes two;
//! - `births`: how many of a species there were; `appears`: the line.

use std::sync::Arc;

use nethacked_arena::{ActorId, ActorSex, Edog};
use nethacked_data::mondata;
use nethacked_data::ruleset::MonsterDef;
use nethacked_data::{mflags, WornMask};
use nethacked_types::{BranchId, Coord, TrapType};

use crate::dig::DF_NONE;
use crate::events::GameEvent;
use crate::mkobj::species::Mndx;
use crate::mon_types::MmFlags;
use crate::world::SimulationWorld;

mod appears;
mod belongings;
mod births;
pub(crate) use births::{mbirth_limit, MAXMONNO};
mod choice;
mod clone;
mod company;
mod hp;
mod mimic;
mod nature;
mod outfit;
mod place;
mod rnd_items;
mod rooms;
mod staging;
mod things;
mod weapons;

pub use choice::ClassPick;

/// C `STRAT_APPEARMSG` (monst.h:172): its arrival is told once.
pub(crate) const STRAT_APPEARMSG: u32 = 0x8000_0000;
/// C `STRAT_WAITFORU` (monst.h:177).
pub const STRAT_WAITFORU: u32 = 0x2000_0000;
/// C `STRAT_CLOSE` (monst.h:178).
pub(crate) const STRAT_CLOSE: u32 = 0x1000_0000;
/// C `STRAT_WAITMASK` (monst.h:179): `STRAT_CLOSE | STRAT_WAITFORU`.
pub(crate) const STRAT_WAITMASK: u32 = STRAT_CLOSE | STRAT_WAITFORU;
/// C `STRAT_HEAL` (monst.h:180): a covetous monster hides and recovers.
pub const STRAT_HEAL: u32 = 0x0800_0000;
/// C `STRAT_GROUND` (monst.h:181): what it wants lies on the floor.
pub const STRAT_GROUND: u32 = 0x0400_0000;
/// C `STRAT_MONSTR` (monst.h:182): another monster carries it.
pub const STRAT_MONSTR: u32 = 0x0200_0000;
/// C `STRAT_PLAYER` (monst.h:183): the hero carries it.
pub const STRAT_PLAYER: u32 = 0x0100_0000;
/// C `STRAT_NONE` (monst.h:184).
pub const STRAT_NONE: u32 = 0;
/// C `STRAT_STRATMASK` (monst.h:185).
pub const STRAT_STRATMASK: u32 = 0x0f00_0000;
/// C `STRAT_GOAL` (monst.h:187): the want (`M3_WANTS*`) it goes for.
pub const STRAT_GOAL: u32 = 0x0000_00ff;

/// What C `makemon` keeps in its locals while it makes one monster.
#[derive(Debug, Clone, Copy)]
struct Birth {
    mon: ActorId,
    /// The species asked for or chosen; a new shape does not change it.
    mndx: Mndx,
    mmflags: MmFlags,
    /// C `anymon`: the species was left to chance.
    anymon: bool,
    /// C `byyou`: made for the hero's own square.
    byyou: bool,
    /// C `allow_minvent`.
    allow_minvent: bool,
}

impl SimulationWorld {
    /// C `makemon(ptr, x, y, mmflags)` (makemon.c:1147): a new monster of
    /// `species` (at random when `None`) at `at`: anywhere out of the hero's
    /// sight when `None` (C's 0, 0), next to her when it is her own square and
    /// no level is being made. `None` when there is no good place, the species is genocided, or
    /// the level has no random monsters (sp_lev.c `nomongen`).
    // C: makemon.c makemon
    pub fn makemon(
        &mut self,
        species: Option<Mndx>,
        at: Option<Coord>,
        mmflags: MmFlags,
        events: &mut Vec<GameEvent>,
    ) -> Option<ActorId> {
        if self.moveloop.debug_mongen || (!self.level.flags.rndmongen && species.is_none()) {
            return None;
        }
        let rules = Arc::clone(&self.ruleset);
        let byyou = at == Some(self.hero_coord());
        let at = self.place_for(species.map(|m| &rules.monsters[m]), at, mmflags)?;
        let mndx = match species {
            Some(m) if self.is_genod(m) => return None,
            Some(m) => m,
            None => self.species_for(at, mmflags)?,
        };
        self.propagate(mndx, !mmflags.contains(MmFlags::NOCOUNTBIRTH), false);
        let mut birth = Birth {
            mon: self.newmonst(mndx, at, mmflags),
            mndx,
            mmflags,
            anymon: species.is_none(),
            byyou,
            allow_minvent: !mmflags.contains(MmFlags::NO_MINVENT),
        };
        let def = &rules.monsters[mndx];
        self.settle_in(&birth, def, events);
        self.shape_and_name(&mut birth, def, events);
        self.sleep_or_notice(&birth, def);
        self.change_of_heart(&birth, def);
        self.bring_company(&birth, def, events);
        self.equip(&birth, def, events);
        self.set_strategy(&birth, def);
        if birth.allow_minvent && !self.carry.migrating_objs.is_empty() {
            self.deliver_obj_to_mon(birth.mon, 1, DF_NONE); // waiting items
        }
        self.appears(&birth, events);
        Some(birth.mon)
    }

    /// The monster itself, with its number, hit points and sex, on its square
    /// (makemon.c:1235-1297). Its attitude comes next.
    // C: makemon.c makemon
    fn newmonst(&mut self, mndx: Mndx, at: Coord, mmflags: MmFlags) -> ActorId {
        let rules = Arc::clone(&self.ruleset);
        let def = &rules.monsters[mndx];
        let mut rec = def.create_record_with_hp(at, 1, 1, def.level);
        (rec.is_tame, rec.tameness, rec.is_peaceful) = (false, 0, false);
        rec.mon.msleeping = mmflags.contains(MmFlags::ASLEEP);
        rec.mon.edog = mmflags.contains(MmFlags::EDOG).then(Edog::default);
        rec.mon.mgenmklev = self.in_mklev;
        let uz = self.u_uz();
        rec.mon.mwandexp = self.Is_stronghold()
            || self.at_level(self.dungeon.topology.knox_level)
            || self.in_endgame()
            || self.inhell()
            || self.In_V_tower(uz)
            || self.In_quest(uz);
        let mon = self.arena.spawn_actor(rec);
        self.arena.actors[mon].mon.m_id = self.next_ident();
        if self.is_her_quest_leader(def) {
            self.quest_state.leader_m_id = self.arena.actors[mon].mon.m_id;
        }
        if mmflags.contains(MmFlags::EMIN) {
            self.newemin(mon); // makemon.c:1243
        }
        self.newmonhp(mon, mndx);
        self.arena.actors[mon].sex = Some(self.sex_at_birth(def, mmflags));
        self.know_traps(mon, def);
        mon
    }

    /// C `ptr->msound == MS_LEADER && quest_info(MS_LEADER) == mndx`.
    // C: makemon.c makemon
    fn is_her_quest_leader(&self, def: &MonsterDef) -> bool {
        let quest = nethacked_core::get_role_quest_config_or_default(self.role_name());
        def.msound == nethacked_data::MonsterSound::Leader
            && self
                .quest_species(quest.leader_name)
                .is_some_and(|hers| self.ruleset.monsters[hers].id == def.id)
    }

    /// Whether `mon` is her quest leader, by his number.
    pub(crate) fn is_quest_leader(&self, m_id: u32) -> bool {
        m_id != 0 && m_id == self.quest_state.leader_m_id
    }

    /// Its sex: the species' only one, the one asked for, or an even draw.
    // C: makemon.c makemon
    fn sex_at_birth(&mut self, def: &MonsterDef, mmflags: MmFlags) -> ActorSex {
        let neuter = mondata::is_neuter(def);
        let femaleok = !mondata::is_male(def) && !neuter;
        let maleok = !mondata::is_female(def) && !neuter;
        if mondata::is_female(def) || (mmflags.contains(MmFlags::FEMALE) && femaleok) {
            ActorSex::Female
        } else if mondata::is_male(def) || (mmflags.contains(MmFlags::MALE) && maleok) {
            ActorSex::Male
        } else if let Some(gend) = self.quest_person_gender(def) {
            gend
        } else if !femaleok {
            ActorSex::Neuter
        } else if self.rn2(2) != 0 {
            ActorSex::Female
        } else {
            ActorSex::Male
        }
    }

    /// The gender `role_init` chose for the leader or the nemesis of her quest, if `def` is one.
    // C: makemon.c makemon
    fn quest_person_gender(&self, def: &MonsterDef) -> Option<ActorSex> {
        use nethacked_data::MonsterSound as Ms;
        let quest = nethacked_core::get_role_quest_config_or_default(self.role_name());
        let (name, gend) = match def.msound {
            Ms::Leader => (quest.leader_name, self.quest_state.ldrgend),
            Ms::Nemesis => (quest.nemesis_name, self.quest_state.nemgend),
            _ => return None,
        };
        let hers = self.quest_species(name)?;
        (self.ruleset.monsters[hers].id == def.id).then_some(match gend {
            0 => ActorSex::Male,
            1 => ActorSex::Female,
            _ => ActorSex::Neuter,
        })
    }

    /// The traps it knows from birth: those of Sokoban and the Castle, where it is made,
    /// and all of them for a quest leader or nemesis.
    // C: makemon.c makemon
    fn know_traps(&mut self, mon: ActorId, def: &MonsterDef) {
        use nethacked_data::MonsterSound as Ms;
        if self.current_branch == BranchId::Sokoban && !mondata::mindless(def) {
            self.mon_learns_traps(mon, TrapType::Pit);
            self.mon_learns_traps(mon, TrapType::Hole);
        }
        if self.Is_stronghold() && !mondata::mindless(def) {
            self.mon_learns_traps(mon, TrapType::TrapDoor); // know about trap doors
        }
        if matches!(def.msound, Ms::Leader | Ms::Nemesis) {
            self.arena.actors[mon].mon.mtrapseen = !0; // C ALL_TRAPS
        }
    }

    /// What it carries, and one time in 100 a saddle on a domestic animal
    /// (makemon.c:1440-1459).
    // C: makemon.c makemon
    fn equip(&mut self, birth: &Birth, def: &MonsterDef, events: &mut Vec<GameEvent>) {
        let mon = birth.mon;
        if !birth.allow_minvent {
            self.discard_minvent(mon, true);
            return;
        }
        if mondata::is_armed(def) {
            self.m_initweap(mon, events);
        }
        self.m_initinv(mon, events);
        self.m_dowear(mon, true, events);
        if self.rn2(100) == 0
            && mondata::is_domestic(def)
            && self.can_saddle(mon)
            && self.which_armor(mon, WornMask::W_SADDLE).is_none()
        {
            self.put_saddle_on_mon(None, mon, events);
        }
    }

    /// Whether it waits for the hero, and whether its arrival is told.
    // C: makemon.c makemon
    fn set_strategy(&mut self, birth: &Birth, def: &MonsterDef) {
        if birth.mmflags.contains(MmFlags::NOWAIT) {
            return;
        }
        let has = |bits: u32| def.flags3 & bits != 0;
        let strategy = &mut self.arena.actors[birth.mon].mon.mstrategy;
        for (bits, strat) in [
            (mflags::M3_WAITFORU, STRAT_WAITFORU),
            (mflags::M3_CLOSE, STRAT_CLOSE),
            (mflags::M3_WAITMASK | mflags::M3_COVETOUS, STRAT_APPEARMSG),
        ] {
            if has(bits) {
                *strategy |= strat;
            }
        }
    }

    /// C `mtmp->mnum`: the species it has now.
    pub(crate) fn mnum(&self, mon: ActorId) -> Option<Mndx> {
        let def = self.ruleset.monster_for_actor(&self.arena.actors[mon])?;
        let mut all = self.ruleset.monsters.iter();
        all.position(|d| std::ptr::eq(d, def))
    }
}
