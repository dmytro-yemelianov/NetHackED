//! C mthrowu.c `breamm` and `breathwep_name`: a monster's breath weapon.

use nethacked_arena::ActorId;
use nethacked_i18n::Messages;
use nethacked_types::{Attack, Coord, DamageType};

use crate::events::GameEvent;
use crate::mon_types::MAttk;
use crate::monmove::lined::{cvt_adtyp_to_mseenres, M_SEEN_REFL};
use crate::world::{say, SimulationWorld};

/// C `BZ_OFS_AD(adtyp)` (hack.h:1476) of a `BZ_VALID_ADTYP` (hack.h:1474):
/// the breath's kind 0..7 from `AD_MAGM`; `None` for any other.
pub(crate) fn bz_ofs_ad(adtyp: DamageType) -> Option<i32> {
    Some(match adtyp {
        DamageType::MagicMissile => 0,
        DamageType::Fire => 1,
        DamageType::Cold => 2,
        DamageType::Sleep => 3,
        DamageType::Disintegrate => 4,
        DamageType::Elec => 5,
        DamageType::DrainStr => 6,
        DamageType::Acid => 7,
        _ => return None,
    })
}

/// C `BZ_M_BREATH(bztyp)` (hack.h:1488).
pub(crate) const fn bz_m_breath(bztyp: i32) -> i32 {
    -20 - bztyp
}

/// The sign of `n`, C `sgn`.
fn sgn(n: i32) -> i32 {
    n.signum()
}

impl SimulationWorld {
    /// C `breathwep_name(typ)` (mthrowu.c:1083): "fire", "frost", ..; a
    /// hallucinating hero sees a silly name instead.
    // C: mthrowu.c breathwep_name
    pub(crate) fn breathwep_name(&mut self, ofs: i32) -> &'static str {
        if self.hallucination() {
            return self.rnd_hallublast();
        }
        Messages::breathwep(ofs as usize)
    }

    /// C `breamm(mtmp, mattk, mtarg)` (mthrowu.c:1093): `magr` breathes
    /// at `mdef` (the hero too) when lined up and rested; C's result, and
    /// whether it breathed.
    // C: mthrowu.c breamm
    pub(crate) fn breamm_breathed(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        events: &mut Vec<GameEvent>,
    ) -> (MAttk, bool) {
        let typ = self.get_atkdam_type(mattk.ad);
        let utarget = mdef == self.player_id;
        if !self.m_lined_up(mdef, magr) {
            return (MAttk::HIT, false);
        }
        if self.arena.actors[magr].is_cancelled {
            self.breather_coughs(magr, events);
            return (MAttk::MISS, false);
        }
        // if we've seen the actual resistance, don't bother, or if we're
        // close by and they reflect, just jump the player
        if utarget
            && (self.m_seenres(magr, cvt_adtyp_to_mseenres(typ)) != 0
                || self.m_seenres(magr, M_SEEN_REFL) != 0)
        {
            return (MAttk::HIT, false);
        }
        if self.arena.actors[magr].mspec_used != 0 || self.rn2(3) == 0 {
            return (MAttk::MISS, false);
        }
        let Some(ofs) = bz_ofs_ad(typ) else {
            // C impossible("Breath weapon %d used", typ-1)
            return (MAttk::HIT, false);
        };
        self.breamm_breathe(magr, mattk, mdef, ofs, events);
        self.breamm_rests(magr, utarget, typ);
        (MAttk::HIT, true)
    }

    /// `breamm`'s cough of a cancelled breather (mthrowu.c:1099-1106).
    fn breather_coughs(&mut self, magr: ActorId, events: &mut Vec<GameEvent>) {
        if self.deaf() {
            return;
        }
        let line = if self.canseemon(&self.arena.actors[magr]) {
            let who = self.ray_monnam(magr);
            Messages::breather_coughs(Some(&who), self.locale)
        } else {
            // not modelled: Soundeffect(se_cough) (sound)
            Messages::breather_coughs(None, self.locale)
        };
        say(events, &line);
    }

    /// `breamm`'s breath (mthrowu.c:1115-1127): the line, then the ray
    /// toward `sgn(tbx), sgn(tby)` from C's `linedup`.
    fn breamm_breathe(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        ofs: i32,
        events: &mut Vec<GameEvent>,
    ) {
        let utarget = mdef == self.player_id;
        let from = self.arena.actors[magr].coord;
        if self.canseemon(&self.arena.actors[magr]) {
            let who = self.ray_monnam(magr);
            let line = Messages::breathes(&who, self.breathwep_name(ofs), self.locale);
            say(events, &line);
        }
        // C linedup's tbx, tby: the target's square less the breather's
        let to: Coord = if utarget {
            self.mux(magr)
        } else {
            self.arena.actors[mdef].coord
        };
        let tbx = to.x as i32 - from.x as i32;
        let tby = to.y as i32 - from.y as i32;
        self.attack.buzzer = Some(magr);
        let kind = bz_m_breath(ofs);
        self.dobuzz(
            kind,
            i32::from(mattk.n),
            from,
            sgn(tbx),
            sgn(tby),
            utarget,
            utarget,
            false,
            events,
        );
        self.attack.buzzer = None;
        self.nomul();
    }

    /// `breamm`'s rest after a breath (mthrowu.c:1128-1144): breath runs
    /// out sometimes; a pet gets hungry.
    fn breamm_rests(&mut self, magr: ActorId, utarget: bool, typ: DamageType) {
        // give the monster some cunning; don't breathe if the target fell
        // asleep. C writes a dead breather's fields too.
        let mut rested = None;
        if !utarget || self.rn2(3) == 0 {
            rested = Some(8 + self.rn2(18));
        }
        let more = if utarget && typ == DamageType::Sleep && !self.sleep_resistance() {
            self.rnd(20)
        } else {
            0
        };
        let Some(m) = self.arena.actors.get_mut(magr) else {
            return;
        };
        if let Some(rested) = rested {
            m.mspec_used = rested as u8;
        }
        m.mspec_used = (u32::from(m.mspec_used) + more) as u8;
        // minions and spell beings won't hunger
        if m.is_tame && !m.mon.isminion {
            if let Some(dog) = m.mon.edog.as_mut() {
                // hunger effects will catch up next move
                if dog.hungrytime >= 10 {
                    dog.hungrytime -= 10;
                }
            }
        }
    }
}
