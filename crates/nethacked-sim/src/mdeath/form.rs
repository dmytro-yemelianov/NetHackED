//! A monster's species and the forms a shapeshifter may take (C mondata.c
//! `set_mon_data`; mon.c `select_newcham_form`, `accept_newcham_form`,
//! `mgender_from_permonst`, `pm_to_cham`, `pick_animal`, `mon_animal_list`,
//! `isspecmon`, `validspecmon`; topten.c `tt_doppel`).

use nethacked_arena::{ActorId, ActorSex};
use nethacked_data::{mondata, MonsterSpeciesId as M, WornMask};

use crate::mkobj::species::Mndx;
use crate::world::SimulationWorld;

/// C `sysopt.tt_oname_maxrank`, as sys.c:70 sets it.
const TT_ONAME_MAXRANK: u32 = 10;

/// C `SPECIAL_PM - LOW_PM`: the species `rn1(SPECIAL_PM - LOW_PM, LOW_PM)`
/// draws from, all before the long worm's tail.
fn special_pm() -> u32 {
    u32::from(M::LONG_WORM_TAIL.0)
}

impl SimulationWorld {
    /// C `set_mon_data(mon, ptr)`: `mon` becomes of species `ptr`. What C
    /// reads from `mon->data` the engine keeps in the record: the name, the
    /// armor class, the speed, the alignment, the resistances and the
    /// abilities. A slower form keeps its share of the unused movement.
    // C: mondata.c set_mon_data
    pub fn set_mon_data(&mut self, mon: ActorId, ptr: Mndx) {
        let rules = std::sync::Arc::clone(&self.ruleset);
        let def = &rules.monsters[ptr];
        let a = &mut self.arena.actors[mon];
        let old_speed = rules.monster_for_actor(a).map_or(0, |d| d.speed);
        let base = def.create_record_with_hp(a.coord, a.hp, a.max_hp, a.level);
        (a.name, a.species) = (base.name, base.species);
        (a.ac, a.speed, a.alignment) = (base.ac, base.speed, base.alignment);
        (a.intrinsics, a.is_unique, a.abilities) =
            (base.intrinsics, base.is_unique, base.abilities);
        // prorate unused movement if new form is slower
        let new_speed = def.speed;
        if a.movement != 0 && new_speed < old_speed {
            a.movement = a.movement * new_speed as i32 / old_speed as i32;
        }
    }

    /// C `pm_to_cham(mndx)`: the species itself if it is a shapeshifter.
    // C: mon.c pm_to_cham
    pub fn pm_to_cham(&self, species: Mndx) -> Option<Mndx> {
        mondata::is_shapeshifter(&self.ruleset.monsters[species]).then_some(species)
    }

    /// C `mon->cham` as an index of the ruleset's monsters.
    pub(crate) fn cham_of(&self, mon: ActorId) -> Option<Mndx> {
        let cham = self.arena.actors[mon].mon.cham.as_ref()?;
        let def = self.ruleset.monster_for_species(cham)?;
        self.ruleset
            .monsters
            .iter()
            .position(|d| std::ptr::eq(d, def))
    }

    /// C `accept_newcham_form(mon, mndx)`: the form if `mon` may take it: not
    /// genocided, not a placeholder, and `polyok` but for a player monster
    /// and a shapeshifter's own form.
    // C: mon.c accept_newcham_form
    pub(crate) fn accept_newcham_form(&self, mon: ActorId, mndx: Option<Mndx>) -> Option<Mndx> {
        let mndx = mndx?;
        let mdat = &self.ruleset.monsters[mndx];
        if self.is_genod(mndx) || mondata::is_placeholder(mdat) {
            return None;
        }
        if mondata::is_mplayer(mdat) {
            return Some(mndx);
        }
        if mondata::is_shapeshifter(mdat) && self.cham_of(mon) == Some(mndx) {
            return Some(mndx);
        }
        mondata::polyok(mdat).then_some(mndx)
    }

    /// C `mgender_from_permonst(mtmp, mdat)`: a form of one sex forces it;
    /// else one change in ten (`rn2(10)`, drawn also for a vampire, which
    /// keeps its own).
    // C: mon.c mgender_from_permonst
    pub(crate) fn mgender_from_permonst(&mut self, mon: ActorId, mdat: Mndx) {
        let rules = std::sync::Arc::clone(&self.ruleset);
        let d = &rules.monsters[mdat];
        let female = if mondata::is_male(d) {
            false
        } else if mondata::is_female(d) {
            true
        } else if !mondata::is_neuter(d) {
            let was = self.arena.actors[mon].sex == Some(ActorSex::Female);
            let flip = self.rn2(10) == 0 && !(mondata::is_vampire(d) || self.is_vampshifter(mon));
            was != flip
        } else {
            return; // the record keeps no sex for a neuter species
        };
        self.arena.actors[mon].sex = Some(if female {
            ActorSex::Female
        } else {
            ActorSex::Male
        });
    }

    /// C `isspecmon(mon)`: a shopkeeper, a priest, a guard or the quest
    /// leader, who keep a form that can talk and handle gold.
    // C: mon.c isspecmon
    pub(crate) fn isspecmon(&self, mon: ActorId) -> bool {
        let m = &self.arena.actors[mon];
        let quest = nethacked_core::get_role_quest_config_or_default(self.role_name());
        m.mon.isshk
            || m.mon.ispriest
            || m.mon.isgd
            || m.name.eq_ignore_ascii_case(quest.leader_name)
    }

    /// C `validspecmon(mon, mndx)`: `None` (random) always does; else the
    /// form must be accepted, and a special monster's must take things and
    /// have a head.
    // C: mon.c validspecmon
    pub(crate) fn validspecmon(&self, mon: ActorId, mndx: Option<Mndx>) -> bool {
        let Some(m) = mndx else {
            return true; // caller wants random
        };
        if self.accept_newcham_form(mon, Some(m)).is_none() {
            return false; // geno'd or !polyok
        }
        let ptr = &self.ruleset.monsters[m];
        // reject notake because object manipulation is expected and nohead
        // because speech capability is expected
        !self.isspecmon(mon) || (!mondata::notake(ptr) && mondata::has_head(ptr))
    }

    /// C `mon_animal_list(TRUE)`: the animals a chameleon picks from, in C's
    /// order of species.
    // C: mon.c mon_animal_list
    pub(crate) fn mon_animal_list(&self) -> Vec<Mndx> {
        let ids = (0..special_pm() as u16).map(M);
        let animal = |m: &Mndx| mondata::is_animal(&self.ruleset.monsters[*m]);
        ids.filter_map(|id| self.species_index(id))
            .filter(animal)
            .collect()
    }

    /// C `pick_animal()`: one of [`Self::mon_animal_list`].
    // C: mon.c pick_animal
    pub(crate) fn pick_animal(&mut self) -> Option<Mndx> {
        let list = self.mon_animal_list();
        let mut i = self.rn2(list.len() as u32) as usize;
        if list.get(i).is_some_and(|&m| self.lower_case_on_rogue(m)) {
            i = self.rn2(list.len() as u32) as usize;
        }
        list.get(i).copied()
    }

    /// C `Is_rogue_level(&u.uz) && !isupper(monsym(mdat))`.
    // C: part of pick_animal (mon.c)
    pub(super) fn lower_case_on_rogue(&self, m: Mndx) -> bool {
        self.is_rogue_level() && !self.ruleset.monsters[m].glyph.is_ascii_uppercase()
    }

    /// The species of C's `rn1(SPECIAL_PM - LOW_PM, LOW_PM)`.
    fn any_species(&mut self) -> Option<Mndx> {
        let n = self.rn2(special_pm()) as u16;
        self.species_index(M(n))
    }

    /// C `select_newcham_form(mon)`: the form a shapeshifter picks, its draws
    /// by kind: a chameleon an animal on `rn2(3)`, a doppelganger a nasty
    /// one, a role, a guardian or a humanoid, a vampire a shape of its own;
    /// dragon armor decides for an ordinary monster; else one draw over all
    /// species (50 on the Rogue level).
    // C: mon.c select_newcham_form
    pub(crate) fn select_newcham_form(&mut self, mon: ActorId) -> Option<Mndx> {
        let cham_id = self.cham_of(mon).and_then(|c| self.ruleset.monsters[c].id);
        let mut mndx = match (cham_id, self.arena.actors[mon].mon.cham.is_some()) {
            (Some(M::SANDESTIN), _) => match self.rn2(7) {
                0 => None,
                _ => self.pick_nasty(self.difficulty_under(M::ARCHON)),
            },
            (Some(M::DOPPELGANGER), _) => self.doppelganger_form(mon),
            (Some(M::CHAMELEON), _) => match self.rn2(3) {
                0 => self.pick_animal(),
                _ => None,
            },
            (Some(M::VLAD_THE_IMPALER | M::VAMPIRE_LEADER | M::VAMPIRE), _) => {
                self.pickvampshape(mon)
            }
            (_, false) => self.dragon_armor_form(mon),
            _ => None,
        };
        // not modelled: wiz_force_cham_form, the wizard's control
        if mndx.is_none() {
            // the first draw stands, valid or not; on the Rogue level the first ten are for a
            // valid form of an upper case letter
            for tryct in (0..50).rev() {
                mndx = self.any_species();
                let bad = !self.validspecmon(mon, mndx);
                let lower = mndx.is_none_or(|m| self.lower_case_on_rogue(m));
                if !(bad && tryct > 40 && lower) {
                    break;
                }
            }
        }
        mndx
    }

    /// C `select_newcham_form` for a doppelganger.
    // C: part of select_newcham_form (mon.c)
    fn doppelganger_form(&mut self, mon: ActorId) -> Option<Mndx> {
        if self.rn2(7) == 0 {
            return self.pick_nasty(self.difficulty_under(M::JABBERWOCK));
        }
        if self.rn2(3) != 0 {
            return self.tt_doppel(mon); // role monsters
        }
        if self.rn2(3) == 0 {
            // quest guardians, but not the own role's
            let n = M::STUDENT.0 + self.rn2(u32::from(M::APPRENTICE.0 - M::STUDENT.0 + 1)) as u16;
            let quest = nethacked_core::get_role_quest_config_or_default(self.role_name());
            let m = self.species_index(M(n));
            return m.filter(|m| {
                !self.ruleset.monsters[*m]
                    .name
                    .eq_ignore_ascii_case(quest.guardian_name)
            });
        }
        // general humanoids
        for _ in 0..5 {
            let m = self.any_species();
            let d = m.map(|m| &self.ruleset.monsters[m]);
            if d.is_some_and(|d| mondata::humanoid(d) && mondata::polyok(d)) {
                return m;
            }
        }
        None
    }

    /// C `select_newcham_form` for an ordinary monster: the dragon of the
    /// scales or the scale mail it wears.
    // C: part of select_newcham_form (mon.c)
    fn dragon_armor_form(&self, mon: ActorId) -> Option<Mndx> {
        let armor = self.which_armor(mon, WornMask::W_ARM)?;
        let k = self.otyp(armor)?.obj_index().index();
        let scales = nethacked_data::ItemKindId::GRAY_DRAGON_SCALES
            .obj_index()
            .index();
        let mail = nethacked_data::ItemKindId::GRAY_DRAGON_SCALE_MAIL
            .obj_index()
            .index();
        let colors = (M::YELLOW_DRAGON.0 - M::GRAY_DRAGON.0) as usize;
        let nth = [scales, mail]
            .into_iter()
            .find(|f| (*f..=*f + colors).contains(&k))
            .map(|f| k - f)?;
        self.species_index(M(M::GRAY_DRAGON.0 + nth as u16))
    }

    /// C `get_rnd_toptenentry()`: a rank of the record, which has no entry here.
    // not modelled: the record of games, its names and sexes (M8)
    // C: topten.c get_rnd_toptenentry
    pub(crate) fn get_rnd_toptenentry(&mut self) {
        let _rank = self.rnd(TT_ONAME_MAXRANK);
    }

    /// C `tt_doppel(mon)`: a role monster, by a random entry of the record
    /// (`rn2(13)` draws whether to look); with no record, any role.
    // C: topten.c tt_doppel
    fn tt_doppel(&mut self, _mon: ActorId) -> Option<Mndx> {
        if self.rn2(13) != 0 {
            self.get_rnd_toptenentry();
        }
        let n = M::ARCHEOLOGIST.0 + self.rn2(u32::from(M::WIZARD.0 - M::ARCHEOLOGIST.0 + 1)) as u16;
        self.species_index(M(n))
    }

    /// C `mons[pm].difficulty - 1`, the `difcap` a shapeshifter's nasty form
    /// stays under.
    fn difficulty_under(&self, pm: M) -> u32 {
        let d = self.species_index(pm).map(|m| &self.ruleset.monsters[m]);
        d.map_or(0, |d| d.difficulty.saturating_sub(1))
    }
}
