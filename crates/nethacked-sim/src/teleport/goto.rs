//! The change of level that waits for the end of the turn (C do.c
//! `schedule_goto`, `deferred_goto`), and what the new level's air is like.

use nethacked_i18n::Messages;
use nethacked_types::BranchId;

use crate::actions::stairs::Arrival;
use crate::carry_over::{utotype, Goto};
use crate::events::GameEvent;
use crate::placement::hellish;
use crate::were::olfaction;
use crate::world::{say, SimulationWorld};

/// The branches by C's dungeon number in the engine, `branch as i16`.
const BRANCHES: [BranchId; 10] = [
    BranchId::DungeonsOfDoom,
    BranchId::GnomishMines,
    BranchId::Sokoban,
    BranchId::Gehennom,
    BranchId::AstralPlane,
    BranchId::Quest,
    BranchId::WizardsTower,
    BranchId::VladsTower,
    BranchId::FortLudios,
    BranchId::RogueLevel,
];

/// The branch of a `d_level`'s `dnum`.
pub(crate) fn branch_of(dnum: i16) -> BranchId {
    let known = BRANCHES.into_iter().find(|b| *b as i16 == dnum);
    known.unwrap_or(BranchId::DungeonsOfDoom)
}

impl SimulationWorld {
    /// C `schedule_goto(tolev, utotype_flags, pre_msg, post_msg)`: the hero
    /// leaves for `dlev` at the end of the turn, after the monsters have
    /// moved.
    // C: do.c schedule_goto
    pub(crate) fn schedule_goto(
        &mut self,
        dlev: (i16, i16),
        utotype_flags: u32,
        pre: Option<&str>,
        post: Option<&str>,
    ) {
        let to = &mut self.carry.goto;
        // DEFERRED is set, so that no flag at all still sends her off
        to.utotype = utotype_flags | utotype::DEFERRED;
        to.utolev = dlev;
        if let Some(pre) = pre {
            to.pre_msg = Some(pre.into());
        }
        if let Some(post) = post {
            to.post_msg = Some(post.into());
        }
    }

    /// C `deferred_goto()`: the change of level [`Self::schedule_goto`] put
    /// off, with its lines before and after.
    // C: do.c deferred_goto
    pub(crate) fn deferred_goto(&mut self, events: &mut Vec<GameEvent>) {
        let here = |w: &Self| (w.current_branch as i16, w.depth as i16);
        let oldlev = here(self);
        let dest = self.carry.goto.utolev;
        if oldlev != dest {
            let typmask = self.carry.goto.utotype; // goto_level zeroes it
            if let Some(line) = &self.carry.goto.pre_msg {
                say(events, line);
            }
            let is = |bit: u32| typmask & bit != 0;
            let how = Arrival {
                at_stairs: is(utotype::ATSTAIRS),
                falling: is(utotype::FALLING),
                portal: is(utotype::PORTAL),
            };
            let depth = usize::try_from(dest.1).unwrap_or(0);
            self.goto_level_by(branch_of(dest.0), depth, how, events);
            if self.ending.game.is_some() {
                return;
            }
            if is(utotype::RMPORTAL) && self.level.traps.contains_key(&self.hero_coord()) {
                self.deltrap(self.hero_coord(), events); // remove portal
            }
            let post = self.carry.goto.post_msg.take();
            if let Some(line) = post.filter(|_| here(self) != oldlev) {
                say(events, &line);
            }
        }
        // the caller keys off of utotype
        let utolev = self.carry.goto.utolev;
        self.carry.goto = Goto {
            utolev,
            ..Goto::default()
        };
    }

    /// The places where C calls [`Self::deferred_goto`]: whether the hero
    /// left the level.
    // (`if (u.utotype) deferred_goto()`: moveloop_core, movemon, unmul)
    pub(crate) fn goto_if_scheduled(&mut self, events: &mut Vec<GameEvent>) -> bool {
        let going = self.carry.goto.utotype != 0 && self.ending.game.is_none();
        if going {
            self.deferred_goto(events);
        }
        going
    }

    /// C `hellish_smoke_mesg()`: how hot or cold the level is, and
    /// Gehennom's smoke.
    // C: do.c hellish_smoke_mesg
    fn hellish_smoke_mesg(&self, events: &mut Vec<GameEvent>) {
        let temperature = self.level.flags.temperature;
        if temperature != 0 {
            say(
                events,
                Messages::it_is_hot_here(temperature > 0, self.locale),
            );
        }
        if self.inhell() && temperature > 0 {
            let smells = self.youmonst_data().is_none_or(olfaction);
            say(events, Messages::smells_smoke(smells, self.locale));
        }
    }

    /// The level the hero has just left (C `u.uz0` inside `goto_level`): the
    /// one stored last.
    fn uz0(&self) -> (BranchId, usize) {
        let left = self.stored_levels.iter().max_by_key(|(_, l)| l.tmstamp);
        left.map_or((self.current_branch, self.depth), |(k, _)| *k)
    }

    /// C `temperature_change_msg(prev_temperature)`: the level is warmer or
    /// colder than the one the hero left.
    // C: do.c temperature_change_msg
    pub(crate) fn temperature_change_msg(
        &mut self,
        prev_temperature: i32,
        events: &mut Vec<GameEvent>,
    ) {
        let now = i32::from(self.level.flags.temperature);
        if prev_temperature == now {
            return;
        }
        if now != 0 {
            self.hellish_smoke_mesg(events);
        } else if prev_temperature > 0 {
            let from_hell = hellish(self.uz0().0);
            say(events, Messages::heat_is_gone(from_hell, self.locale));
        } else {
            say(events, Messages::out_of_the_cold(self.locale));
        }
    }
}
