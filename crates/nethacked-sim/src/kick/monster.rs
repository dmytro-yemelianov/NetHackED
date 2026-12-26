//! The hero's kick at a monster (C dokick.c `maybe_kick_monster`,
//! `kick_monster`, `kickdmg`).

use nethacked_arena::{ActorId, MApType};
use nethacked_core::ac::ArmorSlot;
use nethacked_data::mondata::{
    bigmonst, can_teleport, haseyes, is_floater, is_flyer, is_undead, nohands, nolimbs, slithy,
    thick_skinned, verysmall,
};
use nethacked_data::{MonsterSpeciesId as M, RoleId, WornMask};
use nethacked_i18n::monnam::{monnam_cap, x_monnam, Article};
use nethacked_i18n::{Evasion, KickLine, Messages};
use nethacked_types::{Alignment, AttackType as At, Coord, Skill};

use super::Aim;
use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::mgear::species::attacktype;
use crate::mhitu::getmattk::NATTK;
use crate::mon_types::{MAttk, MTrap, MmFlags};
use crate::monmove::isok;
use crate::mtravel::levels::helpless;
use crate::question::PendingQuestion;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// Whether the hero has the kick of a form.
    // C: dokick.c kick_monster
    fn kicks_as_a_form(&self) -> bool {
        let form = self.youmonst_data();
        self.hero.upolyd() && form.is_some_and(|d| attacktype(d, At::Kick))
    }

    /// C `maybe_kick_monster(mon, x, y)`: whether the kick goes on. A hidden
    /// monster found, a refusal and a faint stop it. `false` with a pending
    /// question: the answer goes on ([`Self::kick_agreed`]).
    // C: dokick.c maybe_kick_monster
    pub(super) fn maybe_kick_monster(
        &mut self,
        mon: ActorId,
        at: Coord,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        self.attack.bhitpos = Some(at);
        self.attack.notonhead = self.arena.actors[mon].coord != at;
        let m = &self.arena.actors[mon];
        // attack even if invisible
        let forcefight = !(m.is_peaceful || m.tameness > 0) || !self.canspotmon(m);
        if self.attack_checks(mon, None, forcefight, events) {
            if let Some(PendingQuestion::Attack(q)) = &mut self.pending {
                q.asker = crate::question::Asker::Kick(at);
            }
            return false;
        }
        !self.overexertion(events)
    }

    /// She said yes to "Really attack?": the kick at `at` goes on.
    // C: dokick.c maybe_kick_monster, dokick
    pub(crate) fn kick_agreed(&mut self, mon: ActorId, at: Coord, events: &mut Vec<GameEvent>) {
        if self.overexertion(events) {
            return;
        }
        let u = self.hero_coord();
        let dir = (at.x as i32 - u.x as i32, at.y as i32 - u.y as i32);
        self.kick_lands_on(mon, at, dir, events);
    }

    /// `dokick` with a monster on the square: the noise, the kick, the 'I' of
    /// one she does not see, and the recoil of a floating hero.
    // C: dokick.c dokick
    pub(super) fn kick_lands_on(
        &mut self,
        mon: ActorId,
        at: Coord,
        dir: (i32, i32),
        events: &mut Vec<GameEvent>,
    ) {
        events.push(GameEvent::KickSwung { at });
        self.wake_nearby(false, events);
        events.extend(self.u_wipe_engr(2));
        let marked = self.level.remembered_unseen.contains(&at);
        // for the recoil, in case it gets killed
        let mass = self.mdat(mon).map_or(0, |d| i64::from(d.body_weight));
        self.kick_monster(mon, Aim { at: Some(at), dir }, events);
        if self.ending.game.is_some() {
            return;
        }
        let there = self.arena.actors.get(mon);
        match there.filter(|m| !m.is_dead && m.hp > 0) {
            // what she thought was there before the kick stays
            None if !marked => _ = self.unmap_invisible(at),
            None => {}
            Some(m) => {
                let unseen = !self.canspotmon(m) && m.coord == at;
                if unseen && !marked && !self.engulfing_u(mon) {
                    self.map_invisible(at);
                }
            }
        }
        if self.is_airlevel() || self.levitation() {
            let own = self.youmonst_data().map_or(0, |d| i64::from(d.body_weight));
            let load = own + i64::from(self.hero_carried_weight());
            let range = (3 * mass / load.max(1)).max(1);
            self.hurtle(-dir.0, -dir.1, range as i32, true, events);
        }
    }

    /// C `passive(mon, uarmf, mhit, malive, AT_KICK, FALSE)`.
    fn kick_answered(&mut self, mon: ActorId, hit: bool, alive: bool, ev: &mut Vec<GameEvent>) {
        let boots = self.worn_in(ArmorSlot::Boots);
        self.passive(mon, boots, hit, alive, At::Kick, false, ev);
    }

    /// The kicks of a form that kicks: normal attacks, not special. If it
    /// has more than one kick attack, she gets all of them.
    // C: part of dokick.c kick_monster
    fn kicks_of_the_form(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        let (tmp, penalty) = self.find_roll_to_hit(mon, At::Kick, None, &mut 0, events);
        self.mon_maybe_unparalyze(mon);
        for i in 0..NATTK {
            // first of two kicks might have provoked counterattack that has
            // incapacitated the hero (ie, floating eye)
            if self.hero_helpless() || self.ending.game.is_some() {
                break;
            }
            // read again each time: a passive answer may have ended the form
            let form = self.youmonst_data();
            let uattk = form.and_then(|d| d.attacks.get(i)).copied();
            let Some(uattk) = uattk.filter(|a| a.at == At::Kick) else {
                continue;
            };
            let kickdieroll = self.rnd(20) as i32;
            let feet = WornMask::W_ARMF;
            let (specialdmg, _) = self.special_dmgval(self.player_id, mon, feet);
            let whom = self.mon_nam(&self.arena.actors[mon]);
            if self.weapon_target(mon).shade && specialdmg == 0 {
                // doesn't matter whether it would have hit or missed, and
                // shades have no passive counterattack
                say(events, &Messages::kick_passes_through(&whom, self.locale));
                break; // skip any additional kicks
            }
            if tmp <= kickdieroll {
                self.missum(mon, &uattk, tmp + penalty > kickdieroll, events);
                self.kick_answered(mon, false, true, events);
                continue;
            }
            say(events, &Messages::you_kick(&whom, self.locale));
            let sum = self.damageum(mon, &uattk, specialdmg, events);
            let died = sum.contains(MAttk::DEF_DIED);
            self.kick_answered(mon, sum != MAttk::MISS, !died, events);
            if died {
                break; // Defender died
            }
        }
    }

    /// C `kick_monster(mon, x, y)`.
    // C: dokick.c kick_monster
    fn kick_monster(&mut self, mon: ActorId, aim: Aim, events: &mut Vec<GameEvent>) {
        // anger target even if wild miss will occur
        self.setmangry(mon, true, events);
        let small = |d: &nethacked_data::ruleset::MonsterDef| verysmall(d) && !is_flyer(d);
        if self.levitation() && self.rn2(3) == 0 && self.mdat(mon).is_some_and(small) {
            self.kick_says(KickLine::FloatingMiss, events);
            self.exercise(Attr::Dex, false, events);
            return self.kick_answered(mon, false, true, events);
        }
        self.kick_reveals(mon, events);
        if self.kicks_as_a_form() {
            return self.kicks_of_the_form(mon, events);
        }
        let Some(clumsy) = self.kick_is_clumsy() else {
            self.kick_says(KickLine::NoDamage, events);
            return self.kick_answered(mon, false, true, events);
        };
        let name = self.mon_nam(&self.arena.actors[mon]);
        say(events, &Messages::you_kick(&name, self.locale));
        if self.kick_avoided(mon, aim, clumsy, events) {
            return self.kick_answered(mon, false, true, events);
        }
        self.kickdmg(mon, aim.dir, clumsy, events);
    }

    /// `kick_monster`: a hidden target shows, even if the kick will miss.
    // C: dokick.c kick_monster
    fn kick_reveals(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        let m = &self.arena.actors[mon].mon;
        let posed = m.m_ap_type != MApType::Nothing;
        if !m.mundetected && (!posed || m.m_ap_type == MApType::Monster) {
            return;
        }
        if posed {
            self.seemimic(mon, events);
        }
        self.arena.actors[mon].mon.mundetected = false;
        let m = &self.arena.actors[mon];
        let what = if self.canspotmon(m) {
            let view = self.monster_view(mon);
            Some(x_monnam(&view, Article::A, None, 0, false, self.locale))
        } else {
            let at = self.attack.bhitpos.unwrap_or(m.coord);
            self.map_invisible(at);
            None
        };
        say(
            events,
            &Messages::kick_reveals(what.as_deref(), self.locale),
        );
    }

    /// `kick_monster`: over 70% of what she can carry, a kick may do no
    /// damage (`None`) or be clumsy; fumbling and bulky armor make it clumsy.
    // C: dokick.c kick_monster
    fn kick_is_clumsy(&mut self) -> Option<bool> {
        let (i, j) = (-self.inv_weight(), i64::from(self.hero_weight_capacity()));
        let mut clumsy = false;
        if i < (j * 3) / 10 {
            let odds = match () {
                () if i < j / 10 => 2,
                () if i < j / 5 => 3,
                () => 4,
            };
            if self.rn2(odds) == 0 {
                return self.martial().then_some(false);
            }
            clumsy = i < j / 10 || self.rn2(if i < j / 5 { 2 } else { 3 }) == 0;
        }
        if self.fumbling() {
            return Some(true);
        }
        let suit = self
            .worn_in(ArmorSlot::Suit)
            .and_then(|s| self.weapon_obj(s));
        // C oc_bulky shares its field with oc_bimanual
        let bulky = suit.is_some_and(|s| s.bimanual);
        if bulky && self.acurr(Attr::Dex) < self.rnd(25) as i32 {
            return Some(true);
        }
        Some(clumsy)
    }

    /// `kick_monster`: the target blocks the kick or gets out of its way.
    // C: dokick.c kick_monster
    fn kick_avoided(
        &mut self,
        mon: ActorId,
        aim: Aim,
        clumsy: bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let Some(d) = self.mdat(mon) else {
            return false;
        };
        let (big, hands) = (bigmonst(d), !nohands(d));
        let fit = !thick_skinned(d) && d.glyph != ';' && haseyes(d) && d.speed >= 12;
        let way = match () {
            () if can_teleport(d) && !self.noteleport_level(mon) => Evasion::Teleports,
            () if is_floater(d) => Evasion::Floats,
            () if is_flyer(d) => Evasion::Swoops,
            () if nolimbs(d) || slithy(d) => Evasion::Slides,
            () => Evasion::Jumps,
        };
        if self.rn2(if clumsy { 3 } else { 4 }) != 0 || (big && !clumsy) {
            return false;
        }
        let m = &self.arena.actors[mon].mon;
        let able = m.mcansee && !m.mtrapped && m.mcanmove && !m.mstun && !m.mconf && !m.msleeping;
        if !(fit && able) {
            return false;
        }
        if hands && self.rn2(if self.martial() { 5 } else { 3 }) == 0 {
            let who = monnam_cap(&self.monster_view(mon), self.locale);
            say(
                events,
                &Messages::blocks_your_kick(&who, clumsy, self.locale),
            );
            return true;
        }
        self.maybe_mnexto(mon, events);
        let now = self.arena.actors[mon].coord;
        let Some(at) = aim.at.filter(|at| *at != now) else {
            return false;
        };
        self.unmap_invisible(at);
        let who = monnam_cap(&self.monster_view(mon), self.locale);
        say(
            events,
            &Messages::evades_your_kick(&who, way, clumsy, self.locale),
        );
        true
    }

    /// C `check_caitiff(mon)`: a Knight does not strike the helpless or the
    /// fleeing, nor a Samurai the peaceful.
    // C: uhitm.c check_caitiff
    pub(crate) fn check_caitiff(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        if self.alignment_record <= -10 {
            return;
        }
        let m = &self.arena.actors[mon];
        let knight = self.role_id == Some(RoleId::Knight);
        let lawful = self.hero_alignment() == Alignment::Lawful;
        let weak = helpless(m) || (m.is_fleeing && !m.mon.mavenge);
        let line = if knight && lawful && !self.mdat(mon).is_some_and(is_undead) && weak {
            KickLine::Caitiff
        } else if self.role_is(nethacked_data::RoleId::Samurai) && m.is_peaceful {
            KickLine::Dishonorable
        } else {
            return;
        };
        self.kick_says(line, events);
        self.adjalign_now(-1);
    }

    /// C `kickdmg(mon, clumsy)`: the damage of a kick, the reeling of what a
    /// martial artist kicks, the monster's answer and its death.
    // C: dokick.c kickdmg
    fn kickdmg(&mut self, mon: ActorId, dir: (i32, i32), clumsy: bool, ev: &mut Vec<GameEvent>) {
        let mut dmg = (self.acurrstr() + self.acurr(Attr::Dex) + self.acurr(Attr::Con)) / 15;
        if self.wears_kicking_boots() {
            dmg += 5;
        }
        // excessive wt affects dex, so it affects dmg
        if clumsy {
            dmg /= 2;
        }
        let shade = self.mdat(mon).is_some_and(|d| d.id == Some(M::SHADE));
        // kicking a dragon or an elephant will not harm it
        if shade || self.mdat(mon).is_some_and(thick_skinned) {
            dmg = 0;
        }
        let special = self
            .special_dmgval(self.player_id, mon, nethacked_data::WornMask::W_ARMF)
            .0;
        if shade && special == 0 {
            // no skill, no abuse, no fright, and no passive counterattack
            return self.kick_says(KickLine::PassesThrough, ev);
        }
        if self.arena.actors[mon].mon.m_ap_type != MApType::Nothing {
            self.seemimic(mon, ev);
        }
        self.check_caitiff(mon, ev);
        self.kick_frightens_pet(mon, dmg, ev);
        let mut skilled = false;
        if dmg > 0 {
            // convert potential damage to actual damage
            dmg = self.rnd(dmg as u32) as i32;
            if self.martial() {
                skilled = dmg > 1;
                dmg += self.rn2((self.acurr(Attr::Dex) / 2 + 1) as u32) as i32;
            }
            // a good kick exercises your dex
            self.exercise(Attr::Dex, true, ev);
        }
        let boots = self.worn_in(ArmorSlot::Boots);
        let spe = boots.map_or(0, |b| i32::from(self.arena.items[b].enchantment));
        dmg += special + spe + self.progress.udaminc;
        if dmg > 0 {
            let m = &mut self.arena.actors[mon];
            m.hp = m.hp.saturating_sub(dmg as u32);
            let (at, lethal) = (m.coord, m.hp == 0);
            ev.push(GameEvent::KickLanded { at, lethal });
        }
        let trapkilled = self.kick_reels(mon, dir, ev);
        if self.arena.actors.contains_key(mon) {
            let alive = !trapkilled && self.arena.actors[mon].hp > 0;
            self.kick_answered(mon, true, alive, ev);
            if !alive && !trapkilled && self.ending.game.is_none() {
                self.killed(mon, ev);
            }
        }
        if skilled {
            self.use_skill(Some(Skill::MARTIAL_ARTS), 1, ev);
        }
    }

    /// `kickdmg`: a kicked pet is abused, and one still tame flees.
    // C: dokick.c kickdmg
    fn kick_frightens_pet(&mut self, mon: ActorId, dmg: i32, events: &mut Vec<GameEvent>) {
        if self.arena.actors[mon].tameness == 0 {
            return;
        }
        self.abuse_dog(mon, events);
        if self.arena.actors[mon].tameness != 0 {
            let time = if dmg > 0 {
                self.rnd(dmg as u32) as i32
            } else {
                1
            };
            self.monflee(mon, time, false, false, events);
        } else {
            self.arena.actors[mon].is_fleeing = false;
        }
    }

    /// `kickdmg`: one time in three, a martial artist's kick sends the target
    /// a square back; whether a trap there killed it.
    // C: dokick.c kickdmg
    fn kick_reels(&mut self, mon: ActorId, dir: (i32, i32), events: &mut Vec<GameEvent>) -> bool {
        let big = self.mdat(mon).is_some_and(bigmonst);
        if self.arena.actors[mon].hp == 0 || !self.martial() || big || self.rn2(3) != 0 {
            return false;
        }
        let m = &self.arena.actors[mon];
        if !m.mon.mcanmove || self.plight.ustuck == Some(mon) || m.mon.mtrapped {
            return false;
        }
        let to = isok(m.coord.x as i32 + dir.0, m.coord.y as i32 + dir.1);
        let Some(to) = to.filter(|c| self.goodpos_mon(*c, mon, MmFlags::NONE)) else {
            return false;
        };
        let who = monnam_cap(&self.monster_view(mon), self.locale);
        say(events, &Messages::reels_from_blow(&who, self.locale));
        if !self.m_in_out_region(mon, to, events) {
            return false;
        }
        self.place_monster(mon, to);
        self.set_apparxy(mon);
        self.mintrap(mon, 0, events) == MTrap::Killed
    }
}
