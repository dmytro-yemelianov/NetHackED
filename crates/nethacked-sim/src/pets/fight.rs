//! Whom a pet fights (P2; C dogmove.c `dog_move`, its fight; mondata.c
//! `max_passive_dmg`; muse.c `mon_reflects`). `mattackm` aims by C's `gb.bhitpos` and
//! `gn.notonhead`.

use nethacked_arena::ActorId;
use nethacked_data::mondata::*;
use nethacked_data::{ItemKindId as K, MonsterSound as Ms, MonsterSpeciesId as M, Prop, WornMask};
use nethacked_i18n::Reflector;
use nethacked_types::{AttackType, Coord, DamageType};

use crate::events::GameEvent;
use crate::mon_types::{MAttk, MMove};
use crate::props::effects::dist2;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// The monster at `n` that the pet may fight: it weighs its audacity by
    /// the levels and its share of hit points; a floating eye and a cube are
    /// fought only on `rn2(10)` 0. `None` when it leaves it alone.
    // C: dogmove.c dog_move
    pub(super) fn fights(
        &mut self,
        mon: ActorId,
        after: bool,
        n: Coord,
        events: &mut Vec<GameEvent>,
    ) -> Option<MMove> {
        let mtmp2 = self.m_at(n)?;
        if self.balks(mon, mtmp2) || self.dangerous_foe(mon, mtmp2) {
            return None;
        }
        if after {
            return Some(MMove::Nothing); // hit only once each move
        }
        self.attack.bhitpos = Some(n);
        // a long worm's tail is not its head
        self.attack.notonhead = self.arena.actors[mtmp2].coord != n;
        let mstatus = self.mattackm(mon, mtmp2, events);
        if mstatus.contains(MAttk::AGR_DIED) {
            return Some(MMove::Died); // the pet died
        }
        let hit = mstatus.contains(MAttk::HIT) && !mstatus.contains(MAttk::DEF_DIED);
        let moves = self.scheduler.turn as i64;
        let pc = self.arena.actors[mon].coord;
        if hit
            && self.rn2(4) != 0
            && (self.arena.actors.get(mtmp2)).is_some_and(|m| m.mon.mlstmv != moves)
            && !self.onscary(pc, mtmp2)
            && self.monnear(mtmp2, pc)
        {
            // long worms hit on their tail: monnear
            self.attack.bhitpos = Some(pc);
            self.attack.notonhead = false;
            let back = self.mattackm(mtmp2, mon, events); // the return attack
            if back.contains(MAttk::DEF_DIED) {
                return Some(MMove::Died);
            }
        }
        Some(MMove::Done)
    }

    /// The pet balks at a foe of a level it dares not, a fellow pet, one
    /// whose passive would kill it, or, when weak, a peaceful one.
    // C: dogmove.c dog_move
    fn balks(&self, mon: ActorId, mtmp2: ActorId) -> bool {
        let (m, m2) = (&self.arena.actors[mon], &self.arena.actors[mtmp2]);
        let balk = m.level as i64 + (5 * i64::from(m.hp)) / i64::from(m.max_hp.max(1)) - 2;
        let conflict = self.conflict();
        let msound = self.mdat(mtmp2).map(|d| d.msound);
        let weak = m.hp * 4 < m.max_hp || matches!(msound, Some(Ms::Guardian | Ms::Leader));
        m2.level as i64 >= balk
            || (m2.tameness > 0 && m.tameness > 0 && !conflict)
            || self.max_passive_dmg(mtmp2, mon) >= m.hp as i32
            || (weak && m2.is_peaceful && !conflict)
    }

    /// A floating eye that would paralyze it, a cube that would engulf it, a
    /// cockatrice it would touch: left alone unless it can shoot at it.
    // C: dogmove.c dog_move
    fn dangerous_foe(&mut self, mon: ActorId, mtmp2: ActorId) -> bool {
        let id2 = self.mdat(mtmp2).and_then(|d| d.id);
        let dangerous =
            (id2 == Some(M::FLOATING_EYE) && self.rn2(10) != 0 && self.eye_sees(mon, mtmp2))
                || (id2 == Some(M::GELATINOUS_CUBE) && self.rn2(10) != 0)
                || (self.mdat(mtmp2).is_some_and(touch_petrifies)
                    && !self.resists_elem(mon, Prop::StoneRes));
        if !dangerous {
            return false;
        }
        // only skip this foe if a ranged attack isn't viable; C's FIXME:
        // `ranged_only` isn't used as intended yet, so it is skipped anyway
        let (a, b) = (self.arena.actors[mon].coord, self.arena.actors[mtmp2].coord);
        if dist2(a, b) > 2 {
            self.best_target(mon, false);
        }
        true
    }

    /// The pet would see the floating eye's gaze, and not reflect it.
    fn eye_sees(&self, mon: ActorId, eye: ActorId) -> bool {
        let (m, e) = (&self.arena.actors[mon], &self.arena.actors[eye]);
        let ptr = self.mdat(mon);
        m.mon.mcansee
            && ptr.is_some_and(haseyes)
            && e.mon.mcansee
            && (!e.mon.minvis || ptr.is_some_and(perceives))
            && self.mon_reflects(mon).is_none()
    }

    /// The pet pushes `mtmp2` aside (`mdisplacem`, P3).
    // C: dogmove.c dog_move
    pub(super) fn pet_pushes(
        &mut self,
        mon: ActorId,
        mtmp2: ActorId,
        events: &mut Vec<GameEvent>,
    ) -> MMove {
        let mstatus = self.mdisplacem(mon, mtmp2, false, events);
        if mstatus.contains(MAttk::DEF_DIED) {
            MMove::Died
        } else {
            MMove::Nothing
        }
    }

    /// C `max_passive_dmg(mdef, magr)`: the most that `mdef`'s passive does
    /// to `magr`, which strikes with each of its attacks.
    // C: mondata.c max_passive_dmg
    pub fn max_passive_dmg(&self, mdef: ActorId, magr: ActorId) -> i32 {
        let (Some(dptr), Some(aptr)) = (self.mdat(mdef), self.mdat(magr)) else {
            return 0;
        };
        use AttackType as A;
        let multi2 = (aptr.attacks.iter())
            .filter(|a| {
                matches!(
                    a.at,
                    A::Claw
                        | A::Bite
                        | A::Kick
                        | A::Butt
                        | A::Touch
                        | A::Sting
                        | A::Hug
                        | A::Engulf
                        | A::Tentacle
                        | A::Weapon
                )
            })
            .count() as i32;
        let Some(passive) = dptr
            .attacks
            .iter()
            .find(|a| matches!(a.at, A::Passive | A::Boom))
        else {
            return 0;
        };
        let resists = |p: Prop| self.resists_elem(magr, p);
        let ad = passive.ad;
        let dmg = if (ad == DamageType::Fire && completelyburns(aptr))
            || (ad == DamageType::Decay && completelyrots(aptr))
            || (ad == DamageType::Rust && completelyrusts(aptr))
        {
            self.arena.actors[magr].hp as i32
        } else if (ad == DamageType::Acid && !resists(Prop::AcidRes))
            || (ad == DamageType::Cold && !resists(Prop::ColdRes))
            || (ad == DamageType::Fire && !resists(Prop::FireRes))
            || (ad == DamageType::Elec && !resists(Prop::ShockRes))
            || ad == DamageType::Phys
        {
            let damn = if passive.n == 0 {
                dptr.level as i32 + 1
            } else {
                i32::from(passive.n)
            };
            damn * i32::from(passive.d)
        } else {
            0
        };
        dmg * multi2
    }

    /// C `mon_reflects(mon, NULL)`: what of `mon` reflects, if anything.
    /// The caller that tells it makes the shield or amulet known.
    // C: muse.c mon_reflects
    pub fn mon_reflects(&self, mon: ActorId) -> Option<Reflector> {
        let worn = |slot: WornMask| self.otyp(self.which_armor(mon, slot));
        if worn(WornMask::W_ARMS) == Some(K::SHIELD_OF_REFLECTION) {
            return Some(Reflector::Shield);
        }
        // due to wielded artifact weapon
        if self.wielded_by(mon).is_some_and(|w| self.arti_reflects(w)) {
            return Some(Reflector::Weapon);
        }
        if worn(WornMask::W_AMUL) == Some(K::AMULET_OF_REFLECTION) {
            return Some(Reflector::Amulet);
        }
        if matches!(
            worn(WornMask::W_ARM),
            Some(K::SILVER_DRAGON_SCALES | K::SILVER_DRAGON_SCALE_MAIL)
        ) {
            return Some(Reflector::Armor);
        }
        // silver dragons only reflect when mature; babies do not
        let id = self.mdat(mon).and_then(|d| d.id);
        matches!(id, Some(M::SILVER_DRAGON | M::CHROMATIC_DRAGON)).then_some(Reflector::Scales)
    }
}
