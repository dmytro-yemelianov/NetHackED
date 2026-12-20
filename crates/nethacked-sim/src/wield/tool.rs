//! Wielding a tool to apply it (C `wield.c wield_tool`): a pick-axe, a
//! whip, a grappling hook or a polearm.

use nethacked_arena::ItemId;
use nethacked_core::ac::ArmorSlot;
use nethacked_data::WornMask;
use nethacked_i18n::Messages;
use nethacked_types::ItemClass;

use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// Wield `obj` to `verb` it ("wield" when `None`); whether it is
    /// wielded after. The apply commands that call it are not ported yet
    /// (M6). Not modelled: `flags.pushweapon` (off by default) and
    /// `gu.unweapon` (see `dowield`).
    // not modelled: the option `pushweapon`, off, and its `setuswapwep` (M8)
    // C: wield.c wield_tool
    pub fn wield_tool(
        &mut self,
        obj: ItemId,
        verb: Option<&str>,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        if self.uwep() == Some(obj) {
            return true; // nothing to do if already wielding it
        }
        let verb = verb.unwrap_or("wield");
        let named = self.obj_name_observe(obj);
        // not modelled: xname's "pair of " and "s of " (no tool or weapon
        // name has them)
        let more_than_1 = named.obj().quan > 1;
        let worn = WornMask(WornMask::W_ARMOR.0 | WornMask::W_ACCESSORY.0);
        if self.owornmask(obj).intersects(worn) {
            let line =
                Messages::cant_tool_while_wearing(verb, named.obj(), more_than_1, self.locale);
            say(events, &line);
            return false;
        }
        if self.welded_learn(self.uwep()) {
            // not modelled: !flags.verbose's "You can't do that." (verbose is on)
            let hands = self.bimanual(self.uwep());
            let line = Messages::tool_weapon_welded(hands, verb, named.obj(), self.locale);
            say(events, &line);
            return false;
        }
        if self.cantwield() {
            say(
                events,
                Messages::cant_hold_strongly(more_than_1, self.locale),
            );
            return false;
        }
        // check shield
        if self.worn_in(ArmorSlot::Shield).is_some() && self.bimanual(Some(obj)) {
            let weapon = self.arena.items.get(obj).map(|i| i.class) == Some(ItemClass::Weapon);
            let line = Messages::tool_two_hander_with_shield(verb, weapon, self.locale);
            say(events, &line);
            return false;
        }
        self.wield_tool_now(obj, events)
    }

    /// `wield_tool` once the checks pass.
    fn wield_tool_now(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) -> bool {
        if self.uquiver() == Some(obj) {
            self.set_uquiver(None);
        }
        if self.uswapwep() == Some(obj) {
            self.doswapweapon(events);
            // doswapweapon might fail
            if self.uswapwep() == Some(obj) {
                return false;
            }
        } else if self.will_weld(obj) {
            // hope none of ready_weapon()'s early returns apply here...
            self.ready_weapon(Some(obj), events);
        } else {
            let named = self.obj_name_observe(obj);
            let phrase = self.worn_phrase(obj);
            say(
                events,
                &Messages::now_wield(named.obj(), phrase, self.locale),
            );
            self.setuwep(Some(obj), events);
        }
        if self.uwep().is_some_and(|w| w != obj) {
            return false; // rewielded old object after dying
        }
        // applying weapon or tool that gets wielded ends two-weapon combat
        self.untwoweapon(events);
        true
    }
}
