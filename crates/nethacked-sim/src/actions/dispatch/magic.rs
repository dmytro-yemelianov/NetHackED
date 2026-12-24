//! Potions, scrolls, spells, wands, wishes, prayer and the tools that act.

use nethacked_core::ActionAst;

use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// The commands of magic and of the gods.
    pub(super) fn dispatch_magic(
        &mut self,
        action: ActionAst,
        menu: bool,
        events: &mut Vec<GameEvent>,
    ) {
        match action {
            ActionAst::Quaff(Some(idx)) => events.extend(self.handle_quaff(idx)),
            ActionAst::Quaff(None) => self.dodrink_here(menu, events),
            ActionAst::Read(idx) => self.doread(idx, events),
            ActionAst::Cast { spell_index, dir } => {
                events.extend(self.handle_cast(spell_index, dir))
            }
            ActionAst::ZapWand { dir, .. } => events.extend(self.handle_zap_wand(dir)),
            ActionAst::ZapSelectedWand {
                item_index,
                expected_item,
                dir,
                ..
            } => events.extend(self.handle_zap_selected_wand(item_index, expected_item, dir)),
            ActionAst::CancelZapSelection => events.push(GameEvent::LogMessage {
                text: nethacked_i18n::Messages::never_mind(self.locale).into(),
            }),
            ActionAst::Wish(wish_str) => events.extend(self.handle_wish(wish_str)),
            ActionAst::Pray => self.dopray(events),
            ActionAst::Sacrifice(idx) => events.extend(self.handle_sacrifice(idx)),
            ActionAst::OfferHere => self.offer_here(menu, events),
            ActionAst::TurnUndead => self.doturn(events),
            ActionAst::Rub(idx) => events.extend(self.handle_rub(idx)),
            // C apply.c doapply
            ActionAst::Apply(_) if self.check_capacity(events) => {}
            ActionAst::Apply(idx) => events.extend(self.handle_apply(idx)),
            ActionAst::Dip { item_index, potion } => self.dodip(item_index, potion, menu, events),
            ActionAst::EngraveWith { item_index, text } => {
                let Some(&stylus) = self.invent().get(item_index) else {
                    return;
                };
                let took = self.doengrave(Some(stylus), &text, events);
                self.command_time(took);
            }
            // not ported: spelleffects, dojump, dovspell (S1)
            ActionAst::CastAt { .. } | ActionAst::Jump | ActionAst::KnownSpells => {}
            ActionAst::BreakWand(index) => {
                if let Some(&wand) = self.invent().get(index) {
                    self.do_break_wand(wand, events);
                }
            }
            other => debug_assert!(false, "{other:?} is not a magic command"),
        }
    }
}
