//! The potions whose effect the engine lacks (C `potion.c` `peffects`): the
//! hero is told what C tells one on whom the effect does not show, and
//! learns what that line teaches.

use nethacked_arena::ItemRecord;
use nethacked_data::ItemKindId as K;
use nethacked_i18n::Messages;
use nethacked_types::Buc;

use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

/// What an effect that does not show left C's `dopotion` with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Quaffed {
    /// `gp.potion_nothing`: "You have a peculiar feeling for a moment".
    Nothing,
    /// `gp.potion_unkn`, or `strange_feeling`: the type stays unknown.
    Unknown,
    /// The line gives the type away.
    Shown,
}

impl SimulationWorld {
    /// `peffects` of a potion without an effect in the engine.
    // C: potion.c peffects
    pub(super) fn peffects_unseen(
        &mut self,
        otyp: K,
        otmp: &ItemRecord,
        events: &mut Vec<GameEvent>,
    ) -> Quaffed {
        let (cursed, diluted) = (otmp.buc == Buc::Cursed, otmp.obj.odiluted);
        let (halluc, loc) = (self.hallucination(), self.locale);
        let (line, quaffed) = match otyp {
            // not modelled: peffect_hallucination, peffect_invisibility,
            // peffect_confusion, peffect_blindness, peffect_levitation (M7)
            K::POT_HALLUCINATION
            | K::POT_INVISIBILITY
            | K::POT_CONFUSION
            | K::POT_BLINDNESS
            | K::POT_LEVITATION => return Quaffed::Nothing,
            K::POT_WATER if otmp.buc == Buc::Uncursed => {
                // not modelled: its nutrition (M7)
                (Messages::tastes_like_water(loc).into(), Quaffed::Shown)
            }
            K::POT_BOOZE => {
                // not modelled: the confusion and the rest of peffect_booze (M7)
                let line = Messages::tastes_like_booze(diluted, halluc, loc);
                (line, Quaffed::Unknown)
            }
            K::POT_ENLIGHTENMENT if cursed => {
                let line = Messages::enlightenment_uneasy(loc);
                (line.into(), Quaffed::Unknown)
            }
            K::POT_SEE_INVISIBLE | K::POT_FRUIT_JUICE => {
                // not modelled: the sight and the nutrition (M7)
                let line = Messages::tastes_like_juice(cursed, diluted, halluc, loc);
                (line, Quaffed::Unknown)
            }
            // not modelled: the paralysis and the sleep (M7)
            K::POT_PARALYSIS => (Messages::you_stiffen(loc).into(), Quaffed::Shown),
            K::POT_SLEEPING => (Messages::you_yawn(loc).into(), Quaffed::Shown),
            K::POT_MONSTER_DETECTION => {
                // not modelled: `monster_detect` (detect.c) of a monster (M7)
                self.strange_feeling(otmp, Messages::you_feel_threatened(halluc, loc), events);
                return Quaffed::Unknown;
            }
            K::POT_OBJECT_DETECTION => {
                // not modelled: `object_detect` (detect.c) of an object (M7)
                self.strange_feeling(otmp, Messages::you_feel_a_lack(loc), events);
                return Quaffed::Unknown;
            }
            // not modelled: what the poison does, and the rest of the lines (M7)
            K::POT_SICKNESS => (Messages::tastes_like_poison(loc).into(), Quaffed::Shown),
            // not modelled: burning oil (M7)
            K::POT_OIL => (Messages::oil_goes_down(cursed, loc).into(), Quaffed::Shown),
            // not modelled: peffect_enlightenment, peffect_gain_energy, and
            // peffect_water of holy and unholy water: C has no line for an
            // effect that does not show (M7)
            _ => return Quaffed::Unknown,
        };
        say(events, &line);
        quaffed
    }

    /// `peffect_acid`: it burns, and cures stoning. The type stays unknown:
    /// holy and unholy water can burn like acid too.
    // C: potion.c peffect_acid
    pub(crate) fn peffect_acid(&mut self, buc: Buc, events: &mut Vec<GameEvent>) {
        // not modelled: the damage and the exercise of the burn (M7)
        let (halluc, loc) = (self.hallucination(), self.locale);
        if self.acid_resistance() {
            say(events, Messages::acid_tastes(halluc, loc));
        } else {
            say(events, Messages::acid_burns(buc, loc));
        }
        if self.hero.afflictions.petrification.is_some() {
            // C: eat.c fix_petrification
            let fine = self.acurr(Attr::Cha) > 15;
            nethacked_core::afflictions::cure_petrification(&mut self.hero);
            say(events, Messages::no_longer_stoned(halluc, fine, loc));
        }
    }
}
