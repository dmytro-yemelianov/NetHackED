//! What C `hmon_hitmon` does after the damage: the pet that is struck, the
//! troll whose corpse will not revive and the knockback (C uhitm.c).

use nethacked_arena::{ActorId, ItemId};

use crate::events::GameEvent;
use crate::mon_types::MAttk;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `troll_baned(m, o)`: a troll struck with Trollsbane, whose corpse
    /// will not revive.
    // C: monst.h troll_baned
    pub(crate) fn troll_baned(&self, mon: ActorId, obj: Option<ItemId>) -> bool {
        let trollsbane = |o: ItemId| {
            self.arena
                .items
                .get(o)
                .and_then(|i| i.artifact_id.as_deref())
                == Some("ART_TROLLSBANE")
        };
        self.mdat(mon).is_some_and(|d| d.glyph == 'T') && obj.is_some_and(trollsbane)
    }

    /// C `hmon_hitmon_pet`: a pet the hero hurts is abused, even one the blow
    /// kills (it tells the pet's revival), and one still tame flees.
    // C: uhitm.c hmon_hitmon_pet
    pub(crate) fn hmon_hitmon_pet(
        &mut self,
        mon: ActorId,
        dmg: u32,
        destroyed: bool,
        events: &mut Vec<GameEvent>,
    ) {
        if self.arena.actors[mon].tameness != 0 && dmg > 0 {
            // do this even if the pet is being killed or migrating
            self.abuse_dog(mon, events); // reduces tameness

            // flee if still alive and still tame; if already suffering from
            // untimed fleeing, no effect, otherwise increases timed fleeing
            if self.arena.actors[mon].tameness != 0 && !destroyed {
                let fleetime = 10 * self.rnd(dmg) as i32;
                self.monflee(mon, fleetime, false, false, events);
            }
        }
    }

    /// C `killed(mon)` of the hero's blow, with `gm.mkcorpstat_norevive` set
    /// around it for a troll struck with Trollsbane.
    // C: uhitm.c hmon_hitmon
    pub(crate) fn hero_blow_kills(
        &mut self,
        mon: ActorId,
        obj: Option<ItemId>,
        events: &mut Vec<GameEvent>,
    ) {
        self.attack.mkcorpstat_norevive = self.troll_baned(mon, obj);
        self.on_actor_killed(self.player_id, mon, events); // takes care of most messages
        self.attack.mkcorpstat_norevive = false;
    }

    /// The end of C `hmon_hitmon`: a weapon blow of the hero's own form may
    /// knock its target back (`maybe_knockback`). Returns whether the target
    /// died of it.
    // not modelled: jousting, which comes first (M7)
    // C: uhitm.c hmon_hitmon
    pub(super) fn hero_knockback(
        &mut self,
        mon: ActorId,
        dmg: u32,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let twoweap = self.worn().twoweap();
        if dmg <= 1 || self.hero.polymorph.is_some() || twoweap || self.uwep().is_none() {
            return false;
        }
        let Some(mattk) = self
            .youmonst_data()
            .and_then(|d| d.attacks.first().copied())
        else {
            return false;
        };
        let mut hitflags = MAttk::HIT;
        self.mhitm_knockback(self.player_id, mon, &mattk, &mut hitflags, true, events)
            && hitflags.contains(MAttk::DEF_DIED)
    }
}
