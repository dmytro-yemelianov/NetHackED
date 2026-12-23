//! The hero's teleport to another level (C teleport.c `level_tele`).

use nethacked_arena::DLevel;
use nethacked_core::is_sanctum_accessible;
use nethacked_data::mondata::is_silent;
use nethacked_i18n::{Messages, SurfaceBy};
use nethacked_types::BranchId;

use crate::dungeon::branch_level;
use crate::end::{EndHow, Killer};
use crate::events::GameEvent;
use crate::question::{TeleportAfter, TeleportStage};
use crate::sight::UTrapType;
use crate::world::{say, SimulationWorld};

/// C `atoi`: the number a text begins with, 0 for none.
fn atoi(buf: &str) -> i32 {
    let buf = buf.trim_start();
    let digits = buf.strip_prefix(['-', '+']).unwrap_or(buf);
    let end = digits.find(|c: char| !c.is_ascii_digit());
    let n = digits[..end.unwrap_or(digits.len())].parse::<i32>();
    let n = n.unwrap_or(if digits.starts_with(|c: char| c.is_ascii_digit()) {
        i32::MAX // longer than an int
    } else {
        0
    });
    if buf.starts_with('-') {
        -n
    } else {
        n
    }
}

/// `level_tele`'s loop ends with this answer: it begins with a digit, or with
/// a minus and a digit.
fn is_number(buf: &str) -> bool {
    let digit = |s: &str| s.starts_with(|c: char| c.is_ascii_digit());
    digit(buf) || buf.strip_prefix('-').is_some_and(digit)
}

impl SimulationWorld {
    /// C `level_tele()`: the hero goes to another level, of her choice if
    /// she has teleport control and is not stunned. Whether it asked: then
    /// [`Self::answer_teleport`] goes on, and does what `after` says.
    // not modelled: the `m` prefix, which opens the menu at once, and "? for a menu"
    // in the wizard's second question (interface, M8)
    // C: teleport.c level_tele
    pub(crate) fn level_tele(&mut self, after: TeleportAfter, events: &mut Vec<GameEvent>) -> bool {
        let sokoban = self.current_branch == BranchId::Sokoban;
        if (self.hero_has_amulet() || self.in_endgame() || sokoban) && !self.wizard() {
            say(events, Messages::very_disoriented(self.locale));
            return false;
        }
        let stunned = self.hero.afflictions.transient.stunned > 0;
        if (self.teleport_control() && !stunned) || self.wizard() {
            return self.ask_teleport(TeleportStage::Level { trycnt: 1 }, after);
        }
        self.random_levtport(events);
        false
    }

    /// `level_tele`'s `random_levtport`: a level without her choice.
    // C: teleport.c level_tele
    fn random_levtport(&mut self, events: &mut Vec<GameEvent>) {
        let newlev = self.random_teleport_level();
        if newlev == self.cur_depth() {
            say(events, Messages::you_shudder(self.locale));
        } else {
            self.level_tele_to(newlev, events);
        }
    }

    /// The answer to "To what level do you want to teleport?", `None` for
    /// Escape; `trycnt` counts the questions. The next question, if any.
    // C: teleport.c level_tele
    pub(crate) fn level_tele_answer(
        &mut self,
        buf: Option<&str>,
        trycnt: u32,
        events: &mut Vec<GameEvent>,
    ) -> Option<TeleportStage> {
        if buf == Some("*") {
            self.random_levtport(events);
            return None;
        }
        if self.confusion() && self.rnl(5) != 0 {
            say(events, Messages::tele_oops(self.locale));
            self.random_levtport(events);
            return None;
        }
        let buf = buf?; // cancelled
        if self.wizard() && buf == "?" {
            let (mut destlev, mut destdnum) = (0, 0);
            // not modelled: the level picked from the menu: `force_dest` and
            // the Amulet for the endgame (interface, M8)
            let _ = self.print_dungeon(true, &mut destlev, &mut destdnum, events);
            return None;
        }
        let newlev = match self.lev_by_name(buf) {
            0 => atoi(buf),
            newlev => newlev,
        };
        if newlev == 0 && !is_number(buf) && trycnt < 10 {
            return Some(TeleportStage::Level { trycnt: trycnt + 1 });
        }
        if newlev == 0 {
            // no dungeon escape via this route
            if trycnt < 10 {
                return Some(TeleportStage::Nowhere);
            }
            self.random_levtport(events);
        } else {
            self.level_tele_chosen(newlev, events);
        }
        None
    }

    /// `level_tele` with a level she chose: Fort Ludios keeps her, and the
    /// quest counts its levels from its home.
    // C: teleport.c level_tele
    fn level_tele_chosen(&mut self, newlev: i32, events: &mut Vec<GameEvent>) {
        let mut newlev = newlev;
        if newlev > 0 && self.single_level_branch(self.u_uz()) {
            say(events, Messages::you_shudder(self.locale));
            return;
        }
        if newlev > 0 && self.In_quest(self.u_uz()) {
            newlev = newlev.saturating_add(self.depth_range(BranchId::Quest).0 - 1);
        }
        self.level_tele_to(newlev, events);
    }

    /// She goes to Nowhere: she ceases to exist, unless her life is saved.
    // C: teleport.c level_tele
    pub(crate) fn level_tele_nowhere(&mut self, events: &mut Vec<GameEvent>) {
        let loc = self.locale;
        let silent = self.youmonst_data().is_some_and(is_silent);
        say(events, Messages::body_begins_to_warp(silent, loc));
        say(events, Messages::you_cease_to_exist(loc));
        if !self.invent().is_empty() {
            let surface = self.surface(self.hero_coord());
            say(events, &Messages::possessions_land(surface, loc));
        }
        let killer = Killer::bare("committed suicide");
        events.extend(self.end_game(EndHow::Died, killer));
        if self.ending.game.is_some() {
            return;
        }
        say(events, Messages::cloud_of_dust_coalesces(loc));
        let pack = !self.invent().is_empty();
        say(events, Messages::body_rematerializes(pack, loc));
    }

    /// The rest of `level_tele`: out of the dungeon for a negative `newlev`,
    /// else to the level of that depth.
    // not modelled: next_to_u, a pet on a leash (M7)
    // C: teleport.c level_tele
    fn level_tele_to(&mut self, newlev: i32, events: &mut Vec<GameEvent>) {
        if self.plight.utrap != 0 && self.plight.utraptype == UTrapType::BuriedBall {
            self.buried_ball_to_punishment(events);
        }
        let newlevel = if newlev < 0 {
            let Some(how) = self.level_tele_skyward(newlev, events) else {
                return; // she died
            };
            say(events, Messages::back_to_the_surface(how, self.locale));
            (BranchId::DungeonsOfDoom, 0) // escape the dungeon
        } else if self.current_branch == BranchId::DungeonsOfDoom
            && newlev > self.depth_range(BranchId::DungeonsOfDoom).1
        {
            let mut hell = DLevel::default();
            self.find_hell(&mut hell);
            branch_level(hell)
        } else {
            match self.level_tele_depth(newlev, events) {
                Some(to) => to,
                None => return,
            }
        };
        let to = (newlevel.0 as i16, newlevel.1 as i16);
        let post = Messages::materialize_on_level(self.locale); // flags.verbose
        self.schedule_goto(to, 0, None, Some(post));
    }

    /// `level_tele` above the dungeon: how she comes back to the surface;
    /// `None` if the game is over.
    // not modelled: u.uz of the death, the surface or heaven, and no bones
    // there (M8)
    // C: teleport.c level_tele
    fn level_tele_skyward(
        &mut self,
        newlev: i32,
        events: &mut Vec<GameEvent>,
    ) -> Option<SurfaceBy> {
        if self.hero_rooms.ushops0[0] != 0 {
            // take unpaid inventory items off of shop bills
            self.in_mklev = true; // suppress map update
            let ushops0 = self.hero_rooms.ushops0;
            self.u_left_shop(ushops0, true, events);
            // you're now effectively out of the shop
            (self.hero_rooms.ushops0[0], self.hero_rooms.ushops[0]) = (0, 0);
            self.in_mklev = false;
        }
        let loc = self.locale;
        let killer = if newlev <= -10 {
            say(events, Messages::arrive_in_heaven(loc));
            say(events, Messages::thou_art_early(loc));
            Killer::bare("went to heaven prematurely")
        } else {
            if newlev == -9 {
                Messages::cloud_nine(loc).map(|line| say(events, line));
            } else {
                say(events, Messages::high_above_the_clouds(loc));
            }
            if self.levitation() {
                return Some(SurfaceBy::Floating);
            }
            if self.flying() {
                return Some(SurfaceBy::Flying);
            }
            Messages::plummet_to_death(loc).map(|line| say(events, line));
            let uhis = if self.hero_female() { "her" } else { "his" };
            Killer::bare(format!(
                "teleported out of the dungeon and fell to {uhis} death"
            ))
        };
        events.extend(self.end_game(EndHow::Died, killer));
        // can only get here via life-saving; the hero has left the dungeon
        self.ending.game.is_none().then_some(SurfaceBy::LifeSaved)
    }

    /// The level of depth `newlev` seen from the hero's dungeon, or `None`
    /// with the line of a place that cannot be reached.
    // C: teleport.c level_tele
    fn level_tele_depth(
        &mut self,
        newlev: i32,
        events: &mut Vec<GameEvent>,
    ) -> Option<(BranchId, usize)> {
        let mut newlev = newlev;
        let quest = self.In_quest(self.u_uz());
        let home = self.depth_range(BranchId::Quest).0;
        let deepest = if quest || self.In_mines(self.u_uz()) {
            self.depth_range(self.current_branch).1 // the last of the quest or of the Mines
        } else {
            self.depth_range(BranchId::Gehennom).1
        };
        // if invocation did not yet occur, teleporting into the last level
        // of Gehennom is forbidden
        if self.inhell() && !is_sanctum_accessible(self.ritual_progress) && newlev >= deepest {
            newlev = deepest - 1;
            say(events, Messages::tele_sorry(self.locale));
        }
        // no teleporting out of quest dungeon
        if quest && newlev < home {
            newlev = home;
        }
        let to = self.get_level(newlev);
        if to == (self.current_branch, self.depth) && newlev != self.cur_depth() {
            let anywhere = newlev > deepest;
            say(events, Messages::cant_get_there_from(anywhere, self.locale));
            return None;
        }
        Some(to)
    }
}
