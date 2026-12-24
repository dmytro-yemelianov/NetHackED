//! Potions, scrolls, spells, wands, wishes, prayer and the tools that act.

use nethacked_core::energy::NORMAL_SPEED;
use nethacked_core::ActionAst;

use crate::events::GameEvent;
use crate::spell::cast::SpellAim;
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
                self.docast(spell_index, SpellAim::Toward(dir), events)
            }
            ActionAst::CastAt { spell_index, at } => {
                self.docast(spell_index, SpellAim::At(at), events)
            }
            ActionAst::CastAsk(spell_index) => self.docast(spell_index, SpellAim::Ask, events),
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
            ActionAst::Pray => events.extend(self.handle_pray()),
            ActionAst::Sacrifice(idx) => events.extend(self.handle_sacrifice(idx)),
            ActionAst::Rub(idx) => events.extend(self.handle_rub(idx)),
            // C apply.c doapply
            ActionAst::Apply(_) if self.check_capacity(events) => {}
            ActionAst::Apply(idx) => events.extend(self.handle_apply(idx)),
            ActionAst::Dip { item_index, potion } => self.dodip(item_index, potion, menu, events),
            ActionAst::KnownSpells => self.dovspell(events),
            ActionAst::Jump => {
                if self.dojump(events) {
                    self.scheduler.hero_act(NORMAL_SPEED);
                }
            }
            // not ported: doturn,
            // dosacrifice's floorfood (P2), doengrave with an object (G1),
            ActionAst::TurnUndead | ActionAst::OfferHere | ActionAst::EngraveWith { .. } => {}
            ActionAst::BreakWand(index) => {
                if let Some(&wand) = self.invent().get(index) {
                    self.do_break_wand(wand, events);
                }
            }
            other => debug_assert!(false, "{other:?} is not a magic command"),
        }
    }
}
