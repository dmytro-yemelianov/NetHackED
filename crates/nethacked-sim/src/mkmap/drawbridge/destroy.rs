//! The drawbridge is destroyed (dbridge.c `destroy_drawbridge`).

use nethacked_data::ItemKindId;
use nethacked_i18n::{BridgeFate, Messages};
use nethacked_types::{Coord, DbUnder, DoorState, Tile};

use super::do_entity::no_corpse;
use super::entity::Occupants;
use crate::dig::MAY_HIT;
use crate::end::{EndHow, Killer};
use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

/// C's `occupants[0]`, who is on the span, and `occupants[1]`, who is at the portcullis.
const ON_SPAN: usize = 0;
const AT_WALL: usize = 1;

impl SimulationWorld {
    /// C `destroy_drawbridge(x, y)`: the bridge at `at` is gone, its portcullis an empty doorway,
    /// iron chains fly about, and who stood there is struck.
    // C: dbridge.c destroy_drawbridge
    pub(crate) fn destroy_drawbridge(&mut self, at: Coord, events: &mut Vec<GameEvent>) {
        let Tile::Drawbridge { open, under, .. } = *self.level.get_tile(at) else {
            return;
        };
        let wall = self.wall_for_db(at);
        self.bridge_falls(at, wall, (open, under), events);
        self.wake_nearto(at, 500, events);
        let doorway = Tile::Door {
            state: DoorState::NoDoor,
            trapped: false,
        };
        self.level.set_tile(wall, doorway);
        self.level.set_wall_info(wall, 0); // one field with C's doormask
        self.clear_bridge_squares(at, wall, events);
        self.scatter_debris(at, wall, events);
        if self.ending.game.is_some() {
            return; // C does not come back from the hero's death
        }
        self.vision_recalc(); // unblock_point of the doorway with it
        let castle = self.Is_stronghold();
        if castle {
            self.plight.uevent.uopened_dbridge = true;
        }
        let mut occ = Occupants::default();
        self.set_entity(wall, &mut occ, AT_WALL);
        self.debris_strikes(&mut occ, events);
        if self.ending.game.is_some() {
            return;
        }
        self.set_entity(at, &mut occ, ON_SPAN);
        self.chunks_strike(at, &mut occ, events);
        if castle && self.ending.game.is_none() {
            self.plight.uevent.uheard_tune = 3; // bridge is gone so tune is now useless
        }
    }

    /// What is under the bridge comes to light, and the line of its fall.
    // C: part of dbridge.c destroy_drawbridge (900-941)
    fn bridge_falls(
        &mut self,
        at: Coord,
        wall: Coord,
        (open, under): (bool, DbUnder),
        events: &mut Vec<GameEvent>,
    ) {
        let into = match under {
            DbUnder::Moat => Some("moat".to_string()),
            DbUnder::Lava => Some("lava".to_string()), // not modelled: hliquid (M8),
            DbUnder::Ice | DbUnder::Floor => None,
        };
        // the portcullis of a raised bridge is what falls into the moat
        let portcullis = !open && into.is_some();
        let seen = if portcullis { wall } else { at };
        if self.cansee(seen) || self.hero_coord() == seen {
            let line = Messages::drawbridge_falls(portcullis, into.as_deref(), self.locale);
            say(events, &line);
        } else if let Some(you) = self.you_hear() {
            say(
                events,
                &Messages::drawbridge_heard(you, into.is_some(), self.locale),
            );
        }
        let left = match under {
            DbUnder::Moat => Tile::Moat,
            DbUnder::Lava => Tile::Lava,
            DbUnder::Ice => Tile::Ice { was_moat: true },
            DbUnder::Floor => Tile::Room,
        };
        self.level.set_tile(at, left);
        if into.is_some() {
            if let Some(boulder) = self.floor_boulder_at(at) {
                self.obj_extract_self(boulder);
                self.flooreffects(boulder, at, "fall", events);
            }
        }
    }

    /// The iron chains of a bridge that fell, on its two squares.
    // C: dbridge.c destroy_drawbridge
    fn scatter_debris(&mut self, at: Coord, wall: Coord, events: &mut Vec<GameEvent>) {
        for _ in 0..self.rn2(6) {
            // the span and its portcullis share a row or a column
            let x = if self.rn2(2) != 0 { at.x } else { wall.x };
            let y = if self.rn2(2) != 0 { at.y } else { wall.y };
            let c = Coord::new_unchecked(x, y);
            let chain = self.mksobj_at(ItemKindId::IRON_CHAIN, c, true, false);
            self.scatter(c, 1, MAY_HIT, Some(chain), events);
        }
    }

    /// Who is at the portcullis: only an automisser survives this.
    // C: part of dbridge.c destroy_drawbridge (966-981)
    fn debris_strikes(&mut self, occ: &mut Occupants, events: &mut Vec<GameEvent>) {
        let Some(e) = occ.get(AT_WALL).cloned() else {
            return;
        };
        let e_inview = self.e_canseemon(&e);
        if self.automiss(&e) {
            return;
        }
        if e_inview {
            self.say_fate(&e, BridgeFate::BlownApart, events);
        }
        let end = (EndHow::Crushing, Killer::an("exploding drawbridge"));
        self.e_died(occ, AT_WALL, no_corpse(e_inview), end, events);
    }

    /// Who is on the span: struck by the bridge's pieces, or fallen in.
    // C: part of dbridge.c destroy_drawbridge (982-1014)
    fn chunks_strike(&mut self, at: Coord, occ: &mut Occupants, events: &mut Vec<GameEvent>) {
        let Some(e) = occ.get(ON_SPAN).cloned() else {
            return;
        };
        let (is_u, e_inview) = (self.is_u(&e), self.e_canseemon(&e));
        if self.e_missed(&e, true) {
            // if there is water or lava here, fall in now
            if is_u {
                self.spoteffects_here(false, events);
            } else {
                self.minliquid(e.emon, self.attack.mon_moving, events);
            }
            return;
        }
        if e_inview {
            let fate = match !is_u && self.hallucination() {
                true => BridgeFate::IntoHeavyMetal,
                false => BridgeFate::HitByMetal,
            };
            self.say_fate(&e, fate, events);
        } else if !self.is_pool(at) {
            self.hears_crushing(events);
        }
        let end = (EndHow::Crushing, Killer::an("collapsing drawbridge"));
        self.e_died(occ, ON_SPAN, no_corpse(e_inview), end, events);
        let there = occ.get(ON_SPAN).map(|e| self.level.get_tile(e.at));
        if matches!(there, Some(Tile::Moat)) {
            self.do_entity(occ, ON_SPAN, events);
        }
    }
}
