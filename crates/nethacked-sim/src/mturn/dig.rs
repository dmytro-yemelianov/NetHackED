//! A monster digs and breaks rock (T1; C dig.c `mdig_tunnel`,
//! `draft_message`, monmove.c `m_break_boulder`, zap.c `fracture_rock`).

use nethacked_arena::{ActorId, ItemId, ItemLocation};
use nethacked_data::ItemKindId as K;
use nethacked_dungeon::room::rtype::SHOPBASE;
use nethacked_i18n::{Draft, Messages, Sense};
use nethacked_types::{Coord, DoorState, Tile};

use crate::actions::religion::STRIDENT;
use crate::events::GameEvent;
use crate::peace::alignment_type;
use crate::props::effects::dist2;
use crate::world::{say, SimulationWorld};
use crate::Attr;

impl SimulationWorld {
    /// C `mdig_tunnel(mon)` (dig.c): `mon` digs through the square it
    /// stepped on. It draws `rnd(12)` first, also when there is nothing to
    /// dig. True when it died (of a trapped door).
    // C: dig.c mdig_tunnel
    pub fn mdig_tunnel(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) -> bool {
        let pile = self.rnd(12);
        let at = self.arena.actors[mon].coord;
        if let Tile::SecretDoor { .. } = self.level.get_tile(at) {
            self.cvt_sdoor_to_door(at);
        }
        // Eats away door if present & closed or locked
        if let Tile::Door { state, trapped } = *self.level.get_tile(at) {
            if matches!(state, DoorState::Closed | DoorState::Locked) {
                return self.eats_the_door(mon, at, trapped, events);
            }
        }
        let tile = self.level.get_tile(at).clone();
        if tile == Tile::SecretCorr {
            self.level.set_tile(at, Tile::Corr);
            self.unblock_point(at);
            self.draft_message(false, events);
            return false;
        }
        // Only rock, trees, and walls fall through to this point; C's
        // impossible() of an undiggable one
        if !tile.is_obstructed() || self.level.sq(at).nondiggable {
            return false; // no dig
        }
        if tile.is_wall() {
            self.digs_a_wall(at, events);
        } else if matches!(tile, Tile::Tree { .. }) {
            self.level.set_tile(at, Tile::Room);
            if pile < 5 {
                self.rnd_treefruit_at(at);
            }
        } else {
            self.level.set_tile(at, Tile::Corr);
            if pile < 5 {
                let otyp = if pile == 1 { K::BOULDER } else { K::ROCK };
                self.mksobj_at(otyp, at, true, false);
            }
        }
        if !self.sobj_at(K::BOULDER, at) {
            self.unblock_point(at); // vision
        }
        false
    }

    /// A closed door is eaten: broken, or gone with its trap, which goes off.
    // C: dig.c mdig_tunnel
    fn eats_the_door(
        &mut self,
        mon: ActorId,
        at: Coord,
        trapped: bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        self.add_shop_damage(at, 0);
        // sawit: closed door location is more visible than an open one
        let sawit = self.canseemon(&self.arena.actors[mon]);
        let state = if trapped {
            DoorState::NoDoor
        } else {
            DoorState::Broken
        };
        let door = Tile::Door {
            state,
            trapped: false,
        };
        self.level.set_tile(at, door);
        self.recalc_block_point(at);
        if trapped {
            let seeit = self.canseemon(&self.arena.actors[mon]);
            return self.mb_trapped(mon, sawit || seeit, events);
        }
        // flags.verbose; not too often
        if !self.unaware() && self.rn2(3) == 0 {
            self.draft_message(true, events);
        }
        false
    }

    /// A wall is dug: a noise one time in five, then [`Self::dug_wall`].
    // C: dig.c mdig_tunnel
    fn digs_a_wall(&mut self, at: Coord, events: &mut Vec<GameEvent>) {
        // KMH -- Okay on arboreal levels (room walls are still stone)
        if self.rn2(5) == 0 {
            if let Some(you) = self.you_hear() {
                say(events, &Messages::crashing_rock(you, self.locale));
            }
        }
        self.add_shop_damage(at, 0);
        self.level.set_tile(at, self.dug_wall(at));
    }

    /// C `cvt_sdoor_to_door(lev)`: a secret door becomes a closed or locked
    /// door, which might be trapped, or a doorway on the Rogue level.
    // C: detect.c cvt_sdoor_to_door
    pub(crate) fn cvt_sdoor_to_door(&mut self, at: Coord) {
        if self.is_rogue_level() {
            let (state, trapped) = (DoorState::NoDoor, false);
            self.level.set_tile(at, Tile::Door { state, trapped });
        } else {
            self.level.get_tile_mut(at).reveal_secret_door();
        }
        self.level.set_wall_info(at, 0); // C keeps the door's mask there
        if let Some(sq) = self.level.sq.get_mut(&at) {
            sq.candig = false; // C's arboreal_sdoor
        }
    }

    /// C `draft_message(unexpected)` (dig.c): the hero feels the air move
    /// where a door was eaten (`unexpected`) or a corridor opened.
    // C: dig.c draft_message
    pub(crate) fn draft_message(&mut self, unexpected: bool, events: &mut Vec<GameEvent>) {
        let you = Messages::you_sense(Sense::Feel, self.unaware(), false, self.locale);
        let draft = match (unexpected, self.hallucination()) {
            (true, false) => Draft::Unexpected,
            (true, true) => {
                let attrs = [
                    Attr::Str,
                    Attr::Dex,
                    Attr::Con,
                    Attr::Cha,
                    Attr::Int,
                    Attr::Wis,
                ];
                let unfit = attrs.iter().any(|a| self.acurr(*a) < 6);
                Draft::Conscript { unfit }
            }
            (false, false) => Draft::Plain,
            (false, true) => {
                // Lawful: 0..1, Neutral: 1..2, Chaotic: 2..3
                let sgn = alignment_type(self.hero_alignment()).signum();
                let mut dridx = self.rn1(2, 1 - sgn);
                if self.alignment_record < STRIDENT {
                    dridx += self.rn1(3, sgn - 1);
                }
                Draft::Reaction(dridx.clamp(0, 3) as usize)
            }
        };
        say(events, &Messages::draft(you, draft, self.locale));
    }

    /// C `m_break_boulder(mon, x, y)` (monmove.c): a Rider, or one that
    /// casts the spell, breaks the boulder at `at` into rocks. The spell
    /// costs `rn1(20, 10)` turns; a Rider pays nothing (monmove.c:157).
    // C: monmove.c m_break_boulder
    pub fn m_break_boulder(&mut self, mon: ActorId, at: Coord, events: &mut Vec<GameEvent>) {
        if !self.m_can_break_boulder(mon) {
            return;
        }
        let pile = self.arena.items_at_floor(at).into_iter();
        let Some(otmp) = pile
            .into_iter()
            .find(|id| self.otyp(*id) == Some(K::BOULDER))
        else {
            return;
        };
        let rider = self
            .mdat(mon)
            .is_some_and(nethacked_data::mondata::is_rider);
        if !rider {
            let m = &self.arena.actors[mon];
            if !self.deaf() && dist2(m.coord, self.hero_coord()) < 4 * 4 {
                let prayer = m.mon.ispriest;
                let line = Messages::mon_mutters(&self.monster_view(mon), prayer, self.locale);
                say(events, &line);
            }
            let cost = self.rn1(20, 10).max(0) as u8;
            let m = &mut self.arena.actors[mon];
            m.mspec_used = m.mspec_used.saturating_add(cost);
        }
        if self.cansee(at) {
            say(events, Messages::boulder_falls_apart(self.locale));
        }
        // boulders pushed onto shop's boundary or free spot are cases where an
        // item not in hero's inventory can have its unpaid flag set; if the
        // boulder isn't already on the bill, don't charge for it
        if self.arena.items[otmp].obj.unpaid {
            // remove original from bill + add cloned copy to used-up bill
            self.bill_dummy_object(otmp, events);
        }
        self.fracture_rock(otmp, events);
    }

    /// C `fracture_rock(obj)` (zap.c): the boulder becomes `rn1(60, 7)` rocks
    /// on top of its pile.
    /// The hero pays for a shop's.
    // C: zap.c fracture_rock
    pub(crate) fn fracture_rock(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        if !self.attack.mon_moving {
            self.fractures_goods(obj, events);
        }
        if !self.attack.mon_moving && self.otyp(obj) == Some(K::BOULDER) {
            self.sokoban_guilt(&mut Vec::new()); // it says nothing
        }
        self.set_otyp(obj, K::ROCK);
        let quan = self.rn1(60, 7).max(1) as u32;
        let item = &mut self.arena.items[obj];
        item.quantity = quan;
        let state = &mut item.obj;
        (state.dknown, state.bknown, state.rknown) = (false, false, false);
        state.known = true; // a rock has no oc_uses_known
        let owt = self.weight(obj);
        self.arena.items[obj].weight = owt;
        if let ItemLocation::Floor(at) = self.arena.items[obj].location {
            self.place_object(obj, at); // move rocks back on top
            if !self.does_block(at) {
                self.unblock_point(at);
                self.vision_recalc();
            }
        }
    }

    /// `fracture_rock`: the boulder or statue is a shopkeeper's; she is told
    /// what "it" is before she is told that she owes for it.
    // C: part of zap.c fracture_rock
    fn fractures_goods(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        let at = self.get_obj_location(obj);
        let Some(at) = at.filter(|at| self.costly_spot(*at)) else {
            return;
        };
        let objroom = self.in_rooms(at, SHOPBASE).first().copied().unwrap_or(0);
        let mut shkp = None;
        if !self.billable(&mut shkp, obj, objroom, false) {
            return;
        }
        if let Some(shkp) = shkp {
            let name = self.xname_observe(obj);
            let line = Messages::you_fracture(&self.shkname(shkp), &name, self.locale);
            say(events, &line);
        }
        // it leaves a boulder and a statue where they are
        self.breakobj(obj, at, true, false, events);
    }
}
