//! The hero becomes a new one of her own kind (C polyself.c `newman`).

use nethacked_i18n::{ChangeLine as Line, Messages, SelfTouch};

use crate::afflict::SICK_ALL;
use crate::attributes::Attr;
use crate::end::{EndHow, Killer};
use crate::events::GameEvent;
use crate::missile::shoot::rounddiv;
use crate::world::{say, SimulationWorld};
use nethacked_types::MAXULEV;

impl SimulationWorld {
    /// C `newman()`: a level up to two higher or lower, other attributes,
    /// hit points and power, and the hero's own form; `sex_change_ok` is C's
    /// `gs.sex_change_ok`.
    // not modelled: the livelog of a new form (M8)
    // C: polyself.c newman
    pub(super) fn newman(&mut self, sex_change_ok: bool, events: &mut Vec<GameEvent>) {
        let oldlvl = self.hero_level() as i32;
        let newlvl = oldlvl + self.rn1(5, -2); // new = old + {-2,-1,0,+1,+2}
        if !(1..=127).contains(&newlvl) {
            // old level is still intact (in case of lifesaving)
            return self.unhealthy_new_form(events);
        }
        let newlvl = newlvl.min(MAXULEV as i32);
        // If your level goes down, your peak level goes down by the same
        // amount; if it goes up, your peak level does *not*
        let lost = (oldlvl - newlvl).max(0) as u32;
        let peak = self.progress.level_max.saturating_sub(lost);
        self.progress.level_max = peak.max(newlvl as u32);
        self.set_hero_level(newlvl as u32);
        if sex_change_ok && self.rn2(10) == 0 {
            self.change_sex(events);
        }
        self.adjabil_into(oldlvl as u32, newlvl as u32, events);
        self.progress.exp = self.rndexp(false);
        self.redist_attr();
        self.new_hit_points(oldlvl as u32, newlvl as u32);
        self.new_power(oldlvl as u32, newlvl as u32);

        let old = self.player_nutrition;
        self.player_nutrition = self.rn1(500, 500);
        if self.sick_left() != 0 {
            self.make_sick(0, None, false, SICK_ALL, events);
        }
        if self.stoned_left() != 0 {
            self.make_stoned(0, None, 0, None, events);
        }
        let (uhp, uhpmax) = self.uhp();
        if uhp <= 0 {
            // even when Stunned || Unaware
            if !self.polymorph_control() {
                return self.unhealthy_new_form(events);
            }
            self.set_uhp(1, uhpmax);
        }
        self.newuhs(old, false, events);
        self.same_kind_again(events);
    }

    /// The end of `newman`: she has her own form.
    // C: part of polyself.c newman
    fn same_kind_again(&mut self, events: &mut Vec<GameEvent>) {
        // use saved gender we're about to revert to, not current
        let female = if self.hero.upolyd() {
            self.hero.mfemale
        } else {
            self.flags_female()
        };
        let line = Messages::new_man(self.hero_race, female, self.locale);
        self.polyman(&line, events);
        if self.ending.game.is_some() {
            return;
        }
        if self.slimed_left() != 0 {
            self.change_line(Line::StillSlimed, events);
            self.make_slimed(10, None, events);
        }
        self.encumber_msg(events);
        // not modelled: retouch_equipment(2) (M7b)
        if self.worn.uarmg.is_none() {
            self.selftouch(SelfTouch::NoLongerResistant, events);
        }
    }

    /// `newman`'s `dead`.
    // C: part of polyself.c newman
    fn unhealthy_new_form(&mut self, events: &mut Vec<GameEvent>) {
        self.change_line(Line::NewFormUnhealthy, events);
        let killer = Killer::an("unsuccessful polymorph");
        events.extend(self.end_game(EndHow::Died, killer));
        if self.ending.game.is_none() {
            // life-saved
            self.newuhs(self.player_nutrition, false, events);
            self.encumber_msg(events);
        }
    }

    /// `newman`: the hit points of the levels go, 80 to 110 percent of the
    /// extra stay, and those of the new levels come.
    // C: part of polyself.c newman
    fn new_hit_points(&mut self, oldlvl: u32, newlvl: u32) {
        let (uhp, uhpmax) = self.uhp();
        let gained: i32 = self.gained(&self.progress.hp_increments, oldlvl);
        let mut hpmax = rounddiv((uhpmax - gained) * self.rn1(4, 8), 10);
        for level in 0..newlvl {
            hpmax += self.newhp_at(level);
        }
        let hpmax = hpmax.max(newlvl as i32); // min of 1 HP per level
                                              // retain same proportion for current HP
        let hp = rounddiv(uhp * hpmax, uhpmax);
        self.setuhpmax(hpmax, true);
        self.set_uhp(hp, hpmax);
    }

    /// `newman`: the same for spell power.
    // C: part of polyself.c newman
    fn new_power(&mut self, oldlvl: u32, newlvl: u32) {
        let uenmax = self.player_max_pw as i32;
        let gained = self.gained(&self.progress.en_increments, oldlvl);
        let mut enmax = rounddiv((uenmax - gained) * self.rn1(4, 8), 10);
        for level in 0..newlvl {
            enmax += self.newpw_at(level);
        }
        let enmax = enmax.max(newlvl as i32);
        let uen = rounddiv(self.player_pw as i32 * enmax, uenmax.max(1));
        (self.player_pw, self.player_max_pw) = (uen as u32, enmax as u32);
    }

    /// What the levels below `level` gave of `increments`.
    fn gained(&self, increments: &[i32], level: u32) -> i32 {
        increments.iter().take(level as usize).sum()
    }

    pub(super) fn change_line(&self, line: Line<'_>, events: &mut Vec<GameEvent>) {
        say(events, &Messages::change_line(line, self.locale));
    }

    /// C `redist_attr()`: each attribute's most moves by up to two, and what
    /// she has of it in proportion. The mind stays.
    // C: attrib.c redist_attr
    fn redist_attr(&mut self) {
        for i in 0..self.progress.attr_max.len() {
            // Polymorphing doesn't change your mind
            if i == Attr::Int as usize || i == Attr::Wis as usize {
                continue;
            }
            let (min, max) = self.attr_limits(i);
            let tmp = self.progress.attr_max[i];
            let step = self.rn2(5) as i32 - 2;
            let amax = (tmp + step).min(max).max(min);
            let p = &mut self.progress;
            p.attr_max[i] = amax;
            p.attr_base[i] = (p.attr_base[i] * amax / tmp.max(1)).max(min);
        }
    }
}
