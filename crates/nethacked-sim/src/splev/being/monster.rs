//! `create_monster`: a monster of a level file as C's `monster` describes it.

use nethacked_arena::{ActorId, ActorRecord, ActorSex, MApType};
use nethacked_data::{mondata, MonsterSpeciesId as M, RaceId};
use nethacked_lua::Error;

use super::align::{amask2align, AM_SPLEV_RANDOM};
use super::is_monclass;
use crate::events::GameEvent;
use crate::makemon::{ClassPick, STRAT_WAITFORU};
use crate::mkobj::species::Mndx;
use crate::mon_types::MmFlags;
use crate::splev::lua::level::BOOL_RANDOM;
use crate::splev::lua::location::{square, HOT, NO_LOC_WARN, SOLID, WET};
use crate::world::SimulationWorld;

/// C `DRY` (sp_lev.h), the first of the humidity flags.
pub const DRY: u32 = 0x1;

/// C `monster` (sp_lev.h). The numbers that are C's booleans are its `int`s: -1 is by chance.
#[derive(Debug, Clone)]
pub(super) struct Monster {
    pub name: Option<String>,
    /// C `appear` and `appear_as`.
    pub appear: Option<(MApType, String)>,
    pub id: Option<Mndx>,
    pub sp_amask: u32,
    pub coord: i64,
    /// C `class`: `None` is -1.
    pub class: Option<char>,
    pub peaceful: i32,
    pub asleep: i32,
    pub female: bool,
    pub invis: bool,
    pub cancelled: bool,
    pub revived: bool,
    pub avenge: bool,
    pub stunned: bool,
    pub confused: bool,
    pub waiting: bool,
    pub fleeing: i32,
    pub blinded: i32,
    pub paralyzed: i32,
    pub m_lev_adj: i32,
    pub mm_flags: MmFlags,
    /// C `DEFAULT_INVENT` of `has_invent`.
    pub default_invent: bool,
    /// C `CUSTOM_INVENT` of `has_invent`.
    pub custom_invent: bool,
}

impl Default for Monster {
    // C: part of lspo_monster (sp_lev.c)
    fn default() -> Self {
        Self {
            name: None,
            appear: None,
            id: None,
            sp_amask: AM_SPLEV_RANDOM,
            coord: 0,
            class: None,
            peaceful: BOOL_RANDOM,
            asleep: BOOL_RANDOM,
            female: false,
            invis: false,
            cancelled: false,
            revived: false,
            avenge: false,
            stunned: false,
            confused: false,
            waiting: false,
            fleeing: 0,
            blinded: 0,
            paralyzed: 0,
            m_lev_adj: 0,
            mm_flags: MmFlags::NONE,
            default_invent: true,
            custom_invent: false,
        }
    }
}

impl SimulationWorld {
    /// The humidity flags of a square the species can be on.
    // C: sp_lev.c pm_to_humidity
    pub fn pm_to_humidity(&self, pm: Option<usize>) -> u32 {
        let Some(pm) = pm.map(|pm| &self.ruleset.monsters[pm]) else {
            return DRY;
        };
        let eel = pm.glyph == ';';
        let mut loc = if eel || mondata::amphibious(pm) || mondata::is_swimmer(pm) {
            WET
        } else {
            DRY
        };
        if mondata::is_flyer(pm) || mondata::is_floater(pm) {
            loc |= HOT | WET;
        }
        if mondata::passes_walls(pm) || mondata::noncorporeal(pm) {
            loc |= SOLID;
        }
        if mondata::likes_fire(pm) {
            loc |= HOT;
        }
        loc
    }

    /// The monster `m` of a level file, in the room `croom` or on the map. An unknown class is
    /// an error of the file; C stops the game.
    // C: sp_lev.c create_monster
    pub(super) fn create_monster(
        &mut self,
        m: &Monster,
        croom: Option<usize>,
        events: &mut Vec<GameEvent>,
    ) -> Result<(), Error> {
        if let Some(class) = m.class.filter(|c| !is_monclass(*c)) {
            let text = format!("create_monster: unknown monster class '{class}'");
            return Err(Error::msg(text));
        }
        let amask = self.sp_amask_to_amask(m.sp_amask);
        let Some(pm) = self.species_of_file(m) else {
            return Ok(());
        };
        let Some(at) = self.monster_place(m, pm, croom) else {
            return Ok(());
        };
        let mtmp = if m.sp_amask != AM_SPLEV_RANDOM {
            self.file_roamer(pm, amask2align(amask), at, m.peaceful != 0, events)
        } else if m.id.is_some_and(|id| self.is_mplayer_species(id)) {
            self.mk_mplayer(pm, at, false, events)
        } else {
            self.makemon(pm, Some(at), m.mm_flags, events)
        };
        let Some(mtmp) = mtmp else {
            return Ok(());
        };
        // C: "handle specific attributes for some special monsters"
        if let Some(name) = &m.name {
            self.christen_monst(mtmp, name);
        }
        if let Some((appear, appear_as)) = &m.appear {
            self.file_appearance(mtmp, *appear, appear_as);
        }
        self.file_attributes(mtmp, m, events);
        self.file_inventory(mtmp, m, events);
        Ok(())
    }

    /// C's `pm`: `Some(None)` is a random monster, `None` no monster at all.
    // C: part of create_monster (sp_lev.c)
    fn species_of_file(&mut self, m: &Monster) -> Option<Option<Mndx>> {
        let mut pm = match (m.class, m.id) {
            (None, _) => None,
            (Some(_), Some(id)) => {
                let def = &self.ruleset.monsters[id];
                let extinct = def
                    .id
                    .is_some_and(|id| self.mvflags(id) & crate::mvitals::G_EXTINCT != 0);
                if mondata::unique_corpstat(def) && extinct {
                    return None;
                }
                // genocided or extinct: a random monster
                (!self.is_gone(id)).then_some(id)
            }
            (Some(class), None) => {
                let nogen = ClassPick {
                    nogen: true,
                    ..ClassPick::default()
                };
                // the whole class may be genocided: a random monster then
                self.mkclass(class, nogen)
            }
        };
        if let Some(kin) = pm.filter(|_| self.In_mines(self.u_uz())) {
            let ptr = &self.ruleset.monsters[kin];
            let kind = match self.hero_race {
                RaceId::Dwarf => mondata::is_dwarf(ptr),
                RaceId::Gnome => mondata::is_gnome(ptr),
                _ => false,
            };
            if kind && self.rn2(3) != 0 {
                pm = None;
            }
        }
        Some(pm)
    }

    /// The square for the monster; `None` when it is not in the room.
    // C: part of create_monster (sp_lev.c)
    fn monster_place(
        &mut self,
        m: &Monster,
        pm: Option<Mndx>,
        croom: Option<usize>,
    ) -> Option<nethacked_types::Coord> {
        let (x, y) = if pm.is_some() {
            let loc = self.pm_to_humidity(pm);
            // a monster that likes water: first without DRY
            match self.get_location_coord(loc | NO_LOC_WARN, croom, m.coord) {
                (-1, -1) => self.get_location_coord(loc | DRY, croom, m.coord),
                at => at,
            }
        } else {
            self.get_location_coord(DRY, croom, m.coord)
        };
        let mut at = square(x, y)?;
        // someone else is already there
        if self.mon_at(at).is_some() {
            at = self.close_place(at, pm).unwrap_or(at);
        }
        let inside = croom.is_none_or(|croom| self.inside_room(croom, at));
        inside.then_some(at)
    }

    /// C `enexto(&cc, x, y, pm)`.
    pub(super) fn close_place(
        &mut self,
        at: nethacked_types::Coord,
        pm: Option<Mndx>,
    ) -> Option<nethacked_types::Coord> {
        let rules = std::sync::Arc::clone(&self.ruleset);
        self.enexto_maybe(at, pm.map(|pm| &rules.monsters[pm]))
    }

    /// C `mk_roamer` of a species that may be left to chance.
    fn file_roamer(
        &mut self,
        pm: Option<Mndx>,
        alignment: i8,
        at: nethacked_types::Coord,
        peaceful: bool,
        events: &mut Vec<GameEvent>,
    ) -> Option<ActorId> {
        // not modelled: a roamer of a random species, when that of the file is genocided (M8)
        self.mk_roamer(pm?, alignment, at, peaceful, events)
    }

    /// C `PM_ARCHEOLOGIST <= id && id <= PM_WIZARD`.
    fn is_mplayer_species(&self, id: Mndx) -> bool {
        let id = self.ruleset.monsters[id].id;
        id.is_some_and(|id| (M::ARCHEOLOGIST..=M::WIZARD).contains(&id))
    }

    // C: part of create_monster (sp_lev.c)
    fn file_attributes(&mut self, mtmp: ActorId, m: &Monster, events: &mut Vec<GameEvent>) {
        // the record keeps no sex for a neuter species, but for a shapeshifter in its form
        let neuter = self.mdat(mtmp).is_some_and(mondata::is_neuter);
        match m.female {
            true if !neuter || self.cham_of(mtmp).is_some() => {
                self.arena.actors[mtmp].sex = Some(ActorSex::Female);
            }
            false if !neuter => self.arena.actors[mtmp].sex = Some(ActorSex::Male),
            _ => {}
        }
        if m.peaceful > BOOL_RANDOM {
            self.arena.actors[mtmp].is_peaceful = m.peaceful != 0;
            self.set_malign(mtmp); // it changed again
        }
        self.arena.actors[mtmp].set_states(m);
        if m.waiting {
            self.arena.actors[mtmp].mon.mstrategy |= STRAT_WAITFORU;
            // a vampire made in the shape of a bat, fog or wolf the file did not ask for
            let vampshifted =
                self.is_vampshifter(mtmp) && !self.mdat(mtmp).is_some_and(mondata::is_vampire);
            let asked = matches!(m.appear, Some((MApType::Monster, _)));
            if vampshifted && !asked {
                self.newcham(mtmp, self.cham_of(mtmp), 0, false, events);
            }
        }
        if m.m_lev_adj != 0 {
            let level = &mut self.arena.actors[mtmp].level;
            *level = (*level as i32 + m.m_lev_adj).clamp(0, 49) as u32;
        }
    }

    // C: part of create_monster (sp_lev.c)
    fn file_inventory(&mut self, mtmp: ActorId, m: &Monster, events: &mut Vec<GameEvent>) {
        if !m.default_invent {
            // a quest nemesis keeps his Bell and artifact on the floor, whatever the file says
            self.mdrop_special_objs(mtmp, events);
            self.discard_minvent(mtmp, true);
        }
        if m.custom_invent {
            self.making_mut().invent_carrying_monster = Some(mtmp);
        }
    }
}

/// `create_monster`'s fields of the monster itself.
trait SetStates {
    fn set_states(&mut self, m: &Monster);
}

impl SetStates for ActorRecord {
    // C: part of create_monster (sp_lev.c)
    fn set_states(&mut self, m: &Monster) {
        if m.asleep > BOOL_RANDOM {
            self.mon.msleeping = m.asleep != 0;
        }
        // C's `seentraps` is always 0
        self.is_cancelled |= m.cancelled;
        self.mon.mrevived |= m.revived;
        self.mon.mavenge |= m.avenge;
        self.mon.mstun |= m.stunned;
        self.mon.mconf |= m.confused;
        if m.invis {
            (self.mon.minvis, self.mon.perminvis) = (true, true);
        }
        if m.blinded != 0 {
            self.mon.mcansee = false;
            self.mon.mblinded = (m.blinded % 127) as _;
        }
        if m.paralyzed != 0 {
            self.mon.mcanmove = false;
            self.mon.mfrozen = (m.paralyzed % 127) as _;
        }
        if m.fleeing != 0 {
            self.is_fleeing = true;
            self.mon.mfleetim = (m.fleeing % 127) as _;
        }
    }
}
