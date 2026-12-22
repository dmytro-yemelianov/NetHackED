//! The small traps' effects (C trap.c), card T2: teleporters, the statue
//! trap, the rolling boulder's trigger, the magic portal and the vibrating
//! square; and what every trap's effect asks.

use nethacked_arena::ActorId;
use nethacked_data::mondata::{humanoid, is_clinger, is_floater, is_flyer, nolimbs, slithy};
use nethacked_data::MonsterDef;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M};
use nethacked_i18n::monnam::{x_monnam, Article, SUPPRESS_SADDLE};
use nethacked_i18n::{Messages, MonFoot};
use nethacked_types::{Coord, TrapVl};

use super::launch::{LAUNCH_KNOWN, LAUNCH_UNSEEN, ROLL};
use crate::events::GameEvent;
use crate::mtrap::mintrapflags::FORCETRAP;
use crate::props::effects::dist2;
use crate::world::{say, SimulationWorld};

/// C `enum trap_result` (trap.h:97) as a trap's effect returns it.
pub(crate) const TRAP_EFFECT_FINISHED: i32 = 0;
pub(crate) const TRAP_CAUGHT_MON: i32 = 1;
pub(crate) const TRAP_KILLED_MON: i32 = 2;
pub(crate) const TRAP_MOVED_MON: i32 = 3;

impl SimulationWorld {
    /// C `u.usteed`.
    pub(super) fn usteed(&self) -> Option<ActorId> {
        self.hero.mount.as_ref().map(|m| m.steed_id)
    }

    /// A trap effect's `in_sight`: `canseemon(mtmp) || mtmp == u.usteed`.
    pub(super) fn trap_in_sight(&self, mon: ActorId) -> bool {
        self.canseemon(&self.arena.actors[mon]) || self.is_usteed(mon)
    }

    /// C `grounded(mptr)` (mondata.h:23).
    // C: mondata.h grounded
    pub(super) fn grounded(&self, ptr: &MonsterDef) -> bool {
        !is_flyer(ptr) && !is_floater(ptr) && (!is_clinger(ptr) || !self.has_ceiling())
    }

    /// C `trap->madeby_u`.
    pub(super) fn made_by_hero(&self, trap: Coord) -> bool {
        self.level.traps.get(&trap).is_some_and(|t| t.madeby_u)
    }

    /// C `DEADMONSTER(mtmp)`: also one that is gone from the arena.
    pub(super) fn dead_monster(&self, mon: ActorId) -> bool {
        self.arena.actors.get(mon).is_none_or(|m| m.hp == 0)
    }

    /// The end of most effects on a monster: `trapkilled`, else whether it
    /// is trapped.
    pub(super) fn trap_result(&self, mon: ActorId, trapkilled: bool) -> i32 {
        let m = self.arena.actors.get(mon);
        match m {
            _ if trapkilled => TRAP_KILLED_MON,
            Some(m) if m.mon.mtrapped => TRAP_CAUGHT_MON,
            _ => TRAP_EFFECT_FINISHED,
        }
    }

    /// The steed as `trapeffect_pit` and `trapeffect_web` name it: without
    /// the article when it has a name of its own.
    // C: trap.c trapeffect_pit, trapeffect_web
    pub(super) fn steed_in_trap(&self, adjective: Option<&str>) -> Option<String> {
        let view = self.monster_view(self.usteed()?);
        let article = match view.given_name.is_some() && !self.hallucination() {
            true => Article::None,
            false => Article::The,
        };
        // Ukrainian has no "poor" that agrees with every name
        let adjective = adjective.filter(|_| self.locale == nethacked_types::Locale::En);
        let name = x_monnam(
            &view,
            article,
            adjective,
            SUPPRESS_SADDLE,
            false,
            self.locale,
        );
        Some(name)
    }

    /// C `trapeffect_telep_trap`.
    // C: trap.c trapeffect_telep_trap
    #[allow(dead_code)] // the callers are dotrap and mintrap (T1)
    pub(crate) fn trapeffect_telep_trap(
        &mut self,
        mon: ActorId,
        trap: Coord,
        _trflags: u32,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        if mon == self.player_id {
            self.seetrap(trap);
            self.tele_trap(trap, events);
            return TRAP_EFFECT_FINISHED;
        }
        let in_sight = self.trap_in_sight(mon);
        self.mtele_trap(mon, trap, in_sight.into(), events);
        TRAP_MOVED_MON
    }

    /// C `trapeffect_level_telep`.
    // C: trap.c trapeffect_level_telep
    pub(crate) fn trapeffect_level_telep(
        &mut self,
        mon: ActorId,
        trap: Coord,
        trflags: u32,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        if mon == self.player_id {
            self.seetrap(trap);
            self.level_tele_trap(trap, trflags, events);
            return TRAP_EFFECT_FINISHED;
        }
        let in_sight = self.trap_in_sight(mon);
        let forcetrap = trflags & FORCETRAP != 0;
        self.mlevel_tele_trap(mon, Some(trap), forcetrap, in_sight.into(), events)
    }

    /// C `trapeffect_statue_trap`: monsters do not trigger it.
    // C: trap.c trapeffect_statue_trap
    #[allow(dead_code)] // the callers are dotrap and mintrap (T1)
    pub(crate) fn trapeffect_statue_trap(
        &mut self,
        mon: ActorId,
        trap: Coord,
        _trflags: u32,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        if mon == self.player_id {
            let _ = self.activate_statue_trap(Some(trap), self.hero_coord(), false, events);
        }
        TRAP_EFFECT_FINISHED
    }

    /// `launch_obj` of a rolling boulder trap's boulder, from its `launch`
    /// to its `launch2`. Whether a boulder rolled.
    // C: trap.c trapeffect_rolling_boulder_trap
    fn release_boulder(&mut self, trap: Coord, style: i32, events: &mut Vec<GameEvent>) -> bool {
        let record = self.level.traps.get(&trap);
        // a trap without a place to launch from has no boulder there
        let Some((from, to)) = record.and_then(|t| match t.vl {
            TrapVl::Launch2(to) => t.launch.map(|from| (from, to)),
            _ => None,
        }) else {
            return false;
        };
        self.launch_obj(i32::from(K::BOULDER.0), from, to, style, events) != 0
    }

    /// C `trapeffect_rolling_boulder_trap`.
    // C: trap.c trapeffect_rolling_boulder_trap
    #[allow(dead_code)] // the callers are dotrap and mintrap (T1)
    pub(crate) fn trapeffect_rolling_boulder_trap(
        &mut self,
        mon: ActorId,
        trap: Coord,
        _trflags: u32,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        let known = self.level.traps.get(&trap).is_some_and(|t| t.tseen);
        if mon == self.player_id {
            self.seetrap(trap); // feeltrap
            let line = Messages::you_trigger_a_boulder(self.deaf(), self.locale);
            say(events, line);
            let style = ROLL | if known { LAUNCH_KNOWN } else { 0 };
            if !self.release_boulder(trap, style, events) {
                say(events, Messages::no_boulder_released(known, self.locale));
            }
            return TRAP_EFFECT_FINISHED;
        }
        if self.m_in_air(mon) {
            return TRAP_EFFECT_FINISHED;
        }
        let m = &self.arena.actors[mon];
        let in_sight = self.is_usteed(mon) || (self.cansee(m.coord) && self.canspotmon(m));
        if in_sight {
            let who = self.monster_view(mon);
            let line = Messages::mon_triggers_a_boulder(&who, self.deaf(), known, self.locale);
            say(events, &line);
        }
        let style = ROLL | if in_sight { 0 } else { LAUNCH_UNSEEN };
        let mut trapkilled = false;
        if self.release_boulder(trap, style, events) {
            if in_sight {
                self.seetrap(trap);
            }
            trapkilled = self.dead_monster(mon);
        }
        self.trap_result(mon, trapkilled)
    }

    /// C `trapeffect_magic_portal`.
    // C: trap.c trapeffect_magic_portal
    #[allow(dead_code)] // the callers are dotrap and mintrap (T1)
    pub(crate) fn trapeffect_magic_portal(
        &mut self,
        mon: ActorId,
        trap: Coord,
        trflags: u32,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        if mon != self.player_id {
            return self.trapeffect_level_telep(mon, trap, trflags, events);
        }
        self.seetrap(trap); // feeltrap
        self.domagicportal(trap, events);
        TRAP_EFFECT_FINISHED
    }

    /// C `trapeffect_vibrating_square`: the hero's lines are said elsewhere;
    /// the trap only marks the square.
    // C: trap.c trapeffect_vibrating_square
    #[allow(dead_code)] // the callers are dotrap and mintrap (T1)
    pub(crate) fn trapeffect_vibrating_square(
        &mut self,
        mon: ActorId,
        trap: Coord,
        _trflags: u32,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        if mon == self.player_id {
            self.seetrap(trap); // feeltrap
            return TRAP_EFFECT_FINISHED;
        }
        let at = self.arena.actors[mon].coord;
        if !self.cansee(at) || self.blind() {
            return TRAP_EFFECT_FINISHED;
        }
        let in_sight = self.trap_in_sight(mon);
        self.seetrap(trap); // before messages
        let you_see = self.you_see();
        let line = if in_sight {
            let ptr = self.mdat(mon).filter(|d| !nolimbs(d));
            let foot = ptr.filter(|_| !self.m_in_air(mon)).map(mon_foot);
            let who = self.monster_view(mon);
            Messages::vibration_beneath(you_see, &who, foot, self.locale)
        } else {
            // hearing uses a larger threshold for 'nearby'
            let near = dist2(at, self.hero_coord()) <= 2 * 2;
            Messages::ground_vibrates(you_see, near, self.locale)
        };
        say(events, &line);
        TRAP_EFFECT_FINISHED
    }
}

/// C `mbodypart(mon, FOOT)`, without its "rear ".
// C: polyself.c mbodypart (its FOOT column)
fn mon_foot(ptr: &MonsterDef) -> MonFoot {
    let is = |id: M| ptr.id == Some(id);
    let mlet = ptr.glyph;
    if matches!(mlet, 'd' | 'f' | 'r') || is(M::OWLBEAR) {
        return MonFoot::Paw; // S_DOG, S_FELINE, S_RODENT
    }
    if mlet == 'Y' {
        return MonFoot::Foot; // S_YETI
    }
    if is(M::JELLYFISH) || is(M::KRAKEN) {
        return MonFoot::Tentacle;
    }
    match mlet {
        'c' => MonFoot::Foot, // S_COCKATRICE
        _ if is(M::RAVEN) => MonFoot::Foot,
        'C' | 'u' => MonFoot::Hoof, // S_CENTAUR, S_UNICORN
        _ if is(M::KI_RIN) || is(M::ROTHE) => MonFoot::Hoof,
        'y' => MonFoot::Beam,             // S_LIGHT
        ';' => MonFoot::AnalFin,          // S_EEL
        'w' => MonFoot::PosteriorSegment, // S_WORM
        's' => MonFoot::Claw,             // S_SPIDER
        _ if slithy(ptr) => MonFoot::Region,
        'e' => MonFoot::LowerAppendage,            // S_EYE
        'j' | 'P' | 'b' => MonFoot::PseudopodRoot, // S_JELLY, S_PUDDING, S_BLOB
        'v' | 'E' => MonFoot::LowerCurrent,        // S_VORTEX, S_ELEMENTAL
        'F' => MonFoot::Root,                      // S_FUNGUS
        _ if humanoid(ptr) => MonFoot::Foot,
        _ => MonFoot::Claw,
    }
}
