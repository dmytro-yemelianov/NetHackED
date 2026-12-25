//! The rest of what a wish says of its object: the species, the curse, the
//! damage, the lock, the name and the bites taken (objnam.c `readobjnam`,
//! card Q2).

use nethacked_data::ObjIdx;
use nethacked_data::{item_skill_id, ItemKindId as K, MonsterSound, MonsterSpeciesId as M};
use nethacked_i18n::grammar::cap_the;
use nethacked_types::generated::grammar::SIR_TERRY_NOVELS;
use nethacked_types::{Buc, ItemClass, ONAME_WISH};

use super::make::Making;
use super::TinContents;
use crate::mkobj::species::{Mndx, TinForce};
use crate::object_timers::{ObjectTimerKind, ObjectTimerTarget};
use crate::were::counter_were;
use crate::world::SimulationWorld;

/// C `WT_IRON_BALL_INCR` (weight.h).
pub(crate) const WT_IRON_BALL_INCR: u32 = 160;

impl SimulationWorld {
    /// All that follows the species. `false`: the artifact is denied her.
    // C: objnam.c readobjnam
    pub(super) fn wished_state(&mut self, w: &Making) -> bool {
        self.wished_curse(w);
        self.wished_damage(w);
        self.wished_recharge_and_poison(w);
        self.wished_contents(w);
        self.wished_lock(w);
        let class = w.oclass;
        let item = &mut self.arena.items[w.otmp];
        if w.d.isgreased {
            item.obj.greased = true;
        }
        if w.d.isdiluted && class == ItemClass::Potion {
            item.obj.odiluted = w.typ != Some(K::POT_WATER);
        }
        if let Some(variety) = w.d.tvariety.filter(|_| w.typ == Some(K::TIN)) {
            if self.rn2(4) != 0 || w.wizard {
                self.set_tin_variety(w.otmp, TinForce::Variety(variety));
            }
        }
        self.wished_name(w);
        if self.permapoisoned(w.otmp) {
            self.arena.items[w.otmp].poisoned = true;
        }
        // more wishing abuse: don't allow wishing for certain artifacts, and
        // charge them for the wish anyway!
        let denied = self.is_quest_artifact(w.otmp)
            || (self.arena.items[w.otmp].artifact_id.is_some() && {
                let nartifact_exist = self.arena.artiexist.len() as u32;
                self.rn2(nartifact_exist) > 1
            });
        if denied && !w.wizard {
            if let Some(art) = self.arena.items[w.otmp].artifact_id.clone() {
                self.arena.artiexist.remove(&art);
            }
            self.obfree(w.otmp);
            return false;
        }
        if w.d.halfeaten && class == ItemClass::Food {
            let nut = self.obj_nutrition(w.otmp);
            if nut > 1 {
                // C consume_oeaten(otmp, 1): half is gone
                self.arena.items[w.otmp].obj.oeaten = nut >> 1;
            }
        }
        self.set_own_weight(w.otmp);
        if w.d.very != 0 && w.typ == Some(K::HEAVY_IRON_BALL) {
            self.arena.items[w.otmp].weight += WT_IRON_BALL_INCR;
        }
        true
    }

    /// The species of a tin, corpse, egg, figurine or statue, or the dragon
    /// of a scale mail.
    // C: objnam.c readobjnam
    pub(super) fn wished_monster(&mut self, w: &Making) {
        let Some(m) = w.d.mntmp else {
            return;
        };
        let m = if m == M::LONG_WORM_TAIL {
            M::LONG_WORM
        } else {
            m
        };
        let Some(mut mndx) = self.species_index(m) else {
            return;
        };
        // a werecreature leaves no corpse in beast form: the human one's
        if w.typ != Some(K::FIGURINE) && self.mv_no_corpse(mndx) {
            let human = counter_were(m).and_then(|human| self.species_index(human));
            mndx = human.unwrap_or(mndx);
        }
        let def = &self.ruleset.monsters[mndx];
        let common = !def.is_unique || w.wizard;
        match w.typ {
            Some(K::TIN) => {
                let food = def.corpse_nutrition != 0;
                if self.dead_species(mndx, false) {
                    self.put_corpsenm(w.otmp, None); // it's empty
                } else if common && !self.mv_no_corpse(mndx) && food {
                    self.put_corpsenm(w.otmp, Some(mndx));
                }
            }
            Some(K::CORPSE) => self.wished_corpse(w, mndx, common),
            Some(K::EGG) => {
                let hatched = self.can_be_hatched(mndx);
                self.set_corpsenm(w.otmp, hatched, self.birthplace());
            }
            Some(K::FIGURINE) => {
                let human = def.is_human && !nethacked_data::mondata::is_were(def);
                if !def.is_unique && !human && def.id != Some(M::MAIL_DAEMON) {
                    self.put_corpsenm(w.otmp, Some(mndx));
                }
            }
            Some(K::STATUE) => {
                self.put_corpsenm(w.otmp, Some(mndx));
                if self.verysmall(mndx) {
                    self.delete_contents(w.otmp); // no spellbook
                }
            }
            Some(K::SCALE_MAIL) => self.wished_dragon_mail(w, m),
            _ => {}
        }
    }

    /// The corpse, which may be on its way to rise as a zombie.
    // C: objnam.c readobjnam
    fn wished_corpse(&mut self, w: &Making, mut mndx: Mndx, common: bool) {
        if common && !self.mv_no_corpse(mndx) {
            let def = &self.ruleset.monsters[mndx];
            if def.msound == MonsterSound::Guardian {
                let role = def.id.and_then(guarded_role);
                let role = role.and_then(|m| self.species_index(m));
                mndx = role.unwrap_or(mndx);
            }
            self.set_corpsenm(w.otmp, Some(mndx), self.birthplace());
        }
        let zombie = crate::monmove::aggress::zombie_form(&self.ruleset.monsters[mndx]);
        if w.d.zombify && zombie.is_some() {
            let when = self.rn1(5, 10) as u64;
            let body = ObjectTimerTarget::Active(w.otmp);
            self.start_object_timer(body, ObjectTimerKind::ZombifyMon, when)
                .expect("a wished corpse's deadline fits the world clock");
        }
    }

    /// Dragon mail, by the order of the objects and of the dragons.
    // C: objnam.c readobjnam
    fn wished_dragon_mail(&mut self, w: &Making, m: M) {
        if !(M::GRAY_DRAGON.0..=M::YELLOW_DRAGON.0).contains(&m.0) {
            return;
        }
        let nth = m.0 - M::GRAY_DRAGON.0;
        let mail = ObjIdx(K::GRAY_DRAGON_SCALE_MAIL.obj_index().0 + nth);
        if let Some(mail) = mail.kind() {
            self.set_otyp(w.otmp, mail);
        }
    }

    /// Blessed, uncursed or cursed as asked; with bad Luck always cursed. A
    /// negative enchantment is cursed unless the wish says otherwise.
    // C: objnam.c readobjnam
    fn wished_curse(&mut self, w: &Making) {
        let d = &w.d;
        let unlucky = self.luck() < 0 && !w.wizard;
        if d.iscursed {
            self.curse(w.otmp);
        } else if d.uncursed || d.blessed {
            self.arena.items[w.otmp].buc = match d.uncursed {
                _ if unlucky => Buc::Cursed,
                true => Buc::Uncursed,
                false => Buc::Blessed,
            };
        } else if d.spesgn < 0 {
            self.curse(w.otmp);
        }
    }

    /// No damage but what the wish says and the object can have; proofing
    /// needs no bad Luck, and may come with damage.
    // C: objnam.c readobjnam
    fn wished_damage(&mut self, w: &Making) {
        let otyp = self.otyp(w.otmp);
        if !self.erosion_matters(w.oclass, otyp) {
            return;
        }
        let damage = self.damageable(w.oclass, otyp);
        let lucky = self.luck() >= 0 || w.wizard;
        let d = &w.d;
        let item = &mut self.arena.items[w.otmp];
        item.erosion = if damage.first() { d.eroded as u8 } else { 0 };
        item.obj.oeroded2 = if damage.second() { d.eroded2 as u8 } else { 0 };
        if d.erodeproof && (damage.any() || otyp == Some(K::CRYSKNIFE)) {
            item.proofed = lucky;
        }
    }

    /// A wand's recharges, all used up for the wand of wishing; poison on a
    /// weapon that takes it, and food as old as can be in its place.
    // C: objnam.c readobjnam
    fn wished_recharge_and_poison(&mut self, w: &Making) {
        if w.oclass == ItemClass::Wand {
            let wishing = w.typ == Some(K::WAN_WISHING) && !w.wizard;
            let recharged = if wishing { 1 } else { w.d.rechrg };
            self.arena.items[w.otmp].recharged = recharged as u8;
        }
        if !w.d.ispoisoned {
            return;
        }
        let skill = w.typ.and_then(item_skill_id);
        let moves = self.scheduler.turn;
        if self.is_poisonable(&self.arena.items[w.otmp], skill) {
            self.arena.items[w.otmp].poisoned = self.luck() >= 0;
        } else if w.oclass == ItemClass::Food {
            let item = &mut self.arena.items[w.otmp];
            item.obj.age = 1;
            if item.is_corpse() {
                item.corpse_age = moves.saturating_sub(1) as u32; // moves - age
            }
        }
    }

    /// "trapped" and "untrapped", and "empty" of anything but a tin.
    // C: objnam.c readobjnam
    fn wished_contents(&mut self, w: &Making) {
        let boxes = matches!(w.typ, Some(K::LARGE_BOX | K::CHEST));
        if w.d.trapped != 0 && (boxes || w.typ == Some(K::TIN)) {
            self.arena.items[w.otmp].trapped = w.d.trapped == 1;
        }
        if w.d.contents != TinContents::Empty {
            return;
        }
        if matches!(w.typ, Some(K::BAG_OF_TRICKS | K::HORN_OF_PLENTY)) {
            let item = &mut self.arena.items[w.otmp];
            item.enchantment = item.enchantment.min(0);
        } else {
            self.delete_contents(w.otmp);
        }
    }

    /// The lock of a chest or a large box; a broken one has no trap.
    // C: objnam.c readobjnam
    fn wished_lock(&mut self, w: &Making) {
        if !matches!(w.typ, Some(K::LARGE_BOX | K::CHEST)) {
            return;
        }
        let d = &w.d;
        let item = &mut self.arena.items[w.otmp];
        if d.locked || d.unlocked || d.broken {
            item.locked = d.locked;
            item.obj.obroken = d.broken && !d.locked && !d.unlocked;
        }
        if item.obj.obroken {
            item.trapped = false;
        }
    }

    /// The object's own name; a novel's is one of its titles, and an
    /// artifact's makes it one, which the conduct counts even in vain.
    // C: objnam.c readobjnam
    fn wished_name(&mut self, w: &Making) {
        let Some(name) = w.d.named() else {
            return;
        };
        // an artifact name might need capitalization fixing
        let artifact = self.artifact_name(&name).filter(|a| Some(a.base) == w.typ);
        let name = match w.typ {
            // a title that is none leaves the one the book has
            Some(K::SPE_NOVEL) => match lookup_novel(&name) {
                Some(title) => title.to_owned(),
                None => return,
            },
            _ => artifact.as_ref().map_or(name, |a| self.artiname(a)),
        };
        self.oname_as(w.otmp, &name, ONAME_WISH, &mut Vec::new());
        if self.arena.items[w.otmp].artifact_id.is_some() || artifact.is_some() {
            self.arena.items[w.otmp].quantity = 1;
            self.conducts.wisharti += 1;
        }
    }
}

/// The role a quest guardian belongs to (C `genus(mndx, 1)`).
fn guarded_role(guardian: M) -> Option<M> {
    Some(match guardian {
        M::STUDENT => M::ARCHEOLOGIST,
        M::CHIEFTAIN => M::BARBARIAN,
        M::NEANDERTHAL => M::CAVE_DWELLER,
        M::ATTENDANT => M::HEALER,
        M::PAGE => M::KNIGHT,
        M::ABBOT => M::MONK,
        M::ACOLYTE => M::CLERIC,
        M::HUNTER => M::RANGER,
        M::THUG => M::ROGUE,
        M::ROSHI => M::SAMURAI,
        M::GUIDE => M::TOURIST,
        M::APPRENTICE => M::WIZARD,
        M::WARRIOR => M::VALKYRIE,
        _ => return None,
    })
}

/// The title `lookname` means, without its article or in another spelling
/// (C `lookup_novel`).
// C: do_name.c lookup_novel
fn lookup_novel(lookname: &str) -> Option<&'static str> {
    let is = |name: &str, title: &str| name.eq_ignore_ascii_case(title);
    let the = cap_the(lookname);
    // C: do_name.c NVL_COLOUR_OF_MAGIC
    let lookname = match () {
        () if is(&the, "The Color of Magic") => SIR_TERRY_NOVELS[0],
        () if is(lookname, "Sorcery") => SIR_TERRY_NOVELS[4],
        () if is(lookname, "Masquerade") => SIR_TERRY_NOVELS[17],
        () if is(&the, "The Amazing Maurice") => SIR_TERRY_NOVELS[27],
        () if is(lookname, "Thud") => SIR_TERRY_NOVELS[33],
        () => lookname,
    };
    let the = cap_the(lookname);
    let mut titles = SIR_TERRY_NOVELS.iter().copied();
    titles.find(|title| is(lookname, title) || is(&the, title))
}
