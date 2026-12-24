//! The god is pleased (pray.c `pleased`): troubles mended, and favors.

use nethacked_data::mondata::is_human;
use nethacked_data::props::intrinsic::{FROMOUTSIDE, INTRINSIC};
use nethacked_data::{ItemKindId as K, Prop};
use nethacked_i18n::{Contentment, HeroGlow, Messages, PrayerLine, ProgressGift};
use nethacked_types::{Alignment, BranchId, Buc};
use serde::Serialize;

use crate::attack_state::PlnMsg;
use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::turn_rest::PrayerRest;
use crate::world::{say, SimulationWorld};

/// C's bounds of `u.ualign.record`.
// C: you.h
pub(super) const PIOUS: i32 = 20;
pub(super) const DEVOUT: i32 = 14;
pub(crate) const STRIDENT: i32 = 4;

/// What `pleased` does with her troubles, by its number `action`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Mend {
    Nothing,
    Worst,
    Major,
    WorstAndMajor,
    All,
}

/// `pleased`'s gratuitous favor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Favor {
    Nothing,
    Weapon,
    Tune,
    GoldenGlow,
    Uncurse,
    Progress,
    Crowned,
    Spell,
}

/// The number of one who is not strident: fixed, or left to `rnl(2)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum LowStanding {
    Worst,
    LuckDecides,
}

impl SimulationWorld {
    /// C `pleased(g_align)`.
    // C: pray.c pleased
    pub(super) fn pleased(&mut self, g_align: Alignment, events: &mut Vec<GameEvent>) {
        // don't use p_trouble, worst trouble may get fixed while praying
        let trouble = self.in_trouble(); // what's your worst difficulty?
        let how = match self.alignment_record {
            DEVOUT.. => Contentment::WellPleased,
            STRIDENT.. => Contentment::Pleased,
            _ => Contentment::Satisfied,
        };
        let god = self.align_gname(Some(g_align));
        let hallu = self.hallucination();
        say(
            events,
            &Messages::god_is_pleased(&god, how, hallu, self.locale),
        );
        // not your deity
        if self.on_altar() && self.gods.p_aligntyp != self.hero_alignment() {
            self.adjalign_now(-1);
            return;
        } else if self.alignment_record < 2 && trouble <= 0 {
            self.adjalign_now(1);
        }
        if let Some(pat) = self.favor_without_mending(trouble) {
            self.prayer_ends(g_align, pat, events);
            return;
        }
        let rest = PrayerRest {
            god: g_align,
            action: self.prayer_action(),
            tryct: 0,
        };
        let first = match Self::mend_of(rest.action, trouble) {
            Mend::All | Mend::WorstAndMajor | Mend::Worst => Some(trouble),
            Mend::Major | Mend::Nothing => None,
        };
        self.mend_troubles(rest, first, events);
    }

    /// Whether a favor follows with nothing mended; `None` when the god looks
    /// at her troubles.
    // C: part of `pleased` (pray.c)
    pub(super) fn favor_without_mending(&self, trouble: i32) -> Option<bool> {
        // if hero was in trouble, but got better, no special favor
        (trouble == 0 && self.alignment_record >= DEVOUT).then_some(self.gods.p_trouble == 0)
    }

    /// The `x` of `rn1(x, 1)` that gives the number of what the god does.
    // C: part of `pleased` (pray.c)
    pub(super) fn action_bound(&self) -> u32 {
        // Luck may have dropped during the prayer, but Luck+2 must not be 0
        let prayer_luck = self.luck().max(-1);
        let altar = self.level.get_tile(self.hero_coord());
        let place = match altar {
            nethacked_types::Tile::Altar { shrine, .. } => 3 + i32::from(*shrine),
            _ => 2,
        };
        (prayer_luck + place) as u32
    }

    // C: part of `pleased` (pray.c)
    pub(super) fn capped_action(&self, action: i32) -> i32 {
        match self.on_altar() {
            true => action,
            false => action.min(3),
        }
    }

    // C: part of `pleased` (pray.c)
    pub(super) fn low_standing(&self) -> Option<LowStanding> {
        match self.alignment_record {
            STRIDENT.. => None,
            1.. => Some(LowStanding::Worst),
            _ => Some(LowStanding::LuckDecides),
        }
    }

    // C: part of `pleased` (pray.c)
    pub(super) fn mend_of(action: i32, trouble: i32) -> Mend {
        match action {
            4.. => Mend::All,
            3 => Mend::WorstAndMajor,
            2 => Mend::Major,
            1 if trouble > 0 => Mend::Worst,
            _ => Mend::Nothing, // your god blows you off, too bad
        }
    }

    /// C `action`: how much the god mends, by your luck & align level.
    // C: part of `pleased` (pray.c)
    fn prayer_action(&mut self) -> i32 {
        let rolled = self.rn1(self.action_bound(), 1);
        match self.low_standing() {
            Some(LowStanding::Worst) => 1,
            Some(LowStanding::LuckDecides) => i32::from(self.rnl(2) == 0),
            None => self.capped_action(rolled),
        }
    }

    /// The god mends trouble `next`, then what the `action` has left: the
    /// worst trouble if it is major (1), all major ones (2), the worst and
    /// all major ones (3), or all of them. A question asked by one stops the
    /// prayer until its answer.
    // C: part of `pleased` (pray.c)
    pub(crate) fn mend_troubles(
        &mut self,
        mut rest: PrayerRest,
        mut next: Option<i32>,
        events: &mut Vec<GameEvent>,
    ) {
        loop {
            if let Some(trouble) = next {
                self.fix_worst_trouble(trouble, events);
                if self.pending.is_some() {
                    self.moveloop.prayer_rest = Some(rest);
                    return;
                }
            }
            next = self.next_trouble(&mut rest);
            if next.is_none() {
                break;
            }
        }
        self.prayer_ends(rest.god, Self::favor_follows(rest.action), events);
    }

    /// The condition of `pleased`'s loops: the trouble to mend next.
    // C: part of `pleased` (pray.c)
    fn next_trouble(&mut self, rest: &mut PrayerRest) -> Option<i32> {
        match rest.action {
            4.. => Some(self.in_trouble()).filter(|t| *t != 0),
            2 | 3 => {
                let trouble = self.in_trouble();
                rest.tryct += i32::from(trouble > 0);
                (trouble > 0 && rest.tryct < 10).then_some(trouble)
            }
            _ => None,
        }
    }

    // C: part of `pleased` (pray.c)
    fn prayer_ends(&mut self, god: Alignment, pat_on_head: bool, events: &mut Vec<GameEvent>) {
        if pat_on_head {
            self.pat_on_head(god, events);
        }
        self.sate_the_god();
    }

    // C: part of `pleased` (pray.c)
    pub(super) fn favor_follows(action: i32) -> bool {
        action >= 5
    }

    /// The `x` of the `rn2(x)` that picks the favor.
    // C: part of `pleased` (pray.c)
    pub(super) fn favor_bound(&self) -> u32 {
        ((self.luck() + 6) >> 1) as u32
    }

    // C: part of `pleased` (pray.c)
    pub(super) fn favor_of(&self, favor: u32) -> Favor {
        let may_crown = self.alignment_record >= PIOUS && self.plight.uevent.uhand_of_elbereth == 0;
        match favor {
            0 => Favor::Nothing,
            1 => Favor::Weapon,
            3 if self.tune_left() => Favor::Tune,
            2 | 3 => Favor::GoldenGlow,
            4 => Favor::Uncurse,
            5 => Favor::Progress,
            7 | 8 if may_crown => Favor::Crowned,
            6..=8 => Favor::Spell,
            _ => Favor::Nothing, // C impossible: Confused deity!
        }
    }

    /// `pleased`'s gratuitous favor.
    // C: part of `pleased` (pray.c)
    fn pat_on_head(&mut self, g_align: Alignment, events: &mut Vec<GameEvent>) {
        let favor = self.rn2(self.favor_bound());
        match self.favor_of(favor) {
            Favor::Nothing => {}
            Favor::Weapon => self.favor_weapon(events),
            Favor::Tune => self.favor_tune(g_align, events),
            Favor::GoldenGlow => self.favor_golden_glow(events),
            Favor::Uncurse => self.favor_uncurse(events),
            Favor::Progress => self.favor_progress(events),
            Favor::Crowned => self.gcrownu(events),
            Favor::Spell => self.give_spell(events),
        }
    }

    /// Case 1: the weapon is uncursed or blessed, and mended.
    // not modelled: hcolor's random color of a hallucination (display RNG, M8)
    // C: part of `pleased` (pray.c)
    fn favor_weapon(&mut self, events: &mut Vec<GameEvent>) {
        let uwep = self.uwep();
        let Some(obj) = uwep.filter(|_| self.welded(uwep) || self.ok_wep(uwep)) else {
            return;
        };
        let item = &self.arena.items[obj];
        let (buc, eroded) = (item.buc, item.erosion != 0 || item.obj.oeroded2 != 0);
        let plural = self.is_plural(obj);
        if buc == Buc::Blessed {
            if eroded {
                let blind = self.blind();
                let who = self.yobjnam2_observe(obj, None);
                say(
                    events,
                    &Messages::good_as_new(&who, plural, blind, self.locale),
                );
            }
        } else {
            if self.blind() {
                let god = self.align_gname(Some(self.hero_alignment()));
                let what = self.yname_observe(obj);
                let power = buc == Buc::Cursed;
                let line = Messages::god_over_weapon(power, &god, &what, self.locale);
                say(events, &line);
            } else if buc == Buc::Cursed {
                self.softly_glows(obj, eroded, events);
            } else {
                let who = self.yobjnam2_observe(obj, None);
                let line = Messages::light_blue_weapon_aura(&who, plural, eroded, self.locale);
                self.say_flagged(events, &line, PlnMsg::ObjGlows);
            }
            match buc {
                Buc::Cursed => self.uncurse(obj),
                _ => self.bless(obj),
            }
            self.arena.items[obj].obj.bknown = true; // ok to bypass set_bknown()
        }
        // fix any rust/burn/rot damage, but don't protect against future damage
        let item = &mut self.arena.items[obj];
        (item.erosion, item.obj.oeroded2) = (0, 0);
    }

    /// Whether case 3 still has a hint to give: she has not solved the tune,
    /// nor been past the Valley of the Dead, nor had both hints.
    // C: part of `pleased` (pray.c)
    fn tune_left(&self) -> bool {
        let below = &self.dungeon.dungeons[BranchId::Gehennom as usize];
        let event = &self.plight.uevent;
        !event.uopened_dbridge && below.dunlev_ureached <= 0 && event.uheard_tune < 2
    }

    /// Case 3: takes 2 hints to get the music to enter the stronghold.
    // not modelled: record_achievement(ACH_TUNE) (M8)
    // C: part of `pleased` (pray.c)
    fn favor_tune(&mut self, g_align: Alignment, events: &mut Vec<GameEvent>) {
        match self.plight.uevent.uheard_tune {
            0 => {
                self.godvoice(g_align, None, events);
                let human = self.youmonst_data().is_some_and(is_human);
                let words = Messages::hark(human, self.locale);
                say(events, &Messages::verbalize(words, self.locale));
                self.god_says(PrayerLine::PlayTheRightTune, events);
            }
            _ => {
                if let Some(hears) = self.you_hear() {
                    say(events, &Messages::divine_music(hears, self.locale));
                }
                let tune = &self.dungeon.tune;
                say(events, &Messages::it_sounds_like(tune, self.locale));
            }
        }
        self.plight.uevent.uheard_tune += 1;
    }

    /// Case 2: a lost level comes back, or 5 more hit points; strength and
    /// food too.
    // not modelled: hcolor's random color of a hallucination (display RNG, M8)
    // C: part of `pleased` (pray.c)
    fn favor_golden_glow(&mut self, events: &mut Vec<GameEvent>) {
        if !self.blind() {
            let line = Messages::surrounded_by_glow(HeroGlow::Golden, self.locale);
            say(events, line);
        }
        let (player, upolyd) = (self.player_id, self.hero.upolyd());
        // if any levels have been lost (and not yet regained), treat this
        // effect like blessed full healing
        if self.hero_level() < self.progress.level_max {
            self.progress.level_max -= 1; // see potion.c
            self.pluslvl(false, events);
        } else {
            let max = self.uhp().1 + 5;
            self.set_uhp(max, max);
            self.plight.uhppeak = self.plight.uhppeak.max(max);
            if upolyd {
                self.arena.actors[player].max_hp += 5;
            }
        }
        let max = self.uhp().1;
        self.set_uhp(max, max);
        if upolyd {
            let you = &mut self.arena.actors[player];
            you.hp = you.max_hp;
        }
        let (now, most) = self.strength_lost();
        if now < most {
            self.progress.attr_base[Attr::Str as usize] = most;
            self.encumber_msg(events);
        }
        if self.player_nutrition < 900 {
            self.init_uhunger(events);
        }
        // luck might have been decremented during the praying interval
        self.player_luck = self.player_luck.max(0);
        self.plight.ucreamed = 0;
        self.make_blinded(0, true, events);
    }

    /// Case 4: every cursed thing in her pack is uncursed.
    // not modelled: hcolor's random color of a hallucination (display RNG, M8)
    // C: part of `pleased` (pray.c)
    fn favor_uncurse(&mut self, events: &mut Vec<GameEvent>) {
        if self.blind() {
            let god = self.align_gname(Some(self.hero_alignment()));
            say(events, &Messages::feel_the_power_of(&god, self.locale));
        } else {
            let line = Messages::surrounded_by_glow(HeroGlow::LightBlue, self.locale);
            say(events, line);
        }
        for otmp in self.invent() {
            // [see worst_cursed_item()]
            let helm = Some(otmp) == self.worn.uarmh
                && self.otyp(otmp) == Some(K::HELM_OF_OPPOSITE_ALIGNMENT);
            if !self.is_cursed(otmp) || helm {
                continue;
            }
            if !self.blind() {
                self.softly_glows(otmp, false, events);
                self.arena.items[otmp].obj.bknown = true; // ok to bypass set_bknown()
            }
            self.uncurse(otmp);
        }
    }

    /// Case 5: the gift of an intrinsic.
    // C: part of `pleased` (pray.c)
    fn favor_progress(&mut self, events: &mut Vec<GameEvent>) {
        let words = PrayerLine::PleasedWithProgress.text(self.locale);
        self.godvoice(self.hero_alignment(), Some(words), events);
        let lacks = |w: &Self, prop| w.uprop(prop).intrinsic & INTRINSIC == 0;
        let gift = if lacks(self, Prop::Telepat) {
            self.set_intrinsic(Prop::Telepat, FROMOUTSIDE);
            ProgressGift::Telepathy
        } else if lacks(self, Prop::Fast) {
            self.set_intrinsic(Prop::Fast, FROMOUTSIDE);
            ProgressGift::Speed
        } else if lacks(self, Prop::Stealth) {
            self.set_intrinsic(Prop::Stealth, FROMOUTSIDE);
            ProgressGift::Stealth
        } else {
            if lacks(self, Prop::Protection) {
                self.set_intrinsic(Prop::Protection, FROMOUTSIDE);
                if self.divine_protection == 0 {
                    self.divine_protection = self.rn1(3, 2) as _;
                }
            } else {
                self.divine_protection += 1;
            }
            ProgressGift::Protection
        };
        say(events, &Messages::grant_gift(gift, self.locale));
        if gift == ProgressGift::Telepathy && self.blind() {
            self.newsym_monsters_in_view(); // see_monsters
        }
        self.god_says(PrayerLine::UseItWisely, events);
    }

    /// The time until the god hears her again.
    // C: part of `pleased` (pray.c)
    fn sate_the_god(&mut self) {
        let mut ublesscnt = self.rnz(350);
        let uevent = &self.plight.uevent;
        let kick_on_butt = i32::from(uevent.udemigod) + i32::from(uevent.uhand_of_elbereth != 0);
        if kick_on_butt != 0 {
            ublesscnt += kick_on_butt * self.rnz(1000);
        }
        // Avoid games that go into infinite loops of copy-pasted commands:
        // past turn 100000 every 100 turns lengthen the prayer timeout by 1
        let moves = self.scheduler.turn;
        if moves > 100_000 {
            let incr = i32::try_from((moves - 100_000) / 100).unwrap_or(i32::MAX);
            ublesscnt = ublesscnt.saturating_add(incr);
        }
        self.gods.ublesscnt = ublesscnt;
    }
}
