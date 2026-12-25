//! A monster throws, shoots or spits at the hero or at another monster
//! (C mthrowu.c `monmulti`, `monshoot`, `thrwmu`, `thrwmm`, `spitmm`,
//! `spitmu`).

use nethacked_arena::{ActorId, ItemId};
use nethacked_data::{mondata, ItemKindId as K, MonsterDef};
use nethacked_i18n::{objnam, Messages};
use nethacked_types::{Attack, Buc, Coord, DamageType, ItemClass};

use crate::events::GameEvent;
use crate::mgear::{NEED_RANGED_WEAPON, NEED_WEAPON};
use crate::mon_types::MAttk;
use crate::monmove::goal::MON_POLE_DIST;
use crate::props::effects::dist2;
use crate::throw::multishot_class_bonus;
use crate::weapon::{ammo_and_launcher, is_ammo, is_pole, WeaponObj};
use crate::world::{maybe_half_phys, say, SimulationWorld};
use nethacked_types::BOLT_LIM;

/// C `PET_MISSILE_RANGE2` (hack.h:1436): the square of how far a monster
/// shoots at another.
const PET_MISSILE_RANGE2: i64 = 36;

/// C `distmin(a, b)`: the larger of the two distances.
fn distmin(a: Coord, b: Coord) -> i32 {
    a.chebyshev_distance(b) as i32
}

impl SimulationWorld {
    /// C `URETREATING(x, y)`: the hero went farther from `<x,y>` in her last
    /// move.
    // C: mthrowu.c URETREATING
    fn uretreating(&self, at: Coord) -> bool {
        distmin(self.hero_coord(), at) > distmin(self.plight.u0(), at)
    }
}

/// C `rounddiv(x, y)`: `x / y` rounded to the nearest, halves away from 0.
// C: hacklib.c rounddiv
pub(crate) fn rounddiv(x: i32, y: i32) -> i32 {
    let (q, r) = (x.abs() / y, x.abs() % y);
    let q = if 2 * r >= y { q + 1 } else { q };
    if x < 0 {
        -q
    } else {
        q
    }
}

impl SimulationWorld {
    /// C `monmulti(mtmp, otmp, mwep)`: how many of `otmp` `mtmp` throws or
    /// shoots in one volley.
    // C: mthrowu.c monmulti
    fn monmulti(&mut self, mtmp: ActorId, otmp: &WeaponObj, mwep: Option<&WeaponObj>) -> i32 {
        let mut multishot: i32 = 1;
        let ammo = is_ammo(otmp.class, otmp.skill);
        let launched = ammo_and_launcher(otmp, mwep);
        let fits = if ammo {
            launched
        } else {
            otmp.class == ItemClass::Weapon
        };
        let mdat = self.mdat(mtmp);
        let is = |f: fn(&MonsterDef) -> bool| mdat.is_some_and(f);
        let (prince, lord, mplayer) = (
            is(mondata::is_prince),
            is(mondata::is_lord),
            is(mondata::is_mplayer),
        );
        let (elf, orc, gnome) = (
            is(mondata::is_elf),
            is(mondata::is_orc),
            is(mondata::is_gnome),
        );
        let pm = mdat.and_then(|d| d.id);
        if otmp.quan > 1 && fits && !self.arena.actors[mtmp].mon.mconf {
            // Assumes lords are skilled, princes are expert; fake players
            // treated as skilled (regardless of role limits)
            if prince {
                multishot += 2;
            } else if lord || mplayer {
                multishot += 1;
            }
            let cursed = |id: ItemId| self.arena.items[id].buc == Buc::Cursed;
            // Elven Craftsmanship makes for light, quick bows
            if otmp.otyp == Some(K::ELVEN_ARROW) && !cursed(otmp.id) {
                multishot += 1;
            }
            let elven_bow = mwep.is_some_and(|l| l.otyp == Some(K::ELVEN_BOW));
            if elven_bow && launched && !mwep.is_some_and(|l| cursed(l.id)) {
                multishot += 1;
            }
            // 1/3 of launcher enchantment
            if let Some(l) = mwep.filter(|l| launched && l.spe > 1) {
                multishot += rounddiv(l.spe, 3);
            }
            multishot = self.rnd(multishot.max(1) as u32) as i32; // Some randomness
            multishot += multishot_class_bonus(pm, otmp, mwep) as i32;
            let racial = |race: bool, arrow: K, bow: K| {
                race && otmp.otyp == Some(arrow) && mwep.is_some_and(|l| l.otyp == Some(bow))
            };
            if racial(elf, K::ELVEN_ARROW, K::ELVEN_BOW)
                || racial(orc, K::ORCISH_ARROW, K::ORCISH_BOW)
                || racial(gnome, K::CROSSBOW_BOLT, K::CROSSBOW)
            {
                multishot += 1;
            }
        }
        multishot.min(otmp.quan as i32).max(1)
    }

    /// C `monshoot(mtmp, otmp, mwep)`: `mtmp` throws or shoots a volley of
    /// `otmp` at `gm.mtarget` or where it takes the hero to be. The caller
    /// has lined it up (`gt.tbx`, `gt.tby`).
    // C: mthrowu.c monshoot
    fn monshoot(
        &mut self,
        mtmp: ActorId,
        otmp: ItemId,
        mwep: Option<ItemId>,
        events: &mut Vec<GameEvent>,
    ) {
        let mtarg = self.attack.mtarget;
        let at = self.arena.actors[mtmp].coord;
        let aim = mtarg.map_or(self.mux(mtmp), |t| self.arena.actors[t].coord);
        let dm = distmin(at, aim);
        let (Some(wobj), wep) = (self.weapon_obj(otmp), mwep.and_then(|w| self.weapon_obj(w)))
        else {
            return;
        };
        let multishot = self.monmulti(mtmp, &wobj, wep.as_ref());
        if self.canseemon(&self.arena.actors[mtmp]) {
            let shoots = ammo_and_launcher(&wobj, wep.as_ref());
            self.attack.m_shot.s = shoots;
            let onm = self.monshoot_onm(otmp, multishot);
            let target = mtarg.map(|t| self.some_mon_nam(t));
            let view = self.monster_view(mtmp);
            let line = Messages::mon_shoots(&view, shoots, &onm, target.as_deref(), self.locale);
            say(events, &line);
            self.attack.m_shot.o = wobj.otyp.map_or(0, |k| k.0 as i16);
        } else {
            self.attack.m_shot.o = 0; // STRANGE_OBJECT: no multishot feedback
        }
        self.attack.m_shot.n = multishot;
        let (dx, dy) = (
            i32::from(self.attack.tbx).signum(),
            i32::from(self.attack.tby).signum(),
        );
        self.attack.m_shot.i = 1;
        while self.attack.m_shot.i <= self.attack.m_shot.n {
            self.m_throw(mtmp, at, dx, dy, dm, otmp, events);
            // conceptually all N missiles are in flight at once, but if
            // mtmp gets killed, otmp might go away
            let dead = self.arena.actors[mtmp].is_dead;
            if dead && self.attack.m_shot.i < self.attack.m_shot.n {
                break; // endmultishot(FALSE)
            }
            self.attack.m_shot.i += 1;
        }
        let shot = &mut self.attack.m_shot;
        (shot.n, shot.i, shot.o, shot.s) = (0, 0, 0, false);
    }

    /// `monshoot`'s "2 arrows", "an arrow" or "the Sting".
    fn monshoot_onm(&mut self, otmp: ItemId, multishot: i32) -> String {
        let view = self.observed_view(otmp);
        if multishot > 1 {
            // multishot > 1 implies quan > 1: xname is already plural
            let name = objnam::xname(&view, self.locale);
            return Messages::volley_onm(multishot, &name, self.locale);
        }
        let one = self.singular_observe(otmp, &objnam::xname);
        Messages::thitu_onm(&one, objnam::obj_is_pname(&view), false, self.locale)
    }

    /// C `some_mon_nam(mon)`: "the newt", or "someone" unseen.
    fn some_mon_nam(&mut self, mon: ActorId) -> String {
        let view = self.augmented_view(mon);
        nethacked_i18n::monnam::some_mon_nam(&view, self.locale)
    }

    /// C `thrwmu(mtmp)`: `mtmp` strikes with a polearm, or throws or
    /// shoots at the hero.
    // C: mthrowu.c thrwmu
    pub fn thrwmu(&mut self, mtmp: ActorId, events: &mut Vec<GameEvent>) {
        // Rearranged beginning so monsters can use polearms not in a line
        if !self.ready_ranged(mtmp, events) {
            return;
        }
        let (Some(otmp), _) = self.select_rwep(mtmp) else {
            return;
        };
        let Some(wobj) = self.weapon_obj(otmp) else {
            return;
        };
        let m = &self.arena.actors[mtmp];
        let (at, mw) = (m.coord, m.mon.mw);
        let rang = dist2(at, self.mux(mtmp));
        let mut always_toss = false;
        if is_pole(&wobj) {
            if Some(otmp) == mw && rang <= MON_POLE_DIST && self.couldsee(at) {
                self.mpole_strike(mtmp, otmp, &wobj, rang, events);
            }
            return; // polearm must be wielded; out of range or a wall between
        } else if let Some(arw) = self
            .autoreturn_weapon(otmp)
            .filter(|_| !self.mwelded(Some(otmp)))
        {
            if rang > i64::from(arw.range) || !self.couldsee(at) {
                return; // Out of range, or intervening wall
            }
            always_toss = true;
        }
        // If you are coming toward the monster, the monster should try to
        // soften you up with missiles. If you are going away, you are
        // probably hurt or running. Give chase, but if you are getting too
        // far away, throw.
        if !self.lined_up(mtmp)
            || (self.uretreating(at)
                && !always_toss
                && self.rn2((BOLT_LIM - distmin(at, self.mux(mtmp))) as u32) != 0)
        {
            return;
        }
        let mwep = self.arena.actors[mtmp].mon.mw;
        self.monshoot(mtmp, otmp, mwep, events); // multishot shooting or throwing
        self.nomul();
    }

    /// `thrwmu`'s and `thrwmm`'s start: a monster that needs a weapon
    /// wields one; `false` when that took its move.
    fn ready_ranged(&mut self, mtmp: ActorId, events: &mut Vec<GameEvent>) -> bool {
        let m = &self.arena.actors[mtmp].mon;
        if m.weapon_check == NEED_WEAPON || m.mw.is_none() {
            self.arena.actors[mtmp].mon.weapon_check = NEED_RANGED_WEAPON;
            // mon_wield_item resets weapon_check as appropriate
            if self.mon_wield_item(mtmp, events) {
                return false;
            }
        }
        true
    }

    /// `thrwmu`'s polearm: "The orc thrusts a spear." and its hit.
    fn mpole_strike(
        &mut self,
        mtmp: ActorId,
        otmp: ItemId,
        wobj: &WeaponObj,
        rang: i64,
        events: &mut Vec<GameEvent>,
    ) {
        if self.canseemon(&self.arena.actors[mtmp]) {
            // "thrusts" or "swings", or "bashes with" if adjacent
            let verb = self.mswings_verb(otmp, rang <= 2).text(self.locale);
            let view = self.observed_view(otmp);
            let onm = objnam::xname(&view, self.locale);
            let onm = Messages::thitu_onm(&onm, objnam::obj_is_pname(&view), false, self.locale);
            let mview = self.monster_view(mtmp);
            say(
                events,
                &Messages::pole_strike(&mview, verb, &onm, self.locale),
            );
        }
        let target = self.hero_target();
        let dam = self.dmgval(wobj, &target);
        let m = &self.arena.actors[mtmp];
        let mut hitv = (3 - distmin(self.hero_coord(), m.coord)).max(-4);
        if self.youmonst_data().is_some_and(mondata::bigmonst) {
            hitv += 1;
        }
        hitv += 8 + wobj.spe;
        let dam = maybe_half_phys(dam.max(1), self.half_physical_damage());
        let mut obj = Some(otmp);
        self.thitu(hitv, dam, &mut obj, None, events);
        self.stop_occupation(events);
    }

    /// C `thrwmm(mtmp, mtarg)`: `mtmp` throws or shoots at `mtarg`.
    // C: mthrowu.c thrwmm
    pub fn thrwmm(&mut self, mtmp: ActorId, mtarg: ActorId, events: &mut Vec<GameEvent>) -> MAttk {
        // Polearms won't be applied by monsters against other monsters
        if !self.ready_ranged(mtmp, events) {
            return MAttk::MISS;
        }
        let (Some(otmp), _) = self.select_rwep(mtmp) else {
            return MAttk::MISS;
        };
        let Some(wobj) = self.weapon_obj(otmp) else {
            return MAttk::MISS;
        };
        let at = self.arena.actors[mtmp].coord;
        let mwep = self.arena.actors[mtmp].mon.mw;
        if is_pole(&wobj) || !self.m_lined_up(mtarg, mtmp) {
            return MAttk::MISS;
        }
        let t = &self.arena.actors[mtarg];
        let (tat, fleeing) = (t.coord, t.is_fleeing);
        let chance = (BOLT_LIM - distmin(at, tat)).max(1);
        if fleeing && self.rn2(chance as u32) != 0 {
            return MAttk::MISS;
        }
        let wep = mwep.and_then(|w| self.weapon_obj(w));
        if ammo_and_launcher(&wobj, wep.as_ref()) && dist2(at, tat) > PET_MISSILE_RANGE2 {
            return MAttk::MISS; // Out of range
        }
        (self.attack.mtarget, self.attack.marcher) = (Some(mtarg), Some(mtmp));
        self.monshoot(mtmp, otmp, mwep, events); // multishot shooting or throwing
        (self.attack.mtarget, self.attack.marcher) = (None, None);
        self.nomul();
        MAttk::HIT
    }

    /// C `spitmu(mtmp, mattk)`: `mtmp` spits venom at the hero.
    // C: mthrowu.c spitmu
    pub fn spitmu(&mut self, mon: ActorId, mattk: &Attack, events: &mut Vec<GameEvent>) -> MAttk {
        self.spitmm(mon, mattk, self.player_id, events)
    }

    /// C `spitmm(mtmp, mattk, mtarg)`: `mtmp` spits venom at `mtarg`, the
    /// hero or a monster.
    // C: mthrowu.c spitmm
    pub fn spitmm(
        &mut self,
        mtmp: ActorId,
        mattk: &Attack,
        mtarg: ActorId,
        events: &mut Vec<GameEvent>,
    ) -> MAttk {
        if self.arena.actors[mtmp].is_cancelled {
            self.dry_rattle(mtmp, events);
            return MAttk::MISS;
        }
        if !self.m_lined_up(mtarg, mtmp) {
            return MAttk::MISS;
        }
        let utarg = mtarg == self.player_id;
        let at = self.arena.actors[mtmp].coord;
        let tat = if utarg {
            self.mux(mtmp)
        } else {
            self.arena.actors[mtarg].coord
        };
        let venom = match mattk.ad {
            DamageType::Blind | DamageType::DrainStr => K::BLINDING_VENOM, // AD_BLND, AD_DRST
            _ => K::ACID_VENOM, // impossible("bad attack type in spitmm") but AD_ACID
        };
        let otmp = self.mksobj(venom, true, false);
        let dm = distmin(at, tat);
        if self.rn2((BOLT_LIM - dm).max(1) as u32) != 0 {
            self.obfree(otmp); // obj_extract_self
            return MAttk::MISS;
        }
        if self.canseemon(&self.arena.actors[mtmp]) {
            let view = self.monster_view(mtmp);
            say(events, &Messages::spits_venom(&view, self.locale));
        }
        if !utarg {
            self.attack.mtarget = Some(mtarg);
        }
        let (dx, dy) = (
            i32::from(self.attack.tbx).signum(),
            i32::from(self.attack.tby).signum(),
        );
        self.m_throw(mtmp, at, dx, dy, dm, otmp, events);
        self.attack.mtarget = None;
        self.nomul();
        // a pet gets hungry; minions and spell beings won't hunger
        let m = &mut self.arena.actors[mtmp];
        if m.is_tame && !m.mon.isminion {
            if let Some(dog) = m.mon.edog.as_mut().filter(|d| d.hungrytime > 1) {
                dog.hungrytime -= 5; // Hunger effects will catch up next move
            }
        }
        MAttk::HIT
    }

    /// `spitmm`'s cancelled spitter: "A dry rattle comes from the cobra's
    /// throat."
    fn dry_rattle(&mut self, mtmp: ActorId, events: &mut Vec<GameEvent>) {
        let m = &self.arena.actors[mtmp];
        let near = dist2(m.coord, self.hero_coord()) < i64::from(BOLT_LIM * BOLT_LIM);
        if self.deaf() || !near {
            return;
        }
        let line = if self.canspotmon(m) {
            Messages::dry_rattle(&self.monster_view(mtmp), self.locale)
        } else {
            // not modelled: Soundeffect(se_dry_throat_rattle) (sound)
            Messages::hear_dry_rattle(self.hearing(), self.locale)
        };
        say(events, &line);
    }
}
