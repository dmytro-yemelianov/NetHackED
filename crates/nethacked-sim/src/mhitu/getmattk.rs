//! The attack a monster makes from a slot (C mhitu.c `getmattk`), the
//! variables of `mattacku` (`calc_mattacku_vars`) and `mtrapped_in_pit`.

use nethacked_arena::ActorId;
use nethacked_data::generation::is_home_elemental;
use nethacked_data::mondata::touch_petrifies;
use nethacked_data::monsters::MonsterSpeciesId as Pm;
use nethacked_data::ruleset::MonsterDef;
use nethacked_data::{ItemKindId as K, Prop};
use nethacked_types::{Attack, AttackType as At, DamageType as Ad, TrapType};

use crate::mon_types::MAttk;
use crate::props::effects::dist2;
use crate::sight::UTrapType;
use crate::world::SimulationWorld;

/// C `NATTK` (permonst.h): the slots of a form's attacks.
pub(crate) const NATTK: usize = 6;

/// C's empty slot, `{ AT_NONE, AD_PHYS, 0, 0 }`.
pub(crate) const NO_ATTK: Attack = Attack {
    at: At::Passive,
    ad: Ad::Phys,
    n: 0,
    d: 0,
};

/// C `mptr->mattk[i]`: the slots past a form's last attack are empty.
pub(crate) fn attack_slot(mptr: &MonsterDef, i: usize) -> Attack {
    mptr.attacks.get(i).copied().unwrap_or(NO_ATTK)
}

/// The variables `calc_mattacku_vars` works out for `mattacku`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct UVars {
    /// The monster is not next to the hero (`mdistu > 3`).
    pub ranged: bool,
    /// The monster is not next to where it takes the hero to be.
    pub range2: bool,
    /// The hero is where the monster takes her to be.
    pub foundyou: bool,
    /// The hero sees the monster.
    pub youseeit: bool,
}

impl SimulationWorld {
    /// C `getmattk(magr, mdef, indx, prev_result, alt_attk_buf)`: the attack
    /// of slot `indx` of `magr`'s form, or a changed copy of it. The flag
    /// says it is the copy (C's `alt_attk_buf`).
    // C: mhitu.c getmattk
    pub(crate) fn getmattk(
        &self,
        magr: ActorId,
        mdef: ActorId,
        indx: usize,
        prev_result: &[MAttk; NATTK],
    ) -> (Attack, bool) {
        let Some(mptr) = self.mdat(magr) else {
            return (NO_ATTK, false);
        };
        let attk = attack_slot(mptr, indx);
        let udefend = mdef == self.player_id;
        let rec = &self.arena.actors[magr];
        let mut alt = attk;
        // not modelled: SYSOPT_SEDUCE off (c_sa_no); the default build seduces
        if indx > 0
            && prev_result[indx - 1].0 > MAttk::MISS.0
            && matches!(attk.ad, Ad::Disease | Ad::Pestilence | Ad::Famine)
            && attk.ad == attack_slot(mptr, indx - 1).ad
        {
            alt.ad = Ad::Stun;
        } else if attk.ad == Ad::DrainEnergy && udefend {
            self.dren_dice(&mut alt);
        } else if rec.mspec_used != 0
            && (matches!(attk.at, At::Engulf | At::Hug)
                || matches!(attk.ad, Ad::Sticky | Ad::Polymorph))
        {
            weaker_hold(&mut alt);
        } else if indx == 0
            && magr != self.player_id
            && attk.at == At::Weapon
            && attk.ad != Ad::Phys
            && !(attack_slot(mptr, 1).at == At::Weapon && attack_slot(mptr, 1).ad == Ad::Phys)
            && (rec.is_cancelled || self.weapon_forces_phys(magr))
        {
            alt.ad = Ad::Phys;
        } else if indx == 0
            && attk.at == At::Touch
            && attk.ad == Ad::Cold
            && self.getmattk_resists_cold(mdef)
        {
            alt.ad = Ad::Phys;
            alt.n = alt.n.div_ceil(2);
            if alt.d == 10 {
                alt.d = 6;
            }
        } else if is_home_elemental(mptr, self.monster_spawn_context().endgame_plane) {
            // elementals on their home plane do double damage
            alt.n = alt.n.saturating_mul(2);
        } else {
            return (attk, false);
        }
        (alt, true)
    }

    /// C getmattk's AD_DREN dice against the hero: 2d6 is less for a hero
    /// low on energy and more for one rich in it.
    fn dren_dice(&self, attk: &mut Attack) {
        let ulev = i64::from(self.hero_level().max(6));
        let (uen, uenmax) = (i64::from(self.player_pw), i64::from(self.player_max_pw));
        if uen <= 5 * ulev && attk.n > 1 {
            attk.n -= 1; // low energy: 2d6 -> 1d6
            if uenmax <= 2 * ulev && attk.d > 3 {
                attk.d -= 3; // very low energy: 1d6 -> 1d3
            }
        } else if uen > 12 * ulev {
            attk.n += 1; // high energy: 2d6 -> 3d6
            if uenmax > 20 * ulev {
                attk.d += 3; // very high energy: 3d6 -> 3d9
            }
        }
    }

    /// C getmattk: a cockatrice corpse, Stormbringer or Vorpal Blade in the
    /// hand makes a weapon attack physical.
    fn weapon_forces_phys(&self, magr: ActorId) -> bool {
        let Some(weap) = self.arena.actors[magr].mon.mw else {
            return false;
        };
        let art = self.arena.items[weap].artifact_id.as_deref();
        (self.otyp(weap) == Some(K::CORPSE) && self.species_of(weap).is_some_and(touch_petrifies))
            || matches!(art, Some("ART_STORMBRINGER" | "ART_VORPAL_BLADE"))
    }

    /// C getmattk: the target resists cold and is not a shade, which no
    /// normal damage hurts.
    fn getmattk_resists_cold(&self, mdef: ActorId) -> bool {
        let (resists, form) = if mdef == self.player_id {
            (self.cold_resistance(), self.youmonst_data())
        } else {
            (self.mon_resists_elem(mdef, Prop::ColdRes), self.mdat(mdef))
        };
        resists && form.is_none_or(|d| d.id != Some(Pm::SHADE))
    }

    /// C `calc_mattacku_vars(mtmp, ...)`: where `mon` and the hero stand.
    // C: mhitu.c calc_mattacku_vars
    pub(crate) fn calc_mattacku_vars(&mut self, mon: ActorId) -> UVars {
        let hero = self.hero_coord();
        let rec = &self.arena.actors[mon];
        let mux = self.mux(mon);
        let v = UVars {
            ranged: dist2(rec.coord, hero) > 3,
            range2: !self.monnear(mon, mux),
            foundyou: mux == hero,
            youseeit: self.canseemon(rec),
        };
        // do_attack() uses bhitpos to set/clear notonhead; do likewise here
        self.attack.bhitpos = Some(hero);
        self.attack.notonhead = false;
        v
    }

    /// C `mtrapped_in_pit(mtmp)`: `mon` (or the hero) is trapped in a pit.
    // C: mhitu.c mtrapped_in_pit
    pub fn mtrapped_in_pit(&self, mon: ActorId) -> bool {
        let at = if mon == self.player_id {
            (self.plight.utrap != 0 && self.plight.utraptype == UTrapType::Pit)
                .then(|| self.hero_coord())
        } else {
            let m = &self.arena.actors[mon];
            m.mon.mtrapped.then_some(m.coord)
        };
        at.and_then(|c| self.trap_at(c))
            .is_some_and(|t| matches!(t, TrapType::Pit | TrapType::SpikedPit))
    }
}

/// C getmattk: a holder or engulfer that let the hero go strikes weakly
/// until its `mspec_used` runs out.
fn weaker_hold(attk: &mut Attack) {
    let wimpy = attk.d == 0; // lichen, violet fungus
    if matches!(attk.ad, Ad::Acid | Ad::Elec | Ad::Cold | Ad::Fire) {
        attk.at = At::Touch;
    } else {
        attk.at = At::Claw; // attack message will be "<foo> hits"
        attk.ad = Ad::Phys;
    }
    attk.n = 1; // relatively weak: 1d6
    attk.d = 6;
    if wimpy && attk.at == At::Claw {
        attk.at = At::Touch;
        attk.n = 0;
        attk.d = 0;
    }
}
