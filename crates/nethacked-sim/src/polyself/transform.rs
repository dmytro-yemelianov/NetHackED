//! The hero's change of form, at random or by her choice (C polyself.c
//! `polyself`).

use nethacked_arena::ItemId;
use nethacked_core::Reply;
use nethacked_data::mondata::*;
use nethacked_data::props::intrinsic::I_SPECIAL;
use nethacked_data::ruleset::MonsterDef;
use nethacked_data::{pmname, ItemKindId as K, MonGender, MonsterSpeciesId as M};
use nethacked_i18n::grammar::{an, the};
use nethacked_i18n::{ChangeLine as Line, Messages};

use super::armor::armor_to_dragon;
use super::class::name_to_monclass;
use crate::attributes::Attr;
use crate::end::Killer;
use crate::events::GameEvent;
use crate::mkobj::species::Mndx;
use crate::naming::mungspaces;
use crate::objnam::the_unique_pm;
use crate::question::MagicAsk;
use crate::were::{counter_were, were_beastie};
use crate::wish::names::name_to_mon;
use crate::wish::text::strstri;
use crate::world::{say, SimulationWorld};

/// C `POLY_NOFLAGS` and its flags (hack.h).
pub(crate) const POLY_NOFLAGS: i32 = 0x00;
pub(crate) const POLY_CONTROLLED: i32 = 0x01;
pub(crate) const POLY_MONSTER: i32 = 0x02;
pub(crate) const POLY_REVERT: i32 = 0x04;
pub(crate) const POLY_LOW_CTRL: i32 = 0x08;

/// How often `polyself` asks for the kind, C's first `tryct`.
const POLY_TRIES: i32 = 5;

/// What of the hero decides how she changes.
#[derive(Clone, Copy)]
struct Nature {
    /// The dragon of her armor of scales, C `draconian`.
    draconian: Option<M>,
    iswere: bool,
    isvamp: bool,
    controllable: bool,
}

/// What an answer to "Become what kind of monster?" comes to.
enum Named {
    /// No form for her; C's `mntmp` is what the last of the tries leaves.
    Again(Option<Mndx>),
    Reverted,
    Shift(Mndx),
    Kind(Mndx),
}

fn is_mons(m: Mndx, id: M) -> bool {
    m == usize::from(id.0)
}

impl SimulationWorld {
    /// `gy.youmonst.data == &mons[id]`.
    fn form_is(&self, id: M) -> bool {
        self.youmonst_data().is_some_and(|d| d.id == Some(id))
    }

    // C: part of polyself.c polyself
    fn nature(&self) -> Nature {
        Nature {
            draconian: armor_to_dragon(self.otyp(self.worn.uarm)),
            iswere: self.plight.ulycn.is_some(),
            isvamp: self.youmonst_data().is_some_and(is_vampire)
                || self.is_vampshifter(self.player_id),
            controllable: self.controllable_poly(),
        }
    }

    /// C's `controllable_poly`.
    // C: part of polyself.c polyself, were.c you_were
    pub(crate) fn controllable_poly(&self) -> bool {
        self.polymorph_control() && !(self.stunned() || self.unaware())
    }

    /// C `polyself(psflags)`: the hero changes form. Where C asks which, the
    /// question is left pending, and [`Self::become_answer`] goes on from it.
    // C: polyself.c polyself
    pub(crate) fn polyself(&mut self, psflags: i32, events: &mut Vec<GameEvent>) {
        let set = |flag| psflags & flag != 0;
        let mut you = self.nature();
        if self.unchanging() {
            self.change_line(Line::FailToTransform, events);
            return;
        }
        let special = you.draconian.is_some() || you.iswere || you.isvamp;
        // being Stunned|Unaware doesn't negate this aspect of Poly_control
        if !self.polymorph_control() && !set(POLY_CONTROLLED) && !special {
            let con = self.acurr(Attr::Con);
            if self.rn2(20) as i32 > con {
                say(events, Messages::you_shudder(self.locale));
                let dmg = self.rnd(30) as i32;
                self.losehp(dmg, Killer::an("system shock"), events);
                self.exercise(Attr::Con, false, events);
                return;
            }
        }
        let mut mntmp = None;
        let mut monsterpoly = set(POLY_MONSTER);
        if set(POLY_REVERT) {
            mntmp = self.hero.mcham;
            (monsterpoly, you.controllable) = (true, false);
        }
        let forcecontrol = self.forces_control(psflags, monsterpoly);
        if monsterpoly && you.isvamp {
            self.become_vampiric(mntmp, MonGender::Neutral, psflags, events);
        } else if you.controllable || forcecontrol {
            self.ask_kind(psflags, POLY_TRIES);
        } else if you.draconian.is_some() {
            self.merge_with_scales(events);
        } else if you.iswere {
            self.shift_to_beast(None, events);
        } else if you.isvamp {
            self.become_vampiric(None, MonGender::Neutral, psflags, events);
        } else {
            self.become_ordinary(mntmp, false, events);
        }
        self.vision.full_recalc = true; // the light of a form
    }

    /// C's `forcecontrol`: a blessed potion or the debug mode's `#polyself`
    /// lets her choose. The potion does not where her nature decides.
    // C: part of polyself.c polyself
    fn forces_control(&self, psflags: i32, monsterpoly: bool) -> bool {
        let you = self.nature();
        let decided = you.draconian.is_some() || monsterpoly || you.isvamp || you.iswere;
        psflags & POLY_CONTROLLED != 0 && !(psflags & POLY_LOW_CTRL != 0 && decided)
    }

    fn ask_kind(&mut self, psflags: i32, tryct: i32) {
        let prompt = Messages::become_what(self.locale).into();
        let ask = MagicAsk::BecomeKind { psflags, tryct };
        self.ask_magic(ask, prompt, Vec::new());
    }

    /// `polyself` from the answer to "Become what kind of monster?", with
    /// `tryct` tries left; the last bad one leaves its kind to `newman`.
    // C: polyself.c polyself
    pub(crate) fn become_answer(
        &mut self,
        reply: &Reply,
        (psflags, mut tryct): (i32, i32),
        events: &mut Vec<GameEvent>,
    ) {
        let you = self.nature();
        let forcecontrol = self.forces_control(psflags, psflags & POLY_MONSTER != 0);
        let mut gvariant = MonGender::Neutral;
        let typed = match reply {
            Reply::Text(line) => Some(mungspaces(line)),
            _ => None,
        };
        let picked = match typed.as_deref() {
            None if forcecontrol => {
                say(events, Messages::never_mind(self.locale));
                return;
            }
            // explicitly requesting random result: no thats_enough_tries
            None | Some("*" | "random") => {
                tryct = -1;
                None
            }
            Some(buf) => match self.kind_named(buf, you, (&mut gvariant, &mut tryct), events) {
                Named::Again(_) if tryct > 1 => return self.ask_kind(psflags, tryct - 1),
                Named::Again(last) => {
                    tryct = 0;
                    say(events, Messages::enough_tries(self.locale));
                    last
                }
                Named::Reverted => return,
                Named::Shift(m) => return self.shift_to_beast(Some(m), events),
                Named::Kind(m) => Some(m),
            },
        };
        let is = |id: M| tryct <= 0 || picked.is_some_and(|m| is_mons(m, id));
        let bat = picked.is_some_and(|m| is_bat(&self.ruleset.monsters[m]));
        // allow skin merging, even when polymorph is controlled
        if you.draconian.is_some_and(is) {
            self.merge_with_scales(events);
        } else if you.isvamp && (is(M::WOLF) || is(M::FOG_CLOUD) || bat) {
            self.become_vampiric(picked, gvariant, psflags, events);
        } else {
            self.become_ordinary(picked, forcecontrol, events);
        }
        self.vision.full_recalc = true;
    }

    /// The kind that `buf` names, for the hero to become; tells why not.
    // C: part of polyself.c polyself
    fn kind_named(
        &mut self,
        buf: &str,
        you: Nature,
        (gvariant, tryct): (&mut MonGender, &mut i32),
        events: &mut Vec<GameEvent>,
    ) -> Named {
        let mut variant = Some(*gvariant);
        let named = name_to_mon(buf.as_bytes(), &mut variant);
        *gvariant = variant.unwrap_or(MonGender::Neutral);
        loop {
            let (class, mntmp) = match named {
                Some(m) => (None, Some(self.placeholder_kind(m))),
                None => self.kind_of_class(buf, you),
            };
            let Some(m) = mntmp else {
                let line = match class {
                    None => Line::NeverHeard,
                    Some(_) => Line::CannotBecomeThose,
                };
                self.change_line(line, events);
                return Named::Again(None);
            };
            if self.wizard() && self.is_her_role(m, buf) {
                // in wizard mode, picking own role while poly'd reverts to
                // normal without newman()'s chance of level or sex change
                self.rehumanize(events);
                return Named::Reverted;
            }
            if self.is_her_beast(m) {
                return Named::Shift(m);
            }
            let rules = std::sync::Arc::clone(&self.ruleset);
            let ptr = &rules.monsters[m];
            // humans are illegal as monsters, but an illegal monster forces
            // newman(), which is what we want if they specified a human
            let own = is_mons(m, M::HUMAN)
                || (self.your_race(ptr) && !ptr.is_unique)
                || m == self.hero.umonster;
            if polyok(ptr) || own {
                return Named::Kind(m);
            }
            // mkclass_poly() can pick a !polyok() candidate; if so, usually
            // try again
            if class.is_some() {
                if self.rn2(3) != 0 {
                    continue;
                }
                *tryct -= 1;
                if *tryct > 0 {
                    continue;
                }
                // no retries left; put one back, for the loop's decrement
                *tryct += 1;
            }
            self.refuse_kind(ptr, events);
            return Named::Again(Some(m));
        }
    }

    /// "You can't polymorph into a human zombie."
    // C: part of polyself.c polyself
    fn refuse_kind(&self, ptr: &MonsterDef, events: &mut Vec<GameEvent>) {
        let name = self.form_name(ptr);
        let name = if the_unique_pm(ptr) {
            the(name)
        } else if !type_is_pname(ptr) {
            an(name)
        } else {
            name.into()
        };
        self.change_line(Line::CannotBecome(&name), events);
    }

    /// Whether a polymorphed hero asked for her own role: "priest" and
    /// "priestess" match the monster rather than the role, unless the text
    /// says "aligned".
    // C: part of polyself.c polyself
    fn is_her_role(&self, m: Mndx, buf: &str) -> bool {
        let umonster = self.hero.umonster;
        let priest = is_mons(umonster, M::CLERIC)
            && is_mons(m, M::ALIGNED_CLERIC)
            && strstri(buf.as_bytes(), "aligned").is_none();
        self.hero.upolyd() && (m == umonster || priest)
    }

    /// Whether a lycanthrope asked for the beast, or the human, she is.
    // C: part of polyself.c polyself
    fn is_her_beast(&self, m: Mndx) -> bool {
        let species = |m: Mndx| self.ruleset.monsters[m].id;
        let Some(ulycn) = self.plight.ulycn.and_then(species) else {
            return false;
        };
        let asked = species(m);
        asked.and_then(were_beastie) == Some(ulycn)
            || asked == counter_were(ulycn)
            || (self.hero.upolyd() && is_mons(m, M::HUMAN))
    }

    /// `polyself`'s `by_class`: the class, and a kind of it.
    // C: part of polyself.c polyself
    fn kind_of_class(&mut self, buf: &str, you: Nature) -> (Option<char>, Option<Mndx>) {
        let (class, kind) = name_to_monclass(buf);
        let index = |id: M| usize::from(id.0);
        let class = class.or_else(|| Some(self.ruleset.monsters[index(kind?)].glyph));
        let mntmp = match (class, kind) {
            (_, Some(kind)) => Some(index(kind)),
            (Some('D'), None) if you.draconian.is_some() => you.draconian.map(index),
            (Some(class), None) => self.mkclass_poly(class),
            (None, None) => None,
        };
        (class, mntmp)
    }

    /// `polyself`: placeholder monsters are for corpses, but they are
    /// reasonable polymorph targets: a suitable substitute.
    // C: part of polyself.c polyself
    fn placeholder_kind(&mut self, m: M) -> Mndx {
        let mndx = usize::from(m.0);
        let ptr = &self.ruleset.monsters[mndx];
        // when your own race, fall to !polyok() case
        if !is_placeholder(ptr) || self.your_race(ptr) {
            return mndx;
        }
        let (often, seldom) = match m {
            M::ORC => (M::HILL_ORC, M::MORDOR_ORC),
            M::ELF => (M::GREEN_ELF, M::GREY_ELF),
            M::GIANT => (M::STONE_GIANT, M::HILL_GIANT),
            _ => return mndx,
        };
        let pick = if self.rn2(3) != 0 { often } else { seldom };
        usize::from(pick.0)
    }

    /// `polyself`'s `do_merge`: the hero becomes the dragon of her scales,
    /// which become her skin.
    // C: part of polyself.c polyself
    fn merge_with_scales(&mut self, events: &mut Vec<GameEvent>) {
        let Some(uarm) = self.worn.uarm else {
            return;
        };
        let Some(dragon) = armor_to_dragon(self.otyp(uarm)) else {
            return;
        };
        let mntmp = usize::from(dragon.0);
        if !self.is_genod(mntmp) {
            self.scales_to_skin(uarm, events);
        }
        self.become_special(mntmp, events);
    }

    // C: part of polyself.c polyself
    fn scales_to_skin(&mut self, uarm: ItemId, events: &mut Vec<GameEvent>) {
        let was_lit = self.arena.items[uarm].obj.lamplit;
        let arm_light = self.arti_light_radius(uarm);
        let otyp = self.otyp(uarm);
        match otyp.filter(|k| *k < K::GRAY_DRAGON_SCALES) {
            // dragon scales remain intact as uskin
            None => self.change_line(Line::MergeWithScales, events),
            // dragon scale mail reverts to scales
            Some(mail) => {
                let name = self.simpleonames(uarm).replacen(" dragon ", " ", 1);
                self.change_line(Line::RevertsToScales(&name), events);
                let nth = mail.0 - K::GRAY_DRAGON_SCALE_MAIL.0;
                self.set_otyp(uarm, K(K::GRAY_DRAGON_SCALES.0 + nth));
                self.observe_object(uarm);
            }
        }
        self.worn.uskin = Some(uarm);
        self.worn.uarm = None;
        // save/restore hack
        self.arena.items[uarm].obj.owornmask |= I_SPECIAL;
        if was_lit {
            self.maybe_adjust_light(uarm, arm_light, events);
        }
    }

    /// `polyself`'s `do_shift`: a lycanthrope becomes her beast.
    // C: part of polyself.c polyself
    fn shift_to_beast(&mut self, asked: Option<Mndx>, events: &mut Vec<GameEvent>) {
        let Some(ulycn) = self.plight.ulycn else {
            return;
        };
        let species = |m: Mndx| self.ruleset.monsters[m].id;
        let beastie = asked.and_then(species).and_then(were_beastie);
        let mntmp = if self.hero.upolyd() && beastie != species(ulycn) {
            usize::from(M::HUMAN.0) // Illegal; force newman()
        } else {
            ulycn
        };
        self.become_special(mntmp, events);
    }

    /// `polyself`'s `do_vampyr`: a vampire becomes a wolf, a cloud or a bat,
    /// or a vampire again; under control the hero may refuse.
    // C: part of polyself.c polyself
    fn become_vampiric(
        &mut self,
        mntmp: Option<Mndx>,
        gvariant: MonGender,
        psflags: i32,
        events: &mut Vec<GameEvent>,
    ) {
        let kept = mntmp.filter(|&m| !self.ruleset.monsters[m].is_unique);
        let mntmp = kept.unwrap_or_else(|| {
            let id = if self.form_is(M::VAMPIRE_LEADER) && self.rn2(10) == 0 {
                M::WOLF
            } else if self.rn2(4) == 0 {
                M::FOG_CLOUD
            } else {
                M::VAMPIRE_BAT
            };
            let shape = usize::from(id.0);
            let shifted = !self.youmonst_data().is_some_and(is_vampire);
            match self.hero.mcham.filter(|_| shifted) {
                Some(cham) if self.rn2(2) == 0 => cham,
                _ => shape,
            }
        });
        if psflags & POLY_REVERT == 0 && self.controllable_poly() {
            let id = self.ruleset.monsters[mntmp].id;
            let kind = an(id.map_or("", |id| pmname(id, gvariant)));
            let prompt = Messages::become_kind(&kind, self.locale);
            let ask = MagicAsk::Become {
                mnum: mntmp,
                psflags,
            };
            self.ask_magic(ask, prompt, Vec::new());
            return;
        }
        self.become_special(mntmp, events);
    }

    /// The end of `polyself`'s special changes. If polymon fails, a line was
    /// given, so no other polymon or newman follows.
    // C: part of polyself.c polyself
    pub(crate) fn become_special(&mut self, mntmp: Mndx, events: &mut Vec<GameEvent>) {
        if is_mons(mntmp, M::HUMAN) {
            self.newman(false, events); // werecritter
        } else {
            self.polymon(mntmp as i32, events);
        }
        self.vision.full_recalc = true;
    }

    /// The end of `polyself`: `picked`, or any ordinary monster; or she stays
    /// her own kind, a new one.
    // C: part of polyself.c polyself
    fn become_ordinary(&mut self, picked: Option<Mndx>, forced: bool, events: &mut Vec<GameEvent>) {
        let rules = std::sync::Arc::clone(&self.ruleset);
        let mntmp = picked.unwrap_or_else(|| {
            let mut mntmp = 0;
            for _ in 0..200 {
                // SPECIAL_PM - LOW_PM
                mntmp = self.rn1(u32::from(M::LONG_WORM_TAIL.0), 0) as usize;
                let ptr = &rules.monsters[mntmp];
                if polyok(ptr) && !is_placeholder(ptr) {
                    break;
                }
            }
            mntmp
        });
        // polyok() fails if we deliberately chose something illegal to force
        // newman()
        let ptr = &rules.monsters[mntmp];
        if !polyok(ptr) || (!forced && self.rn2(5) == 0) || self.your_race(ptr) {
            self.newman(true, events);
        } else {
            self.polymon_sexed(mntmp as i32, true, events);
        }
    }
}
