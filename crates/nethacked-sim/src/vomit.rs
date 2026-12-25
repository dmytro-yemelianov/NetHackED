//! Vomiting: its countdown (C timeout.c `vomiting_dialogue`) and what it does
//! (C eat.c `vomit`); the tin that may save her (C eat.c `Popeye`).

use nethacked_core::HungerState;
use nethacked_data::mondata::acidic;
use nethacked_data::props::intrinsic::TIMEOUT;
use nethacked_data::ruleset::MonsterDef;
use nethacked_data::{MonsterSpeciesId as M, Prop};
use nethacked_i18n::{Messages, Nausea, VomitLine};
use nethacked_types::{Attack, AttackType, DamageType};

use crate::afflict::SICK_VOMITABLE;
use crate::attributes::Attr;
use crate::engulf::attacktype_fordmg;
use crate::events::GameEvent;
use crate::helpless::MultiReason;
use crate::occupation::Occupation;
use crate::ray::{bz_ofs_ad, zt_breath};
use crate::trap::parts::Part;
use crate::world::{say, SimulationWorld};

/// C `cantvomit(ptr)`: rats and mice, and horses.
// C: mondata.c cantvomit
fn cantvomit(ptr: &MonsterDef) -> bool {
    match ptr.id {
        Some(M::ROCK_MOLE | M::WOODCHUCK) => false,
        Some(M::WARHORSE | M::HORSE | M::PONY) => true,
        _ => ptr.glyph == 'r', // S_RODENT
    }
}

impl SimulationWorld {
    /// C `cantvomit(youmonst.data)`.
    fn hero_cantvomit(&self) -> bool {
        self.youmonst_data().is_some_and(cantvomit)
    }

    /// C `vomiting_dialogue()`: she gets sicker and sicker prior to
    /// vomiting. `nh_timeout` has not counted down for this turn yet.
    // C: timeout.c vomiting_dialogue
    pub(crate) fn vomiting_dialogue(&mut self, events: &mut Vec<GameEvent>) {
        let left = self.uprop(Prop::Vomiting).intrinsic & TIMEOUT;
        let txt = match left.saturating_sub(1) {
            14 => Some(Nausea::Mild),
            11 => {
                let confused = self.hero.afflictions.transient.confused > 0;
                Some(Nausea::Confused(confused))
            }
            6 => {
                let more = self.hero.afflictions.transient.stunned + self.d(2, 4) as u32;
                self.make_stunned(more, false, events);
                if !self.Popeye(Prop::Vomiting) {
                    self.stop_occupation(events);
                }
                self.nausea_confuses(events);
                None
            }
            9 => {
                self.nausea_confuses(events);
                None
            }
            8 => Some(Nausea::CannotThink(self.stunned())),
            5 => Some(Nausea::IncrediblySick),
            2 if self.hero_cantvomit() => Some(Nausea::Gag),
            2 if self.hallucination() => Some(Nausea::AboutToHurl),
            2 => Some(Nausea::AboutToVomit),
            0 => {
                self.countdown_vomits(events);
                None
            }
            _ => None,
        };
        if self.ending.game.is_some() {
            return;
        }
        if let Some(txt) = txt {
            say(events, txt.text(self.locale));
        }
        self.exercise(Attr::Con, false, events);
    }

    // C: part of timeout.c vomiting_dialogue
    fn nausea_confuses(&mut self, events: &mut Vec<GameEvent>) {
        let more = self.hero.afflictions.transient.confused + self.d(2, 4) as u32;
        self.make_confused(more, false, events);
        self.stop_count();
    }

    /// `vomit` words what a form that cannot, or an empty stomach, does.
    // C: part of timeout.c vomiting_dialogue
    fn countdown_vomits(&mut self, events: &mut Vec<GameEvent>) {
        self.stop_occupation(events);
        if !self.hero_cantvomit() {
            self.more_hungry(20, events);
            if self.ending.game.is_some() {
                return;
            }
            if self.uhs > HungerState::Fainting {
                let line = VomitLine::Vomit(self.hallucination());
                say(events, line.text(self.locale));
            }
        }
        self.vomit(events);
    }

    /// C `vomit()`: the side effects of vomiting.
    // C: eat.c vomit
    pub(crate) fn vomit(&mut self, events: &mut Vec<GameEvent>) {
        let mut spewed = false;
        if self.hero_cantvomit() {
            // doesn't cure food poisoning
            say(events, VomitLine::JawGapes.text(self.locale));
        } else {
            let kind = i32::from(self.plight.usick_type);
            if self.uprop(Prop::Sick).intrinsic != 0 && kind & SICK_VOMITABLE != 0 {
                self.make_sick(0, None, true, SICK_VOMITABLE, events);
            }
            // if not enough in stomach to actually vomit then dry heave
            if self.uhs <= HungerState::Fainting {
                let stomach = self.body_part(self.player_id, Part::Stomach);
                say(events, &Messages::stomach_heaves(stomach, self.locale));
            } else {
                spewed = true;
            }
        }
        // the hero might be immobilized for some other reason
        if self.hero.afflictions.transient.helpless <= 2 {
            self.nomul_wake(2, true);
            self.moveloop.multi_reason = Some(MultiReason::Vomiting);
        }
        if spewed {
            self.spews(events);
        }
    }

    // C: part of eat.c vomit
    fn spews(&mut self, events: &mut Vec<GameEvent>) {
        let here = self.hero_coord();
        let acid = Some(DamageType::Acid);
        let breath =
            (self.youmonst_data()).and_then(|d| attacktype_fordmg(d, AttackType::Breath, acid));
        // currently, only yellow dragons can breathe acid
        if let Some(mattk) = breath {
            say(events, VomitLine::BreatheAcid.text(self.locale));
            self.ubreatheu(&mattk, events);
            if self.ending.game.is_some() {
                return;
            }
        }
        // vomiting on an altar is, all things considered, rather impolite
        if self.on_altar() {
            self.altar_wrath(here, events);
        }
        // if poly'd into acidic form, stomach acid is stronger than normal
        if self.youmonst_data().is_some_and(acidic) && self.level.get_tile(here).is_ice() {
            let line = VomitLine::AcidMelts.text(self.locale);
            self.melt_ice(here, Some(line), events);
        }
    }

    /// C `ubreatheu(mattk)`: a polymorphed hero's breath against herself.
    // C: zap.c ubreatheu
    fn ubreatheu(&mut self, mattk: &Attack, events: &mut Vec<GameEvent>) {
        let Some(dtyp) = bz_ofs_ad(mattk.ad) else {
            return;
        };
        let kind = zt_breath(dtyp); // breath by hero
        let flash = self.flash_str(kind, true);
        self.zhitu(kind, mattk.n as i32, &flash, self.hero_coord(), events);
    }

    /// C `Popeye(threat)`: whether she is opening a tin that may save her
    /// from `threat`, one of `Stoned`, `Slimed` and `Vomiting`. Food that is
    /// not tinned works on first bite.
    // C: eat.c Popeye
    #[allow(non_snake_case)] // C's name
    pub(crate) fn Popeye(&self, threat: Prop) -> bool {
        if self.moveloop.occupation != Some(Occupation::OpeningTin) {
            return false;
        }
        // make sure hero still has access to tin
        let Some(otin) = self.moveloop.tin.tin.filter(|&t| self.tin_in_reach(t)) else {
            return false;
        };
        // unknown tin is assumed to be helpful
        if !self.arena.items[otin].obj.known {
            return true;
        }
        // known tin is helpful if it will stop life-threatening problem
        match threat {
            // flesh from lizards and acidic critters stops petrification
            Prop::Stoned => self.corpsenm(otin).is_some_and(|m| {
                let def = &self.ruleset.monsters[m];
                def.id == Some(M::LIZARD) || acidic(def)
            }),
            // polymorph into a fiery monster
            Prop::Slimed => self.polyfood(otin),
            // no tins can cure Vomiting (yet?)
            _ => false,
        }
    }
}
