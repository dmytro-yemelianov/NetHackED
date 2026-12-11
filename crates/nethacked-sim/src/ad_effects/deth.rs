//! Death's touch on the hero (C uhitm.c mhitm_ad_deth, the mhitu branch,
//! and mcastu.c touch_of_death).

use nethacked_arena::ActorRecord;
use nethacked_data::MonsterSpeciesId;
use nethacked_i18n::Messages;

use crate::end::{EndHow, Killer};
use crate::events::GameEvent;
use crate::peace::monnam_article;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `mhitm_ad_deth`'s mhitu branch: no negation; the damage left for
    /// the caller.
    // C: uhitm.c mhitm_ad_deth
    pub(super) fn mhitm_ad_deth(
        &mut self,
        magr: &ActorRecord,
        dmg: u32,
        events: &mut Vec<GameEvent>,
    ) -> u32 {
        let article = monnam_article(&self.ruleset, &magr.name);
        say(
            events,
            &Messages::deadly_touch(&magr.name, article, self.locale),
        );
        let form = self.hero.polymorph.as_ref().and_then(|f| {
            let id = MonsterSpeciesId(u16::try_from(f.monster_id).ok()?);
            self.ruleset.monster_by_id(id)
        });
        if form.is_some_and(|pd| pd.is_undead()) {
            say(events, Messages::touch_of_death_doubt(self.locale));
            return dmg.div_ceil(2);
        }
        match self.rn2(20) {
            17..=19 if !self.antimagic() => {
                self.touch_of_death(magr, events);
                0
            }
            5..=19 => {
                say(events, Messages::life_force_draining(self.locale));
                // not modelled: mhm->permdmg, hitmu's drain of u.uhpmax (M5)
                dmg
            }
            _ => {
                // not modelled: shieldeff(u.ux, u.uy) when Antimagic, a display effect (M8)
                say(events, Messages::death_touch_failed(self.locale));
                0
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
        // not modelled: death_inflicted_by's " inflicted by <monster>" (M5)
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
