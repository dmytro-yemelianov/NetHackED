//! A wand a monster zaps at the hero (C muse.c `mbhit`, `mbhitm`,
//! `fhito_loc`): it flies straight and hits whom it meets.

use nethacked_arena::{ActorId, ItemId, MApType};
use nethacked_data::mondata::is_undead;
use nethacked_data::{ItemClass, ItemKindId as K};
use nethacked_dungeon::room::rtype::TEMPLE;
use nethacked_i18n::Messages;
use nethacked_types::{Coord, DoorState, Tile};

use crate::afflict::{NOTELL, TELL};
use crate::end::Killer;
use crate::events::GameEvent;
use crate::monmove::isok;
use crate::monmove::lined::M_SEEN_MAGR;
use crate::mtravel::RLOC_MSG;
use crate::ray::{c_oclass, exclam};
use crate::throw::{closed_door, zap_pos};
use crate::world::{say, SimulationWorld};

/// C `int (*fhitm)(struct monst *, struct obj *)`, a monster's wand hitting
/// a monster (the hero for `None`).
pub(super) type FHitM =
    fn(&mut SimulationWorld, Option<ActorId>, ItemId, &mut Vec<GameEvent>) -> i32;
/// C `int (*fhito)(struct obj *, struct obj *)`, a wand hitting an object.
pub(super) type FHitO = fn(&mut SimulationWorld, ItemId, ItemId) -> i32;

impl SimulationWorld {
    /// C `mbhit(mon, range, fhitm, fhito, obj)`: the wand `obj` flies from
    /// `mon` toward where it takes the hero to be, `fhitm` on whom it meets
    /// and `fhito` on the objects it passes.
    // not modelled: `find_drawbridge` and `destroy_drawbridge` (M6c)
    // C: muse.c mbhit
    pub(super) fn mbhit(
        &mut self,
        mon: ActorId,
        range: i32,
        fhitm: FHitM,
        fhito: FHitO,
        obj: ItemId,
        events: &mut Vec<GameEvent>,
    ) {
        let from = self.arena.actors[mon].coord;
        self.attack.bhitpos = Some(from);
        let mux = self.mux(mon);
        let ddx = (mux.x as i32 - from.x as i32).signum();
        let ddy = (mux.y as i32 - from.y as i32).signum();
        let (mut range, mut pos) = (range, from);
        while range > 0 {
            range -= 1;
            let Some(c) = isok(pos.x as i32 + ddx, pos.y as i32 + ddy) else {
                break;
            };
            pos = c;
            self.attack.bhitpos = Some(c);
            if c == self.hero_coord() {
                fhitm(self, None, obj, events);
                range -= 3;
            } else if let Some(m) = self.m_at(c) {
                if self.cansee(c) && !self.canspotmon(&self.arena.actors[m]) {
                    self.map_invisible(c);
                }
                fhitm(self, Some(m), obj, events);
                range -= 3;
            }
            if self.fhito_loc(obj, c, fhito) {
                range -= 1;
            }
            // C's ltyp, from before the wand changes the door
            let passes = zap_pos(self.level.get_tile(c));
            if self.otyp(obj) == Some(K::WAN_STRIKING) && self.doorlock(obj, c, events) {
                if self.attack.zap_oseen {
                    self.makeknown(K::WAN_STRIKING);
                }
                // the shopkeeper mends it, at no cost to the hero
                let state = DoorState::Broken;
                if matches!(self.level.get_tile(c), Tile::Door { state: s, .. } if *s == state) {
                    self.add_shop_damage(c, 0);
                }
            }
            if !passes || closed_door(self.level.get_tile(c)) {
                self.attack.bhitpos = Some(Coord::new_unchecked(
                    (c.x as i32 - ddx) as usize,
                    (c.y as i32 - ddy) as usize,
                ));
                break;
            }
        }
    }

    /// C `fhito_loc(obj, tx, ty, bhito)`: the wand hits the objects on the
    /// square; true when it did something to one.
    // C: muse.c fhito_loc
    fn fhito_loc(&mut self, obj: ItemId, at: Coord, fhito: FHitO) -> bool {
        let pile = self.arena.items_at_floor(at);
        let mut hitanything = 0;
        for otmp in pile {
            hitanything += fhito(self, otmp, obj);
        }
        hitanything != 0
    }

    /// C `bhito(obj, otmp)` (zap.c): the wand `otmp` hits the object `obj`.
    /// A stub: nothing happens.
    // not modelled: `bhito`, and what only it reaches: `breaks` of a struck object,
    // `corpse_revive_type`, `display_cinventory` of a probed box with its `cinv_doname`
    // and `invdisp_nothing` (M7)
    // C: zap.c bhito
    pub fn bhito(&mut self, _obj: ItemId, _otmp: ItemId) -> i32 {
        self.entered_stub("bhito");
        0
    }

    /// C `mbhitm(mtmp, otmp)`: the wand `otmp` hits `target`, the hero for
    /// `None`.
    // not modelled: cancel_monst of a wand of cancellation (M7)
    // C: muse.c mbhitm
    pub(super) fn mbhitm(
        &mut self,
        target: Option<ActorId>,
        obj: ItemId,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        let otyp = self.otyp(obj);
        if let Some(m) = target.filter(|_| otyp != Some(K::WAN_UNDEAD_TURNING)) {
            self.arena.actors[m].mon.msleeping = false;
            if self.arena.actors[m].mon.m_ap_type != MApType::Nothing {
                self.seemimic(m, events);
            }
        }
        let reveal_invis = match otyp {
            Some(K::WAN_STRIKING) => {
                self.mbhitm_striking(target, events);
                true
            }
            Some(K::WAN_TELEPORTATION) => {
                self.mbhitm_teleport(target, events);
                false
            }
            Some(K::WAN_UNDEAD_TURNING) => self.mbhitm_undead(target, events),
            _ => false,
        };
        // not modelled: the hero's own square, C's canspotmon(&youmonst)
        let Some(m) = target else { return 0 };
        let seen = self.attack.bhitpos.is_some_and(|c| self.cansee(c));
        let rec = &self.arena.actors[m];
        if reveal_invis && !self.deadmonster(m) && seen && !self.canspotmon(rec) {
            if let Some(c) = self.attack.bhitpos {
                self.map_invisible(c);
            }
        }
        0
    }

    /// `mbhitm`'s wand of striking (muse.c:1606-1648).
    // C: muse.c mbhitm
    fn mbhitm_striking(&mut self, target: Option<ActorId>, events: &mut Vec<GameEvent>) {
        // not modelled: shieldeff and Soundeffect (M8)
        let learnit = match target {
            None => self.striking_hits_you(events),
            Some(m) if self.resists_magm(m) => {
                say(events, Messages::boing(self.locale));
                true
            }
            Some(m) if (self.rnd(20) as i32) < 10 + self.find_mac(m) => {
                let tmp = self.d(2, 12) as i32;
                self.ray_hit("wand", m, exclam(tmp), events);
                self.resist(m, c_oclass(ItemClass::Wand), tmp, TELL, events);
                true
            }
            Some(m) => {
                self.ray_miss("wand", m, events);
                false
            }
        };
        // need to see the wand being zapped and also the spot where the
        // target is hit; don't have to see the target itself though
        let spot = target.is_none_or(|m| self.cansee(self.arena.actors[m].coord));
        if learnit && self.attack.zap_oseen && spot {
            self.makeknown(K::WAN_STRIKING);
        }
    }

    /// The wand of striking at the hero (muse.c:1608-1630): true when she
    /// learns what it is.
    // C: muse.c mbhitm
    fn striking_hits_you(&mut self, events: &mut Vec<GameEvent>) -> bool {
        let uac = self.arena.actors[self.player_id].ac;
        let unpracticed = |w: &Self| {
            w.attack
                .buzzer
                .is_some_and(|b| !w.arena.actors[b].mon.mwandexp)
        };
        let learnit = if self.antimagic() {
            self.monstseesu(M_SEEN_MAGR); // monsters notice hero resisting
            say(events, Messages::boing(self.locale));
            true
        } else if (self.rnd(20) as i32) < 10 + uac && !unpracticed(self) {
            self.monstunseesu(M_SEEN_MAGR); // mons see hero not resisting
            say(events, Messages::the_wand_hits_you(true, self.locale));
            let mut tmp = self.d(2, 12) as i32;
            if self.half_spell_damage() {
                tmp = (tmp + 1) / 2;
            }
            self.losehp(tmp, Killer::an("wand"), events);
            true
        } else {
            say(events, Messages::the_wand_hits_you(false, self.locale));
            false
        };
        self.stop_occupation(events);
        self.nomul();
        learnit
    }

    /// `mbhitm`'s wand of teleportation (muse.c:1649-1665).
    // C: muse.c mbhitm
    fn mbhitm_teleport(&mut self, target: Option<ActorId>, events: &mut Vec<GameEvent>) {
        let Some(m) = target else {
            self.tele(events);
            if self.attack.zap_oseen {
                self.makeknown(K::WAN_TELEPORTATION);
            }
            return;
        };
        // for consistency with zap.c, don't identify
        let at = self.arena.actors[m].coord;
        let temple = !self.in_rooms(at, TEMPLE).is_empty();
        if self.arena.actors[m].mon.ispriest && temple {
            if self.cansee(at) {
                let view = self.monster_view(m);
                say(events, &Messages::resists_the_magic(&view, self.locale));
            }
        } else if !self.tele_restrict(m, events) {
            self.rloc(m, RLOC_MSG, events);
        }
    }

    /// `mbhitm`'s wand of undead turning (muse.c:1670-1695): true when it
    /// reveals an invisible monster.
    // not modelled: unturn_you and unturn_dead, the corpses that rise;
    // context.bypasses (M7)
    // C: muse.c mbhitm
    fn mbhitm_undead(&mut self, target: Option<ActorId>, events: &mut Vec<GameEvent>) -> bool {
        let (mut learnit, mut reveal_invis) = (false, false);
        match target {
            None => learnit = self.attack.zap_oseen,
            Some(m) => {
                let undead = self.mdat(m).is_some_and(is_undead);
                let wake = undead || self.is_vampshifter(m);
                if wake {
                    reveal_invis = true;
                    let dmg = self.rnd(8) as i32;
                    self.resist(m, c_oclass(ItemClass::Wand), dmg, NOTELL, events);
                    if !self.deadmonster(m) {
                        self.wakeup(m, false, events);
                    }
                    learnit = self.attack.zap_oseen;
                }
            }
        }
        if learnit {
            self.makeknown(K::WAN_UNDEAD_TURNING);
        }
        reveal_invis
    }
}
