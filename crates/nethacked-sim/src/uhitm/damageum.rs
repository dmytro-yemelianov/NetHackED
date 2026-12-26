//! The damage of a form's own attacks (C uhitm.c `damageum`, `demonpet`,
//! `explum`).

use nethacked_arena::ActorId;
use nethacked_data::mondata::{haseyes, is_demon};
use nethacked_data::MonsterSpeciesId as Pm;
use nethacked_i18n::monnam::monnam_cap;
use nethacked_i18n::Messages;
use nethacked_types::{Attack, AttackType as At, DamageType as Ad};

use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::explode::{adtyp_to_expltype, MON_EXPLODE};
use crate::makemon::STRAT_WAITFORU;
use crate::mdeath::XKILL_NOMSG;
use crate::mhitm_ad::MhitmData;
use crate::mon_types::{MAttk, MmFlags};
use crate::peace::alignment_type;
use crate::ray::bz_ofs_ad;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `damageum(mdef, mattk, specialdmg)`: the hero's attack `mattk` in
    /// another form lands on `mdef`; `specialdmg` is the blessed and silver
    /// bonus.
    // C: uhitm.c damageum
    pub(crate) fn damageum(
        &mut self,
        mdef: ActorId,
        mattk: &Attack,
        specialdmg: i32,
        events: &mut Vec<GameEvent>,
    ) -> MAttk {
        let mut mhm = MhitmData {
            damage: self.d(u32::from(mattk.n), u32::from(mattk.d)) as i32,
            specialdmg,
            ..MhitmData::default()
        };
        let form = self.youmonst_data();
        let demon = form.is_some_and(is_demon);
        let lone = matches!(
            form.and_then(|d| d.id),
            Some(Pm::AMOROUS_DEMON | Pm::BALROG)
        );
        if demon && self.rn2(13) == 0 && self.uwep().is_none() && !lone {
            self.demonpet(events);
            return MAttk::MISS;
        }
        self.mhitm_adtyping(self.player_id, mattk, mdef, &mut mhm, events);
        if mhm.done {
            return mhm.hitflags;
        }
        let dmg = mhm.damage.max(0) as u32;
        if let Some(m) = self.arena.actors.get_mut(mdef) {
            // in case player is very fast
            m.mon.mstrategy &= !STRAT_WAITFORU;
            m.hp = m.hp.saturating_sub(dmg);
            if m.hp == 0 {
                m.is_dead = true;
            }
        }
        let dead = self.deadmonster(mdef);
        if dmg > 0 {
            events.push(GameEvent::AttackLanded {
                attacker: self.player_id,
                target: mdef,
                damage: dmg,
                lethal: dead,
            });
        }
        if !dead {
            return MAttk::HIT;
        }
        self.damageum_kills(mdef, mattk, dmg > 0, events);
        MAttk::DEF_DIED
    }

    /// The end of `damageum` for a target that is dead: `hurt` is false for
    /// one that its damage type has killed already.
    // C: part of uhitm.c damageum
    fn damageum_kills(
        &mut self,
        mdef: ActorId,
        mattk: &Attack,
        hurt: bool,
        events: &mut Vec<GameEvent>,
    ) {
        // troll killed by Trollsbane won't auto-revive
        if matches!(mattk.at, At::Weapon | At::Claw) {
            self.attack.mkcorpstat_norevive = self.troll_baned(mdef, self.uwep());
        }
        let m = self.arena.actors.get(mdef);
        if m.is_some_and(|m| m.tameness != 0 && !self.cansee(m.coord)) {
            say(events, Messages::embarrassed(self.locale));
            if hurt {
                self.xkilled(mdef, XKILL_NOMSG, events);
            }
        } else if hurt {
            self.killed(mdef, events); // regular "you kill <mdef>" message
        }
        self.attack.mkcorpstat_norevive = false;
    }

    /// C `demonpet`: send in a demon pet for the hero; exercise wisdom.
    // C: uhitm.c demonpet
    fn demonpet(&mut self, events: &mut Vec<GameEvent>) {
        say(events, Messages::hellp_arrives(self.locale));
        let align = alignment_type(self.hero_alignment()).signum() as i8;
        let other = match self.rn2(6) == 0 {
            true => self.ndemon(align),
            false => None,
        };
        let pm = other.or_else(|| self.species_index(self.youmonst_data()?.id?));
        let at = self.hero_coord();
        if let Some(dtmp) = self.makemon(pm, Some(at), MmFlags::NONE, events) {
            self.tamedog(dtmp, None, false, events);
        }
        self.exercise(Attr::Wis, true, events);
    }

    /// C `explum(mdef, mattk)`: the hero's form explodes at `mdef`, or just
    /// at nothing.
    // C: uhitm.c explum
    pub(crate) fn explum(
        &mut self,
        mdef: Option<ActorId>,
        mattk: &Attack,
        events: &mut Vec<GameEvent>,
    ) -> MAttk {
        let tmp = self.d(u32::from(mattk.n), u32::from(mattk.d)) as i32;
        let at = self.hero_coord();
        match (mattk.ad, mdef) {
            (Ad::Blind, Some(m)) if !self.resists_blnd_mon(m) => {
                self.flash_hits(m, true, events);
                let mon = &mut self.arena.actors[m].mon;
                mon.mblinded = (i32::from(mon.mblinded) + tmp).min(127) as u8;
                mon.mcansee = false;
            }
            (Ad::Hallucinate, Some(m))
                if self.mdat(m).is_some_and(haseyes) && self.arena.actors[m].mon.mcansee =>
            {
                self.flash_hits(m, false, events);
                self.arena.actors[m].mon.mconf = true;
            }
            (Ad::Cold | Ad::Fire | Ad::Elec, _) => {
                // the hero's explosions are +20 to +29, not negative
                let expltype = adtyp_to_expltype(mattk.ad);
                let ofs = bz_ofs_ad(mattk.ad).unwrap_or(0);
                self.explode(at, ofs + 20, tmp, MON_EXPLODE, expltype, events);
                if mdef.is_some_and(|m| self.deadmonster(m)) {
                    // Other monsters may have died too, but return this if
                    // the actual target died.
                    return MAttk::DEF_DIED;
                }
            }
            _ => {}
        }
        self.wake_nearto(at, 7 * 7, events); // same radius as exploding monster
        MAttk::HIT
    }

    /// The line of a light's flash, which has `blinded` or addled `mon`.
    // C: part of uhitm.c explum
    fn flash_hits(&mut self, mon: ActorId, blinded: bool, events: &mut Vec<GameEvent>) {
        let who = monnam_cap(&self.monster_view(mon), self.locale);
        say(events, &Messages::flash_hits(&who, blinded, self.locale));
    }
}
