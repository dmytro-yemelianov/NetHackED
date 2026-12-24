//! Who stands on the bridge or under its portcullis (dbridge.c `struct
//! entity`), the hero and a monster alike.

use nethacked_arena::ActorId;
use nethacked_data::mondata::{
    is_floater, is_flyer, is_swimmer, likes_lava, noncorporeal, passes_walls,
};
use nethacked_data::{MonsterDef, MonsterSpeciesId, Prop};
use nethacked_i18n::monnam::MonsterView;
use nethacked_i18n::{BridgeFate, Messages};
use nethacked_types::{Coord, DamageType};

use crate::end::{EndHow, Killer};
use crate::events::GameEvent;
use crate::mdeath::{KilledHow, XKILL_NOCONDUCT, XKILL_NOCORPSE, XKILL_NOMSG};
use crate::mtravel::levels::helpless;
use crate::seduce::sex_of;
use crate::world::{say, SimulationWorld};

/// C `struct entity`: `emon` and `ex, ey`; `edata` is `None` for no one, and
/// for one who died.
#[derive(Debug, Clone)]
pub(super) struct Entity {
    pub(super) emon: ActorId,
    pub(super) at: Coord,
    pub(super) edata: Option<MonsterDef>,
}

/// C `go.occupants`: whom one call of the bridge deals with. A local value,
/// as `nokiller` empties it before the call ends.
#[derive(Debug, Default)]
pub(super) struct Occupants([Option<Entity>; 2]);

impl Occupants {
    /// The entity `i`, unless there is none or it died (C tests `edata`).
    pub(super) fn get(&self, i: usize) -> Option<&Entity> {
        self.0[i].as_ref().filter(|e| e.edata.is_some())
    }

    /// C `e_at(x, y)`: which entity is at `at`.
    // C: dbridge.c e_at
    pub(super) fn e_at(&self, at: Coord) -> Option<usize> {
        (0..self.0.len()).find(|&i| self.get(i).is_some_and(|e| e.at == at))
    }

    /// The entity `i` is at `at` now.
    pub(super) fn moved(&mut self, i: usize, at: Coord) {
        if let Some(e) = &mut self.0[i] {
            e.at = at;
        }
    }

    /// The monster `mon` died: neither of its entities is there any more (a
    /// long worm may be both).
    fn gone(&mut self, mon: ActorId) {
        for e in self.0.iter_mut().flatten().filter(|e| e.emon == mon) {
            e.edata = None;
        }
    }
}

impl Entity {
    /// Its species.
    fn is(&self, test: impl Fn(&MonsterDef) -> bool) -> bool {
        self.edata.as_ref().is_some_and(test)
    }

    /// C `is_flyer(etmp->edata) || is_floater(etmp->edata)`.
    pub(super) fn is_aloft(&self) -> bool {
        self.is(is_flyer) || self.is(is_floater)
    }
}

impl SimulationWorld {
    /// C `set_entity(x, y, etmp)`: `occ`'s entity `i` is who stands at `at`.
    // C: dbridge.c set_entity
    pub(super) fn set_entity(&self, at: Coord, occ: &mut Occupants, i: usize) {
        occ.0[i] = match at == self.hero_coord() {
            true => Some(self.u_to_e()),
            false => self.m_at(at).map(|mon| self.m_to_e(mon, at)),
        };
    }

    /// C `u_to_e(etmp)`.
    // C: dbridge.c u_to_e
    fn u_to_e(&self) -> Entity {
        Entity {
            emon: self.player_id,
            at: self.hero_coord(),
            edata: self.youmonst_data().cloned(),
        }
    }

    /// C `m_to_e(mtmp, x, y, etmp)`: the monster, or the tail of a long worm.
    // C: dbridge.c m_to_e
    fn m_to_e(&self, mon: ActorId, at: Coord) -> Entity {
        let m = &self.arena.actors[mon];
        let edata = match m.mon.wormno != 0 && at != m.coord {
            true => self.ruleset.monster_by_id(MonsterSpeciesId::LONG_WORM_TAIL),
            false => self.mdat(mon),
        };
        Entity {
            emon: mon,
            at,
            edata: edata.cloned(),
        }
    }

    /// C `is_u(etmp)`.
    pub(super) fn is_u(&self, e: &Entity) -> bool {
        e.emon == self.player_id
    }

    /// C `e_canseemon(etmp)`.
    // C: dbridge.c e_canseemon
    pub(super) fn e_canseemon(&self, e: &Entity) -> bool {
        self.is_u(e) || self.canseemon(&self.arena.actors[e.emon])
    }

    /// Whom the line is about: `None` for the hero.
    pub(super) fn e_view(&self, e: &Entity) -> Option<MonsterView> {
        (!self.is_u(e)).then(|| self.monster_view(e.emon))
    }

    /// The line of what becomes of `e`.
    // C: dbridge.c E_phrase
    pub(super) fn say_fate(&self, e: &Entity, fate: BridgeFate, events: &mut Vec<GameEvent>) {
        let line = Messages::bridge_fate(self.e_view(e).as_ref(), fate, self.locale);
        say(events, &line);
    }

    /// C `e_survives_at(etmp, x, y)`: whether it can be at `at`.
    // C: dbridge.c e_survives_at
    pub(super) fn e_survives_at(&self, e: &Entity, at: Coord) -> bool {
        let is_u = self.is_u(e);
        if e.is(noncorporeal) {
            return true;
        }
        if self.is_pool(at) {
            let hero = is_u
                && (self.wwalking() || self.safe_in_water() || self.flying() || self.levitation());
            return hero || e.is(is_swimmer) || e.is_aloft();
        }
        // must force call to lava_effects in e_died if is_u
        if self.level.get_tile(at).is_lava() {
            let hero = is_u && (self.levitation() || self.flying());
            return hero || e.is(likes_lava) || e.is(is_flyer);
        }
        if self.is_db_wall(at) {
            return self.e_passes_walls(e);
        }
        true
    }

    /// C `is_u(etmp) ? Passes_walls : passes_walls(etmp->edata)`.
    fn e_passes_walls(&self, e: &Entity) -> bool {
        match self.is_u(e) {
            true => self.passes_walls(),
            false => e.is(passes_walls),
        }
    }

    /// C `automiss(etmp)`: a bridge or a portcullis never touches it.
    // C: dbridge.c automiss
    pub(super) fn automiss(&self, e: &Entity) -> bool {
        self.e_passes_walls(e) || e.is(noncorporeal)
    }

    /// C `e_missed(etmp, chunks)`: whether the bridge or the portcullis
    /// (`chunks`: the pieces of a broken bridge) misses it.
    // C: dbridge.c e_missed
    pub(super) fn e_missed(&mut self, e: &Entity, chunks: bool) -> bool {
        if self.automiss(e) {
            return true;
        }
        let is_u = self.is_u(e);
        let idle = match is_u {
            true => self.unaware(),
            false => helpless(&self.arena.actors[e.emon]),
        };
        let mut misses = if e.is(is_flyer) && !idle {
            5 // out of 8: flying requires mobility
        } else if e.is(is_floater) || (is_u && self.levitation()) {
            3 // doesn't require mobility
        } else if chunks && self.is_pool(e.at) {
            2 // sitting ducks
        } else {
            0
        };
        if self.is_db_wall(e.at) {
            misses -= 3; // less airspace
        }
        misses >= self.rnd(8) as i32
    }

    /// C `e_jumps(etmp)`: whether it jumps from death.
    // not modelled: the debug line's `E_phrase` (M8)
    // C: dbridge.c e_jumps
    pub(super) fn e_jumps(&mut self, e: &Entity) -> bool {
        let (stuck, confused, stunned) = if self.is_u(e) {
            let fumbling = self.h_or_e(Prop::Fumbling);
            let stunned = self.hero.afflictions.transient.stunned > 0;
            (self.unaware() || fumbling, self.confusion(), stunned)
        } else {
            let m = &self.arena.actors[e.emon];
            let stuck = helpless(m) || e.is(|d| d.speed == 0) || m.mon.wormno != 0;
            (stuck, m.mon.mconf, m.mon.mstun)
        };
        if stuck {
            return false;
        }
        let mut tmp = 4; // out of 10
        if confused {
            tmp -= 2;
        }
        if stunned {
            tmp -= 3;
        }
        if self.is_db_wall(e.at) {
            tmp -= 2; // less room to maneuver
        }
        tmp >= self.rnd(10) as i32
    }

    /// C `e_died(etmp, xkill_flags, how)`: `killer` is C's `svk.killer`, of
    /// which `drown` and `lava_effects` know better.
    // C: dbridge.c e_died
    pub(super) fn e_died(
        &mut self,
        occ: &mut Occupants,
        i: usize,
        flags: u32,
        (how, killer): (EndHow, Killer),
        events: &mut Vec<GameEvent>,
    ) {
        let Some(e) = occ.get(i).cloned() else {
            return;
        };
        if self.is_u(&e) {
            self.hero_died(&e, how, killer, events);
            // we might have crawled out of the moat to survive
            occ.moved(i, self.hero_coord());
        } else {
            self.monster_died(e.emon, flags, events);
            occ.gone(e.emon);
        }
    }

    /// `e_died` for the hero. C does not come back from `done` unless she
    /// was saved; here the caller asks whether the game is over.
    // not modelled: a hero who drowns and chooses where to teleport answers after the
    // bridge is done with the others, C before (M7)
    // C: part of dbridge.c e_died
    fn hero_died(&mut self, e: &Entity, how: EndHow, killer: Killer, events: &mut Vec<GameEvent>) {
        match how {
            EndHow::Drowning => {
                self.drown(events);
            }
            EndHow::Burning => {
                self.lava_effects(events);
            }
            _ => {
                let end = self.end_game(how, killer);
                events.extend(end);
                // so, she didn't die
                if self.ending.game.is_some() || self.e_survives_at(e, e.at) {
                    return;
                }
                let to = e.edata.as_ref().and_then(|d| self.enexto(e.at, d));
                // otherwise on top of the drawbridge is the only viable spot
                // in the dungeon, so stay there
                if let Some(to) = to {
                    let normal = self.hallucination();
                    say(events, Messages::force_teleports_you(normal, self.locale));
                    self.teleds_drag(to, events); // TELEDS_NO_FLAGS: no ball yet (M7)
                }
            }
        }
    }

    /// `e_died` for a monster. One saved by its amulet is killed again;
    /// otherwise another might be placed on the same spot.
    // C: part of dbridge.c e_died
    fn monster_died(&mut self, mon: ActorId, flags: u32, events: &mut Vec<GameEvent>) {
        let msg = (flags & XKILL_NOMSG == 0).then_some("");
        self.crushed(mon, msg, flags, events);
        if self.deadmonster(mon) {
            return;
        }
        let seen = self.canspotmon(&self.arena.actors[mon]);
        let view = self.monster_view(mon);
        self.crushed(mon, Some(""), flags | XKILL_NOMSG | XKILL_NOCONDUCT, events);
        if self.deadmonster(mon) && seen {
            let he = sex_of(self.mon_gender(mon)).he(self.locale);
            say(events, &Messages::still_crushed(&view, he, self.locale));
        }
    }

    /// If monsters are moving, one of them caused the destruction; else the
    /// hero did.
    // C: part of dbridge.c e_died
    fn crushed(
        &mut self,
        mon: ActorId,
        msg: Option<&str>,
        flags: u32,
        events: &mut Vec<GameEvent>,
    ) {
        if !self.attack.mon_moving {
            return self.xkilled(mon, flags, events);
        }
        // the fake "digested to death" suppresses the corpse
        let how = match flags & XKILL_NOCORPSE != 0 {
            true => DamageType::Digest,
            false => DamageType::Phys,
        };
        self.monkilled(mon, msg, KilledHow::Attack(how), events);
    }
}
