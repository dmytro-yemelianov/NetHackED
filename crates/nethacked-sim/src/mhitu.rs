//! The monsters' attacks on the hero (C mhitu.c, card H1): `mattacku` and
//! the attack it picks (`getmattk`), the hit (`hitmu`), the misses
//! (`missmu`, `mswings`, `wildmiss`), the exploders (`explmu`), and the
//! helpers `could_seduce`, `cloneu`, `assess_dmg` and
//! `mon_avoiding_this_attack`. C's `ranged_attk_assessed` is `#if 0`: it
//! has no body to port.

use nethacked_arena::ActorId;
use nethacked_data::mondata::{humanoid, is_animal, is_neuter, perceives};
use nethacked_data::monsters::MonsterSpeciesId as Pm;
use nethacked_i18n::monnam::Sex;
use nethacked_i18n::Messages;
use nethacked_types::{Attack, DamageType as Ad};

use crate::events::GameEvent;
use crate::mdeath::XKILL_NOMSG;
use crate::mon_types::{MAttk, MmFlags};
use crate::monmove::lined::cvt_adtyp_to_mseenres;
use crate::monmove::resist::dmgtype;
use crate::world::{say, SimulationWorld};

mod explmu;
mod found_out;
pub(crate) mod getmattk;
mod hitmu;
mod mattacku;
mod miss;

use getmattk::attack_slot;

impl SimulationWorld {
    /// C `could_seduce(magr, mdef, mattk)`: 1 when `magr` would seduce
    /// `mdef` (of the other gender), 2 when a nymph would charm one of her
    /// own, else 0. `mattk` `None` asks about the form in general.
    // C: mhitu.c could_seduce
    pub fn could_seduce(&mut self, magr: ActorId, mdef: ActorId, mattk: Option<&Attack>) -> i32 {
        let w: &Self = self;
        let you = w.player_id;
        let (pagr, agrinvis, genagr) = if magr == you {
            (w.youmonst_data(), w.invis(), w.poly_gender())
        } else {
            let m = &w.arena.actors[magr];
            (w.mdat(magr), m.mon.minvis, w.gender(magr))
        };
        let Some(pagr) = pagr else {
            return 0;
        };
        if is_animal(pagr) {
            return 0;
        }
        let (defperc, gendef) = if mdef == you {
            (w.see_invisible(), w.poly_gender())
        } else {
            (w.mdat(mdef).is_some_and(perceives), w.gender(mdef))
        };
        let adtyp = match mattk {
            Some(a) => a.ad,
            None if dmgtype(pagr, Ad::SeduceSex) => Ad::SeduceSex,
            None if dmgtype(pagr, Ad::Seduce) => Ad::Seduce,
            None => Ad::Phys,
        };
        // SYSOPT_SEDUCE is on in the default build: AD_SSEX stays
        if agrinvis && !defperc && adtyp == Ad::Seduce {
            return 0;
        }
        let nymph = pagr.glyph == 'n'; // S_NYMPH
        if (!nymph && pagr.id != Some(Pm::AMOROUS_DEMON))
            || !matches!(adtyp, Ad::Seduce | Ad::SeduceSex | Ad::StealItem)
        {
            return 0;
        }
        if genagr == 1 - gendef {
            1
        } else if nymph {
            2
        } else {
            0
        }
    }

    /// C `gender(mtmp)` as a number: 2 for a neuter form, else 1 for a
    /// female; the gender is the one of the monster's name (i18n `gender`).
    pub(crate) fn gender(&self, mon: ActorId) -> i32 {
        let view = crate::monnam::view_of(&self.ruleset, &self.arena.actors[mon], true, true);
        match nethacked_i18n::monnam::gender(&view) {
            // the index of genders[] (role.c:688)
            Sex::Male => 0,
            Sex::Female => 1,
            Sex::Neuter => 2,
            Sex::Group => 3,
        }
    }

    /// C `poly_gender()`: the hero's gender in her form, 2 for none.
    // C: polyself.c poly_gender
    pub(crate) fn poly_gender(&self) -> i32 {
        if self
            .youmonst_data()
            .is_some_and(|d| is_neuter(d) || !humanoid(d))
        {
            return 2;
        }
        i32::from(self.flags_female())
    }

    /// C `cloneu()`: a hero in a pudding's form splits off a tame copy of
    /// herself, which takes half her hit points.
    // C: mhitu.c cloneu
    pub(crate) fn cloneu(&mut self, events: &mut Vec<GameEvent>) -> Option<ActorId> {
        let you = self.player_id;
        let def = self.youmonst_data()?;
        let (id, level) = (def.id, def.level);
        let mndx = self
            .ruleset
            .monsters
            .iter()
            .position(|d| std::ptr::eq(d, def))?;
        if self.arena.actors[you].hp <= 1 {
            return None;
        }
        if id.is_some_and(|i| self.mvflags(i) & crate::mvitals::G_EXTINCT != 0) {
            return None;
        }
        let flags = MmFlags::NO_MINVENT | MmFlags::EDOG | MmFlags::NOMSG;
        let mon = self.makemon(Some(mndx), Some(self.hero_coord()), flags, events)?;
        self.arena.actors[mon].mon.mcloned = true;
        let plname = self.arena.actors[you].name.clone();
        self.christen_monst(mon, &plname);
        self.initedog(mon, true);
        let (mh, mhmax) = (self.arena.actors[you].hp, self.arena.actors[you].max_hp);
        let m = &mut self.arena.actors[mon];
        (m.level, m.max_hp, m.hp) = (level, mhmax, mh / 2);
        let p = &mut self.arena.actors[you];
        p.hp -= mh / 2;
        Self::sync_hero_form_from_actor(&mut self.hero, p);
        Some(mon)
    }

    /// C `assess_dmg(mtmp, tmp)`: a passive response hurts the attacker,
    /// which may die of it.
    // C: mhitu.c assess_dmg
    pub fn assess_dmg(&mut self, mon: ActorId, tmp: i32, events: &mut Vec<GameEvent>) -> MAttk {
        let rec = &mut self.arena.actors[mon];
        let mhp = i64::from(rec.hp) - i64::from(tmp);
        rec.hp = u32::try_from(mhp.max(0)).unwrap_or(u32::MAX);
        if mhp <= 0 {
            let view = self.monster_view(mon);
            say(events, &Messages::monster_dies(&view, self.locale));
            self.xkilled(mon, XKILL_NOMSG, events);
            if !self.deadmonster(mon) {
                return MAttk::HIT;
            }
            return MAttk::AGR_DIED;
        }
        MAttk::HIT
    }

    /// C `mon_avoiding_this_attack(mtmp, attkidx)`: the monster has seen
    /// the hero resist the damage of its attack in slot `attkidx`.
    // C: mhitu.c mon_avoiding_this_attack
    pub fn mon_avoiding_this_attack(&mut self, mon: ActorId, attkidx: Option<usize>) -> bool {
        let Some(i) = attkidx else {
            return false;
        };
        let Some(ad) = self.mdat(mon).map(|d| attack_slot(d, i).ad) else {
            return false;
        };
        let typ = self.get_atkdam_type(ad);
        self.m_seenres(mon, cvt_adtyp_to_mseenres(typ)) != 0
    }

    /// C `DEADMONSTER(mon)`: gone, or below 1 hit point.
    pub(crate) fn deadmonster(&self, mon: ActorId) -> bool {
        self.arena
            .actors
            .get(mon)
            .is_none_or(|m| m.is_dead || m.hp == 0)
    }
}
