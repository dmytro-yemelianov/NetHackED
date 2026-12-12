//! The rest of what a wish says of its object: the species, the curse, the
//! damage, the lock, the name and the bites taken (objnam.c `readobjnam`,
//! card Q2).

use nethacked_data::ObjIdx;
use nethacked_data::{item_skill_id, ItemKindId as K, MonsterSound, MonsterSpeciesId as M};
use nethacked_i18n::grammar::cap_the;
use nethacked_types::generated::grammar::SIR_TERRY_NOVELS;
use nethacked_types::{Buc, ItemClass};

use super::make::Making;
use super::TinContents;
use crate::mkobj::species::{Mndx, TinForce};
use crate::world::SimulationWorld;

/// C `PL_PSIZ` (global.h), with the closing NUL: the longest name given.
const PL_PSIZ: usize = 63;
/// C `WT_IRON_BALL_INCR` (weight.h).
const WT_IRON_BALL_INCR: u32 = 160;

impl SimulationWorld {
    /// All that follows the species.
    // C: objnam.c readobjnam
    pub(super) fn wished_state(&mut self, w: &Making) {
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
        // not modelled: permapoisoned, and a quest artifact or, by a draw on
        // how many exist, any other that slips away: "For a moment, you feel
        // something in your hands, but it disappears!" (M7)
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
        if w.typ != Some(K::FIGURINE) && self.no_corpse(mndx) {
            let human = human_were(m).and_then(|human| self.species_index(human));
            mndx = human.unwrap_or(mndx);
        }
        let def = &self.ruleset.monsters[mndx];
        let common = !def.is_unique || w.wizard;
        match w.typ {
            Some(K::TIN) => {
                let food = def.corpse_nutrition != 0;
                if self.dead_species(mndx, false) {
                    self.put_corpsenm(w.otmp, None); // it's empty
                } else if common && !self.no_corpse(mndx) && food {
                    self.put_corpsenm(w.otmp, Some(mndx));
                }
            }
            Some(K::CORPSE) => self.wished_corpse(w, mndx, common),
            Some(K::EGG) => {
                let hatched = self.can_be_hatched(mndx);
                self.set_corpsenm(w.otmp, hatched, self.birthplace());
            }
            Some(K::FIGURINE) => {
                let human = def.is_human && !def.has_flag("were");
                if !def.is_unique && !human && def.id != Some(M::MAIL_DAEMON) {
                    self.put_corpsenm(w.otmp, Some(mndx));
                }
            }
            Some(K::STATUE) => {
                self.put_corpsenm(w.otmp, Some(mndx));
                if self.verysmall(mndx) {
                    self.delete_contents(w); // no spellbook
                }
            }
            Some(K::SCALE_MAIL) => self.wished_dragon_mail(w, m),
            _ => {}
        }
    }

    /// Not modelled: the timer of a corpse that rises as a zombie
    /// (`ZOMBIFY_MON`, M7).
    // C: objnam.c readobjnam
    fn wished_corpse(&mut self, w: &Making, mut mndx: Mndx, common: bool) {
        if common && !self.no_corpse(mndx) {
            let def = &self.ruleset.monsters[mndx];
            if def.msound == MonsterSound::Guardian {
                let role = def.id.and_then(guarded_role);
                let role = role.and_then(|m| self.species_index(m));
                mndx = role.unwrap_or(mndx);
            }
            self.set_corpsenm(w.otmp, Some(mndx), self.birthplace());
        }
        if w.d.zombify {
            // C tests zombie_form's NON_PM for true: any monster's corpse
            let _when = self.rn1(5, 10);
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
        let unlucky = self.player_luck < 0 && !w.wizard;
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
        let lucky = self.player_luck >= 0 || w.wizard;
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
            self.arena.items[w.otmp].poisoned = self.player_luck >= 0;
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
            self.delete_contents(w);
        }
    }

    /// C `delete_contents(otmp)`.
    fn delete_contents(&mut self, w: &Making) {
        for child in self.arena.items_in_container(w.otmp) {
            self.dealloc_obj(child);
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

    /// The object's own name; a novel's is one of its titles. Not modelled:
    /// the name of an artifact, which makes it one, alone and against the
    /// conduct (M7), and `oname` itself, which a gift of a name goes through
    /// too (D2).
    // C: objnam.c readobjnam
    fn wished_name(&mut self, w: &Making) {
        let Some(name) = w.d.named() else {
            return;
        };
        let name = match w.typ {
            // a title that is none leaves the one the book has
            Some(K::SPE_NOVEL) => match lookup_novel(&name) {
                Some(title) => title,
                None => return,
            },
            _ => &name,
        };
        let cut = name.char_indices().map(|(at, c)| at + c.len_utf8());
        let end = cut.take_while(|&end| end < PL_PSIZ).last().unwrap_or(0);
        let name = name[..end].to_owned();
        self.arena.items[w.otmp].obj.oname = (!name.is_empty()).then_some(name);
    }
}

/// The human form of a werecreature's beast form (C `counter_were`).
fn human_were(beast: M) -> Option<M> {
    match beast {
        M::WEREWOLF => Some(M::HUMAN_WEREWOLF),
        M::WEREJACKAL => Some(M::HUMAN_WEREJACKAL),
        M::WERERAT => Some(M::HUMAN_WERERAT),
        _ => None,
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
