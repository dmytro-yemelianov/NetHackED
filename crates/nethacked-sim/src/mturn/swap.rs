//! The hero walks into a pet or a peaceful monster (T2; C uhitm.c
//! `do_attack`'s safe monster, hack.c `domove_swap_with_pet`).

use nethacked_arena::ActorId;
use nethacked_data::mondata::{bigmonst, is_longworm, passes_walls, verysmall};
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M};
use nethacked_dungeon::RoomType;
use nethacked_i18n::monnam::swapped_nam;
use nethacked_i18n::{Messages, Stop};
use nethacked_types::{Coord, TrapType};

use crate::events::GameEvent;
use crate::memory::trapname;
use crate::mon_types::{MTrap, MmFlags};
use crate::monmove::flags::nodiag;
use crate::mtrap::mintrapflags::NO_TRAP_FLAGS;
use crate::world::{say, SimulationWorld};

/// C `WT_TOOMUCH_DIAGONAL`-like bound of `domove_swap_with_pet` (hack.c:2128).
const HEAVY_LOAD: i64 = 600;

impl SimulationWorld {
    /// The hero walks into `mon` at `to`, which she will not
    /// attack. C `do_attack`'s block for a safe monster (uhitm.c:462): one
    /// step in seven she stops (a shopkeeper she sees is paid instead) and a
    /// pet flees `rnd(6)`; a frozen or sleeping one "doesn't seem to move!";
    /// else she goes on. Whether she stopped, which takes the time.
    // C: uhitm.c do_attack
    pub(crate) fn bump_safemon(
        &mut self,
        mon: ActorId,
        to: Coord,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        // C's foo: a pet with a tail does not change places
        let tail =
            self.mdat(mon).is_some_and(is_longworm) && self.arena.actors[mon].mon.wormno != 0;
        // she stands in a wall, where it cannot follow
        let walled = self.level.get_tile(self.hero_coord()).is_obstructed()
            && !self.mdat(mon).is_some_and(passes_walls);
        let stop = self.punished() || self.rn2(7) == 0 || tail || walled;
        if stop || self.in_tended_shop(to) {
            if !self.move_ctx.travel
                && self.move_ctx.run == 0
                && self.canspotmon(&self.arena.actors[mon])
                && self.arena.actors[mon].mon.isshk
            {
                self.dopay_core(events); // the move takes the time, whatever it returns
                return true;
            }
            self.end_running(true); // uhitm.c:501
            if tame(&self.arena.actors[mon]) {
                let fleetime = self.rnd(6) as i32;
                self.monflee(mon, fleetime, false, false, events);
            }
            let line =
                Messages::you_stop_before(&self.monster_view(mon), &Stop::InTheWay, self.locale);
            say(events, &line);
            return true;
        }
        let m = &self.arena.actors[mon];
        let sessile = self.mdat(mon).is_some_and(|d| d.speed == 0);
        if m.mon.mfrozen != 0 || m.mon.msleeping || !m.mon.mcanmove || (sessile && self.rn2(6) != 0)
        {
            let line = Messages::doesnt_seem_to_move(&self.monster_view(mon), self.locale);
            say(events, &line);
            return true;
        }
        false
    }

    /// C `is_safemon(mon)`: a peaceful monster the hero spots, and she is not
    /// confused, hallucinating or stunned (`flags.safe_dog` is on).
    // C: display.h is_safemon
    pub(crate) fn is_safemon(&self, mon: ActorId) -> bool {
        let Some(m) = self.arena.actors.get(mon) else {
            return false;
        };
        let t = &self.hero.afflictions.transient;
        // all tame monsters are also peaceful
        (m.is_peaceful || tame(m))
            && self.canspotmon(m)
            && t.confused == 0
            && !self.hallucination()
            && !self.stunned()
    }

    /// uhitm.c:481-486: `c` is in a shop whose shopkeeper is inside it.
    // C: uhitm.c do_attack (tended_shop)
    pub(crate) fn in_tended_shop(&self, c: Coord) -> bool {
        self.level.room_at(c).is_some_and(|room| {
            room.room_type == RoomType::Shop
                && self.fmon().into_iter().any(|id| {
                    let a = &self.arena.actors[id];
                    a.hp > 0 && a.mon.isshk && room.contains_inner(a.coord)
                })
        })
    }

    /// C `domove_swap_with_pet(mon, x, y)`: the hero at `from` and `mon` at
    /// `to` change places, unless one of C's refusals stops her. True when
    /// they did.
    // C: hack.c domove_swap_with_pet
    pub(crate) fn domove_swap_with_pet(
        &mut self,
        mon: ActorId,
        from: Coord,
        to: Coord,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        self.arena.actors[mon].mon.mundetected = false;
        if self.arena.actors[mon].mon.m_ap_type != nethacked_arena::MApType::Nothing {
            self.seemimic(mon, events);
        }
        let m = &self.arena.actors[mon];
        let trap = m.mon.mtrapped.then(|| self.trap_at(m.coord)).flatten();
        if trap.is_none() {
            self.arena.actors[mon].mon.mtrapped = false;
        }
        if let Some(why) = self.refuses_to_swap(mon, from, to, trap) {
            if let Some(why) = why {
                let line = Messages::you_stop_before(&self.monster_view(mon), &why, self.locale);
                say(events, &line);
            }
            let hidden = self.plight.uundetected;
            self.u_on_newpos(from); // domove_core: she is back where she was
            self.plight.uundetected = hidden; // C sets u.ux and u.uy only
            self.earth_sense(events);
            return false;
        }
        self.arena.actors[mon].mon.mtrapped = false;
        events.extend(self.swap_hero_with(mon, from, to));
        self.exercise_steed(events);
        let peaceful = self.arena.actors[mon].is_peaceful || tame(&self.arena.actors[mon]);
        let who = swapped_nam(&self.monster_view(mon), peaceful, self.locale);
        let line = if peaceful {
            Messages::swap_places_with(&who, self.locale)
        } else {
            Messages::you_frighten(&who, self.locale)
        };
        say(events, &line);
        self.swapped_into_danger(mon, events);
        self.earth_sense(events); // domove_core's `u_on_newpos` comes after the swap
        self.moved_hero_hides(events);
        true
    }

    /// C's refusals in their order: a pit with a boulder (no line), the
    /// diagonal of a grid bug, a boulder under the hero, a narrow gap, a
    /// trap, a square it may not have. `Some(None)`: refused silently.
    // not modelled: `handle_tip` of a trapped pet, a tip window (M8)
    // C: hack.c domove_swap_with_pet
    fn refuses_to_swap(
        &mut self,
        mon: ActorId,
        from: Coord,
        to: Coord,
        trap: Option<TrapType>,
    ) -> Option<Option<Stop>> {
        let ptr = self.mdat(mon).cloned()?;
        let m = &self.arena.actors[mon];
        let pinned = matches!(trap, Some(TrapType::Pit | TrapType::SpikedPit))
            && self.sobj_at(K::BOULDER, m.coord);
        if pinned {
            return Some(None);
        }
        let diagonal = from.x != to.x && from.y != to.y;
        if diagonal && nodiag(&ptr) {
            return Some(Some(Stop::NoDiagonal));
        }
        let load = self.curr_mon_load(mon);
        let packless = self.minvent(mon).is_empty();
        if self.sobj_at(K::BOULDER, to) && !(verysmall(&ptr) && (packless || load <= HEAVY_LOAD)) {
            return Some(Some(Stop::NoRoomByTheBoulder));
        }
        let gap = |w: &Self| {
            w.bad_rock(&ptr, Coord::new_unchecked(to.x, from.y))
                && w.bad_rock(&ptr, Coord::new_unchecked(from.x, to.y))
        };
        if diagonal && gap(self) && (bigmonst(&ptr) || load > HEAVY_LOAD) {
            return Some(Some(Stop::WontFitThrough));
        }
        let m = &self.arena.actors[mon];
        let peaceful = m.is_peaceful || tame(m);
        if peaceful && m.mon.mtrapped {
            return Some(Some(Stop::CantMoveOutOf(self.which_trap(m.coord, trap?))));
        }
        let unsafe_square =
            !self.goodpos(from, Some(&ptr), MmFlags::GP_ALLOW_U) || self.trap_at(from).is_some();
        if peaceful && (unsafe_square || self.mundisplaceable(mon, &ptr)) {
            return Some(Some(Stop::WontSwap));
        }
        None
    }

    /// "that bear trap", or "a web" for one the hero had not seen, which she
    /// sees now.
    // C: hack.c domove_swap_with_pet
    fn which_trap(&mut self, at: Coord, trap: TrapType) -> String {
        let what = trapname(trap);
        if self.level.traps.get(&at).is_none_or(|rec| rec.tseen) {
            return format!("that {what}");
        }
        self.feeltrap(at); // show on map once mtmp is out of the way
        nethacked_i18n::an(what)
    }

    /// C `mundisplaceable(mon)`: a temple priest, a shopkeeper, a vault guard,
    /// the Oracle, the quest leader.
    // C: monst.h mundisplaceable
    fn mundisplaceable(&self, mon: ActorId, ptr: &nethacked_data::ruleset::MonsterDef) -> bool {
        let m = &self.arena.actors[mon].mon;
        m.ispriest || m.isshk || m.isgd || ptr.id == Some(M::ORACLE) || self.is_quest_leader(m.m_id)
    }

    /// What the square does to the monster that was put there: water and
    /// lava, then the trap. A death is the hero's kill, with `rn2(4)` for the
    /// guilt (hack.c:2213).
    // not modelled: livelog (M8)
    // C: hack.c domove_swap_with_pet
    fn swapped_into_danger(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        let victim = self.arena.actors[mon].clone();
        let result = if self.minliquid(mon, false, events) {
            MTrap::Killed
        } else {
            self.mintrap(mon, NO_TRAP_FLAGS, events)
        };
        let lim = nethacked_core::peace::alignlim(self.scheduler.turn);
        match result {
            MTrap::NotCaught => {}
            MTrap::Caught | MTrap::Moved => {
                // there's already been a trap message, reinforce it
                self.abuse_dog(mon, events);
                self.adjalign_with(-3, lim);
            }
            MTrap::Killed => {
                nethacked_core::conducts::record_kill(&mut self.conducts);
                // C: hack.c:2202 `experience(mtmp, mvitals[mndx].died)`
                let nk = self
                    .monsndx(mon)
                    .and_then(|m| self.ruleset.monsters[m].id)
                    .map_or(0, |id| self.ending.died.get(&id).copied().unwrap_or(0));
                self.award_kill_experience(&victim, u32::from(nk), events);
                self.newexplevel(events);
                if self.rn2(4) != 0 {
                    say(events, Messages::guilty_about_your_pet(self.locale));
                    self.gods.ugangr += 1;
                    self.alignment_record =
                        nethacked_core::adjalign(self.alignment_record, -15, lim);
                }
            }
        }
    }
}

/// C `mtmp->mtame`: the engine's record says it in two fields.
pub(crate) fn tame(m: &nethacked_arena::ActorRecord) -> bool {
    m.is_tame || m.tameness > 0
}
