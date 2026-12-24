//! A zap up or down where the hero stands (zap.c `zap_updown`).

use nethacked_arena::ItemId;
use nethacked_core::EngravingMedium;
use nethacked_data::mondata::hides_under;
use nethacked_data::ItemKindId as K;
use nethacked_i18n::{makeplural, Messages, Shatters};
use nethacked_types::{Coord, TrapType};

use crate::end::Killer;
use crate::events::GameEvent;
use crate::trap::parts::Part;
use crate::world::{maybe_half_phys, say, SimulationWorld};

use super::BridgeMagic;

impl SimulationWorld {
    /// C `zap_updown(obj)` with `u.dz`, -1 or 1: true if the wand gives
    /// itself away. C does not come back from the hero's death.
    // C: zap.c zap_updown
    pub(super) fn zap_updown(&mut self, obj: ItemId, dz: i32, events: &mut Vec<GameEvent>) -> bool {
        // a drawbridge might move the hero; the zap stays here
        let at = self.hero_coord();
        let otyp = self.otyp(obj);
        if otyp == Some(K::WAN_PROBING) {
            self.probe_updown(at, obj, dz, events);
            return true;
        }
        let mut disclose = match otyp.and_then(BridgeMagic::of) {
            Some(BridgeMagic::Opening) => self.opens_updown(at, dz, events),
            Some(magic) => self.strikes_updown(at, magic, dz, events),
            None => {
                if otyp == Some(K::SPE_STONE_TO_FLESH) {
                    self.bleeds_updown(at, dz, events);
                }
                false
            }
        };
        if self.ending.game.is_some() {
            return disclose;
        }
        if dz > 0 {
            self.bhitpile(obj, at, dz, events);
            if self.ending.game.is_none() {
                self.zap_map(at, obj, dz, events);
            }
        } else if self.plight.uundetected && self.youmonst_data().is_some_and(hides_under) {
            // a zap upward hits what she is hiding under
            let here = self.hero_coord();
            let top = self.arena.items_at_floor(here).first().copied();
            if top.is_some_and(|otmp| self.bhito(otmp, obj, events) != 0) {
                self.plight.uundetected = !self.arena.items_at_floor(here).is_empty();
                disclose = true;
            }
        }
        disclose
    }

    /// `zap_updown` of probing, which does its own `bhitpile`.
    // not modelled: the window of display_binventory (display, M8)
    // C: part of zap.c zap_updown
    fn probe_updown(&mut self, at: Coord, obj: ItemId, dz: i32, events: &mut Vec<GameEvent>) {
        let (mut ptmp, loc) = (0, self.locale);
        if dz < 0 {
            let line = Messages::probe_towards(true, self.ceiling(at), loc);
            say(events, &line);
        } else {
            let known = |w: &mut Self| w.update_mapseen_for(at.x as i32, at.y as i32);
            let remembered = known(self);
            ptmp += self.bhitpile(obj, at, dz, events);
            let tile = self.surface_at(at);
            self.zap_map(at, obj, dz, events);
            let surf = if tile.is_ice() || tile.is_furniture() {
                ptmp += i32::from(known(self) != remembered);
                "it".to_string()
            } else {
                nethacked_i18n::grammar::the(self.surface(at))
            };
            say(events, &Messages::probe_towards(false, &surf, loc));
            ptmp += self.probe_beneath(at);
        }
        if ptmp == 0 {
            say(events, Messages::probe_reveals_nothing(loc));
        }
    }

    /// `display_binventory(x, y, TRUE)`: how many objects lie in the water
    /// or are buried there; she knows those that are buried.
    // C: part of invent.c display_binventory
    fn probe_beneath(&mut self, at: Coord) -> i32 {
        let tile = self.level.get_tile(at);
        let deep = (tile.is_pool() || tile.is_lava()) && !self.plight.uinwater;
        let sunk = if deep {
            self.arena.items_at_floor(at).len()
        } else {
            0
        };
        let place = nethacked_arena::ItemLocation::Buried(at);
        let items = self.arena.items.iter().filter(|(_, i)| i.location == place);
        let buried: Vec<ItemId> = items.map(|(id, _)| id).collect();
        for &obj in &buried {
            self.observe_object(obj);
        }
        (sunk + buried.len()) as i32
    }

    /// `zap_updown` of opening.
    // C: part of zap.c zap_updown
    fn opens_updown(&mut self, at: Coord, dz: i32, events: &mut Vec<GameEvent>) -> bool {
        let mut disclose = false;
        // up or down, but at closed portcullis only
        let span = self.find_drawbridge(at).filter(|_| self.is_db_wall(at));
        if let Some(span) = span {
            self.open_drawbridge(span, events);
            disclose = true;
        } else if dz > 0 && self.level.stairs_down == at && self.quest_shut() {
            // can't use the stairs down until the leader "unlocks" them
            say(events, Messages::stairs_ripple(self.locale));
            disclose = true;
        }
        if dz > 0 && self.ending.game.is_none() {
            let me = self.player_id;
            if self.plight.utrap != 0 {
                // down will release you from bear trap or web
                self.openholdingtrap(me, &mut disclose, events);
            } else {
                // down will trigger trapdoor, hole, or [spiked-] pit
                self.openfallingtrap(me, false, &mut disclose, events);
            }
        }
        disclose
    }

    /// `zap_updown` of locking and of striking.
    // C: part of zap.c zap_updown
    pub(super) fn strikes_updown(
        &mut self,
        at: Coord,
        magic: BridgeMagic,
        dz: i32,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let striking = magic == BridgeMagic::Striking;
        // down at open bridge or up or down at open portcullis
        let acts = match self.is_lowered_span(at) {
            true => dz > 0,
            false => self.is_drawbridge_wall(at).is_some() && !self.is_db_wall(at),
        };
        if let Some(span) = self.find_drawbridge(at).filter(|_| acts) {
            match striking {
                false => self.close_drawbridge(span, events),
                true => self.destroy_drawbridge(span, events),
            }
            return true;
        }
        if striking
            && dz < 0
            && self.rn2(3) != 0
            && !self.is_airlevel()
            && !self.is_waterlevel()
            && !self.plight.uinwater
            && !self.is_qstart()
        {
            self.rock_from_above(at, events);
            return false;
        }
        match self.trap_at(at).filter(|_| dz > 0) {
            Some(ttyp) => self.traps_beneath(at, ttyp, striking, events),
            None => false,
        }
    }

    /// `zap_updown` of striking, upwards: a rock comes down.
    // C: part of zap.c zap_updown
    fn rock_from_above(&mut self, at: Coord, events: &mut Vec<GameEvent>) {
        let head = self.body_part(self.player_id, Part::Head);
        let line = Messages::rock_dislodged(self.ceiling(at), head, self.locale);
        say(events, &line);
        let helmet = self.worn.uarmh.is_some_and(|h| self.hard_helmet(h));
        let dmg = self.rnd(if helmet { 2 } else { 6 }) as i32;
        let dmg = maybe_half_phys(dmg, self.half_physical_damage());
        if self.losehp(dmg, Killer::an("falling rock"), events) {
            return;
        }
        let rock = self.mksobj_at(K::ROCK, at, false, false);
        self.xname_observe(rock); // set dknown, maybe bknown
        self.stackobj(rock, events);
    }

    /// `zap_updown` of locking and of striking, down at the trap under her.
    // C: part of zap.c zap_updown
    fn traps_beneath(
        &mut self,
        at: Coord,
        ttyp: TrapType,
        striking: bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let mut disclose = false;
        if !striking && self.closeholdingtrap(self.player_id, &mut disclose, events) {
            return disclose; // now stuck in web or bear trap
        }
        let (blind, loc) = (self.blind(), self.locale);
        let ice = self.level.get_tile(at).is_ice();
        let Some(trap) = self.level.traps.get_mut(&at) else {
            return disclose;
        };
        let tseen = trap.tseen;
        if striking && ttyp == TrapType::TrapDoor {
            // striking transforms trapdoor into hole
            let how = match (tseen, blind) {
                (true, _) => Shatters::Known,
                (false, true) => Shatters::Felt,
                (false, false) => Shatters::New,
            };
            trap.trap_type = TrapType::Hole;
            trap.tseen = true;
            say(events, Messages::trapdoor_shatters(how, loc));
            self.dotrap(at, 0, events); // might fall down hole
            return tseen;
        }
        if !striking && ttyp == TrapType::Hole {
            // locking transforms hole into trapdoor
            trap.trap_type = TrapType::TrapDoor;
            if blind || !tseen {
                say(events, Messages::swirls_beneath(ice, loc));
            } else {
                say(events, Messages::trapdoor_appears(loc));
                disclose = true;
            }
        }
        disclose
    }

    /// `zap_updown` of stone to flesh.
    // C: part of zap.c zap_updown
    fn bleeds_updown(&mut self, at: Coord, dz: i32, events: &mut Vec<GameEvent>) {
        let loc = self.locale;
        let nothing = Messages::nothing_happens(loc);
        let me = self.player_id;
        if self.is_airlevel()
            || self.is_waterlevel()
            || self.plight.uinwater
            || (self.is_qstart() && dz < 0)
        {
            say(events, nothing);
        } else if dz < 0 {
            let face = self.body_part(me, Part::Face);
            say(events, &Messages::blood_drips(face, loc));
        } else if self.arena.items_at_floor(at).is_empty() {
            // only if there wasn't an engraving affected here
            let e = self.level.engravings.get(&at);
            if e.is_some_and(|e| e.medium == EngravingMedium::Carved) {
                return;
            }
            let tile = self.level.get_tile(at);
            if tile.is_pool() || tile.is_ice() {
                say(events, nothing);
                return;
            }
            let lava = tile.is_lava();
            let feet = makeplural(self.body_part(me, Part::Foot));
            let line = Messages::blood_pools(lava, self.levitation(), &feet, loc);
            say(events, &line);
        }
    }
}
