//! Rays and breath (card R1): C zap.c `buzz`, `dobuzz`, `zhitm`, `zhitu`,
//! `zap_hit`, `zap_over_floor`, `burn_floor_objects`, `resist`,
//! `disintegrate_mon`, `flashburn`; mthrowu.c `breamu`, `breamm`,
//! `breathwep_name`; muse.c `ureflects`.
//!
//! A ray's `kind` is C's `type`: 0..9 a wand of the hero, 10..19 her spell,
//! 20..29 her breath (polymorphed); -10..-19 a monster's spell, -20..-29 its
//! breath, -30..-39 its wand.

mod bounce;
mod breath;
mod buzz;
mod floor;
mod floor_liquid;
mod zhitm;
mod zhitu;

pub(crate) use breath::{bz_m_breath, bz_ofs_ad};
pub(crate) use floor::PHYS_EXPL_TYPE;

use nethacked_arena::ActorId;
use nethacked_data::attack_tables::{zaptype, FLASH_TYPES, ZT_BREATH_BASE, ZT_SPELL_BASE};
use nethacked_data::MonsterSpeciesId as M;
use nethacked_data::{mondata, ItemKindId as K, Prop, WornMask};
use nethacked_i18n::{monnam, Messages};
use nethacked_types::{Attack, AttackType, Coord, DamageType, ItemClass};

use crate::events::GameEvent;
use crate::mon_types::MAttk;
use crate::world::{say, SimulationWorld};

/// C `MAGIC_COOKIE` (zap.c:13): `zhitm`'s damage for a disintegration.
pub(crate) const MAGIC_COOKIE: i32 = 1000;

/// C's number of an object class (objclass.h:137): `RANDOM_CLASS` 0 comes
/// before `ILLOBJ_CLASS`, the first of [`ItemClass`].
pub(crate) const fn c_oclass(class: ItemClass) -> i32 {
    class as i32 + 1
}

/// C `ZT_SPELL(x)` (zap.c:56).
pub(crate) const fn zt_spell(x: i32) -> i32 {
    ZT_SPELL_BASE + x
}

/// C `ZT_BREATH(x)` (zap.c:57).
pub(crate) const fn zt_breath(x: i32) -> i32 {
    ZT_BREATH_BASE + x
}

/// C `exclam(force)` (zap.c:3547): the end of a line of damage.
// C: zap.c exclam
pub(crate) fn exclam(force: i32) -> &'static str {
    if force < 0 {
        "?"
    } else if force <= 4 {
        "."
    } else {
        "!"
    }
}

impl SimulationWorld {
    /// C `buzz(type, nd, sx, sy, dx, dy)` (zap.c:4767): a ray that tells
    /// its hits out of sight.
    // C: zap.c buzz
    pub fn buzz(
        &mut self,
        kind: i32,
        nd: i32,
        at: Coord,
        dx: i32,
        dy: i32,
        events: &mut Vec<GameEvent>,
    ) {
        self.dobuzz(kind, nd, at, dx, dy, true, false, false, events);
    }

    /// C `dobuzz(type, nd, sx, sy, dx, dy, sayhit, saymiss, forcemiss)`
    /// (zap.c:4780): a ray from `at` in the direction `dx`, `dy`, that
    /// strikes, bounces and burns what it passes.
    // C: zap.c dobuzz
    #[allow(clippy::too_many_arguments)]
    pub fn dobuzz(
        &mut self,
        kind: i32,
        nd: i32,
        at: Coord,
        dx: i32,
        dy: i32,
        sayhit: bool,
        saymiss: bool,
        forcemiss: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let flags = (sayhit, saymiss, forcemiss);
        self.dobuzz_ray(kind, nd, at, (dx, dy), flags, events);
    }

    /// C `shieldeff_mon(mtmp)`: magic does nothing to `mon`, on a square she sees.
    // not modelled: shieldeff, a display effect (M8)
    // C: mon.c shieldeff_mon
    pub(crate) fn shieldeff_mon(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        // does not depend on seeing the monster; the shield effect is visible
        if self.cansee(self.arena.actors[mon].coord) {
            let view = self.monster_view(mon);
            say(events, &Messages::mon_resists(&view, self.locale));
        }
    }

    /// C `resist(mtmp, oclass, damage, tell)` (zap.c:6100): whether `mon`
    /// resists magic of the class `oclass` (an `ItemClass` as C's number; 0
    /// is a spell); half of `damage` when it does. It dies of the damage.
    // C: zap.c resist
    pub fn resist(
        &mut self,
        mon: ActorId,
        oclass: i32,
        damage: i32,
        tell: i32,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let mplayer = self.mdat(mon).is_some_and(mondata::is_mplayer);
        // fake players always pass resistance test against Conflict
        if oclass == c_oclass(ItemClass::Ring) && damage == 0 && tell == 0 && mplayer {
            return true;
        }
        let ulevel = self.hero_level() as i32;
        let alev = match oclass {
            c if c == c_oclass(ItemClass::Wand) => 12,
            c if c == c_oclass(ItemClass::Tool) => 10, // instrument
            c if c == c_oclass(ItemClass::Weapon) => 10, // artifact
            c if c == c_oclass(ItemClass::Scroll) => 9,
            c if c == c_oclass(ItemClass::Potion) => 6,
            c if c == c_oclass(ItemClass::Ring) => 5,
            _ => ulevel, // spell
        };
        let dlev = match self.arena.actors[mon].level as i32 {
            l if l > 50 => 50,
            l if l < 1 && mplayer => ulevel,
            l if l < 1 => 1,
            l => l,
        };
        let mr = self.mdat(mon).map_or(0, |d| i32::from(d.mr));
        let resisted = (self.rn2((100 + alev - dlev) as u32) as i32) < mr;
        let mut damage = damage;
        if resisted {
            if tell != 0 {
                self.shieldeff_mon(mon, events);
            }
            damage = (damage + 1) / 2;
        }
        if damage != 0 {
            let m = &mut self.arena.actors[mon];
            m.hp = m.hp.saturating_sub(damage.max(0) as u32);
            if m.hp == 0 {
                if self.attack.m_using {
                    let how = crate::mdeath::KilledHow::Attack(DamageType::RandomBreath);
                    self.monkilled(mon, Some(""), how, events);
                } else {
                    self.killed(mon, events);
                }
            }
        }
        resisted
    }

    /// C `ureflects(fmt, str)` (muse.c:2836): whether the hero reflects, from
    /// her outermost reflector in; with `what` the line `fmt` names it.
    // C: muse.c ureflects
    pub fn ureflects(
        &mut self,
        fmt: &str,
        what: Option<&str>,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let ereflecting = self.uprop(Prop::Reflecting).extrinsic;
        let (word, known) = if ereflecting & WornMask::W_ARMS.bits() != 0 {
            ("shield", Some(K::SHIELD_OF_REFLECTION))
        } else if ereflecting & WornMask::W_WEP.bits() != 0 {
            ("weapon", None) // due to wielded artifact weapon
        } else if ereflecting & WornMask::W_AMUL.bits() != 0 {
            ("medallion", Some(K::AMULET_OF_REFLECTION))
        } else if ereflecting & WornMask::W_ARM.bits() != 0 {
            let skin = self.worn.uskin.is_some();
            (if skin { "luster" } else { "armor" }, None)
        } else if self.youmonst_data().and_then(|d| d.id) == Some(M::SILVER_DRAGON) {
            ("scales", None)
        } else {
            return false;
        };
        if let Some(s) = what {
            let line = Messages::ureflects_line(
                fmt,
                s,
                Messages::ureflector(word, self.locale),
                self.locale,
            );
            say(events, &line);
            if let Some(kind) = known {
                self.makeknown(kind);
            }
        }
        true
    }

    /// C `breamu(mtmp, mattk)` (mthrowu.c:1277): a monster breathes at the hero.
    // C: mthrowu.c breamu
    pub fn breamu(&mut self, mon: ActorId, mattk: &Attack, events: &mut Vec<GameEvent>) -> MAttk {
        let hero = self.player_id;
        self.breamm(mon, mattk, hero, events)
    }

    /// C `breamm(mtmp, mattk, mtarg)` (mthrowu.c:1093): a monster breathes
    /// at another or at the hero, when lined up and rested.
    // C: mthrowu.c breamm
    pub fn breamm(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        events: &mut Vec<GameEvent>,
    ) -> MAttk {
        self.breamm_breathed(magr, mattk, mdef, events).0
    }

    /// C `flash_str(typ, nohallu)` (zap.c:6429): the name of a ray; a
    /// hallucinating hero sees a "blast of" something.
    // C: zap.c flash_str
    pub(crate) fn flash_str(&mut self, typ: i32, nohallu: bool) -> String {
        let typ = zaptype(typ);
        if self.hallucination() && !nohallu {
            // always return "blast of foo" for simplicity
            return Messages::hallu_flash(self.rnd_hallublast());
        }
        FLASH_TYPES[typ as usize].to_string()
    }

    /// C `hit(str, mtmp, force)` (zap.c:3556) for a ray: "The bolt of fire
    /// hits the jackal!"; "it" when the hero cannot tell what it hit.
    // C: zap.c hit
    pub(crate) fn ray_hit(
        &mut self,
        fltxt: &str,
        mon: ActorId,
        force: &str,
        events: &mut Vec<GameEvent>,
    ) {
        let target = self.hit_target(mon);
        say(
            events,
            &Messages::ray_hits(fltxt, &target, force, self.locale),
        );
    }

    /// Whom C `hit(str, mtmp, force)` names: the monster, or "it" when the
    /// hero sees neither the square `gb.bhitpos` nor the monster.
    // C: zap.c hit
    pub(crate) fn hit_target(&self, mon: ActorId) -> String {
        let rec = &self.arena.actors[mon];
        let seen = self.attack.bhitpos.is_some_and(|c| self.cansee(c));
        let verbosely =
            mon == self.player_id || seen || self.canspotmon(rec) || self.engulfing_u(mon);
        match verbosely {
            true => self.mon_nam(rec),
            false => Messages::ray_it(self.locale).to_string(),
        }
    }

    /// Whom C `miss(str, mtmp)` names, as [`Self::hit_target`] but for an
    /// engulfer.
    // C: zap.c miss
    pub(crate) fn miss_target(&self, mon: ActorId) -> String {
        let rec = &self.arena.actors[mon];
        let seen = self.attack.bhitpos.is_some_and(|c| self.cansee(c));
        match seen || self.canspotmon(rec) {
            true if rec.is_tame => monnam::noit_mon_nam(&self.monster_view(mon), self.locale),
            true => self.mon_nam(rec),
            false => Messages::ray_it(self.locale).to_string(),
        }
    }

    /// C `miss(str, mtmp)` (zap.c:3571) for a ray: "The sleep ray misses it."
    // C: zap.c miss
    pub(crate) fn ray_miss(&mut self, fltxt: &str, mon: ActorId, events: &mut Vec<GameEvent>) {
        let target = self.miss_target(mon);
        say(events, &Messages::ray_misses(fltxt, &target, self.locale));
    }

    /// C `Monnam(mon)`.
    pub(crate) fn ray_monnam(&self, mon: ActorId) -> String {
        monnam::monnam_cap(&self.monster_view(mon), self.locale)
    }

    /// C `zap_hit(ac, type)` (zap.c:4705): whether a ray strikes armor
    /// class `ac`; `rn2(20)`, then `rnd(10)` or `AC_VALUE`'s `rnd(-ac)`.
    // not modelled: spell_hit_bonus, the hero's skill and Dexterity for her
    // spells (M7)
    // C: zap.c zap_hit
    pub(crate) fn zap_hit(&mut self, ac: i32, _spell: bool) -> bool {
        let spell_bonus = 0;
        let chance = self.rn2(20);
        if chance == 0 {
            let rnd10 = self.rnd(10);
            return nethacked_core::combat::zap_hit(ac, spell_bonus, chance, rnd10, 1);
        }
        let ac_roll = if ac < 0 {
            self.rnd(ac.unsigned_abs())
        } else {
            1
        };
        nethacked_core::combat::zap_hit(ac, spell_bonus, chance, 1, ac_roll)
    }

    /// C `flashburn(duration, via_lightning)` (zap.c:3060): the flash of
    /// lightning blinds the hero.
    // C: zap.c flashburn
    pub(crate) fn flashburn(
        &mut self,
        duration: i64,
        _via_lightning: bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        if !self.resists_blnd_hero() {
            say(events, Messages::blinded_by_the_flash(false, self.locale));
            let xtime = duration.clamp(0, i64::from(u32::MAX)) as u32;
            self.make_blinded(xtime, false, events);
            if !self.blind() {
                say(events, Messages::blinded_by_the_flash(true, self.locale));
            }
            return true;
        }
        // not modelled: the sparkle of resists_blnd_by_arti (display, M7)
        false
    }

    /// C `resists_blnd(mon)` (mondata.c:248) for a monster.
    // not modelled: Sunsword, resists_blnd_by_arti (M7)
    // C: mondata.c resists_blnd
    pub(crate) fn mon_resists_blnd(&self, mon: ActorId) -> bool {
        let m = &self.arena.actors[mon].mon;
        let Some(ptr) = self.mdat(mon) else {
            return true;
        };
        if m.mblinded != 0 || !m.mcansee || !mondata::haseyes(ptr) || m.msleeping {
            return true;
        }
        // yellow light, Archon; !dust vortex, !cobra, !raven
        ptr.attacks.iter().any(|a| {
            a.ad == DamageType::Blind && matches!(a.at, AttackType::Explode | AttackType::Gaze)
        })
    }

    /// C `disguised_as_non_mon(mtmp)` (uhitm.c:6300): a mimic that looks
    /// like a thing.
    // C: uhitm.c disguised_as_non_mon
    pub(crate) fn disguised_as_non_mon(&self, mon: ActorId) -> bool {
        use nethacked_arena::MApType;
        let rec = &self.arena.actors[mon];
        !self.sensemon(rec) && !matches!(rec.mon.m_ap_type, MApType::Nothing | MApType::Monster)
    }
}
