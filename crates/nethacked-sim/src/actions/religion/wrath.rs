//! An angry god (pray.c `angrygods`, `god_zaps_you`, `gods_upset`, `desecrate_altar`,
//! `altar_wrath`).

use nethacked_data::{Prop, WornMask};
use nethacked_i18n::monnam::MonsterView;
use nethacked_i18n::{EngulferStruck, Messages, WrathLine};
use nethacked_types::{Alignment, Coord};

use super::STRIDENT;
use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::mdeath::{XKILL_NOCONDUCT, XKILL_NOCORPSE, XKILL_NOMSG};
use crate::minion::god_of;
use crate::monmove::lined::{M_SEEN_DISINT, M_SEEN_ELEC, M_SEEN_REFL};
use crate::priest::amask2align;
use crate::world::{say, SimulationWorld};

/// What an angry god does, by the number `angrygods` draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Wrath {
    Displeased,
    Teaches,
    Punishes,
    Curses,
    Minion,
    Zaps,
}

impl SimulationWorld {
    fn wrath_line(&self, line: WrathLine, events: &mut Vec<GameEvent>) {
        say(events, line.text(self.locale));
    }

    /// C `verbalize` of an angry god's words.
    fn wrath_says(&self, words: &str, events: &mut Vec<GameEvent>) {
        say(events, &Messages::verbalize(words, self.locale));
    }

    /// C `god_zaps_you(resp_god)`: lightning, and then a beam of disintegration.
    // C: pray.c god_zaps_you
    fn god_zaps_you(&mut self, resp_god: Alignment, events: &mut Vec<GameEvent>) {
        if self.engulfer().is_some() {
            self.wrath_line(WrathLine::BoltAtEngulfer, events);
            let (how, flags) = (EngulferStruck::Lightning, XKILL_NOMSG | XKILL_NOCONDUCT);
            self.god_zaps_engulfer(how, EngulferStruck::Fried, Prop::ShockRes, flags, events);
        } else {
            self.wrath_line(WrathLine::BoltAtYou, events);
            self.god_lightning_strikes(resp_god, events);
        }
        if self.ending.game.is_some() {
            return;
        }
        let god = self.align_gname(Some(resp_god));
        say(events, &Messages::god_is_not_deterred(&god, self.locale));
        if self.engulfer().is_some() {
            let flags = XKILL_NOMSG | XKILL_NOCORPSE | XKILL_NOCONDUCT;
            let (how, dust) = (EngulferStruck::Beam, EngulferStruck::Dust);
            self.god_zaps_engulfer(how, dust, Prop::DisintRes, flags, events);
        } else {
            self.wrath_line(WrathLine::BeamAtYou, events);
            self.disintegration_strikes(resp_god, events);
        }
    }

    /// The ray meets the monster she is in, which dies of it unless it resists. She gets
    /// experience for it: it takes guts to pull this off on her god.
    // C: part of `god_zaps_you` (pray.c)
    fn god_zaps_engulfer(
        &mut self,
        how: EngulferStruck,
        dies: EngulferStruck,
        saved_by: Prop,
        flags: u32,
        events: &mut Vec<GameEvent>,
    ) {
        let Some(mon) = self.engulfer() else {
            return;
        };
        let view: MonsterView = self.monster_view(mon);
        say(events, &Messages::engulfer_struck(&view, how, self.locale));
        let resists = self.resists_elem(mon, saved_by);
        let how = match resists {
            true => EngulferStruck::Unaffected,
            false => dies,
        };
        say(events, &Messages::engulfer_struck(&view, how, self.locale));
        if !resists {
            self.xkilled(mon, flags, events);
        }
    }

    // C: part of `god_zaps_you` (pray.c)
    fn god_lightning_strikes(&mut self, resp_god: Alignment, events: &mut Vec<GameEvent>) {
        if self.h_or_e(Prop::Reflecting) {
            if self.blind() {
                self.wrath_line(WrathLine::SomehowUnaffected, events);
            } else {
                self.ureflects("%s reflects from your %s.", Some("It"), events);
            }
            self.monstseesu(M_SEEN_REFL);
        } else if self.h_or_e(Prop::ShockRes) {
            self.wrath_line(WrathLine::BoltDoesNothing, events);
            self.monstseesu(M_SEEN_ELEC);
            self.monstunseesu(M_SEEN_REFL);
        } else {
            self.fry_by_god(resp_god, false, events);
            self.monstunseesu(M_SEEN_REFL | M_SEEN_ELEC);
        }
    }

    /// The beam: her armor first, like black dragon breath, and then the impudent mortal.
    // C: part of `god_zaps_you` (pray.c)
    fn disintegration_strikes(&mut self, resp_god: Alignment, events: &mut Vec<GameEvent>) {
        self.beam_takes_armor(events);
        if self.h_or_e(Prop::DisintRes) {
            self.wrath_line(WrathLine::BlackGlowBask, events);
            let words = WrathLine::BelieveItNot.text(self.locale);
            self.godvoice(resp_god, Some(words), events);
            self.monstseesu(M_SEEN_DISINT);
        } else {
            self.fry_by_god(resp_god, true, events);
            if self.ending.game.is_some() {
                return;
            }
            self.monstunseesu(M_SEEN_DISINT);
        }
        if self.is_astral_level() || self.is_sanctum() {
            // one more try for high altars
            let words = WrathLine::CannotEscape.text(self.locale);
            self.wrath_says(words, events);
            for _ in 0..3 {
                self.summon_minion(amask2align(resp_god) as i8, false, events);
            }
            let words = Messages::destroy_my_servants(self.hero_female(), self.locale);
            self.wrath_says(words, events);
        }
    }

    // C: part of `god_zaps_you` (pray.c)
    fn beam_takes_armor(&mut self, events: &mut Vec<GameEvent>) {
        let saved = |w: &Self, slot: WornMask| {
            let by = |p| w.uprop(p).extrinsic & slot.bits() != 0;
            by(Prop::Reflecting) || by(Prop::DisintRes)
        };
        let shield = self.worn.uarms.filter(|_| !saved(self, WornMask::W_ARMS));
        if shield.is_some() {
            self.disintegrate_arm(shield, events);
        }
        let cloak = self.worn.uarmc.filter(|_| !saved(self, WornMask::W_ARMC));
        if cloak.is_some() {
            self.disintegrate_arm(cloak, events);
        }
        let suit = self.worn.uarm.filter(|_| !saved(self, WornMask::W_ARM));
        if suit.is_some() && self.worn.uarmc.is_none() {
            self.disintegrate_arm(suit, events);
        }
        let shirt = self.worn.uarmu;
        if shirt.is_some() && self.worn.uarm.is_none() && self.worn.uarmc.is_none() {
            self.disintegrate_arm(shirt, events);
        }
    }

    /// C `angrygods(resp_god)`: what the god of `resp_god` does, by its anger and her luck.
    // C: pray.c angrygods
    pub(crate) fn angrygods(&mut self, resp_god: Alignment, events: &mut Vec<GameEvent>) {
        let resp_god = self.answering_god(resp_god);
        self.divine_protection = 0; // lose divine protection
        let anger = self.rn2(self.maxanger(resp_god));
        match self.wrath_of(anger) {
            Wrath::Displeased => {
                let (god, hallu) = (self.align_gname(Some(resp_god)), self.hallucination());
                say(
                    events,
                    &Messages::god_is_displeased(&god, hallu, self.locale),
                );
            }
            Wrath::Teaches => self.god_teaches(resp_god, events),
            Wrath::Punishes => {
                self.gods_angry(resp_god, events);
                self.punish(None, events);
            }
            Wrath::Curses => self.god_curses(resp_god, events),
            Wrath::Minion => self.god_sends_minion(resp_god, events),
            Wrath::Zaps => {
                self.gods_angry(resp_god, events);
                self.god_zaps_you(resp_god, events);
            }
        }
        if self.ending.game.is_some() {
            return;
        }
        // even though this might not be in response to prayer, set pray timer
        let new_ublesscnt = self.rnz(300);
        self.gods.ublesscnt = self.gods.ublesscnt.max(new_ublesscnt);
    }

    /// Whose anger it is: Moloch's in Gehennom.
    // C: part of `angrygods` (pray.c)
    pub(super) fn answering_god(&self, resp_god: Alignment) -> Alignment {
        match self.inhell() {
            true => Alignment::Unaligned,
            false => resp_god,
        }
    }

    // C: part of `angrygods` (pray.c)
    pub(super) fn wrath_of(&self, anger: u32) -> Wrath {
        match anger {
            0 | 1 => Wrath::Displeased,
            2 | 3 => Wrath::Teaches,
            6 if !self.punished() => Wrath::Punishes,
            4..=6 => Wrath::Curses,
            7 | 8 => Wrath::Minion,
            _ => Wrath::Zaps,
        }
    }

    /// `angrygods`'s `maxanger`, 1 to 15.
    // C: part of `angrygods` (pray.c)
    pub(super) fn maxanger(&self, resp_god: Alignment) -> u32 {
        let (luck, record) = (self.luck(), self.alignment_record);
        let anger = if resp_god != self.hero_alignment() {
            record / 2 + if luck > 0 { -luck / 3 } else { -luck }
        } else {
            let lucky = luck > 0 || record >= STRIDENT;
            3 * self.gods.ugangr + if lucky { -luck / 3 } else { -luck }
        };
        // possible if bad align & good luck; and be reasonable
        anger.clamp(1, 15) as u32
    }

    /// Whether C calls her "mortal", and not "creature".
    fn mortal(&self) -> bool {
        self.youmonst_data().is_none_or(|d| d.glyph == '@') // S_HUMAN
    }

    // C: part of `angrygods` (pray.c)
    fn god_teaches(&mut self, resp_god: Alignment, events: &mut Vec<GameEvent>) {
        self.godvoice(resp_god, None, events);
        let strayed = self.alignment_record < 0 && resp_god == self.hero_alignment();
        let line = Messages::thou_art_arrogant(strayed, self.mortal(), self.locale);
        say(events, &line);
        self.wrath_says(WrathLine::RelearnLessons.text(self.locale), events);
        self.adjattrib_into(Attr::Wis, -1, 0, events);
        self.losexp(None, events);
    }

    // not modelled: hcolor's random color of a hallucination (display RNG, M8)
    // C: part of `angrygods` (pray.c)
    fn god_curses(&mut self, resp_god: Alignment, events: &mut Vec<GameEvent>) {
        self.gods_angry(resp_god, events);
        if !self.blind() && !self.h_or_e(Prop::Antimagic) {
            self.wrath_line(WrathLine::BlackGlow, events);
        }
        if self.rn2(2) != 0 || self.attrcurse_prop(events).is_none() {
            self.rndcurse(events);
        }
    }

    // C: part of `angrygods` (pray.c)
    fn god_sends_minion(&mut self, resp_god: Alignment, events: &mut Vec<GameEvent>) {
        self.godvoice(resp_god, None, events);
        let scorned = self.altar_god().is_some_and(|a| a != resp_god);
        self.wrath_says(Messages::thou_durst(scorned, self.locale), events);
        say(events, &Messages::then_die(self.mortal(), self.locale));
        self.summon_minion(amask2align(resp_god) as i8, false, events);
    }

    // C: pray.c gods_angry
    fn gods_angry(&mut self, g_align: Alignment, events: &mut Vec<GameEvent>) {
        let words = WrathLine::Angered.text(self.locale);
        self.godvoice(g_align, Some(words), events);
    }

    /// C `gods_upset(g_align)`: the god of `g_align` is upset with her.
    // C: pray.c gods_upset
    pub(crate) fn gods_upset(&mut self, g_align: Alignment, events: &mut Vec<GameEvent>) {
        self.hold_grudge(g_align);
        self.angrygods(g_align, events);
    }

    // C: part of `gods_upset` (pray.c)
    pub(super) fn hold_grudge(&mut self, g_align: Alignment) {
        if g_align == self.hero_alignment() {
            self.gods.ugangr += 1;
        } else if self.gods.ugangr != 0 {
            self.gods.ugangr -= 1;
        }
    }

    /// C `desecrate_altar(highaltar, altaralign)`: an attempt to convert a high altar, or an
    /// altar destroyed. The god who owns it throws everything at her.
    // C: pray.c desecrate_altar
    pub(crate) fn desecrate_altar(
        &mut self,
        highaltar: bool,
        altaralign: i8,
        events: &mut Vec<GameEvent>,
    ) {
        let altaralign = god_of(altaralign);
        // if you did this to your own altar, your god will hold a grudge...
        if altaralign == self.hero_alignment() {
            self.adjalign_now(-20);
            self.gods.ugangr += 5;
        }
        self.wrath_line(WrathLine::ChargedAir, events);
        let god = self.align_gname(Some(altaralign));
        say(events, &Messages::god_has_noticed_you(&god, self.locale));
        let words = Messages::you_dare_desecrate(highaltar, self.locale);
        self.godvoice(altaralign, Some(words), events);
        self.god_zaps_you(altaralign, events);
    }

    /// C `altar_wrath(x, y)`: the god of the altar at `at` minds what she did to it.
    // C: pray.c altar_wrath
    pub(crate) fn altar_wrath(&mut self, at: Coord, events: &mut Vec<GameEvent>) {
        let Some((altaralign, _)) = self.level.get_tile(at).altar_of() else {
            return;
        };
        if self.hero_alignment() == altaralign && self.alignment_record > -(self.rn2(4) as i32) {
            let words = WrathLine::HowDarest.text(self.locale);
            self.godvoice(altaralign, Some(words), events);
            self.adjattrib_into(Attr::Wis, -1, 0, events);
            self.alignment_record -= 1;
            return;
        }
        let god = self.align_gname(Some(altaralign));
        say(
            events,
            &Messages::altar_voice(&god, self.deaf(), self.locale),
        );
        self.wrath_says(WrathLine::ShaltPay.text(self.locale), events);
        // higher luck is more likely to be reduced; as it approaches -5
        // the chance to lose another point drops down, eventually to 0
        let luck = self.luck();
        if luck > -5 && self.rn2((luck + 6) as u32) != 0 {
            let loss = if self.rn2(20) != 0 { -1 } else { -2 };
            self.change_luck(loss);
        }
    }
}
