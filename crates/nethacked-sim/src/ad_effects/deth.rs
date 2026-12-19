//! Death's touch on the hero (C uhitm.c mhitm_ad_deth, the mhitu branch,
//! and mcastu.c touch_of_death).

use nethacked_arena::{ActorId, ActorRecord};
use nethacked_data::mondata::is_undead;
use nethacked_i18n::Messages;
use nethacked_types::Attack;

use crate::end::{EndHow, Killer};
use crate::events::GameEvent;
use crate::mhitm_ad::MhitmData;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// `hero_ad_effect`'s call: C `mhitm_ad_deth` with the hero as `mdef`;
    /// the damage left for the caller.
    // C: uhitm.c mhitm_ad_deth
    pub(super) fn hero_ad_deth(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        dmg: u32,
        events: &mut Vec<GameEvent>,
    ) -> u32 {
        let mut mhm = MhitmData {
            damage: dmg as i32,
            ..MhitmData::default()
        };
        self.mhitm_ad_deth(magr, mattk, self.player_id, &mut mhm, events);
        // not modelled: mhm->permdmg, hitmu's drain of u.uhpmax (H1)
        mhm.damage.max(0) as u32
    }

    /// C `mhitm_ad_deth`'s mhitu branch: no negation.
    // C: uhitm.c mhitm_ad_deth
    pub(crate) fn deth_hits_hero(
        &mut self,
        magr: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        let rec = self.arena.actors[magr].clone();
        let who = self.mon_nam(&rec);
        say(events, &Messages::deadly_touch(&who, self.locale));
        if self.youmonst_data().is_some_and(is_undead) {
            // still does some damage
            mhm.damage = (mhm.damage + 1) / 2;
            say(events, Messages::touch_of_death_doubt(self.locale));
            return;
        }
        match self.rn2(20) {
            17..=19 if !self.antimagic() => {
                self.touch_of_death(&rec, events);
                mhm.damage = 0;
            }
            5..=19 => {
                say(events, Messages::life_force_draining(self.locale));
                mhm.permdmg = true; // actual damage done by caller
            }
            _ => {
                // not modelled: shieldeff(u.ux, u.uy) when Antimagic, a display effect (M8)
                say(events, Messages::death_touch_failed(self.locale));
                mhm.damage = 0;
            }
        }
    }

    /// C `touch_of_death(mtmp)` (the hero is neither magic resistant nor an
    /// undead or demon).
    // C: mcastu.c touch_of_death
    pub(crate) fn touch_of_death(&mut self, _mtmp: &ActorRecord, events: &mut Vec<GameEvent>) {
        let dmg = 50 + self.d(8, 6) as i32;
        let drain = dmg / 2;
        say(events, Messages::feel_drained(self.locale));
        // not modelled: death_inflicted_by's " inflicted by <monster>" (M5b)
        let kbuf = "the touch of death";
        let Some(hero) = self.arena.actors.get(self.player_id) else {
            return;
        };
        let (uhp, uhpmax, ulevel) = (hero.hp as i32, hero.max_hp as i32, hero.level as i32);
        if self.hero.polymorph.is_some() {
            // not modelled: u.mh = 0 and rehumanize() (M7)
        } else if drain >= uhpmax {
            events.extend(self.end_game(EndHow::Died, Killer::by(kbuf)));
        } else {
            let uhpmin = ulevel.max(3); // C minuhpmax(3)
            let newmax = (uhpmax - drain).max(uhpmin);
            let p = self.arena.actors.get_mut(self.player_id).expect("hero");
            p.max_hp = newmax as u32; // C setuhpmax(newmax, FALSE)
            p.hp = p.hp.min(p.max_hp);
            let h = &mut self.hero;
            (h.base_hp, h.base_max_hp) = (p.hp as i32, p.max_hp as i32);
            let lost = uhp - p.hp as i32;
            let dmg = (dmg - lost).max(1); // C adjuhploss(dmg, olduhp)
            self.losehp(dmg, Killer::by(kbuf), events);
        }
    }
}
