//! Whom a zap hits (zap.c `bhitm`, `release_hold`).

use nethacked_arena::{ActorId, ItemId, MApType};
use nethacked_data::mondata::{is_undead, is_whirly, mindless};
use nethacked_data::monsters::MonsterSize;
use nethacked_data::props::intrinsic::TIMEOUT;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, Prop, RoleId, WornMask};
use nethacked_i18n::{grammar::an, monnam::monnam_cap, Messages};
use nethacked_types::BOLT_LIM;

use crate::afflict::{NOTELL, TELL};
use crate::events::GameEvent;
use crate::mdeath::{
    NC_SHOW_MSG, NC_VIA_WAND_OR_SPELL, NO_NC_FLAGS, XKILL_GIVEMSG, XKILL_NOCORPSE,
};
use crate::ray::{c_oclass, exclam};
use crate::world::{say, SimulationWorld};

use super::mimics::is_box_or_door;

/// What `bhitm` knows of its zap, and what comes of it.
pub(super) struct Zap {
    pub(super) mtmp: ActorId,
    pub(super) otmp: ItemId,
    pub(super) otyp: K,
    /// C's `otmp->oclass`, a wand's or a spell's.
    pub(super) oclass: i32,
    /// A mimic that plays something.
    pub(super) disguised: bool,
    /// Most zaps should wake the monster.
    pub(super) wake: bool,
    /// She wakes it, but does not anger it.
    pub(super) helpful: bool,
    pub(super) reveal_invis: bool,
    pub(super) learn_it: bool,
    /// C's `ret`: the zap ends here.
    pub(super) stops: bool,
}

impl SimulationWorld {
    /// C `bhitm(mtmp, otmp)`: the monster `mtmp` was hit by the wand, the
    /// potion or the spell `otmp`; true when the zap ends there.
    /// C does not come back from the hero's death.
    // C: zap.c bhitm
    pub(crate) fn bhitm(
        &mut self,
        mtmp: ActorId,
        otmp: ItemId,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let Some(otyp) = self.otyp(otmp) else {
            return false;
        };
        let m = &self.arena.actors[mtmp];
        self.attack.notonhead = self.attack.bhitpos != Some(m.coord);
        let mut z = Zap {
            mtmp,
            otmp,
            otyp,
            oclass: c_oclass(self.arena.items[otmp].class),
            disguised: m.mon.m_ap_type != MApType::Nothing
                && self.mdat(mtmp).is_some_and(|d| d.glyph == 'm'),
            wake: true,
            helpful: false,
            reveal_invis: false,
            learn_it: false,
            stops: false,
        };
        self.bhitm_by_kind(&mut z, events);
        if self.ending.game.is_some() {
            return z.stops;
        }
        if z.wake && !self.deadmonster(mtmp) {
            // seemimic() is done by wakeup() and might unblock vision
            self.wakeup(mtmp, !z.helpful, events);
            self.m_respond(mtmp, events);
            if self.hero_rooms.ushops[0] == 0 {
                self.hot_pursuit(mtmp, events); // only a shopkeeper pursues
            }
        }
        if z.reveal_invis && !self.deadmonster(mtmp) {
            let seen = self.attack.bhitpos.filter(|c| self.cansee(*c));
            if let Some(at) = seen.filter(|_| !self.canspotmon(&self.arena.actors[mtmp])) {
                self.map_invisible(at);
            }
        }
        if z.learn_it {
            self.learnwand(otmp);
        }
        z.stops
    }

    /// `bhitm`'s switch.
    // C: part of zap.c bhitm
    fn bhitm_by_kind(&mut self, z: &mut Zap, events: &mut Vec<GameEvent>) {
        match z.otyp {
            K::WAN_STRIKING | K::SPE_FORCE_BOLT => self.bhitm_striking(z, events),
            K::WAN_SLOW_MONSTER | K::SPE_SLOW_MONSTER | K::WAN_SPEED_MONSTER => {
                self.bhitm_speed(z, events)
            }
            K::WAN_UNDEAD_TURNING | K::SPE_TURN_UNDEAD => self.bhitm_undead(z, events),
            K::WAN_POLYMORPH | K::SPE_POLYMORPH | K::POT_POLYMORPH => {
                self.bhitm_polymorph(z, events)
            }
            K::WAN_CANCELLATION | K::SPE_CANCELLATION => {
                self.reveal_mimic(z, events);
                self.cancel_monst(z.mtmp, z.otmp, true, true, false, events);
            }
            K::WAN_TELEPORTATION | K::SPE_TELEPORT_AWAY => {
                self.reveal_mimic(z, events);
                z.reveal_invis = !self.u_teleport_mon(z.mtmp, true, events);
                z.learn_it = self.canspotmon(&self.arena.actors[z.mtmp]);
            }
            K::WAN_MAKE_INVISIBLE => self.bhitm_invisible(z, events),
            K::WAN_LOCKING | K::SPE_WIZARD_LOCK => {
                self.reveal_locked_mimic(z, events);
                z.wake = self.closeholdingtrap(z.mtmp, &mut z.learn_it, events);
            }
            K::WAN_PROBING => {
                z.wake = false;
                z.reveal_invis = true;
                self.probe_monster(z.mtmp, events);
                z.learn_it = true;
            }
            K::WAN_OPENING | K::SPE_KNOCK => self.bhitm_opening(z, events),
            K::SPE_HEALING | K::SPE_EXTRA_HEALING => self.bhitm_healing(z, events),
            K::WAN_LIGHT => {
                // (broken wand)
                if self.flash_hits_mon(z.mtmp, z.otmp, events) != 0 {
                    (z.learn_it, z.reveal_invis) = (true, true);
                }
            }
            K::WAN_SLEEP => self.bhitm_sleep(z, events),
            K::SPE_STONE_TO_FLESH => self.bhitm_stone_to_flesh(z, events),
            K::SPE_DRAIN_LIFE => self.bhitm_drain_life(z, events),
            _ => z.wake = false, // WAN_NOTHING
        }
    }

    pub(super) fn reveal_mimic(&mut self, z: &Zap, events: &mut Vec<GameEvent>) {
        if z.disguised {
            self.seemimic(z.mtmp, events);
        }
    }

    /// `bhitm`'s `box_or_door`, with `that_is_a_mimic`.
    // C: part of zap.c bhitm
    fn reveal_locked_mimic(&mut self, z: &Zap, events: &mut Vec<GameEvent>) {
        if z.disguised && is_box_or_door(&self.arena.actors[z.mtmp].mon) {
            self.that_is_a_mimic(z.mtmp, true, false, events);
        }
    }

    /// A Knight's with the artifact of the Quest, a hit counts twice; and a
    /// spell's has its bonus.
    // C: part of zap.c bhitm (dbldam)
    pub(super) fn zap_damage(&self, z: &Zap, dmg: i32) -> i32 {
        let dbldam = self.role_is(RoleId::Knight) && self.has_quest_artifact();
        let dmg = if dbldam { dmg * 2 } else { dmg };
        match z.otyp {
            K::SPE_FORCE_BOLT | K::SPE_TURN_UNDEAD | K::SPE_DRAIN_LIFE => {
                self.spell_damage_bonus(dmg)
            }
            _ => dmg,
        }
    }

    /// `bhitm` of striking and force bolt.
    // not modelled: shieldeff (M8)
    // C: part of zap.c bhitm
    fn bhitm_striking(&mut self, z: &mut Zap, events: &mut Vec<GameEvent>) {
        let mtmp = z.mtmp;
        z.reveal_invis = true;
        z.learn_it = self.attack.bhitpos.is_some_and(|c| self.cansee(c));
        let text = match z.otyp {
            K::SPE_FORCE_BOLT => "spell",
            _ => "wand",
        };
        if self.resists_magm(mtmp) {
            // match effect on player
            if self.arena.actors[mtmp].mon.m_ap_type != MApType::Monster {
                self.reveal_mimic(z, events);
            }
            say(events, Messages::boing(self.locale));
        } else if self.plight.uswallow || (self.rnd(20) as i32) < 10 + self.find_mac(mtmp) {
            self.reveal_mimic(z, events);
            let dmg = self.d(2, 12) as i32;
            let dmg = self.zap_damage(z, dmg);
            self.ray_hit(text, mtmp, exclam(dmg), events);
            let (hp, struck) = (self.arena.actors[mtmp].hp, events.len());
            self.resist(mtmp, z.oclass, dmg, TELL, events);
            self.show_blow(mtmp, hp, struck, events);
        } else {
            if !z.disguised {
                self.ray_miss(text, mtmp, events);
            }
            z.learn_it = false;
        }
    }

    /// The blow that took `mtmp` down from `hp`, for who shows it, ahead of
    /// the lines of its death at `at`.
    fn show_blow(&self, mtmp: ActorId, hp: u32, at: usize, events: &mut Vec<GameEvent>) {
        let lethal = self.deadmonster(mtmp);
        let left = match lethal {
            true => 0,
            false => self.arena.actors[mtmp].hp,
        };
        let blow = GameEvent::AttackLanded {
            attacker: self.player_id,
            target: mtmp,
            damage: hp.saturating_sub(left),
            lethal,
        };
        events.insert(at, blow);
    }

    /// `bhitm` of slowing and of speed.
    // C: part of zap.c bhitm
    fn bhitm_speed(&mut self, z: &mut Zap, events: &mut Vec<GameEvent>) {
        let (mtmp, faster) = (z.mtmp, z.otyp == K::WAN_SPEED_MONSTER);
        z.helpful = faster; // wake but don't anger a peaceful target
        if self.resist(mtmp, z.oclass, 0, NOTELL, events) {
            return;
        }
        self.reveal_mimic(z, events);
        self.mon_adjust_speed(mtmp, if faster { 1 } else { -1 }, Some(z.otmp), events);
        self.check_gear_next_turn(mtmp); // might want speed boots
        if !faster && self.engulfing_u(mtmp) && self.mdat(mtmp).is_some_and(is_whirly) {
            let view = self.monster_view(mtmp);
            for line in Messages::disrupt_engulfer(&view, self.locale) {
                say(events, &line);
            }
            self.expels(mtmp, None, true, events);
        }
    }

    /// `bhitm` of undead turning.
    // C: part of zap.c bhitm
    fn bhitm_undead(&mut self, z: &mut Zap, events: &mut Vec<GameEvent>) {
        let mtmp = z.mtmp;
        z.wake = self.unturn_dead(mtmp, events) != 0;
        if !self.mdat(mtmp).is_some_and(is_undead) && !self.is_vampshifter(mtmp) {
            return;
        }
        z.reveal_invis = true;
        z.wake = true;
        let dmg = self.rnd(8) as i32;
        let dmg = self.zap_damage(z, dmg);
        self.zapping.bypasses = true; // for make_corpse()
        if !self.resist(mtmp, z.oclass, dmg, NOTELL, events) && !self.deadmonster(mtmp) {
            self.monflee(mtmp, 0, false, true, events);
        }
    }

    /// `bhitm` of polymorph: by a zap, a spell or a thrown potion.
    // not modelled: shieldeff_mon (M8)
    // C: part of zap.c bhitm
    fn bhitm_polymorph(&mut self, z: &mut Zap, events: &mut Vec<GameEvent>) {
        let mtmp = z.mtmp;
        let long_worm = |w: &Self| w.monsndx(mtmp) == w.species_index(M::LONG_WORM);
        // a long worm with mcorpsenm was polymorphed by the current zap and
        // is not affected if hit again
        if long_worm(self) && self.arena.actors[mtmp].mon.mcorpsenm.is_some() {
            return;
        }
        if self.resists_magm(mtmp) || self.resist(mtmp, z.oclass, 0, NOTELL, events) {
            return;
        }
        let sees = self.canseemon(&self.arena.actors[mtmp]);
        let give_msg = !self.hallucination() && (sees || self.engulfing_u(mtmp));
        let polyspot = z.otyp != K::POT_POLYMORPH;
        if polyspot {
            // what it drops won't be hit by this zap
            for obj in self.arena.items_carried_by(mtmp) {
                self.bypass_obj(obj, events);
            }
        }
        // natural shapechangers aren't affected by system shock
        if self.arena.actors[mtmp].mon.cham.is_none() && self.rn2(25) == 0 {
            if sees {
                let who = monnam_cap(&self.monster_view(mtmp), self.locale);
                say(events, &Messages::mon_shudders(&who, self.locale));
                z.learn_it = true;
            }
            self.xkilled(mtmp, XKILL_GIVEMSG | XKILL_NOCORPSE, events);
        } else if self.zapped_into_newcham(mtmp, polyspot, give_msg, events)
            && give_msg
            && (self.canspotmon(&self.arena.actors[mtmp]) || self.engulfing_u(mtmp))
        {
            z.learn_it = true;
        }
        if !self.deadmonster(mtmp) && long_worm(self) {
            // it became a long worm on the current zap: hits on its new tail
            // don't transform it again; clear_bypasses() cleans up
            self.arena.actors[mtmp].mon.mcorpsenm = Some(M::LONG_WORM.0.into());
            self.zapping.bypasses = true;
        }
    }

    /// `bhitm`'s two `newcham`: a new shape or, for want of one, the
    /// original.
    // C: part of zap.c bhitm
    fn zapped_into_newcham(
        &mut self,
        mtmp: ActorId,
        polyspot: bool,
        give_msg: bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let mut flags = NO_NC_FLAGS;
        if polyspot {
            flags |= NC_VIA_WAND_OR_SPELL;
        }
        if give_msg {
            flags |= NC_SHOW_MSG;
        }
        if self.newcham(mtmp, None, flags, false, events) {
            return true;
        }
        let own = self.cham_of(mtmp);
        own.is_some() && self.newcham(mtmp, own, flags, false, events)
    }

    /// `bhitm` of make invisible.
    // C: part of zap.c bhitm
    fn bhitm_invisible(&mut self, z: &mut Zap, events: &mut Vec<GameEvent>) {
        let mtmp = z.mtmp;
        let oldinvis = self.arena.actors[mtmp].mon.minvis;
        let couldsee = self.canseemon(&self.arena.actors[mtmp]);
        self.reveal_mimic(z, events);
        // name it before altering its visibility
        let who = monnam_cap(&self.monster_view(mtmp), self.locale);
        self.mon_set_minvis(mtmp, false);
        if !oldinvis && self.knowninvisible(mtmp) {
            say(events, &Messages::turns_transparent(&who, self.locale));
            z.reveal_invis = true;
            z.learn_it = true;
        } else if couldsee && !self.canseemon(&self.arena.actors[mtmp]) {
            say(events, &Messages::mon_vanishes(&who, self.locale));
        }
    }

    /// C `knowninvisible(mon)`: she knows that it is there and invisible.
    // C: display.h knowninvisible
    fn knowninvisible(&self, mon: ActorId) -> bool {
        let m = &self.arena.actors[mon];
        let detects = self.uprop(Prop::DetectMonsters);
        let near = crate::props::effects::dist2(m.coord, self.hero_coord())
            <= i64::from(BOLT_LIM * BOLT_LIM);
        m.mon.minvis
            && ((self.cansee(m.coord)
                && (self.see_invisible() || detects.intrinsic != 0 || detects.extrinsic != 0))
                || (!self.blind() && self.uprop(Prop::Telepat).intrinsic & TIMEOUT != 0 && near))
    }

    /// `bhitm` of opening and knock.
    // C: part of zap.c bhitm
    fn bhitm_opening(&mut self, z: &mut Zap, events: &mut Vec<GameEvent>) {
        let mtmp = z.mtmp;
        self.reveal_locked_mimic(z, events);
        z.wake = false; // don't want immediate counterattack
        if self.plight.ustuck == Some(mtmp) {
            self.release_hold(events);
            z.learn_it = true;
        } else if self.openholdingtrap(mtmp, &mut z.learn_it, events)
            || self.openfallingtrap(mtmp, true, &mut z.learn_it, events)
        {
            // it might now be on the migrating monsters list
        } else if z.otyp == K::SPE_KNOCK {
            z.wake = true;
            z.stops = true;
            self.knocked_back(mtmp, events);
        } else if let Some(saddle) = self.which_armor(mtmp, WornMask::W_SADDLE) {
            self.saddle_falls(mtmp, saddle, events);
        }
    }

    /// `bhitm` of knock: a small monster is thrown away from her.
    // C: part of zap.c bhitm
    fn knocked_back(&mut self, mtmp: ActorId, events: &mut Vec<GameEvent>) {
        let (at, me) = (self.arena.actors[mtmp].coord, self.hero_coord());
        let small = self
            .mdat(mtmp)
            .is_some_and(|d| d.size < MonsterSize::Medium);
        let moves = small && !self.m_is_steadfast(mtmp);
        if self.canseemon(&self.arena.actors[mtmp]) {
            let who = monnam_cap(&self.monster_view(mtmp), self.locale);
            say(events, &Messages::knocked_back(&who, moves, self.locale));
        }
        if moves {
            let (dx, dy) = (at.x as i32 - me.x as i32, at.y as i32 - me.y as i32);
            let range = self.rnd(2) as i32;
            self.mhurtle(mtmp, dx, dy, range, events);
        }
        if !self.deadmonster(mtmp) {
            let angers = !self.mdat(mtmp).is_some_and(mindless);
            self.wakeup(mtmp, angers, events);
            self.abuse_dog(mtmp, events);
        }
    }

    /// `bhitm` of opening: the saddle comes off.
    // C: part of zap.c bhitm
    fn saddle_falls(&mut self, mtmp: ActorId, saddle: ItemId, events: &mut Vec<GameEvent>) {
        let at = self.arena.actors[mtmp].coord;
        let spots = self.canspotmon(&self.arena.actors[mtmp]);
        let name = self.distant_name(saddle, nethacked_i18n::objnam::xname);
        let who = monnam_cap(&self.monster_view(mtmp), self.locale);
        let whose = format!("{} {name}", nethacked_i18n::grammar::s_suffix(&who));
        if self.cansee(at) {
            let what = match spots {
                true => whose,
                false => nethacked_i18n::capitalize_first(&an(&name)),
            };
            let line = Messages::saddle_falls(&what, Some(self.surface(at)), self.locale);
            say(events, &line);
        } else if spots {
            say(events, &Messages::saddle_falls(&whose, None, self.locale));
        }
        self.mdrop_obj(mtmp, saddle, false, events);
    }
}
