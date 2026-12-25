//! Flight and letting go (T2; C monmove.c `monflee`, `distfleeck`,
//! `release_hero`, mon.c `unstuck`, `set_ustuck`).
#![allow(clippy::ptr_arg)] // C's `events` vector, kept where nothing is said yet

use nethacked_arena::{ActorId, ItemId, MApType};
use nethacked_data::mondata::perceives;
use nethacked_data::MonsterSpeciesId as M;
use nethacked_i18n::monnam::MonsterView;
use nethacked_i18n::Messages;
use nethacked_types::{AttackType, DamageType};

use crate::events::GameEvent;
use crate::mgear::species::attacktype;
use crate::monmove::resist::dmgtype;
use crate::props::effects::dist2;
use crate::world::{say, SimulationWorld};
use nethacked_types::BOLT_LIM;

/// What C `distfleeck` writes: the hero is in reach of a bolt, next to it,
/// and it is scared.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Reach {
    pub inrange: bool,
    pub nearby: bool,
    pub scared: bool,
}

impl SimulationWorld {
    /// C `monflee(mon, fleetime, first, fleemsg)`: `mon` flees for
    /// `fleetime` turns, 0 for ever. With `first` an old flight is not made
    /// longer; times add up to 127 and a flight without end is not shortened.
    /// "turns to flee" only for one that was not fleeing, is seen and has no
    /// disguise.
    // C: monmove.c monflee
    pub fn monflee(
        &mut self,
        mon: ActorId,
        fleetime: i32,
        first: bool,
        fleemsg: bool,
        events: &mut Vec<GameEvent>,
    ) {
        if self.arena.actors.get(mon).is_none_or(|m| m.hp == 0) {
            return;
        }
        if self.plight.ustuck == Some(mon) {
            self.release_hero(mon, events); // expels/unstuck
            if self.ending.game.is_some() {
                return; // C is not back from her death where she landed
            }
        }
        let m = &self.arena.actors[mon];
        if !first || !m.is_fleeing {
            self.flee_time(mon, fleetime);
            let m = &self.arena.actors[mon];
            let shows = !matches!(m.mon.m_ap_type, MApType::Furniture | MApType::Object);
            if !m.is_fleeing && fleemsg && self.canseemon(m) && shows {
                // temporary sleep and paralysis get the same line
                let immobile = !m.mon.mcanmove || self.mdat(mon).is_some_and(|d| d.speed == 0);
                let view = self.monster_view(mon);
                let line = if immobile {
                    Messages::mon_flinches(&view, self.locale)
                } else if let Some(source) = self.flees_light(mon) {
                    self.fear_of_light_line(&view, source)
                } else {
                    Messages::mon_turns_to_flee(&view, self.locale)
                };
                say(events, &line);
            }
            let m = &mut self.arena.actors[mon];
            if self.ruleset.monster_for_actor(m).and_then(|d| d.id) == Some(M::VROCK)
                && m.mspec_used == 0
            {
                let wait = 75 + self.rn2(25);
                self.arena.actors[mon].mspec_used = wait as u8;
                let at = self.arena.actors[mon].coord;
                self.create_gas_cloud(at, 5, 8, events);
            }
            self.arena.actors[mon].is_fleeing = true;
        }
        // ignore recently-stepped spaces when made to flee
        self.mon_track_clear(mon);
    }

    /// C `flees_light(mon)`: a gremlin that sees the light of the hero's
    /// Sunsword or gold dragon scales; the item whose light it is.
    // C: monmove.c flees_light
    fn flees_light(&self, mon: ActorId) -> Option<ItemId> {
        let gremlin = self.mdat(mon).is_some_and(|d| d.id == Some(M::GREMLIN));
        let m = &self.arena.actors[mon];
        if !gremlin || !m.mon.mcansee || !self.couldsee(m.coord) {
            return None;
        }
        let shines = |id: &ItemId| self.arena.items[*id].obj.lamplit && self.artifact_light(*id);
        let mut worn = [self.worn.uwep, self.worn.uarm].into_iter().flatten();
        worn.find(shines)
    }

    /// `monflee`'s line of a gremlin that flees the light of `source`.
    // not modelled: SetVoice (M8)
    // C: monmove.c monflee
    fn fear_of_light_line(&mut self, view: &MonsterView, source: ItemId) -> String {
        if self.unaware() {
            // tell the player even if the hero is unconscious
            return Messages::mon_flees_light(view, None, self.locale);
        }
        if self.rn2(10) == 0 && !self.deaf() {
            return Messages::bright_light(self.locale);
        }
        let light = match self.worn.uwep == Some(source) {
            true => self.bare_artifactname_observe(source),
            false => self.yname_observe(source),
        };
        Messages::mon_flees_light(view, Some(&light), self.locale)
    }

    /// The time of a flight: none (`fleetime` 0) keeps an untimed scare, else
    /// the times add up to 127; a flight of one turn lasts two.
    // C: monmove.c monflee
    fn flee_time(&mut self, mon: ActorId, fleetime: i32) {
        let m = &mut self.arena.actors[mon];
        if fleetime == 0 {
            m.mon.mfleetim = 0;
        } else if !m.is_fleeing || m.mon.mfleetim != 0 {
            let mut fleetime = fleetime + i32::from(m.mon.mfleetim);
            // ensure monster flees long enough to visibly stop fighting
            if fleetime == 1 {
                fleetime += 1;
            }
            m.mon.mfleetim = fleetime.clamp(0, 127) as u8;
        }
    }

    /// `dochug`'s vault guard who might have vanished in his move.
    // C: monmove.c dochug
    pub(super) fn guard_vanished(&self, mon: ActorId) -> bool {
        let gone = |m: &nethacked_arena::ActorRecord| {
            m.mon.isgd && (self.deadmonster(mon) || m.coord.x == 0)
        };
        self.arena.actors.get(mon).is_some_and(gone)
    }

    /// C `distfleeck(mon, &inrange, &nearby, &scared)`: whether the hero, as
    /// `mon` takes her to be, is in a bolt's reach and next to it, and whether
    /// her square scares it. `rn2(5)` comes always and first; a scared one
    /// flees `rnd(10)` turns, `rnd(100)` in one case of seven.
    // C: monmove.c distfleeck
    pub fn distfleeck(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) -> Reach {
        let bravegremlin = self.rn2(5) == 0;
        let m = &self.arena.actors[mon];
        let mux = self.mux(mon);
        let inrange = dist2(m.coord, mux) <= i64::from(BOLT_LIM * BOLT_LIM);
        let nearby = inrange && self.monnear(mon, mux);
        // a displaced image is guarded by its Elbereth, an invisible hero by her own
        let blind_to_her =
            !m.mon.mcansee || (self.invis() && !self.mdat(mon).is_some_and(perceives));
        let seescary = if blind_to_her { mux } else { self.hero_coord() };
        let sawscary = self.onscary(seescary, mon);
        let at = self.arena.actors[mon].coord;
        let scared = nearby
            && (sawscary
                || (!bravegremlin && self.flees_light(mon).is_some())
                || (!self.arena.actors[mon].is_peaceful && self.in_your_sanctuary(Some(mon), at)));
        if scared {
            let long = self.rn2(7) == 0;
            let fleetime = self.rnd(if long { 100 } else { 10 }) as i32;
            self.monflee(mon, fleetime, true, true, events);
        }
        Reach {
            inrange,
            nearby,
            scared,
        }
    }

    /// C `release_hero(mon)`: the monster that holds the hero lets go, an
    /// engulfer spits her out.
    // C: monmove.c release_hero
    pub(crate) fn release_hero(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        if self.plight.ustuck != Some(mon) {
            return;
        }
        if self.plight.uswallow {
            let mdat = self.monsndx(mon);
            self.expels(mon, mdat, true, events);
        } else if !self.youmonst_data().is_some_and(crate::mdeath::sticks) {
            self.unstuck(mon, events); // let go
            say(events, Messages::you_get_released(self.locale));
        }
    }

    /// C `set_ustuck(mon)`: who holds the hero; nobody also ends being
    /// engulfed.
    // not modelled: the sanity check's `impossible` with its `mon_nam`, a
    // debug option (M8)
    // C: mon.c set_ustuck
    pub fn set_ustuck(&mut self, mon: Option<ActorId>) {
        self.plight.ustuck = mon;
        if mon.is_none() {
            self.plight.uswallow = false;
            self.plight.uswldtim = 0;
        }
    }

    /// C `unstuck(mon)`: the hero is no longer held by or inside `mon`; an
    /// engulfed hero stands where it is. A holder or engulfer waits `rnd(2)`
    /// before it holds her again.
    // C: mon.c unstuck
    pub fn unstuck(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        if self.plight.ustuck != Some(mon) {
            return;
        }
        let swallowed = self.plight.uswallow;
        self.set_ustuck(None);
        if swallowed {
            let at = self.arena.actors[mon].coord;
            self.arena.actors[self.player_id].coord = at;
            self.place_steed_with_hero();
            self.placebc(events);
            self.vision.full_recalc = true;
        }
        let Some(ptr) = self.mdat(mon) else {
            return;
        };
        let holds = dmgtype(ptr, DamageType::Sticky)
            || attacktype(ptr, AttackType::Engulf)
            || attacktype(ptr, AttackType::Hug);
        if self.arena.actors[mon].mspec_used == 0 && holds {
            let wait = self.rnd(2);
            self.arena.actors[mon].mspec_used = wait as u8;
        }
    }
}
