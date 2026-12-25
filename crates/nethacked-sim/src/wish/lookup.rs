//! The type a wish's names mean (objnam.c `readobjnam_postparse2`,
//! `readobjnam_postparse3`, `rnd_otyp_by_namedesc`, `rnd_otyp_by_wpnskill`).

use nethacked_data::items::item_skill_id;
use nethacked_data::object_tables::{JAPANESE_ITEMS, O_RANGES, SPELLINGS};
use nethacked_data::{ItemKindId as K, ObjIdx, Skill};
use nethacked_i18n::grammar::{makeplural, makesingular};
use nethacked_i18n::objnam::fruitname;
use nethacked_types::ItemClass;

use super::names::wishymatch;
use super::parse::Goto;
use super::text::{atoi, digits, ends_ci, eq_ci, spaces, starts_ci, strstri};
use super::{TinContents, WishData};
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `readobjnam_postparse2(d)`: a group of types ("lamp", "gray stone"),
    /// a gem by its color, or worthless glass.
    // C: objnam.c readobjnam_postparse2
    pub(super) fn readobjnam_postparse2(&mut self, d: &mut WishData) -> Goto {
        // "grey stone" before any other stone
        if let Some(range) = O_RANGES.iter().find(|r| eq_ci(d.bp(), r.name)) {
            if let (Some(first), Some(last)) = (range.first.kind(), range.last.kind()) {
                let otyp = self.rnd_class(first, last);
                return d.found(otyp);
            }
        }
        let bp = d.bp();
        let stone = [" gem", " stone"].iter().find(|word| ends_ci(bp, word));
        if let Some(word) = stone {
            let end = d.text.eos(d.bp) - word.len();
            d.text.cut(end);
            d.oclass = Some(ItemClass::Gem);
            (d.actualn, d.dn) = (Some(d.bp), Some(d.bp));
            return Goto::Srch;
        }
        let glass = ends_ci(bp, " glass") || eq_ci(bp, "glass");
        if glass && !eq_ci(bp, "looking glass") {
            if let Some(goto) = self.glass(d) {
                return goto;
            }
        }
        d.actualn = Some(d.bp);
        d.dn = d.dn.or(d.actualn); // "skull cap"
        Goto::Srch
    }

    /// Worthless glass: a random color for plain "glass", else the name in
    /// C's form. Broken glass does not exist; its "broken" may be gone as a
    /// box's prefix.
    // C: objnam.c readobjnam_postparse2
    fn glass(&mut self, d: &mut WishData) -> Option<Goto> {
        let mut s = d.bp();
        if d.broken || strstri(s, "broken").is_some() {
            return Some(Goto::Null);
        }
        for words in [
            &["worthless "][..],
            &["piece of "][..],
            &["colored ", "coloured "][..],
        ] {
            let word = words.iter().find(|word| starts_ci(s, word));
            s = &s[word.map_or(0, |word| word.len())..];
        }
        if eq_ci(s, "glass") {
            let first = K::WORTHLESS_WHITE_GLASS.obj_index().0;
            let kinds = K::WORTHLESS_VIOLET_GLASS.obj_index().0 - first + 1;
            let typ = ObjIdx(first + self.rn2(kinds.into()) as u16);
            d.typ = Some(typ);
            return Some(Goto::Typfnd);
        }
        let canonical = [b"worthless piece of ", s].concat();
        d.text.put(d.bp, &canonical);
        None
    }

    /// C `readobjnam_postparse3(d)`: the lookups, in C's order.
    // C: objnam.c readobjnam_postparse3
    pub(super) fn readobjnam_postparse3(&mut self, d: &mut WishData) -> Goto {
        if let (None, Some(actualn)) = (d.oclass, d.actualn) {
            let actualn = d.text.at(actualn);
            let gems = K::DILITHIUM_CRYSTAL.obj_index().0..=K::JADE.obj_index().0;
            let is_it = |&i: &ObjIdx| {
                let zn = self.type_view(i).actual;
                zn.is_some_and(|zn| eq_ci(actualn, &zn))
            };
            if let Some(gem) = gems.map(ObjIdx).find(is_it) {
                d.typ = Some(gem);
                return Goto::Typfnd;
            }
            // else a tin wand would do
            if eq_ci(actualn, "tin") {
                return d.found(K::TIN);
            }
        }
        d.typ = self.by_names(d);
        if d.typ.is_some() {
            return Goto::Typfnd;
        }
        if let Some(actualn) = d.actualn.map(|p| d.text.at(p)) {
            let item = JAPANESE_ITEMS.iter().find(|(_, name)| eq_ci(actualn, name));
            if let Some(&(otyp, _)) = item {
                return d.found(otyp);
            }
        }
        // "plate armor" lost its "armor": try "plate mail"
        if d.oclass == Some(ItemClass::Armor) && strstri(d.bp(), "mail").is_none() {
            let end = d.text.eos(d.bp);
            d.text.put(end, b" mail");
            return Goto::Retry;
        }
        if eq_ci(d.bp(), "spinach") {
            d.contents = TinContents::Spinach;
            return d.found(K::TIN);
        }
        if d.fruit(&fruitname(false)) {
            return d.found(K::SLIME_MOLD);
        }
        if let (None, Some(actualn)) = (d.oclass, d.actualn) {
            // Perhaps it's an artifact specified by name, not type; without
            // one the wish's own name is lost
            let name = String::from_utf8_lossy(d.text.at(actualn)).into_owned();
            let artifact = self.artifact_name(&name);
            d.name = artifact.is_some().then_some(actualn);
            if let Some(a) = artifact {
                return d.found(a.base);
            }
        }
        if let Some(class) = d.oclass {
            let same = |(sp, otyp): &&(&str, K)| {
                self.objects.row(otyp.obj_index()).class == class && wishymatch(d.bp(), sp, true)
            };
            if let Some(&(_, otyp)) = SPELLINGS.iter().find(same) {
                return d.found(otyp);
            }
        }
        Goto::Wiztrap
    }

    /// The four lookups of C `readobjnam_postparse3`: the name, the look, the
    /// name after "called", and the whole line.
    // C: objnam.c readobjnam_postparse3
    fn by_names(&mut self, d: &WishData) -> Option<ObjIdx> {
        let dn = d.dn.filter(|_| d.dn != d.actualn);
        let origbp = Some(d.origbp).filter(|_| Some(d.origbp) != d.actualn);
        [d.actualn, dn, d.un, origbp]
            .into_iter()
            .flatten()
            .find_map(|name| self.by_namedesc(d.text.at(name), d.oclass, 1))
    }

    /// C `rnd_otyp_by_namedesc(name, oclass, xtra_prob)`: a type that `name`
    /// means by its real name, this game's look or the name the hero gave it.
    /// Several share the chance by their own probability plus `xtra_prob`,
    /// which also lets in the types that are never made at random.
    // C: objnam.c rnd_otyp_by_namedesc
    pub fn rnd_otyp_by_namedesc(
        &mut self,
        name: &str,
        class: Option<ItemClass>,
        xtra_prob: i32,
    ) -> Option<ObjIdx> {
        self.by_namedesc(name.as_bytes(), class, xtra_prob)
    }

    /// [`Self::rnd_otyp_by_namedesc`] by bytes.
    pub(super) fn by_namedesc(
        &mut self,
        name: &[u8],
        class: Option<ItemClass>,
        xtra_prob: i32,
    ) -> Option<ObjIdx> {
        if name.is_empty() {
            return None;
        }
        let of_class = |&i: &ObjIdx| class.is_none_or(|c| self.objects.row(i).class == c);
        let valid = |&i: &ObjIdx| self.means(name, i);
        let validobjs: Vec<ObjIdx> = (self.objects.indices())
            .filter(of_class)
            .filter(valid)
            .collect();
        let chance = |w: &Self, i: ObjIdx| i32::from(w.oc_prob_at(i)) + xtra_prob;
        let maxprob: i32 = validobjs.iter().map(|&i| chance(self, i)).sum();
        if maxprob <= 0 {
            return None;
        }
        let mut prob = self.rn2(maxprob as u32) as i32;
        let chosen = validobjs.iter().find(|&&i| {
            prob -= chance(self, i);
            prob < 0
        });
        chosen.or(validobjs.last()).copied()
    }

    /// Whether `name` means the type at `i`. "foo" also means "bar of foo",
    /// but "opening" no Bell of Opening, and a pudding's name no glob of it.
    /// The looks that belong to no type mean nothing. The slime mold's row is
    /// named "fruit" while a game runs: "slime mold" is only the hero's fruit.
    // C: objnam.c rnd_otyp_by_namedesc
    // C: options.c initoptions_finish
    fn means(&self, name: &[u8], i: ObjIdx) -> bool {
        let real = if i == K::SLIME_MOLD.obj_index() {
            Some("fruit".into())
        } else {
            self.type_view(i).actual
        };
        let Some(real) = real else {
            return false;
        };
        let check_of = strstri(name, " of ").is_none();
        let after_of = |zn: &str| {
            let of = strstri(zn.as_bytes(), " of ").filter(|_| check_of);
            of.is_some_and(|of| wishymatch(name, &zn[of + 4..], false))
        };
        let globs = K::GLOB_OF_GRAY_OOZE.obj_index()..=K::GLOB_OF_BLACK_PUDDING.obj_index();
        let whole_only = i == K::BELL_OF_OPENING.obj_index() || globs.contains(&i);
        wishymatch(name, &real, true)
            || (!whole_only && after_of(&real))
            || (self.oc_descr_at(i)).is_some_and(|d| wishymatch(name, d, false) || after_of(d))
            || (self.oc_uname_at(i)).is_some_and(|uname| wishymatch(name, uname, false))
    }

    /// C `rnd_otyp_by_wpnskill(skill)`: a weapon of the skill, each as likely.
    // C: objnam.c rnd_otyp_by_wpnskill
    pub(super) fn rnd_otyp_by_wpnskill(&mut self, skill: Skill) -> Option<ObjIdx> {
        let of_skill = |&i: &ObjIdx| {
            let oc_skill = i.kind().and_then(item_skill_id);
            self.objects.row(i).class == ItemClass::Weapon && oc_skill == Some((skill, false))
        };
        let weapons: Vec<ObjIdx> = ObjIdx::all().filter(of_skill).collect();
        if weapons.is_empty() {
            return None;
        }
        let nth = self.rn2(weapons.len() as u32);
        weapons.get(nth as usize).copied()
    }

    /// C `shiny_obj(oclass)`: a type of the class that looks shiny.
    // C: objnam.c shiny_obj
    pub fn shiny_obj(&mut self, class: ItemClass) -> Option<ObjIdx> {
        self.rnd_otyp_by_namedesc("shiny", Some(class), 0)
    }
}

impl WishData {
    /// Whether the line, without what C lets a fruit have before its name,
    /// is the fruit `fname` (C `gf.ffruit`, which holds one fruit here). Not
    /// modelled: named fruits and the fruits of bones (M8).
    // C: objnam.c readobjnam_postparse3
    pub(super) fn fruit(&mut self, fname: &str) -> bool {
        let (mut cntf, mut blessedf, mut iscursedf) = (0, false, false);
        let (mut uncursedf, mut halfeatenf) = (false, false);
        let mut fp = &self.fruitbuf[..];
        loop {
            let word = |words: &[&str]| {
                let word = words.iter().find(|word| starts_ci(fp, word));
                word.map(|word| word.len())
            };
            let len = if let Some(len) = word(&["an ", "a "]) {
                cntf = 1;
                len
            } else if cntf == 0 && digits(fp) > 0 {
                cntf = atoi(fp);
                digits(fp) + spaces(&fp[digits(fp)..])
            } else if let Some(len) = word(&["blessed "]) {
                blessedf = true;
                len
            } else if let Some(len) = word(&["cursed "]) {
                iscursedf = true;
                len
            } else if let Some(len) = word(&["uncursed "]) {
                uncursedf = true;
                len
            } else if let Some(len) = word(&["partly eaten ", "partially eaten "]) {
                halfeatenf = true;
                len
            } else {
                break;
            };
            fp = &fp[len..];
        }
        // the letter case counts: two fruits may differ in it alone
        let unsaid = if fp == fname.as_bytes() {
            0
        } else if fp == makesingular(fname).as_bytes() {
            1
        } else if fp == makeplural(fname).as_bytes() {
            2
        } else {
            return false;
        };
        self.cnt = if cntf == 0 { unsaid } else { cntf };
        (self.blessed, self.iscursed) = (blessedf, iscursedf);
        (self.uncursed, self.halfeaten) = (uncursedf, halfeatenf);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The hero's fruit is a slime mold until fruits can be named (M8); the
    /// loop takes any name.
    #[test]
    fn a_fruit_takes_its_own_prefixes() {
        let mut d = WishData::new("2 blessed partly eaten kiwis");
        assert!(d.fruit("kiwi"));
        assert_eq!((d.cnt, d.blessed, d.halfeaten), (2, true, true));
        let mut d = WishData::new("uncursed kiwis");
        assert!(d.fruit("kiwi") && d.uncursed);
        assert_eq!(d.cnt, 2);
        assert!(!WishData::new("Kiwi").fruit("kiwi"), "the case counts");
    }
}
