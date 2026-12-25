//! What has become of each species (C `svm.mvitals[].mvflags`): genocided,
//! extinct, without corpses, its eggs known. A pack's own species, which C
//! does not know, can only be genocided, and is kept by name.

use nethacked_data::MonsterSpeciesId;

use crate::world::SimulationWorld;

/// C `G_EXTINCT`: population control, create no more.
pub const G_EXTINCT: u8 = 0x01;
/// C `G_GENOD`: genocided.
pub const G_GENOD: u8 = 0x02;
/// C `MV_KNOWS_EGG`: she recognizes its eggs.
pub const MV_KNOWS_EGG: u8 = 0x08;
/// C `G_NOCORPSE`: no corpse, set here by genocide (the species' own is
/// `mons[].geno`).
pub const G_NOCORPSE: u8 = 0x10;

impl SimulationWorld {
    /// The flags the game has set for `species`.
    // C: decl.h mvitals
    pub fn mvflags(&self, species: MonsterSpeciesId) -> u8 {
        self.mvflags.get(&species).copied().unwrap_or(0)
    }

    pub fn add_mvflags(&mut self, species: MonsterSpeciesId, bits: u8) {
        *self.mvflags.entry(species).or_default() |= bits;
    }

    pub fn clear_mvflags(&mut self, species: MonsterSpeciesId, bits: u8) {
        if let Some(flags) = self.mvflags.get_mut(&species) {
            *flags &= !bits;
            if *flags == 0 {
                self.mvflags.remove(&species);
            }
        }
    }

    /// The mark of C's do_genocide on a species.
    // C: part of `do_genocide` (read.c)
    pub fn genocide(&mut self, species: MonsterSpeciesId) {
        self.add_mvflags(species, G_GENOD | G_NOCORPSE);
    }

    /// Genocides the species of this name, a pack's own too.
    // C: part of `do_genocide` (read.c)
    pub fn genocide_by_name(&mut self, name: &str) {
        let Some(def) = self.ruleset.monster(name) else {
            return;
        };
        match def.id {
            Some(species) => self.genocide(species),
            None => {
                let key = def.name.to_ascii_lowercase();
                *self.pack_mvflags.entry(key).or_default() |= G_GENOD | G_NOCORPSE;
            }
        }
    }

    /// Stands in for C `do_class_genocide` until D2: every species of the
    /// class that has `G_GENO` is genocided.
    // C: read.c do_class_genocide
    pub fn genocide_class(&mut self, glyph: char) {
        let gone: Vec<String> = self
            .ruleset
            .monsters
            .iter()
            .filter(|d| d.glyph == glyph && d.gen_flags.iter().any(|f| f == "geno"))
            .map(|d| d.name.clone())
            .collect();
        for name in gone {
            self.genocide_by_name(&name);
        }
    }

    /// The names of the genocided species, in C's order, a pack's last.
    pub fn genocided_names(&self) -> Vec<String> {
        let genod = |flags: &u8| flags & G_GENOD != 0;
        let c = self.mvflags.iter().filter(|(_, f)| genod(f));
        let c = c.filter_map(|(&id, _)| self.ruleset.monster_by_id(id));
        let pack = self.pack_mvflags.iter().filter(|(_, f)| genod(f));
        c.map(|d| d.name.to_lowercase())
            .chain(pack.map(|(name, _)| name.clone()))
            .collect()
    }

    /// C `num_genocides()`.
    // C: insight.c num_genocides
    pub fn num_genocides(&self) -> usize {
        self.genocided_names().len()
    }

    /// C's genocideless conduct: `num_genocides() == 0`.
    // C: insight.c show_conduct
    pub fn genocideless(&self) -> bool {
        self.num_genocides() == 0
    }

    /// C `mvitals[m].mvflags & bits` of the species in the ruleset's slot.
    pub(crate) fn mv_has(&self, m: usize, bits: u8) -> bool {
        let def = &self.ruleset.monsters[m];
        let flags = match def.id {
            Some(species) => self.mvflags(species),
            None => {
                let key = def.name.to_ascii_lowercase();
                self.pack_mvflags.get(&key).copied().unwrap_or(0)
            }
        };
        flags & bits != 0
    }

    pub(crate) fn actor_is_genocided(&self, name: &str) -> bool {
        let same = |d: &nethacked_data::MonsterDef| d.name.eq_ignore_ascii_case(name);
        let m = self.ruleset.monsters.iter().position(same);
        m.is_some_and(|m| self.mv_has(m, G_GENOD))
    }
}
