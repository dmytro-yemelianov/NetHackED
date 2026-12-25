//! C explode.c `explode`'s injury of the hero, and
//! `engulfer_explosion_msg`.

use nethacked_data::mondata;
use nethacked_i18n::Messages;
use nethacked_types::{DamageType, ItemClass};

use super::boom::Boom;
use super::{MON_EXPLODE, TRAP_EXPLODE};
use crate::attack_state::PlnMsg;
use crate::attributes::Attr;
use crate::end::{EndHow, Killer};
use crate::events::GameEvent;
use crate::monmove::lined::cvt_adtyp_to_mseenres;
use crate::polyself::{AD_COLD, AD_ELEC, AD_FIRE};
use crate::ray::c_oclass;
use crate::world::{maybe_half_phys, say, SimulationWorld};

impl SimulationWorld {
    /// C `explode`'s injury of the hero (explode.c:584-680): she is told,
    /// her gear burns, she takes the damage and may die of it.
    pub(super) fn boom_hero(&mut self, b: &Boom, events: &mut Vec<GameEvent>) {
        let scroll = c_oclass(ItemClass::Scroll);
        let mut caught = None;
        // any monster-induced explosion, or a player-induced one other than
        // a scroll of fire; not modelled: flags.verbose off
        if b.kind < 0 || b.olet != scroll {
            // not modelled: do_hallu's rndmonnam (reported)
            say(
                events,
                &Messages::you_caught_in_explosion(b.told(), self.locale),
            );
            // iflags.last_msg = PLNMSG_CAUGHT_IN_EXPLOSION
            caught = Some(events.len() - 1);
        }
        // do property damage first, in case we end up leaving bones
        if b.adtyp == DamageType::Fire {
            self.burn_away_slime(events);
        }
        // not modelled: Invulnerable, which only the debug mode sets (M8)
        let mut damu = b.damu;
        if matches!(b.adtyp, DamageType::Phys | DamageType::Acid) {
            damu = maybe_half_phys(damu, self.half_physical_damage());
        }
        if b.adtyp == DamageType::Fire {
            self.burnarmor(self.player_id, events);
            let invent = self.invent();
            self.ignite_items(&invent, events);
        }
        self.destroy_items(self.player_id, b.adtyp, b.dam, events);
        let adtyp = match b.adtyp {
            DamageType::Elec => AD_ELEC,
            DamageType::Fire => AD_FIRE,
            _ => AD_COLD, // which heals no golem, nor do the others
        };
        self.ugolemeffects(adtyp, damu, events);
        if b.uhurt == 2 {
            // a poly'd hero grabbing another victim takes double damage
            let at = b.at;
            if b.grabbing
                .is_some_and(|xy| crate::props::effects::dist2(xy, at) <= 2)
            {
                damu *= 2;
            }
        }
        // You resisted the damage, lets not keep that to ourselves
        let seen = cvt_adtyp_to_mseenres(b.adtyp);
        if b.uhurt == 1 {
            self.monstseesu(seen);
        } else {
            self.monstunseesu(seen);
        }
        // the damage of hurt == 2; a form that dies of it rehumanizes
        if b.uhurt == 2 && damu > 0 {
            events.push(GameEvent::HeroHurt);
        }
        if b.uhurt == 2 && self.damage_hero(damu, events) {
            self.boom_hero_dies(b, caught, events);
        }
        self.exercise(Attr::Str, false, events);
    }

    /// C `explode` (explode.c:637-676): the blast killed the hero; how it
    /// is told and written.
    fn boom_hero_dies(&mut self, b: &Boom, caught: Option<usize>, events: &mut Vec<GameEvent>) {
        // not modelled: "it" of a neuter polyform (M7)
        let (uhim, uhis) = if self.hero_female() {
            ("her", "her")
        } else {
            ("him", "his")
        };
        let killer = if b.olet == MON_EXPLODE {
            // an unseen blast is just "explosion"
            Killer::an(&b.str)
        } else if b.olet == TRAP_EXPLODE {
            Killer::bare(format!("caught {uhim}self in a {}", b.str))
        } else if b.kind >= 0 && b.olet != c_oclass(ItemClass::Scroll) {
            Killer::bare(format!("caught {uhim}self in {uhis} own {}", b.str))
        } else if ["tower of flame", "fireball"]
            .iter()
            .any(|s| b.str.eq_ignore_ascii_case(s))
        {
            Killer::an(&b.str)
        } else {
            Killer::by(&b.str)
        };
        let flame = self.last_msg(events) == PlnMsg::TowerOfFlame;
        let last = events
            .iter()
            .rposition(|e| matches!(e, GameEvent::LogMessage { .. }));
        let it = flame || (caught.is_some() && last == caught);
        say(
            events,
            &Messages::explosion_is_fatal(it, &b.str, self.locale),
        );
        let how = if b.adtyp == DamageType::Fire {
            EndHow::Burning
        } else {
            EndHow::Died
        };
        events.extend(self.end_game(how, killer));
    }

    /// C `engulfer_explosion_msg(adtyp, olet)` (explode.c:118): what the
    /// blast does to the hero's engulfer.
    // C: explode.c engulfer_explosion_msg
    pub(super) fn engulfer_explosion_msg(
        &mut self,
        adtyp: DamageType,
        olet: i32,
        events: &mut Vec<GameEvent>,
    ) {
        use DamageType as D;
        let Some(ustuck) = self.plight.ustuck else {
            return;
        };
        let digests = self.mdat(ustuck).is_some_and(mondata::digests);
        let wand = olet == c_oclass(ItemClass::Wand);
        let adj = match (digests, adtyp) {
            (true, D::Fire) => "heartburn",
            (false, D::Fire) => "toasted",
            (_, D::Cold) => "chilly",
            (true, D::Disintegrate) if wand => "irradiated by pure energy",
            (false, D::Disintegrate) if wand => "overwhelmed by pure energy",
            (_, D::Disintegrate) => "perforated",
            (_, D::Elec) => "shocked",
            (true, D::DrainStr) => "poisoned",
            (false, D::DrainStr) => "intoxicated",
            (true, D::Acid) => "an upset stomach",
            (false, D::Acid) => "burned",
            _ => "fried",
        };
        let name = self.ray_monnam(ustuck);
        say(
            events,
            &Messages::engulfer_gets(&name, digests, adj, self.locale),
        );
    }
}
