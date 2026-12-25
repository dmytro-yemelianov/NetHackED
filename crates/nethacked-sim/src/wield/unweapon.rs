//! C `gu.unweapon`: whether the next blow first says that the hero bashes.

use crate::events::GameEvent;
use crate::hero_marks::TrapInfo;
use crate::occupation::Occupation;
use crate::question::{ItemsAsk, PendingQuestion};
use crate::trap::parts::Part;
use crate::weapon::{is_ammo, is_launcher, is_missile, is_pole, is_weptool};
use crate::world::{say, SimulationWorld};
use nethacked_arena::ItemId;
use nethacked_data::{ItemKindId as K, RoleId};
use nethacked_i18n::Messages;
use nethacked_types::ItemClass;

impl SimulationWorld {
    /// C `is_wet_towel(obj)`.
    pub(crate) fn is_wet_towel(&self, id: ItemId) -> bool {
        self.otyp(id) == Some(K::TOWEL) && self.arena.items[id].enchantment > 0
    }

    /// What C `setuwep` sets `gu.unweapon` to once `obj` is in the hand.
    // C: wield.c setuwep
    pub(crate) fn remember_unweapon(&mut self, obj: Option<ItemId>) {
        self.marks.unweapon = match obj.and_then(|id| Some((id, self.weapon_obj(id)?))) {
            None => true, // for the "bare hands" message
            Some((_, o)) if o.class == ItemClass::Weapon => {
                is_launcher(o.class, o.skill)
                    || is_ammo(o.class, o.skill)
                    || is_missile(o.class, o.skill)
                    || (is_pole(&o)
                        && self.hero.mount.is_none()
                        && o.artifact.as_deref() != Some("ART_SNICKERSNEE"))
            }
            Some((id, o)) => !is_weptool(o.class, o.skill) && !self.is_wet_towel(id),
        };
    }

    /// C `restgamestate`'s reset, so that she gets the reminder again.
    // C: restore.c restgamestate
    pub(crate) fn restore_unweapon(&mut self) {
        let uwep = self.uwep();
        self.remember_unweapon(uwep);
        let kind = uwep.map(|w| self.otyp(w));
        if matches!(kind, None | Some(Some(K::PICK_AXE | K::GRAPPLING_HOOK))) {
            self.marks.unweapon = true;
        }
    }

    /// What a load sets again, as C does not keep it.
    // C: restore.c restgamestate
    pub(crate) fn restore_marks(&mut self) {
        self.restore_unweapon();
        self.marks.hero_seq = (self.scheduler.turn as i64) << 3;
        // C has no save in the middle of `use_trap` or `set_trap`: a world
        // that waits there keeps its trap
        let asks = matches!(&self.pending, Some(PendingQuestion::Items(q))
            if matches!(q.ask, ItemsAsk::TrapContinue { .. }));
        if !asks && self.moveloop.occupation != Some(Occupation::SettingTrap) {
            self.marks.trapinfo = TrapInfo::default();
        }
    }

    /// C `do_attack` between the exertion and the exercise: two weapons she
    /// can no longer use are given up, and the first blow with no proper
    /// weapon says so.
    // C: uhitm.c do_attack
    pub(crate) fn before_blow(&mut self, events: &mut Vec<GameEvent>) {
        if self.worn().twoweap() && !self.can_twoweapon(events) {
            self.untwoweapon(events);
        }
        if !std::mem::take(&mut self.marks.unweapon) {
            return;
        }
        let line = if let Some(uwep) = self.uwep() {
            let name = self.yname_observe(uwep);
            Messages::begin_bashing(&name, self.locale)
        } else if !self.cantwield() {
            let monk = self.role_is(RoleId::Monk);
            let gloved = self.worn().uarmg.is_some();
            let hands = nethacked_i18n::makeplural(self.body_part(self.player_id, Part::Hand));
            Messages::begin_bare_handed(monk, gloved, &hands, self.locale)
        } else {
            return;
        };
        say(events, &line);
    }
}
