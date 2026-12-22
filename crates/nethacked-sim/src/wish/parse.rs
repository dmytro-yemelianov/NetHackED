//! `readobjnam` up to its label `typfnd`, and the names it takes apart before
//! it looks any up (objnam.c `readobjnam`, `readobjnam_postparse1`).

use nethacked_data::object_tables::{O_RANGES, SPELLINGS, WRP, WRPSYM};
use nethacked_data::symbols::OBJECT_CLASS_SYMS;
use nethacked_data::{pmname, ItemKindId as K, MonGender, MonsterSpeciesId as M, ObjIdx, Skill};
use nethacked_i18n::grammar::makesingular;
use nethacked_types::ItemClass;

use super::names::{name_to_mon, name_to_monplus, tin_variety_txt, wishymatch};
use super::text::{ends_ci, eq_ci, starts_ci, strstri};
use super::{Parsed, TinContents, WishData};
use crate::world::SimulationWorld;

/// Where C's `readobjnam` goes on: the numbers its `readobjnam_postparse*`
/// return, as their labels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Goto {
    /// `retry`: read what is left for a group of types, a gem or glass.
    Retry,
    /// `srch`: look the names up.
    Srch,
    /// `wiztrap`: no type was found.
    Wiztrap,
    /// `any`: a random object, of the class if there is one.
    Any,
    /// `typfnd`: the type is found.
    Typfnd,
    /// `return otmp`, gold.
    Gold,
    /// `return otmp`, a null one.
    Null,
}

impl SimulationWorld {
    /// C `readobjnam(bp, no_wish)` up to its label `typfnd`: what the wish
    /// `text` asks for, with C's draws. An empty text is C's null one, a
    /// random object. `wizard` is C's debug mode, only for a replay.
    // C: objnam.c readobjnam
    pub fn parse_wish_text(&mut self, text: &str, wizard: bool) -> Parsed {
        let mut d = WishData::new(text);
        if ["nothing", "nil", "none"]
            .iter()
            .any(|no| eq_ci(d.bp(), no))
        {
            return Parsed::Nothing;
        }
        if self.readobjnam_preparse(&mut d, wizard) {
            return self.any_of_class(d);
        }
        if d.cnt == 0 {
            d.cnt = 1; // 2 if the name turns out to be a plural
        }
        d.readobjnam_parse_charges();
        let mut goto = self.readobjnam_postparse1(&mut d, wizard);
        loop {
            goto = match goto {
                Goto::Retry => self.readobjnam_postparse2(&mut d),
                Goto::Srch => self.readobjnam_postparse3(&mut d),
                Goto::Wiztrap => return self.no_type_found(d),
                Goto::Any => return self.any_of_class(d),
                Goto::Typfnd => return Parsed::Type(d),
                Goto::Gold => return Parsed::Gold(d),
                Goto::Null => return Parsed::NoMatch,
            }
        }
    }

    /// C `readobjnam` at its label `wiztrap`: the two weapon groups that have
    /// no range of types, then a random object of the class.
    // C: objnam.c readobjnam
    fn no_type_found(&mut self, mut d: WishData) -> Parsed {
        // not modelled: wizterrainwish, the traps and terrain of debug mode
        if d.oclass.is_some() {
            return self.any_of_class(d);
        }
        let skill = match d.bp() {
            bp if starts_ci(bp, "polearm") => Skill::Polearms,
            bp if starts_ci(bp, "hammer") => Skill::Hammer,
            _ => return Parsed::NoMatch,
        };
        d.typ = self.rnd_otyp_by_wpnskill(skill);
        match d.typ {
            Some(_) => Parsed::Type(d),
            None => Parsed::NoMatch,
        }
    }

    /// C `readobjnam` at its label `any`.
    // C: objnam.c readobjnam
    fn any_of_class(&mut self, mut d: WishData) -> Parsed {
        if d.oclass.is_none() {
            d.oclass = Some(WRPSYM[self.rn2(WRPSYM.len() as u32) as usize]);
        }
        Parsed::Any(d)
    }

    /// C `readobjnam_postparse1(d)`: "named", "called" and "labeled", the
    /// monster in the name, the singular, and what is no type's own name.
    // C: objnam.c readobjnam_postparse1
    fn readobjnam_postparse1(&mut self, d: &mut WishData, wizard: bool) -> Goto {
        let found = d
            .names_given()
            .or_else(|| self.amulet_of_yendor(d))
            .or_else(|| self.glob(d))
            .or_else(|| d.of_a_monster());
        if let Some(goto) = found {
            return goto;
        }
        d.monster_first();
        d.make_singular();
        d.other_name()
            .or_else(|| d.kind_of_item())
            .or_else(|| d.gold(wizard))
            .or_else(|| d.class_symbol(wizard))
            .or_else(|| self.class_word(d))
            .or_else(|| d.trap_object(wizard))
            .unwrap_or(Goto::Retry)
    }

    /// The Amulet of Yendor: the real one's name is the look of the fake one,
    /// so only "fake" or a piece of its full name means the fake.
    // C: objnam.c readobjnam_postparse1
    fn amulet_of_yendor(&self, d: &mut WishData) -> Option<Goto> {
        let look = self.oc_descr(K::AMULET_OF_YENDOR)?;
        let p = strstri(d.bp(), look)?;
        if p > 0 && d.bp()[p - 1] != b' ' {
            return None;
        }
        let mut s = d.bp;
        for word in ["cheap ", "plastic ", "imitation "] {
            if starts_ci(d.text.at(s), word) {
                d.fake = true;
                s += word.len();
            }
        }
        d.real = !d.fake;
        Some(d.found(if d.real {
            K::AMULET_OF_YENDOR
        } else {
            K::FAKE_AMULET_OF_YENDOR
        }))
    }

    /// "pair of ", then "glob", "gray ooze glob" and "glob of gray ooze" in
    /// C's spelling. A monster that leaves no glob fails at the lookup.
    // C: objnam.c readobjnam_postparse1
    fn glob(&mut self, d: &mut WishData) -> Option<Goto> {
        d.pair_of();
        let bp = d.bp();
        let of = strstri(bp, "glob of ").or_else(|| strstri(bp, "globs of "));
        let glob = ["glob", "globs"].iter().any(|g| eq_ci(bp, g))
            || [" glob", " globs"].iter().any(|g| ends_ci(bp, g));
        let name = match of {
            _ if glob => bp,
            Some(p) => &bp[p + strstri(&bp[p..], " of ")? + 4..],
            None => return None,
        };
        let species = name_to_mon(name, &mut None).unwrap_or_else(|| {
            let kinds = M::BLACK_PUDDING.0 - M::GRAY_OOZE.0;
            M(self.rn1(kinds.into(), M::GRAY_OOZE.0.into()) as u16)
        });
        if d.cnt < 2 && strstri(d.bp(), "globs").is_some() {
            d.cnt = 2; // the weight, not the number: a glob is always one
        }
        let globbuf = format!("glob of {}", pmname(species, MonGender::Neutral));
        d.bp = d.text.apart(globbuf.as_bytes());
        d.oclass = Some(ItemClass::Food);
        (d.actualn, d.dn) = (Some(d.bp), None);
        Some(Goto::Srch)
    }

    /// The class word before or after the name: "scroll of foo", "foo
    /// scroll". It goes, except an amulet's, whose names hold it.
    // C: objnam.c readobjnam_postparse1
    fn class_word(&mut self, d: &mut WishData) -> Option<Goto> {
        /// Names that only look as if they began or ended in a class word.
        const NO_CLASS: [&str; 10] = [
            "enchant ",
            "destroy ",
            "detect food",
            "food detection",
            "ring mail",
            "studded leather armor",
            "leather armor",
            "tooled horn",
            "food ration",
            "meat ring",
        ];
        if NO_CLASS.iter().any(|name| starts_ci(d.bp(), name)) {
            return None;
        }
        for (word, &class) in WRP.iter().zip(WRPSYM) {
            if starts_ci(d.bp(), word) {
                d.oclass = Some(class);
                if class == ItemClass::Amulet {
                    d.actualn = Some(d.bp);
                    return Some(Goto::Srch);
                }
                d.bp += word.len();
                if starts_ci(d.bp(), " of ") {
                    d.actualn = Some(d.bp + 4);
                }
                return Some(Goto::Srch);
            }
            if ends_ci(d.bp(), word) {
                d.oclass = Some(class);
                let head = d.bp().len() - word.len();
                let spaced = head > 0 && d.bp()[head - 1] == b' ';
                let head = head - usize::from(spaced);
                if class != ItemClass::Amulet {
                    d.text.cut(d.bp + head);
                } else if starts_ci(d.bp(), "versus poison ") {
                    return Some(d.found(K::AMULET_VERSUS_POISON));
                } else {
                    let look = d.bp()[..head].to_vec(); // "circular amulet"
                    d.typ = self.by_namedesc(&look, d.oclass, 0);
                    if d.typ.is_some() {
                        return Some(Goto::Typfnd);
                    }
                }
                (d.actualn, d.dn) = (Some(d.bp), Some(d.bp));
                return Some(Goto::Srch);
            }
        }
        None
    }
}

impl WishData {
    /// C `goto typfnd` with `d->typ = otyp`.
    pub(super) fn found(&mut self, otyp: K) -> Goto {
        self.typ = Some(otyp.obj_index());
        Goto::Typfnd
    }

    /// Cuts the text at `word`; what follows the word is returned.
    fn cut_at(&mut self, word: &str) -> Option<usize> {
        let p = self.bp + strstri(self.bp(), word)?;
        self.text.cut(p);
        Some(p + word.len())
    }

    /// " named ", " called ", " labeled " and " of spinach". "shield called
    /// reflection" looks for a shield of that name, not for a plain shield.
    // C: objnam.c readobjnam_postparse1
    fn names_given(&mut self) -> Option<Goto> {
        if let Some(name) = self.cut_at(" named ") {
            self.name = Some(name);
        }
        if let Some(un) = self.cut_at(" called ") {
            self.un = Some(un);
            if let Some(range) = O_RANGES.iter().find(|r| eq_ci(self.bp(), r.name)) {
                self.oclass = Some(range.oclass);
                return Some(Goto::Srch);
            }
        }
        let dn = self.cut_at(" labeled ");
        if let Some(dn) = dn.or_else(|| self.cut_at(" labelled ")) {
            self.dn = Some(dn);
        }
        if self.cut_at(" of spinach").is_some() {
            self.contents = TinContents::Spinach;
        }
        None
    }

    /// Skips "pair of ", "pairs of ", "set of " and "sets of ". A pair is two
    /// of a thing; boots, gloves and lenses do not stack, so theirs is one.
    // C: objnam.c readobjnam_postparse1
    fn pair_of(&mut self) {
        let words = ["pair of ", "pairs of ", "set of ", "sets of "];
        let Some(word) = words.iter().find(|word| starts_ci(self.bp(), word)) else {
            return;
        };
        self.bp += word.len();
        if *word == "pair of " || (*word == "pairs of " && self.cnt > 1) {
            self.cnt = self.cnt.wrapping_mul(2);
        }
    }

    /// "tin of french fried kobold meat", "figurine of an orc": the monster after
    /// "of". Names that hold an "of" of their own are left alone ("wand of
    /// death", "gauntlets of ogre power").
    // C: objnam.c readobjnam_postparse1
    fn of_a_monster(&mut self) -> Option<Goto> {
        let own_of = ["wand ", "spellbook ", "gauntlets ", "gloves ", "finger "];
        if own_of.iter().any(|w| strstri(self.bp(), w).is_some()) {
            return None;
        }
        if let Some(p) = strstri(self.bp(), "tin of ") {
            let inside = self.text.at(self.bp + p + 7);
            if eq_ci(inside, "spinach") {
                self.contents = TinContents::Spinach;
                self.mntmp = None;
            } else {
                let (len, variety) = tin_variety_txt(inside);
                self.tvariety = variety;
                self.mntmp = name_to_mon(&inside[len..], &mut self.mgend);
            }
            return Some(self.found(K::TIN));
        }
        let p = self.bp + strstri(self.bp(), " of ")?;
        self.mntmp = name_to_mon(self.text.at(p + 4), &mut self.mgend);
        if self.mntmp.is_some() {
            self.text.cut(p);
        }
        None
    }

    /// The monster a name starts with: "red dragon scale mail", "yeti
    /// corpse". A name that is all monster stays.
    // C: objnam.c readobjnam_postparse1
    fn monster_first(&mut self) {
        /// Not the monsters "samurai", "wizard" and "Death", nor the rank
        /// titles "master", "ninja" and "mage".
        const NO_MONSTER: [&str; 6] = [
            "samurai sword",
            "wizard lock",
            "death wand",
            "master key",
            "ninja-to",
            "magenta",
        ];
        let no_monster = NO_MONSTER.iter().any(|name| starts_ci(self.bp(), name));
        if no_monster || self.mntmp.is_some() || self.bp().len() <= 2 {
            return;
        }
        let found = name_to_monplus(self.text.at(self.bp), &mut self.mgend);
        let Some((species, len)) = found else {
            return;
        };
        self.mntmp = Some(species);
        let obp = self.bp;
        self.bp += len;
        let rest = self.bp();
        if rest.first() == Some(&b' ') {
            self.bp += 1;
        } else if starts_ci(rest, "s ") || starts_ci(self.text.at(self.bp - 1), "s' ") {
            self.bp += 2;
        } else if starts_ci(rest, "es ") || starts_ci(rest, "'s ") {
            self.bp += 3;
        } else if rest.is_empty()
            && (self.actualn, self.dn, self.un) == (None, None, None)
            && self.oclass.is_none()
        {
            // no referent: they do not mean a monster
            self.bp = obp;
            self.mntmp = None;
        }
    }

    /// The name in the singular; a plural with no count is two. "tricks" is a
    /// bag's, and "clothes" must not give a cloth spellbook.
    // C: objnam.c readobjnam_postparse1
    fn make_singular(&mut self) {
        let bp = self.bp();
        if bp.is_empty() || eq_ci(bp, "tricks") || eq_ci(bp, "clothes") {
            return;
        }
        // a name cut inside a letter has no plural
        let Ok(name) = std::str::from_utf8(bp) else {
            return;
        };
        let sng = makesingular(name);
        if sng != name {
            if self.cnt == 1 {
                self.cnt = 2;
            }
            self.text.put(self.bp, sng.as_bytes());
        }
    }

    /// C's table of other spellings, then "grey spellbook" and "armour".
    // C: objnam.c readobjnam_postparse1
    fn other_name(&mut self) -> Option<Goto> {
        let same = |(sp, _): &&(&str, K)| wishymatch(self.bp(), sp, true);
        if let Some(&(_, otyp)) = SPELLINGS.iter().find(same) {
            return Some(self.found(otyp));
        }
        if starts_ci(self.bp(), "grey spell") {
            let rest = [b"a", &self.bp()[3..]].concat();
            self.text.put(self.bp + 2, &rest);
        }
        if let Some(p) = strstri(self.bp(), "armour") {
            let rest = self.bp()[p + 5..].to_vec();
            self.text.put(self.bp + p + 4, &rest);
        }
        None
    }

    /// Names that are no type's own: the scales of a dragon (C has both in
    /// one order), holy water, a paperback, blank paper, and the fruit that
    /// is also a color.
    // C: objnam.c readobjnam_postparse1
    fn kind_of_item(&mut self) -> Option<Goto> {
        let dragon = self.mntmp.map_or(0, |m| m.0);
        let bp = self.bp();
        let otyp =
            if eq_ci(bp, "scales") && (M::GRAY_DRAGON.0..=M::YELLOW_DRAGON.0).contains(&dragon) {
                let first = K::GRAY_DRAGON_SCALES.obj_index();
                self.typ = Some(ObjIdx(first.0 + dragon - M::GRAY_DRAGON.0));
                self.mntmp = None;
                return Some(Goto::Typfnd);
            } else if ends_ci(bp, "holy water") {
                // the prefix loop stops at "potion of unholy water"
                let unholy = ends_ci(&bp[..bp.len() - 10], "un");
                (self.iscursed, self.blessed) = (unholy, !unholy);
                self.uncursed = false;
                K::POT_WATER
            } else if starts_ci(bp, "paperback") {
                if bp.len() > 9 && !starts_ci(&bp[9..], " book") {
                    return Some(Goto::Null);
                }
                K::SPE_NOVEL
            } else if self.unlabeled && ends_ci(bp, "scroll") {
                K::SCR_BLANK_PAPER
            } else if self.unlabeled && ends_ci(bp, "spellbook") {
                K::SPE_BLANK_PAPER
            } else if ends_ci(bp, "orange") && self.mntmp.is_none() {
                K::ORANGE
            } else {
                return None;
            };
        Some(self.found(otyp))
    }

    /// Gold, at most 5000 pieces.
    // C: objnam.c readobjnam_postparse1
    fn gold(&mut self, wizard: bool) -> Option<Goto> {
        let bp = self.bp();
        let gold = ends_ci(bp, "gold piece")
            || ends_ci(bp, "zorkmid")
            || ["gold", "money", "coin"].iter().any(|word| eq_ci(bp, word))
            || bp.first() == Some(&(ItemClass::Coin.symbol() as u8));
        if !gold {
            return None;
        }
        self.cnt = self.cnt.clamp(1, if wizard { i32::MAX } else { 5000 });
        Some(Goto::Gold)
    }

    /// A class by its symbol alone: "/" is a wand.
    // C: objnam.c readobjnam_postparse1
    fn class_symbol(&mut self, wizard: bool) -> Option<Goto> {
        let &[symbol] = self.bp() else {
            return None;
        };
        let class = OBJECT_CLASS_SYMS
            .iter()
            .find(|row| row.symbol == char::from(symbol))?
            .class;
        if class == ItemClass::Illegal || (class == ItemClass::Venom && !wizard) {
            return None;
        }
        self.oclass = Some(class);
        Some(Goto::Any)
    }

    /// In debug mode, "untrapped bear trap" and "land mine object" are the
    /// objects; any other ending, or "trapped", is the armed trap.
    // C: objnam.c readobjnam_postparse1
    fn trap_object(&mut self, wizard: bool) -> Option<Goto> {
        if !wizard {
            return None;
        }
        let trap = [
            ("bear", "trap", K::BEARTRAP),
            ("land", "mine", K::LAND_MINE),
        ];
        let (_, second, otyp) = trap.iter().find(|t| starts_ci(self.bp(), t.0))?;
        let rest = &self.bp()[4..];
        let rest = rest.strip_prefix(b" ").unwrap_or(rest);
        if !starts_ci(rest, second) {
            return None;
        }
        let rest = &rest[4..];
        if self.trapped == 2 || eq_ci(rest, " object") {
            Some(self.found(*otyp))
        } else if self.trapped == 1 || !rest.is_empty() {
            // not modelled: the armed trap, by its `trapname`, for
            // wizterrainwish (M8)
            Some(Goto::Wiztrap)
        } else {
            None
        }
    }
}
