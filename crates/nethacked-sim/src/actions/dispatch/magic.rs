//! Potions, scrolls, spells, wands, wishes, prayer and the tools that act.

use nethacked_core::ActionAst;

use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// The commands of magic and of the gods.
    pub(super) fn dispatch_magic(&mut self, action: ActionAst, events: &mut Vec<GameEvent>) {
        match action {
            ActionAst::Quaff(Some(idx)) => events.extend(self.handle_quaff(idx)),
            // not modelled: drinking from a fountain or a sink (F1)
            ActionAst::Quaff(None) => {}
            ActionAst::Read(idx) => self.doread(idx, events),
            ActionAst::Cast { spell_index, dir } => {
                events.extend(self.handle_cast(spell_index, dir))
            }
            ActionAst::ZapWand { dir, energy } => events.extend(self.handle_zap_wand(dir, energy)),
            ActionAst::ZapSelectedWand {
                item_index,
                expected_item,
                dir,
                energy,
            } => {
                events.extend(self.handle_zap_selected_wand(item_index, expected_item, dir, energy))
            }
            ActionAst::CancelZapSelection => events.push(GameEvent::LogMessage {
                text: nethacked_i18n::Messages::never_mind(self.locale).into(),
            }),
            ActionAst::Wish(wish_str) => events.extend(self.handle_wish(wish_str)),
            ActionAst::Pray => events.extend(self.handle_pray()),
            ActionAst::Sacrifice(idx) => events.extend(self.handle_sacrifice(idx)),
            ActionAst::Rub(idx) => events.extend(self.handle_rub(idx)),
            // C apply.c doapply
            ActionAst::Apply(_) if self.check_capacity(events) => {}
            ActionAst::Apply(idx) => events.extend(self.handle_apply(idx)),
            ActionAst::Dip {
                item_index,
                into_water: Some(water),
            } => events.extend(self.handle_dip(item_index, water)),
            // not modelled: C's question about the fountain, the sink or the pool (F1)
            ActionAst::Dip {
                into_water: None, ..
            } => {}
            other => debug_assert!(false, "{other:?} is not a magic command"),
        }
    }
}
