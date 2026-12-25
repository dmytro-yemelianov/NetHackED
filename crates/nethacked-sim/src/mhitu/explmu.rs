//! A monster that explodes at the hero (C mhitu.c `explmu`).

use nethacked_arena::ActorId;
use nethacked_data::monsters::MonsterSpeciesId as Pm;
use nethacked_i18n::Messages;
use nethacked_types::{Attack, AttackType as At, DamageType as Ad};

use crate::events::GameEvent;
use crate::mon_types::MAttk;
use crate::monmove::resist::dmgtype;
use crate::polyself::{AD_COLD, AD_ELEC, AD_FIRE};
use crate::world::{say, SimulationWorld};

/// The damage of an explosion as `ugolemeffects` has it.
fn golem_adtyp(ad: Ad) -> i32 {
    match ad {
        Ad::Elec => AD_ELEC,
        Ad::Fire => AD_FIRE,
        _ => AD_COLD, // which heals no golem, nor do the others
    }
}

impl SimulationWorld {
    /// C `explmu(mtmp, mattk, ufound)`: `mon` explodes next to the hero,
    /// or where it takes her to be; it dies of it unless saved.
    // C: mhitu.c explmu
    pub fn explmu(
        &mut self,
        mon: ActorId,
        mattk: &Attack,
        ufound: bool,
        events: &mut Vec<GameEvent>,
    ) -> MAttk {
        if self.arena.actors[mon].is_cancelled {
            return MAttk::MISS;
        }
        let mut tmp = self.d(u32::from(mattk.n), u32::from(mattk.d)) as i32;
        let mut not_affected = self.defended(mon, mattk.ad);
        if !ufound {
            let view = self.monster_view(mon);
            let seen = self.canseemon(&self.arena.actors[mon]);
            let water = self.level.get_tile(self.mux(mon)).is_waterwall();
            let line = Messages::explodes_at_a_spot(seen.then_some(&view), water, self.locale);
            say(events, &line);
        } else {
            self.hitmsg(mon, mattk, None, events);
        }
        let mut kill_agr = true;
        match mattk.ad {
            Ad::Cold | Ad::Fire | Ad::Elec => {
                self.mon_explodes(mon, mattk, events);
                if !self.deadmonster(mon) {
                    kill_agr = false; // lifesaving?
                }
            }
            Ad::Blind => {
                not_affected = self.explmu_resists_blnd();
                if ufound && !not_affected {
                    self.explmu_blinds(mon, &mut tmp, events);
                }
            }
            Ad::Hallucinate => {
                not_affected |= self.explmu_halu_immune();
                if ufound && !not_affected {
                    self.explmu_halu(mon, tmp, events);
                    kill_agr = false; // already killed (maybe lifesaved)
                }
            }
            _ => {} // impossible("unknown exploder damage type %d")
        }
        if not_affected {
            say(events, Messages::unaffected_by_it(self.locale));
            self.ugolemeffects(golem_adtyp(mattk.ad), tmp, events);
        }
        if kill_agr && !self.deadmonster(mon) {
            self.mondead(mon, events);
        }
        let at = self.arena.actors[mon].coord;
        self.wake_nearto(at, 7 * 7, events);
        if self.deadmonster(mon) {
            MAttk::AGR_DIED
        } else {
            MAttk::MISS
        }
    }

    /// C `resists_blnd(&gy.youmonst)`: blind or unaware already, or a form
    /// that blinds with its own explosion or gaze.
    // C: mondata.c resists_blnd
    fn explmu_resists_blnd(&self) -> bool {
        let own = self.youmonst_data().is_some_and(|d| {
            d.attacks
                .iter()
                .any(|a| a.ad == Ad::Blind && matches!(a.at, At::Explode | At::Gaze))
        });
        // not modelled: resists_blnd_by_arti, Sunsword and the like (M7)
        self.blind() || self.unaware() || own
    }

    /// C explmu's AD_BLND: a blast of light, unless the monster was unseen
    /// and the blast too weak.
    fn explmu_blinds(&mut self, mon: ActorId, tmp: &mut i32, events: &mut Vec<GameEvent>) {
        let seen = self.mon_visible_id(mon);
        if seen || {
            *tmp /= 2;
            self.rnd((*tmp).max(0) as u32) > self.hero_level()
        } {
            say(events, Messages::blast_of_light(Some(true), self.locale));
            self.make_blinded((*tmp).max(0) as u32, false, events);
            if !self.blind() {
                say(events, Messages::blast_of_light(Some(false), self.locale));
            }
        } else {
            // flags.verbose is on
            say(events, Messages::blast_of_light(None, self.locale));
        }
    }

    /// C explmu's AD_HALU: what keeps the hero from hallucinating.
    fn explmu_halu_immune(&self) -> bool {
        let form = self.youmonst_data();
        let id = form.and_then(|d| d.id);
        self.blind()
            || matches!(id, Some(Pm::BLACK_LIGHT | Pm::VIOLET_FUNGUS))
            || form.is_some_and(|d| dmgtype(d, Ad::Stun))
    }

    /// C explmu's AD_HALU: a blast of kaleidoscopic light.
    fn explmu_halu(&mut self, mon: ActorId, tmp: i32, events: &mut Vec<GameEvent>) {
        if !self.hallucination() {
            say(events, Messages::kaleidoscopic_light(None, self.locale));
        }
        self.mondead(mon, events); // remove it from map now
        let old = self.hero.afflictions.transient.hallucinating;
        let chg = self.make_hallucinated(old.saturating_add(tmp.max(0) as u32), false, events);
        say(
            events,
            Messages::kaleidoscopic_light(Some(chg), self.locale),
        );
    }
}
