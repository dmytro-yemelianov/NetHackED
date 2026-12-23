//! After the step (T1; C monmove.c `postmov`, `mb_trapped`, `vamp_shift`,
//! `m_postmove_effect`, `m_everyturn_effect`). The door is in `doors.rs`,
//! digging and boulders in `dig.rs`, webs in `web.rs`.

use std::sync::Arc;

use nethacked_arena::ActorId;
use nethacked_data::mondata::{amorphous, corpse_eater, hides_under, metallivorous, passes_walls};
use nethacked_data::ruleset::MonsterDef;
use nethacked_data::MonsterSpeciesId as M;
use nethacked_i18n::{Hearing, Messages, Sense};
use nethacked_types::{Coord, DamageType, DoorState, Tile};

use crate::events::GameEvent;
use crate::mgear::{EatResult, NC_SHOW_MSG, NO_NC_FLAGS};
use crate::mkobj::species::Mndx;
use crate::mon_types::{DoorTools, MMove, MTrap};
use crate::monmove::gait::gait;
use crate::monmove::resist::dmgtype;
use crate::mtrap::mintrapflags::NO_TRAP_FLAGS;
use crate::props::effects::dist2;
use crate::throw::closed_door;
use crate::world::{say, SimulationWorld};

/// Bit 1 of C's `seenflgs` (monmove.c:1757): `canseemon` before the step.
pub const SEEN: u8 = 1;
/// Bit 2 of C's `seenflgs`: `canspotmon`, seen or sensed, before the step.
pub const SPOTTED: u8 = 2;

/// C `TRAPPED_DOOR` (trap.h:90): the trap that is part of a door.
const TRAPPED_DOOR: i32 = 24;
/// C `MON_FLOOR` (monst.h:58): the monster is on the map.
pub(crate) const MON_FLOOR: i64 = 0;

/// What C `postmov` keeps of the monster's species before its meals, which
/// may change it (C's cached `ptr`).
struct Kind {
    metal: bool,
    cube: bool,
    corpses: bool,
    hider: bool,
}

impl SimulationWorld {
    /// C `postmov(mon, ..)` (monmove.c): after the step a vampire may turn to
    /// fog at a door, a trap may catch it, it opens, unlocks or breaks the
    /// door or digs; after a step or a whole move it eats, picks up, spins a
    /// web and hides. Each of them may end the move. `from` is where the step
    /// began, `mmoved` what `m_move` found, `seenflgs` C's two bits [`SEEN`]
    /// and [`SPOTTED`], `can` its tools as they are at the call.
    // C: monmove.c postmov
    pub fn postmov(
        &mut self,
        mon: ActorId,
        from: Coord,
        mut mmoved: MMove,
        seenflgs: u8,
        can: DoorTools,
        events: &mut Vec<GameEvent>,
    ) -> MMove {
        let at = self.arena.actors[mon].coord;
        let canseeit = self.cansee(at);
        self.notice_mon(mon, events);
        if mmoved == MMove::Moved {
            // the engine's word of the step, for its frontends (not C's)
            if at != from && !crate::mtravel::is_migrating(&self.arena.actors[mon]) {
                let actor = mon;
                events.push(GameEvent::ActorMoved {
                    actor,
                    from,
                    to: at,
                });
            }
            if let Some(end) = self.after_the_step(mon, from, seenflgs, can, canseeit, events) {
                return end;
            }
        }
        if matches!(mmoved, MMove::Moved | MMove::Done) {
            let Some(kind) = self.kind_before_meals(mon) else {
                return mmoved;
            };
            if self.eats_and_picks_up(mon, &kind, &mut mmoved, events) {
                return MMove::Died;
            }
            self.maybe_spin_web(mon, events);
            if kind.hider {
                self.hides_after_moving(mon, events);
            }
            if self.arena.actors[mon].mon.isshk {
                self.after_shk_move(mon, events);
            }
        }
        mmoved
    }

    /// The part of `postmov` for a monster that moved: fog, the trap, the
    /// door, digging. `Some` ends the move.
    // C: monmove.c postmov
    fn after_the_step(
        &mut self,
        mon: ActorId,
        from: Coord,
        seenflgs: u8,
        can: DoorTools,
        canseeit: bool,
        events: &mut Vec<GameEvent>,
    ) -> Option<MMove> {
        self.fog_under_the_door(mon, from, seenflgs, events);
        match self.mintrap(mon, NO_TRAP_FLAGS, events) {
            MTrap::Killed | MTrap::Moved => return Some(MMove::Died),
            _ if self.arena.actors.get(mon)?.mon.mstate != MON_FLOOR => {
                return Some(MMove::Done);
            }
            _ => {}
        }
        // in case mintrap() caused polymorph
        let rules = Arc::clone(&self.ruleset);
        let ptr = rules.monster_for_actor(&self.arena.actors[mon])?;
        let at = self.arena.actors[mon].coord;
        let door = matches!(self.level.get_tile(at), Tile::Door { .. });
        if door
            && !passes_walls(ptr)
            && !can.tunnel
            && self.door_after_step(mon, can, canseeit, events)
        {
            return Some(MMove::Died);
        }
        if *self.level.get_tile(at) == Tile::IronBars && self.meets_bars(mon, ptr, events) {
            return Some(MMove::Done);
        }
        if can.tunnel && self.may_dig(at) && self.mdig_tunnel(mon, events) {
            return Some(MMove::Died);
        }
        // set also in domove(), hack.c
        let to = self.arena.actors[mon].coord;
        if self.engulfing_u(mon) && to != from {
            // If the monster moved, then update
            self.plight.set_u0(self.hero_coord());
            self.u_on_newpos(to);
            self.earth_sense(events);
            self.vision.full_recalc = true; // C swallowed(0)
        } else {
            self.shows_up(mon); // newsym
        }
        None
    }

    /// `postmov`'s monster on iron bars: it eats through them (true), or it
    /// passes and the hero may see how.
    // C: monmove.c postmov
    fn meets_bars(&mut self, mon: ActorId, ptr: &MonsterDef, events: &mut Vec<GameEvent>) -> bool {
        let at = self.arena.actors[mon].coord;
        let seen = self.canseemon(&self.arena.actors[mon]);
        let eats = dmgtype(ptr, DamageType::Rust)
            || dmgtype(ptr, DamageType::Corrode)
            || metallivorous(ptr);
        if eats && !self.level.sq(at).nondiggable {
            if seen {
                let line = Messages::mon_eats_bars(&self.monster_view(mon), self.locale);
                say(events, &line);
            }
            self.dissolve_bars(at, events);
            return true;
        }
        if seen {
            let (view, through) = (self.monster_view(mon), passes_walls(ptr));
            let line = Messages::mon_passes_bars(&view, gait(ptr), through, self.locale);
            self.norep(events, &line);
        }
        false
    }

    /// A vampire in another shape that stepped onto a closed door turns into
    /// a fog cloud to pass under it. It is put back on its old square for the
    /// change, so that the line comes at the right place (monmove.c:1475).
    // C: monmove.c postmov
    fn fog_under_the_door(
        &mut self,
        mon: ActorId,
        from: Coord,
        seenflgs: u8,
        events: &mut Vec<GameEvent>,
    ) {
        let at = self.arena.actors[mon].coord;
        let shut = matches!(
            self.level.get_tile(at),
            Tile::Door {
                state: DoorState::Closed | DoorState::Locked,
                ..
            }
        );
        if !self.is_vampshifter(mon) || self.mdat(mon).is_none_or(amorphous) {
            return;
        }
        if !shut || !self.can_fog(mon) {
            return;
        }
        if seenflgs != 0 {
            self.arena.actors[mon].coord = from;
        }
        if let Some(fog) = self.species_index(M::FOG_CLOUD) {
            self.vamp_shift(mon, fog, seenflgs & SEEN != 0, events);
        }
        if seenflgs != 0 {
            self.arena.actors[mon].coord = at;
        }
    }

    /// C `vamp_shift(mon, ptr, domsg)`: a vampire takes the shape `to`. True
    /// when it has it.
    // C: monmove.c vamp_shift
    pub(crate) fn vamp_shift(
        &mut self,
        mon: ActorId,
        to: Mndx,
        domsg: bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let shape = self.mdat(mon).and_then(|d| d.id);
        if shape.is_some() && shape == self.ruleset.monsters.get(to).and_then(|d| d.id) {
            return true; // already right shape
        }
        if !self.is_vampshifter(mon) {
            return false;
        }
        let flags = if domsg { NC_SHOW_MSG } else { NO_NC_FLAGS };
        // display_nhwindow(WIN_MESSAGE): the line is shown at once anyway
        self.newcham(mon, Some(to), flags, true, events) // in its own move
    }

    /// C's `ptr` at the meals: what the species eats and whether it hides.
    fn kind_before_meals(&self, mon: ActorId) -> Option<Kind> {
        let ptr = self.mdat(mon)?;
        Some(Kind {
            metal: metallivorous(ptr),
            cube: ptr.id == Some(M::GELATINOUS_CUBE),
            corpses: corpse_eater(ptr),
            hider: hides_under(ptr) || ptr.glyph == ';', // S_EEL
        })
    }

    /// It eats what lies under it, then picks up (monmove.c:1660). True when
    /// it died of metal. `meatobj` and `meatcorpse` never say that a monster
    /// died (`EatResult`), and C goes on to `mpickstuff` with it.
    // C: monmove.c postmov
    fn eats_and_picks_up(
        &mut self,
        mon: ActorId,
        kind: &Kind,
        mmoved: &mut MMove,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let m = &self.arena.actors[mon];
        if self.arena.items_at_floor(m.coord).is_empty() || !m.mon.mcanmove {
            return false;
        }
        if kind.metal && self.meatmetal(mon, events) == EatResult::Died {
            return true;
        }
        if kind.cube && self.meatobj(mon, events) == EatResult::Died {
            return true;
        }
        if kind.corpses && self.meatcorpse(mon, events) == EatResult::Died {
            return true;
        }
        if self.mpickstuff(mon, events) {
            *mmoved = MMove::Done;
        }
        if self.arena.actors.get(mon).is_some_and(|m| m.mon.minvis) {
            self.shows_up(mon); // newsym
            if self.arena.actors[mon].mon.wormno != 0 {
                self.see_wsegs(mon);
            }
        }
        false
    }

    /// A hider or an eel hides; one already hidden stays so, without a draw
    /// (monmove.c:1696).
    // C: monmove.c postmov
    fn hides_after_moving(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        let m = &self.arena.actors[mon].mon;
        let helpless = m.msleeping || !m.mcanmove;
        if m.mundetected || (!helpless && self.rn2(5) != 0) {
            self.hideunder(mon, events);
        }
        self.shows_up(mon); // newsym
    }

    /// C `mb_trapped(mon, canseeit)` (monmove.c): the booby-trapped door
    /// that `mon` opened goes off. True when `mon` dies; one that lives knows
    /// such traps.
    // C: monmove.c mb_trapped
    pub fn mb_trapped(
        &mut self,
        mon: ActorId,
        canseeit: bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        self.mb_trapped_as(mon, canseeit, true, events)
    }

    /// [`Self::mb_trapped`] with C's `flags.verbose`, which `vamprises`
    /// turns off around it.
    // C: monmove.c mb_trapped
    pub(crate) fn mb_trapped_as(
        &mut self,
        mon: ActorId,
        canseeit: bool,
        verbose: bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let at = self.arena.actors[mon].coord;
        let locale = self.locale;
        if verbose && canseeit && !self.unaware() {
            say(events, Messages::door_explodes(locale));
        } else if verbose && !self.deaf() {
            let distant = dist2(at, self.hero_coord()) > 7 * 7;
            if let Some(you) = self.you_hear() {
                say(
                    events,
                    &Messages::door_explosion_heard(you, distant, locale),
                );
            }
        }
        self.wake_nearto(at, 7 * 7, events);
        self.arena.actors[mon].mon.mstun = true;
        let dmg = self.rnd(15);
        let m = &mut self.arena.actors[mon];
        m.hp = m.hp.saturating_sub(dmg);
        if m.hp == 0 {
            self.mondied(mon, events);
            if self.arena.actors.get(mon).is_none_or(|m| m.hp == 0) {
                return true;
            }
            // will get here if lifesaved
        }
        self.mon_learns_ttyp(mon, TRAPPED_DOOR);
        false
    }

    /// The opening of C `You_hear`, or `None` when the hero hears nothing:
    /// she is deaf and awake.
    // C: pline.c You_hear
    pub(crate) fn you_hear(&self) -> Option<&'static str> {
        if self.deaf() && !self.unaware() {
            return None;
        }
        Some(Messages::you_hear(self.hearing(), self.locale))
    }

    /// How C `You_hear` words what she hears: barely under water, in a dream
    /// while she is unconscious.
    // C: pline.c You_hear
    pub(crate) fn hearing(&self) -> Hearing {
        if self.plight.uinwater {
            Hearing::Barely
        } else if self.unaware() {
            Hearing::Dreaming
        } else {
            Hearing::Plainly
        }
    }

    /// The opening of C `You_see`.
    // C: pline.c You_see
    pub(crate) fn you_see(&self) -> &'static str {
        Messages::you_sense(Sense::See, self.unaware(), self.blind(), self.locale)
    }

    /// C `m_postmove_effect(mon)` (monmove.c): what a step leaves behind on
    /// the square it leaves: a hezrou's stench, a steam vortex's vapor.
    // C: monmove.c m_postmove_effect
    pub fn m_postmove_effect(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        let is_u = mon == self.player_id;
        let at = match is_u {
            true => self.plight.u0(),
            false => self.arena.actors[mon].coord,
        };
        // the stench does not cost a move; the vapor is harmless
        let cancelled = !is_u && self.arena.actors[mon].is_cancelled;
        match self.mon_or_you(mon) {
            Some(M::HEZROU) => self.create_gas_cloud(at, 1, 8, events),
            Some(M::STEAM_VORTEX) if !cancelled => self.create_gas_cloud(at, 1, 0, events),
            _ => None,
        };
    }

    /// C `m_everyturn_effect(mon)` (monmove.c): what a living monster does
    /// every turn wherever it is: a fog cloud leaves harmless vapor, but not
    /// under a closed door or in a cloud that is there.
    // C: monmove.c m_everyturn_effect
    pub fn m_everyturn_effect(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        if self.mon_or_you(mon) == Some(M::FOG_CLOUD) {
            let at = self.arena.actors[mon].coord;
            if !closed_door(self.level.get_tile(at)) && self.visible_region_at(at).is_none() {
                self.create_gas_cloud(at, 1, 0, events);
            }
        }
    }

    /// The species of C's `mtmp->data`, also for `&gy.youmonst`.
    fn mon_or_you(&self, mon: ActorId) -> Option<M> {
        let mdat = match mon == self.player_id {
            true => self.youmonst_data(),
            false => self.mdat(mon),
        };
        mdat.and_then(|d| d.id)
    }
}
