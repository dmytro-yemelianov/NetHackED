//! A change of shape (D2; C mon.c `newcham`, `decide_to_shapeshift`,
//! `normal_shape`, `rescham`, `restartcham`, `m_restartcham`, `restore_cham`).

use nethacked_arena::{ActorId, ItemLocation, MApType};
use nethacked_data::{mondata, ItemKindId as K, MonsterDef, MonsterSpeciesId as Pm, WornMask};
use nethacked_i18n::{monnam, Messages, MonSelfTouch};
use nethacked_types::{AttackType, DamageType, BOLT_LIM};

use crate::events::GameEvent;
use crate::makemon::{mbirth_limit, MAXMONNO, STRAT_WAITFORU};
use crate::mgear::species::attacktype;
use crate::mkobj::species::Mndx;
use crate::world::{say, SimulationWorld};

/// C `NO_NC_FLAGS` (hack.h:1462).
pub const NO_NC_FLAGS: u32 = 0;
/// C `NC_SHOW_MSG`: "The oldmon turns into a newmon!"
pub const NC_SHOW_MSG: u32 = 0x01;
/// C `NC_VIA_WAND_OR_SPELL`: a wand or a spell did it.
pub const NC_VIA_WAND_OR_SPELL: u32 = 0x02;

/// C `sticks(ptr)` (mondata.c:654): it holds what it touches.
// C: mondata.c sticks
pub(crate) fn sticks(ptr: &MonsterDef) -> bool {
    let dmg = |t| ptr.attacks.iter().any(|a| a.ad == t);
    dmg(DamageType::Sticky)
        || (dmg(DamageType::Wrap) && !attacktype(ptr, AttackType::Engulf))
        || attacktype(ptr, AttackType::Hug)
}

/// What `newcham` knew before the change.
struct Before {
    olddata: Mndx,
    oldname: Option<String>,
    /// C `l_oldname`: the old form's name, which an engulfed hero breaks
    /// out of.
    l_oldname: String,
    seenorsensed: bool,
    polyspot: bool,
    /// C `context.mon_moving`.
    mon_moving: bool,
}

impl SimulationWorld {
    /// Whether the hero's form holds what it touches: whoever is stuck to her
    /// is held, and does not hold her.
    // C: botl.c bot_via_windowport; mondata.c sticks
    pub fn hero_sticks(&self) -> bool {
        self.youmonst_data().is_some_and(sticks)
    }

    /// C `newcham(mon, mdat, ncflags)`: `mon` changes shape, to `to` or at
    /// random (20 tries); its sex may change, its points keep their share,
    /// then light, invisibility, hiding, the armor that bursts, falls off
    /// or stays, the weapon it can no longer hold. False when nothing
    /// changed. `mon_moving` is C's `svc.context.mon_moving`: in the
    /// monsters' turn the new form looks for the hero again and may fear
    /// her square.
    // C: mon.c newcham
    pub fn newcham(
        &mut self,
        mon: ActorId,
        to: Option<Mndx>,
        flags: u32,
        mon_moving: bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let Some(olddata) = self.monsndx(mon) else {
            return false;
        };
        if self.arena.actors[mon].mon.cham.is_none() && !self.may_change(mon, olddata) {
            return false;
        }
        let before = Before {
            olddata,
            oldname: (flags & NC_SHOW_MSG != 0)
                .then(|| Messages::newcham_oldname(&self.monster_view(mon), self.locale)),
            l_oldname: monnam::mon_nam(&self.monster_view(mon), self.locale),
            seenorsensed: self.canspotmon(&self.arena.actors[mon]),
            polyspot: flags & NC_VIA_WAND_OR_SPELL != 0,
            mon_moving,
        };
        let mdat = match to {
            None => match self.newcham_form(mon) {
                Some(m) => m,
                None => return false,
            },
            Some(m) if self.is_genod(m) => return false, // passed in mdat is genocided
            Some(m) => m,
        };
        if mdat == olddata {
            return false; // still the same monster
        }
        self.mgender_from_permonst(mon, mdat);
        // not modelled: an endgame player monster's title (M7)
        if self.arena.actors[mon].mon.wormno != 0 {
            self.wormgone(mon); // throw tail away; the head stays on its square
        }
        let ap = self.arena.actors[mon].mon.m_ap_type;
        if ap != MApType::Nothing && self.ruleset.monsters[mdat].glyph != 'm' {
            self.seemimic(mon, events); // revert to normal monster
        }
        self.newcham_points(mon, mdat);
        self.set_mon_data(mon, mdat);
        let told = self.newcham_body(mon, &before, mdat, events);
        self.newcham_worm(mon, mdat);
        // never seen mon in present shape; newsym() may change it right back
        self.arena.actors[mon].mon.meverseen = false;
        self.shows_up(mon);
        if let Some(oldname) = before.oldname.as_ref().filter(|_| !told) {
            self.newcham_line(mon, oldname, before.seenorsensed, events);
        }
        self.newcham_after(mon, mdat, &before, events);
        if mon_moving {
            self.newcham_takes_stock(mon, events);
        }
        true
    }

    /// `newcham`'s new long worm: a tail of its own, laid at random.
    // C: part of newcham (mon.c)
    fn newcham_worm(&mut self, mon: ActorId, mdat: Mndx) {
        if self.ruleset.monsters[mdat].id == Some(Pm::LONG_WORM) && self.new_worm_tail(mon, true) {
            let at = self.arena.actors[mon].coord;
            self.place_worm_tail_randomly(mon, at);
        }
    }

    /// C `newcham` in the monsters' turn: the old form might not have been
    /// affected by Elbereth but perhaps the new form is.
    // C: part of newcham (mon.c)
    fn newcham_takes_stock(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        // give it a new chance to pinpoint the hero's location
        if self.mux(mon) != self.hero_coord() {
            self.set_apparxy(mon);
        }
        // if the hero is on Elbereth or a scare monster scroll, the new form
        // might become scared
        let mu = self.mux(mon);
        if !self.arena.actors[mon].is_peaceful && self.onscary(mu, mon) && self.monnear(mon, mu) {
            let fleetime = self.rn1(9, 2); // 2..10 turns
            self.monflee(mon, fleetime, true, true, events);
        }
    }

    /// C `newcham`'s refusals for one that is no shapeshifter: a Rider, a
    /// species of limited births; a cancelled shapeshifter is uncancelled.
    // C: part of newcham (mon.c)
    fn may_change(&mut self, mon: ActorId, olddata: Mndx) -> bool {
        let old = &self.ruleset.monsters[olddata];
        if mondata::is_rider(old) {
            return false;
        }
        // make Nazgul and erinyes immune too
        if old.id.is_some_and(|id| mbirth_limit(id) < MAXMONNO) {
            return false;
        }
        if self.arena.actors[mon].is_cancelled && !self.protection_from_shape_changers() {
            let cham = self.pm_to_cham(olddata);
            let own = cham.map(|c| self.ruleset.monsters[c].actor_species());
            self.arena.actors[mon].mon.cham = own;
            if cham.is_some() {
                self.arena.actors[mon].is_cancelled = false;
            }
        }
        true
    }

    /// C `newcham`'s random shape: `select_newcham_form` and
    /// `accept_newcham_form`, up to 20 times.
    // C: part of newcham (mon.c)
    fn newcham_form(&mut self, mon: ActorId) -> Option<Mndx> {
        for tryct in (1..=20).rev() {
            let mndx = self.select_newcham_form(mon);
            let mdat = self.accept_newcham_form(mon, mndx);
            // the first several tries want upper case on the Rogue level
            if let Some(m) = mdat.filter(|&m| tryct <= 15 || !self.lower_case_on_rogue(m)) {
                return Some(m);
            }
        }
        None
    }

    /// C `newcham`: the new form's level and points, with the same share of
    /// its maximum as before.
    // C: part of newcham (mon.c)
    fn newcham_points(&mut self, mon: ActorId, mdat: Mndx) {
        let (hpn, hpd) = (self.arena.actors[mon].hp, self.arena.actors[mon].max_hp);
        self.newmonhp(mon, mdat);
        let m = &mut self.arena.actors[mon];
        let hp = u64::from(hpn) * u64::from(m.hp) / u64::from(hpd.max(1));
        m.hp = if hp > u64::from(m.max_hp) {
            m.max_hp
        } else {
            hp as u32
        };
        if m.hp == 0 {
            m.hp = 1;
        }
    }

    /// C `newcham`: light, invisibility, hiding and the hero it holds.
    /// True when an engulfed hero was told she broke out (C's `msg = FALSE`).
    // C: part of newcham (mon.c)
    fn newcham_body(
        &mut self,
        mon: ActorId,
        before: &Before,
        mdat: Mndx,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let olddata = before.olddata;
        let rules = std::sync::Arc::clone(&self.ruleset);
        let (old, new) = (&rules.monsters[olddata], &rules.monsters[mdat]);
        if self.arena.actors[mon].mon.mleashed && !self.leashable(mon) {
            self.m_unleash(mon, true, events);
        }
        if mondata::emits_light(old) != mondata::emits_light(new) {
            self.vision.full_recalc = true; // C del_light_source, new_light_source
        }
        let m = &mut self.arena.actors[mon].mon;
        if !m.perminvis || mondata::pm_invisible(old) {
            m.perminvis = mondata::pm_invisible(new);
        }
        m.minvis = !m.invis_blkd && m.perminvis;
        if m.mundetected {
            self.hideunder(mon, events);
        }
        let holds = self.plight.ustuck == Some(mon);
        if holds && self.plight.uswallow {
            return self.newcham_expels(mon, (olddata, mdat), &before.l_oldname, events);
        } else if holds {
            let hero = self.hero.upolyd().then(|| self.youmonst_data()).flatten();
            if (!sticks(new) && !hero.is_some_and(sticks)) || mondata::unsolid(new) {
                self.unstuck(mon, events);
            }
        }
        false
    }

    /// C `newcham`'s line: it disappears, appears or turns into another.
    // C: part of newcham (mon.c)
    fn newcham_line(
        &mut self,
        mon: ActorId,
        oldname: &str,
        seenorsensed: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let view = self.monster_view(mon);
        if !self.canspotmon(&self.arena.actors[mon]) {
            // can't see or sense it now
            if seenorsensed {
                say(events, &Messages::mon_disappears(oldname, self.locale));
            }
            self.usmellmon(self.monsndx(mon), events);
        } else if !seenorsensed {
            say(events, &Messages::mon_appears(&view, self.locale));
        } else {
            say(
                events,
                &Messages::mon_turns_into(oldname, &view, self.locale),
            );
        }
    }

    /// C `newcham` after the line: a new vampire, the weapon and armor that
    /// no longer fit, and a former giant's boulders.
    // C: part of newcham (mon.c)
    fn newcham_after(
        &mut self,
        mon: ActorId,
        mdat: Mndx,
        before: &Before,
        events: &mut Vec<GameEvent>,
    ) {
        let rules = std::sync::Arc::clone(&self.ruleset);
        let new = &rules.monsters[mdat];
        let shifts = !self.protection_from_shape_changers();
        if self.arena.actors[mon].mon.cham.is_none() && new.glyph == 'V' && shifts {
            let cham = self
                .pm_to_cham(mdat)
                .map(|c| rules.monsters[c].actor_species());
            self.arena.actors[mon].mon.cham = cham;
        }
        self.possibly_unwield(mon, before.polyspot, events);
        self.mon_break_armor(mon, before.polyspot, events);
        let gloves = self.arena.actors[mon].mon.misc_worn_check & WornMask::W_ARMG.bits() != 0;
        if !gloves {
            let arg = Some(MonSelfTouch::NoLongerResistant);
            self.mselftouch(mon, arg, !before.mon_moving, events);
        }
        self.check_gear_next_turn(mon);
        // former giants can't continue carrying boulders
        if !mondata::throws_rocks(new) {
            let at = self.arena.actors[mon].coord;
            for obj in self.minvent(mon) {
                if self.otyp(obj) == Some(K::BOULDER) && self.arena.actors[mon].hp > 0 {
                    if before.polyspot {
                        self.bypass_obj(obj, events);
                    }
                    self.arena.set_location(obj, ItemLocation::Limbo);
                    if !self.flooreffects(obj, at, "", events) {
                        self.place_object_with(obj, at, events);
                    }
                }
            }
        }
        if self.is_usteed(mon) {
            let oldshape = rules.monsters[before.olddata].id;
            self.poly_steed(mon, oldshape, events);
        }
    }

    /// C `decide_to_shapeshift(mon)`: a shapeshifter changes on `rn2(6)` and
    /// then rests 3 to 12 turns; a vampire by its points, out of the hero's
    /// sight or far away.
    // C: mon.c decide_to_shapeshift
    pub fn decide_to_shapeshift(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        let was_female = self.arena.actors[mon].sex;
        let mut ptr = None;
        let dochng = if !self.is_vampshifter(mon) {
            // regular shapeshifter
            let unused = self.arena.actors[mon].mspec_used == 0;
            let change = unused && self.rn2(6) == 0;
            if change {
                self.arena.actors[mon].mspec_used = 3 + self.rn2(10) as u8;
            }
            change
        } else if self.arena.actors[mon].mon.mstrategy & STRAT_WAITFORU == 0 {
            self.vampire_shifts(mon, &mut ptr, events)
        } else {
            false
        };
        // m_calcdistress runs after the monsters' turn: mon_moving is off
        if dochng && self.newcham(mon, ptr, NC_SHOW_MSG, false, events) && self.is_vampshifter(mon)
        {
            // for vampshift, override the 10% chance for sex change
            let d = self.mon_data(mon).expect("a species");
            if !mondata::is_male(d) && !mondata::is_female(d) && !mondata::is_neuter(d) {
                self.arena.actors[mon].sex = was_female;
            }
        }
    }

    /// C `decide_to_shapeshift` for a vampire: low on points it goes back to
    /// its own shape (`rn2(4)`), a fog cloud at full points may pick another
    /// shape, a vampire in good health may shift.
    // C: part of decide_to_shapeshift (mon.c)
    fn vampire_shifts(
        &mut self,
        mon: ActorId,
        ptr: &mut Option<Mndx>,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let m = &self.arena.actors[mon];
        let (hp, max) = (m.hp, m.max_hp);
        let unseen = |w: &Self| {
            let m = &w.arena.actors[mon];
            !w.canseemon(m)
                || crate::props::effects::dist2(m.coord, w.hero_coord())
                    > i64::from(BOLT_LIM * BOLT_LIM)
        };
        let data = self.mon_data(mon).expect("a species");
        let (glyph, fog) = (data.glyph, data.id == Some(Pm::FOG_CLOUD));
        let amorphous = mondata::amorphous(data);
        if glyph == 'V' {
            return hp >= 9 * max / 10 && self.rn2(6) == 0 && unseen(self); // 'ptr' stays Null
        }
        let mut dochng = false;
        if hp <= max.div_ceil(6) && self.rn2(4) != 0 && self.cham_of(mon).is_some() {
            (*ptr, dochng) = (self.cham_of(mon), true);
        } else if fog && hp == max && self.rn2(4) == 0 && unseen(self) {
            if let Some(m) = self.pickvampshape(mon) {
                (*ptr, dochng) = (Some(m), Some(m) != self.monsndx(mon));
            }
        }
        let at = self.arena.actors[mon].coord;
        if dochng && amorphous && crate::throw::closed_door(self.level.get_tile(at)) {
            let to = ptr.map(|m| self.ruleset.monsters[m].clone());
            if let Some(c) = to.and_then(|d| self.enexto(at, &d)) {
                self.rloc_to(mon, c, events);
            }
        }
        dochng
    }

    /// C `normal_shape(mon)`: a shapeshifter takes its own shape for good, a
    /// were creature its human one, a mimic shows itself and falls asleep.
    // C: mon.c normal_shape
    pub fn normal_shape(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        if let Some(mcham) = self.cham_of(mon) {
            let mcan = self.arena.actors[mon].is_cancelled;
            // rescham and restore_cham are the hero's (her protection, her
            // arrival); not modelled: a monster's cancellation, cancel_monst()
            // of the hero's wand (M7)
            self.newcham(mon, Some(mcham), NC_SHOW_MSG, false, events);
            self.arena.actors[mon].mon.cham = None;
            // newcham() may uncancel a polymorphing monster; override that
            if mcan {
                self.arena.actors[mon].is_cancelled = true;
            }
        }
        if self
            .mdat(mon)
            .is_some_and(|d| mondata::is_were(d) && d.glyph != '@')
        {
            self.new_were(mon, events); // mon.c:4446
        }
        let m = &self.arena.actors[mon];
        if m.mon.m_ap_type != MApType::Nothing {
            if m.mon.meating == 0 {
                // make revealed mimic fall asleep in lieu of shape change
                if m.mon.m_ap_type != MApType::Monster {
                    self.arena.actors[mon].mon.msleeping = true;
                }
                self.seemimic(mon, events);
            } else {
                self.finish_meating(mon); // quickmimic: the meal ends
            }
        }
    }

    /// C `rescham()`: protection from shape changers makes every monster of
    /// the level show its own shape.
    // C: mon.c rescham
    pub fn rescham(&mut self, events: &mut Vec<GameEvent>) {
        for mon in self.fmon() {
            if self.arena.actors[mon].hp > 0 {
                self.normal_shape(mon, events);
            }
        }
    }

    /// C `m_restartcham(mtmp)`: a chameleon may change again, a sleeping
    /// mimic hides again.
    // C: mon.c m_restartcham
    fn m_restartcham(&mut self, mon: ActorId) {
        if !self.arena.actors[mon].is_cancelled {
            let cham = self.monsndx(mon).and_then(|m| self.pm_to_cham(m));
            self.arena.actors[mon].mon.cham =
                cham.map(|c| self.ruleset.monsters[c].actor_species());
        }
        let mimic = self.mon_data(mon).is_some_and(|d| d.glyph == 'm');
        if mimic && self.arena.actors[mon].mon.msleeping {
            self.set_mimic_sym(mon);
        }
    }

    /// C `restartcham()`: the ring of protection from shape changers came off.
    // C: mon.c restartcham
    pub fn restartcham(&mut self) {
        for mon in self.fmon() {
            if self.arena.actors[mon].hp > 0 {
                self.m_restartcham(mon);
            }
        }
    }

    /// C `restore_cham(mon)`: a monster of a saved level, under the hero's
    /// protection of now.
    // C: mon.c restore_cham
    pub fn restore_cham(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        if self.protection_from_shape_changers() || self.arena.actors[mon].is_cancelled {
            self.normal_shape(mon, events); // force chameleon or mimic to revert
        } else if self.arena.actors[mon].mon.cham.is_none() {
            let cham = self.monsndx(mon).and_then(|m| self.pm_to_cham(m));
            self.arena.actors[mon].mon.cham =
                cham.map(|c| self.ruleset.monsters[c].actor_species());
        }
    }
}
