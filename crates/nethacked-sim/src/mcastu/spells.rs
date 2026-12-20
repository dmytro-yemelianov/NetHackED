//! The spells of monster wizards and clerics (C mcastu.c `mcast_spell`,
//! `m_cure_self` and the `mcast_*` it calls).

use nethacked_arena::ActorId;
use nethacked_data::attack_tables::*;
use nethacked_data::mondata::{is_demon, nonliving};
use nethacked_i18n::monnam::Sex;
use nethacked_i18n::{CastLine, Messages, MonGender, SpellAim};
use nethacked_types::DamageType;

use super::is_undirected_spell;
use crate::events::GameEvent;
use crate::helpless::MultiReason;
use crate::monmove::lined::{M_SEEN_ELEC, M_SEEN_FIRE, M_SEEN_MAGR, M_SEEN_REFL};
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `mcast_spell(mtmp, dmg, spellnum)` (mcastu.c:807): the spell, and
    /// the damage it leaves. A zero `dmg` is a spell not cast at the hero.
    // C: mcastu.c mcast_spell
    pub(crate) fn mcast_spell(
        &mut self,
        mtmp: ActorId,
        dmg: i32,
        spellnum: usize,
        events: &mut Vec<GameEvent>,
    ) {
        if dmg < 0 || (dmg == 0 && !is_undirected_spell(spellnum)) {
            return; // C impossible(): negative damage, or directed at no one
        }
        let locale = self.locale;
        let line = |l| Messages::cast_line(l, locale);
        let dmg = match spellnum {
            MCAST_DEATH_TOUCH => self.mcast_death_touch(mtmp, events),
            MCAST_CLONE_WIZ => self.mcast_clone_wiz(mtmp, events),
            MCAST_SUMMON_MONS => self.mcast_summon_mons(mtmp, events),
            MCAST_AGGRAVATION => {
                say(events, line(CastLine::MonstersAware));
                self.aggravate(events);
                0
            }
            MCAST_CURSE_ITEMS => {
                say(events, line(CastLine::NeedHelp));
                self.rndcurse(events);
                0
            }
            MCAST_DESTRY_ARMR => self.mcast_destroy_armor(events),
            MCAST_WEAKEN_YOU => self.mcast_weaken_you(mtmp, events), // drain strength
            MCAST_DISAPPEAR => self.mcast_disappear(mtmp, events),   // makes self invisible
            MCAST_STUN_YOU => self.mcast_stun_you(events),
            MCAST_HASTE_SELF => {
                self.mon_adjust_speed(mtmp, 1, None, events);
                0
            }
            MCAST_CURE_SELF => self.m_cure_self(mtmp, dmg, events),
            MCAST_PSI_BOLT => self.mcast_psi_bolt(dmg, events),
            MCAST_GEYSER => self.mcast_geyser(events),
            MCAST_FIRE_PILLAR => self.mcast_fire_pillar(mtmp, events),
            MCAST_LIGHTNING => self.mcast_lightning(mtmp, events),
            MCAST_INSECTS => {
                self.mcast_insects(mtmp, events);
                0
            }
            MCAST_BLIND_YOU => self.mcast_blind_you(events),
            MCAST_PARALYZE => self.mcast_paralyze(mtmp, events),
            MCAST_CONFUSE_YOU => self.mcast_confuse_you(mtmp, events),
            MCAST_OPEN_WOUNDS => self.mcast_open_wounds(dmg, events),
            _ => 0, // C impossible(): invalid magic spell
        };
        if dmg != 0 {
            self.mdamageu(mtmp, dmg, events);
        }
    }

    /// C `m_cure_self(mtmp, dmg)` (mcastu.c:308).
    // C: mcastu.c m_cure_self
    fn m_cure_self(&mut self, mtmp: ActorId, dmg: i32, events: &mut Vec<GameEvent>) -> i32 {
        let m = &self.arena.actors[mtmp];
        if m.hp >= m.max_hp {
            return dmg;
        }
        if self.canseemon(m) {
            let who = self.caster_monnam(mtmp);
            say(events, &Messages::looks_better(&who, self.locale));
        }
        // note: player healing does 6d4; this used to do 1d8
        let amt = self.d(3, 6) as i32;
        self.healmon(mtmp, amt, 0);
        0
    }

    /// C `mcast_death_touch(mtmp)` (mcastu.c:387).
    // C: mcastu.c mcast_death_touch
    fn mcast_death_touch(&mut self, mtmp: ActorId, events: &mut Vec<GameEvent>) -> i32 {
        // mhe(): pronoun_gender(mtmp, PRONOUN_HALLU), rn2(4) when hallucinating
        let he = match self.mon_gender(mtmp) {
            MonGender::Male => Sex::Male,
            MonGender::Female => Sex::Female,
            MonGender::Neuter => Sex::Neuter,
            MonGender::Group => Sex::Group,
        }
        .he(self.locale);
        say(events, &Messages::touch_of_death_used(he, self.locale));
        let locale = self.locale;
        let line = |l| Messages::cast_line(l, locale);
        // not modelled: a polymorphed hero's form, youmonst.data (M7)
        if self
            .youmonst_data()
            .is_some_and(|d| nonliving(d) || is_demon(d))
        {
            say(events, line(CastLine::NoDeader));
        } else if !self.antimagic() && self.rn2(self.arena.actors[mtmp].level) > 12 {
            if self.hallucination() {
                say(events, line(CastLine::OutOfBody));
            } else {
                self.touch_of_death(mtmp, events);
            }
            self.monstunseesu(M_SEEN_MAGR);
        } else {
            if self.antimagic() {
                // not modelled: shieldeff (M8)
                self.monstseesu(M_SEEN_MAGR);
            }
            say(events, line(CastLine::Lucky));
        }
        0
    }

    /// C `mcast_clone_wiz(mtmp)` (mcastu.c:410).
    // C: mcastu.c mcast_clone_wiz
    fn mcast_clone_wiz(&mut self, mtmp: ActorId, events: &mut Vec<GameEvent>) -> i32 {
        if self.arena.actors[mtmp].mon.iswiz && self.attack.no_of_wizards == 1 {
            say(
                events,
                Messages::cast_line(CastLine::DoubleTrouble, self.locale),
            );
            self.clonewiz(events);
        } // else C impossible(): bad wizard cloning
        0
    }

    /// C `mcast_summon_mons(mtmp)` (mcastu.c:420).
    // C: mcastu.c mcast_summon_mons
    fn mcast_summon_mons(&mut self, mtmp: ActorId, events: &mut Vec<GameEvent>) -> i32 {
        let count = self.nasty(Some(mtmp), events);
        if count == 0 {
            // nothing was created?
        } else if self.arena.actors[mtmp].mon.iswiz {
            // not modelled: SetVoice (M8)
            say(events, Messages::destroy_the_thief(count != 1, self.locale));
        } else {
            // messages not quite right if plural monsters created but only
            // a single monster is seen
            let aim = match self.spell_aim(mtmp) {
                SpellAim::AtYou => SpellAim::Undirected,
                aim => aim,
            };
            say(
                events,
                &Messages::monsters_appear(count == 1, aim, self.locale),
            );
        }
        0
    }

    /// C `mcast_destroy_armor()` (mcastu.c:451).
    // C: mcastu.c mcast_destroy_armor
    fn mcast_destroy_armor(&mut self, events: &mut Vec<GameEvent>) -> i32 {
        if self.antimagic() {
            // not modelled: shieldeff (M8)
            self.monstseesu(M_SEEN_MAGR);
            say(
                events,
                Messages::cast_line(CastLine::FieldOfForce, self.locale),
            );
        } else if !self.destroy_arm(events) {
            say(
                events,
                Messages::cast_line(CastLine::SkinItches, self.locale),
            );
        } else {
            // monsters only realize you aren't magic-protected if armor is
            // actually destroyed
            self.monstunseesu(M_SEEN_MAGR);
        }
        0
    }

    /// C `mcast_weaken_you(mtmp, dmg)` (mcastu.c:467).
    // C: mcastu.c mcast_weaken_you
    fn mcast_weaken_you(&mut self, mtmp: ActorId, events: &mut Vec<GameEvent>) -> i32 {
        if self.antimagic() {
            // not modelled: shieldeff (M8)
            self.monstseesu(M_SEEN_MAGR);
            say(
                events,
                Messages::cast_line(CastLine::MomentarilyWeakened, self.locale),
            );
            return 0;
        }
        say(
            events,
            Messages::cast_line(CastLine::SuddenlyWeaker, self.locale),
        );
        // paranoia since only chosen when m_lev is high
        let mut dmg = (self.arena.actors[mtmp].level as i32 - 6).max(1);
        if self.half_spell_damage() {
            dmg = (dmg + 1) / 2;
        }
        let num = self.rnd(dmg as u32) as i32;
        let kbuf = self.death_inflicted_by("strength loss", Some(mtmp));
        events.extend(self.losestr(num, crate::end::Killer::by(kbuf)));
        // not killed if we get here
        self.monstunseesu(M_SEEN_MAGR);
        0
    }

    /// C `mcast_disappear(mtmp)` (mcastu.c:489).
    // C: mcastu.c mcast_disappear
    fn mcast_disappear(&mut self, mtmp: ActorId, events: &mut Vec<GameEvent>) -> i32 {
        let m = &self.arena.actors[mtmp];
        if m.mon.minvis || m.mon.invis_blkd {
            return 0; // C impossible(): no reason to cast disappear
        }
        if self.canseemon(m) {
            let (who, see) = (self.caster_monnam(mtmp), self.see_invisible());
            say(events, &Messages::caster_disappears(&who, see, self.locale));
        }
        self.mon_set_minvis(mtmp, false);
        let at = self.arena.actors[mtmp].coord;
        if self.cansee(at) && !self.canspotmon(&self.arena.actors[mtmp]) {
            self.map_invisible(at);
        }
        0
    }

    /// C `mcast_stun_you(dmg)` (mcastu.c:503).
    // C: mcastu.c mcast_stun_you
    fn mcast_stun_you(&mut self, events: &mut Vec<GameEvent>) -> i32 {
        let stunned = self.hero.afflictions.transient.stunned > 0;
        if self.antimagic() || self.free_action() {
            // not modelled: shieldeff (M8)
            self.monstseesu(M_SEEN_MAGR);
            if !stunned {
                say(
                    events,
                    Messages::cast_line(CastLine::MomentarilyDisoriented, self.locale),
                );
            }
            self.make_stunned(1, false, events);
            return 0;
        }
        let line = if stunned {
            CastLine::StruggleBalance
        } else {
            CastLine::Reel
        };
        say(events, Messages::cast_line(line, self.locale));
        let n = if self.acurr(crate::attributes::Attr::Dex) < 12 {
            6
        } else {
            4
        };
        let mut dmg = self.d(n, 4);
        if self.half_spell_damage() {
            dmg = dmg.div_ceil(2);
        }
        let xtime = self.hero.afflictions.transient.stunned + dmg;
        self.make_stunned(xtime, false, events);
        self.monstunseesu(M_SEEN_MAGR);
        0
    }

    /// C `mcast_geyser(dmg)` (mcastu.c:522): physical damage (force, not heat).
    // C: mcastu.c mcast_geyser
    fn mcast_geyser(&mut self, events: &mut Vec<GameEvent>) -> i32 {
        say(events, Messages::cast_line(CastLine::Geyser, self.locale));
        let mut dmg = self.d(8, 6) as i32;
        if self.half_physical_damage() {
            dmg = (dmg + 1) / 2;
        }
        dmg
    }

    /// C `mcast_fire_pillar(mtmp, dmg)` (mcastu.c:538).
    // C: mcastu.c mcast_fire_pillar
    fn mcast_fire_pillar(&mut self, mtmp: ActorId, events: &mut Vec<GameEvent>) -> i32 {
        say(
            events,
            Messages::cast_line(CastLine::FirePillar, self.locale),
        );
        let orig_dmg = self.d(8, 6) as i32;
        let mut dmg = orig_dmg;
        if self.fire_resistance() {
            // not modelled: shieldeff (M8)
            self.monstseesu(M_SEEN_FIRE);
            dmg = 0;
        } else {
            self.monstunseesu(M_SEEN_FIRE);
        }
        if self.half_spell_damage() {
            dmg = (dmg + 1) / 2;
        }
        self.burn_away_slime(events);
        let hero = self.player_id;
        self.burnarmor(hero, events);
        // item destruction dmg
        self.destroy_items(hero, DamageType::Fire, orig_dmg, events);
        // not modelled: ignite_items, lit potions of oil (M7)
        // burn up flammable items on the floor, melt ice terrain
        let u = self.hero_coord();
        self.mon_spell_hits_spot(mtmp, DamageType::Fire, u, events);
        dmg
    }

    /// C `mcast_lightning(mtmp, dmg)` (mcastu.c:567).
    // C: mcastu.c mcast_lightning
    fn mcast_lightning(&mut self, mtmp: ActorId, events: &mut Vec<GameEvent>) -> i32 {
        // not modelled: Soundeffect(se_bolt_of_lightning) (M8)
        say(
            events,
            Messages::cast_line(CastLine::Lightning, self.locale),
        );
        let reflects = self.ureflects("It bounces off your %s%s.", Some(""), events);
        let orig_dmg = self.d(8, 6) as i32;
        let mut dmg = orig_dmg;
        if reflects || self.shock_resistance() {
            // not modelled: shieldeff (M8)
            dmg = 0;
            if reflects {
                self.monstseesu(M_SEEN_REFL);
                return dmg;
            }
            self.monstunseesu(M_SEEN_REFL);
            self.monstseesu(M_SEEN_ELEC);
        } else {
            self.monstunseesu(M_SEEN_ELEC | M_SEEN_REFL);
        }
        if self.half_spell_damage() {
            dmg = (dmg + 1) / 2;
        }
        let hero = self.player_id;
        self.destroy_items(hero, DamageType::Elec, orig_dmg, events);
        // lightning might destroy iron bars; before maybe blinding the hero
        let u = self.hero_coord();
        self.mon_spell_hits_spot(mtmp, DamageType::Elec, u, events);
        // blind hero; no effect if already blind
        let duration = i64::from(self.rnd(100));
        self.flashburn(duration, true, events);
        dmg
    }

    /// C `mcast_psi_bolt(dmg)` (mcastu.c:597).
    // C: mcastu.c mcast_psi_bolt
    fn mcast_psi_bolt(&mut self, mut dmg: i32, events: &mut Vec<GameEvent>) -> i32 {
        dmg = self.mcast_magr_halves(dmg);
        // not modelled: body_part(HEAD) of a polymorphed hero (M7)
        say(events, &Messages::psi_bolt(dmg, "head", self.locale));
        dmg
    }

    /// C `mcast_open_wounds(dmg)` (mcastu.c:622).
    // C: mcastu.c mcast_open_wounds
    fn mcast_open_wounds(&mut self, mut dmg: i32, events: &mut Vec<GameEvent>) -> i32 {
        dmg = self.mcast_magr_halves(dmg);
        say(events, Messages::open_wounds(dmg, self.locale));
        dmg
    }

    /// mcastu.c:601-607, :626-632: magic resistance halves the damage.
    fn mcast_magr_halves(&mut self, dmg: i32) -> i32 {
        if self.antimagic() {
            // not modelled: shieldeff (M8)
            self.monstseesu(M_SEEN_MAGR);
            (dmg + 1) / 2
        } else {
            self.monstunseesu(M_SEEN_MAGR);
            dmg
        }
    }

    /// C `mcast_blind_you()` (mcastu.c:728); resists_blnd() doesn't apply.
    // C: mcastu.c mcast_blind_you
    fn mcast_blind_you(&mut self, events: &mut Vec<GameEvent>) -> i32 {
        if self.hblinded() {
            return 0; // C impossible(): no reason to cast blindness
        }
        // not modelled: body_part(EYE) and eyecount of a polymorphed hero (M7)
        say(events, &Messages::scales_cover("eyes", self.locale));
        let xtime = if self.half_spell_damage() { 100 } else { 200 };
        self.make_blinded(xtime, false, events);
        if !self.blind() {
            say(events, Messages::vision_quickly_clears(self.locale));
        }
        0
    }

    /// C `mcast_paralyze(mtmp)` (mcastu.c:744): the hero is held, and the
    /// turns are also the damage.
    // C: mcastu.c mcast_paralyze
    fn mcast_paralyze(&mut self, mtmp: ActorId, events: &mut Vec<GameEvent>) -> i32 {
        let awake = !self.hero_helpless();
        let dmg = if self.antimagic() || self.free_action() {
            // not modelled: shieldeff (M8)
            self.monstseesu(M_SEEN_MAGR);
            if awake {
                say(
                    events,
                    Messages::cast_line(CastLine::StiffenBriefly, self.locale),
                );
            }
            1 // to produce nomul(-1), not actual damage
        } else {
            if awake {
                say(
                    events,
                    Messages::cast_line(CastLine::FrozenInPlace, self.locale),
                );
            }
            let mut dmg = 4 + self.arena.actors[mtmp].level as i32;
            if self.half_spell_damage() {
                dmg = (dmg + 1) / 2;
            }
            self.monstunseesu(M_SEEN_MAGR);
            dmg
        };
        // C nomovemsg 0, You_can_move_again
        self.nomul_wake(dmg as u32, true);
        self.moveloop.multi_reason = Some(MultiReason::ParalyzedByAMonster);
        dmg
    }

    /// C `mcast_confuse_you(mtmp)` (mcastu.c:770).
    // C: mcastu.c mcast_confuse_you
    fn mcast_confuse_you(&mut self, mtmp: ActorId, events: &mut Vec<GameEvent>) -> i32 {
        if self.antimagic() {
            // not modelled: shieldeff (M8)
            self.monstseesu(M_SEEN_MAGR);
            say(
                events,
                Messages::cast_line(CastLine::MomentarilyDizzy, self.locale),
            );
            return 0;
        }
        let old = self.hero.afflictions.transient.confused;
        let mut dmg = self.arena.actors[mtmp].level;
        if self.half_spell_damage() {
            dmg = dmg.div_ceil(2);
        }
        self.make_confused(old + dmg, true, events);
        let line = Messages::feel_confused(self.hallucination(), old != 0, self.locale);
        say(events, line);
        self.monstunseesu(M_SEEN_MAGR);
        0
    }
}
