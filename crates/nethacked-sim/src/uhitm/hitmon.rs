//! What C `hmon_hitmon` does after the damage: the pet that is struck, the
//! troll whose corpse will not revive and the knockback (C uhitm.c).

use nethacked_arena::{ActorId, ItemId};
use nethacked_data::{Material, MonsterSpeciesId as M};
use nethacked_i18n::Messages;

use crate::events::GameEvent;
use crate::mon_types::MAttk;
use crate::mtrap::mintrapflags::NO_TRAP_FLAGS;
use crate::weapon::{is_ammo, is_missile, is_pole, WeaponObj};
use crate::world::{say, SimulationWorld};

/// C `hmon`'s attack mode (`enum hmon_atkmode_types`, hack.h:555).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Hmon {
    /// `HMON_MELEE`: hand-to-hand.
    Melee,
    /// `HMON_THROWN`: thrown or fired; `HMON_KICKED`.
    Thrown,
    Kicked,
    /// `HMON_DRAGGED`: the iron ball a punished hero drags.
    Dragged,
    /// `HMON_APPLIED`: a polearm, applied at a distance.
    Applied,
}

impl SimulationWorld {
    /// C `hmd.hand_to_hand`: a blow, or a polearm applied at a distance (not
    /// a grapnel, which is no pole; applied implies `uwep`).
    // C: part of `hmon_hitmon` (uhitm.c)
    pub(super) fn hand_to_hand(&self, thrown: Hmon) -> bool {
        let uwep = || self.uwep().and_then(|id| self.weapon_obj(id));
        thrown == Hmon::Melee || (thrown == Hmon::Applied && uwep().as_ref().is_some_and(is_pole))
    }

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
    pub(super) fn hmon_hitmon_pet(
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
    pub(super) fn hero_blow_kills(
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
        if dmg <= 1 || self.hero.upolyd() || twoweap || self.uwep().is_none() {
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

    /// C `hmon_hitmon_splitmon`: a black or brown pudding the hero hits hand
    /// to hand with a wielded iron or metal weapon, not ammunition nor a
    /// missile, divides. Whether it did (C `hmd->hittxt`).
    // not modelled: hmd->offmap, a pudding jousted off the level (M7)
    // C: uhitm.c hmon_hitmon_splitmon
    pub(super) fn hmon_hitmon_splitmon(
        &mut self,
        mon: ActorId,
        obj: Option<&WeaponObj>,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let pudding = matches!(
            self.mdat(mon).and_then(|d| d.id),
            Some(M::BLACK_PUDDING | M::BROWN_PUDDING)
        );
        let m = &self.arena.actors[mon];
        let Some(obj) = obj.filter(|_| pudding && m.hp > 1 && !m.is_cancelled) else {
            return false;
        };
        let twoweap = self.worn.twoweap();
        let wielded = Some(obj.id) == self.uwep() || (twoweap && Some(obj.id) == self.uswapwep());
        let metal = matches!(obj.material, Material::Iron | Material::Metal);
        let thrown = is_ammo(obj.class, obj.skill) || is_missile(obj.class, obj.skill);
        if !wielded || !metal || thrown {
            return false;
        }
        let Some(mclone) = self.clone_mon(mon, None, false, events) else {
            return false;
        };
        let with = twoweap.then(|| self.yname_observe(obj.id));
        let view = self.monster_view(mon);
        say(
            events,
            &Messages::divides_as_you_hit(&view, with.as_deref(), self.locale),
        );
        self.mintrap(mclone, NO_TRAP_FLAGS, events);
        true
    }
}
