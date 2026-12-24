//! What the hero's wand of opening, locking or striking does (zap.c
//! `weffects`): it flies square by square (`bhit`) and acts on each on its
//! way, or goes up or down where she stands (`zap_updown`).
//! `zap_working` spends the charge, and the world does the rest here.

use nethacked_arena::ItemId;
use nethacked_data::ItemKindId as K;
use nethacked_dungeon::room::rtype::SHOPBASE;
use nethacked_types::{Coord, Direction, DoorState, Tile};

use crate::end::more_experienced;
use crate::events::GameEvent;
use crate::monmove::isok;
use crate::throw::{closed_door, zap_pos};
use crate::world::SimulationWorld;

/// The magic that a drawbridge answers to, of a wand or of a spell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BridgeMagic {
    /// `WAN_OPENING`, `SPE_KNOCK`
    Opening,
    /// `WAN_LOCKING`, `SPE_WIZARD_LOCK`
    Locking,
    /// `WAN_STRIKING`, `SPE_FORCE_BOLT`
    Striking,
}

impl BridgeMagic {
    // not modelled: the spells of knock and of wizard lock, which the engine cannot cast (M7)
    pub(crate) fn of(otyp: K) -> Option<Self> {
        match otyp {
            K::WAN_OPENING | K::SPE_KNOCK => Some(Self::Opening),
            K::WAN_LOCKING | K::SPE_WIZARD_LOCK => Some(Self::Locking),
            K::WAN_STRIKING | K::SPE_FORCE_BOLT => Some(Self::Striking),
            _ => None,
        }
    }
}

impl SimulationWorld {
    /// `weffects` of the wand `obj` of opening, locking or striking, outside
    /// an engulfer.
    // not modelled: zap_steed; `ubuzz`, the ray of her wand or spell, still the legacy bolt (M7)
    // C: part of zap.c weffects
    pub(in crate::actions) fn zap_immediate(
        &mut self,
        obj: ItemId,
        dir: Direction,
        events: &mut Vec<GameEvent>,
    ) {
        let Some(otyp) = self.otyp(obj) else {
            return;
        };
        let was_unkn = !self.oc_name_known(otyp);
        self.exercise(crate::Attr::Wis, true, events);
        let down = match dir {
            Direction::Up => false,
            Direction::Down => true,
            _ => {
                let range = self.rn1(8, 6);
                self.bhit_zapped(obj, dir, range, events);
                return;
            }
        };
        let disclose =
            BridgeMagic::of(otyp).is_some_and(|m| self.zap_updown(m, Some(obj), down, events));
        // C does not come back from the hero's death
        if disclose && self.ending.game.is_none() {
            self.learnwand(obj);
            if was_unkn {
                more_experienced(&mut self.progress, 0, 10);
            }
        }
    }

    /// C `bhit(ddx, ddy, range, ZAPPED_WAND, bhitm, bhito, &obj)`: the wand
    /// `obj` flies `range` squares, and three fewer for each monster it hits.
    /// Its place is `bhitpos`, which the debris of a bridge moves (`scatter`):
    /// the wand flies on from where the last of it fell.
    /// C does not come back from the hero's death; here the flight ends.
    // C: part of zap.c bhit
    fn bhit_zapped(
        &mut self,
        obj: ItemId,
        dir: Direction,
        mut range: i32,
        events: &mut Vec<GameEvent>,
    ) {
        let (dx, dy) = dir.delta();
        let mut shopdoor = false;
        let (start, mut path) = (events.len(), Vec::new());
        self.attack.bhitpos = Some(self.hero_coord());
        while range > 0 {
            range -= 1;
            let Some(at) = self.attack.bhitpos else {
                break;
            };
            let Some(next) = isok(at.x as i32 + dx as i32, at.y as i32 + dy as i32) else {
                break;
            };
            self.attack.bhitpos = Some(next);
            path.push(next);
            self.zap_map(next, obj, events);
            if self.ending.game.is_some() {
                break;
            }
            // terrain might have changed
            let tile = self.level.get_tile(next).clone();
            if let Some(mtmp) = self.m_at(next) {
                self.bhitm(mtmp, obj, events);
                range -= 3;
            }
            if self.bhitpile(obj, next, events) {
                range -= 1;
            }
            if matches!(tile, Tile::Door { .. } | Tile::SecretDoor { .. }) {
                shopdoor |= self.bolt_at_door(obj, next, events);
            }
            if self.ending.game.is_some() {
                break;
            }
            if !zap_pos(&tile) || closed_door(self.level.get_tile(next)) {
                self.bhitpos_back(dx as i32, dy as i32);
                break;
            }
        }
        events.insert(start, GameEvent::BeamPropagated { path });
        if shopdoor && self.ending.game.is_none() {
            self.pay_for_damage("destroy", false, events);
        }
    }

    /// C `gb.bhitpos.x -= ddx; gb.bhitpos.y -= ddy`.
    pub(crate) fn bhitpos_back(&mut self, dx: i32, dy: i32) {
        let back = |c: Coord| Coord::new((c.x as i32 - dx) as usize, (c.y as i32 - dy) as usize);
        self.attack.bhitpos = self.attack.bhitpos.and_then(back);
    }

    /// `bhit` at a door: whether the hero broke a shop's.
    // C: part of zap.c bhit
    fn bolt_at_door(&mut self, obj: ItemId, at: Coord, events: &mut Vec<GameEvent>) -> bool {
        if !self.doorlock(obj, at, events) {
            return false;
        }
        let striking = self.otyp(obj) == Some(K::WAN_STRIKING);
        if self.cansee(at) || (striking && !self.deaf()) {
            self.learnwand(obj);
        }
        let state = DoorState::Broken;
        let broken = matches!(self.level.get_tile(at), Tile::Door { state: s, .. } if *s == state);
        if !broken || self.in_rooms(at, SHOPBASE).is_empty() {
            return false;
        }
        self.add_damage(at, crate::shk::SHOP_DOOR_COST);
        true
    }

    /// `zap_map` of a lateral zap of the wand `obj`.
    // not modelled: maybe_explode_trap of cancellation and the map that probing shows (M7)
    // C: part of zap.c zap_map
    fn zap_map(&mut self, at: Coord, obj: ItemId, events: &mut Vec<GameEvent>) {
        let magic = self.otyp(obj).and_then(BridgeMagic::of);
        let learn_it = magic.is_some_and(|m| self.zap_map_bridge(at, m, events));
        if learn_it && self.ending.game.is_none() {
            self.learnwand(obj);
        }
    }

    /// `zap_map` at the drawbridge that `at` is a part of: true if the hero
    /// learns the wand by it.
    // C: part of zap.c zap_map
    pub(crate) fn zap_map_bridge(
        &mut self,
        at: Coord,
        magic: BridgeMagic,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let Some(span) = self.find_drawbridge(at) else {
            return false;
        };
        let seen = self.cansee(span) || self.cansee(at);
        match magic {
            // the "closed door" of a raised drawbridge
            BridgeMagic::Opening if self.is_db_wall(at) => {
                self.open_drawbridge(span, events);
                seen
            }
            BridgeMagic::Opening => false,
            BridgeMagic::Locking => {
                let lowered = self.is_lowered_span(span);
                self.close_drawbridge(span, events);
                seen && lowered
            }
            // not the spot in front of a raised bridge: either the span of a
            // lowered one or the portcullis
            BridgeMagic::Striking if self.is_raised_span(at) => false,
            BridgeMagic::Striking => {
                self.destroy_drawbridge(span, events);
                true
            }
        }
    }

    /// C `levl[x][y].typ == DRAWBRIDGE_DOWN`.
    fn is_lowered_span(&self, at: Coord) -> bool {
        matches!(self.level.get_tile(at), Tile::Drawbridge { open: true, .. })
    }

    /// C `levl[x][y].typ == DRAWBRIDGE_UP`.
    pub(crate) fn is_raised_span(&self, at: Coord) -> bool {
        matches!(
            self.level.get_tile(at),
            Tile::Drawbridge { open: false, .. }
        )
    }

    /// `zap_updown` with magic for a drawbridge: true if it gives itself
    /// away. `obj` is the wand, `None` for a spell.
    // not modelled: the other arms (M7): the stairs down of the quest's home,
    // openholdingtrap, openfallingtrap and closeholdingtrap of the hero, the
    // rock dislodged by rn2(3), the web, the trap door and the hole beneath
    // her; a pile that she hides under
    // C: part of zap.c zap_updown
    pub(crate) fn zap_updown(
        &mut self,
        magic: BridgeMagic,
        obj: Option<ItemId>,
        down: bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        // the drawbridge might move the hero; the zap stays here
        let at = self.hero_coord();
        let acts = match magic {
            // up or down, but at closed portcullis only
            BridgeMagic::Opening => self.is_db_wall(at),
            // down at open bridge or up or down at open portcullis
            _ if self.is_lowered_span(at) => down,
            _ => self.is_drawbridge_wall(at).is_some() && !self.is_db_wall(at),
        };
        let span = self.find_drawbridge(at).filter(|_| acts);
        if let Some(span) = span {
            match magic {
                BridgeMagic::Opening => self.open_drawbridge(span, events),
                BridgeMagic::Locking => self.close_drawbridge(span, events),
                BridgeMagic::Striking => self.destroy_drawbridge(span, events),
            }
        }
        if down && self.ending.game.is_none() {
            if let Some(obj) = obj {
                self.bhitpile(obj, at, events);
            }
            // zap_map of a zap down; an indelible engraving takes the draw too
            let engraved = (self.level.engravings.get(&at))
                .is_some_and(|e| e.medium != nethacked_core::EngravingMedium::Headstone);
            if engraved && magic == BridgeMagic::Striking {
                let cnt = self.d(2, 4);
                events.extend(self.wipe_engr_at(at, cnt, true));
            }
        }
        span.is_some()
    }
}

impl SimulationWorld {
    /// The squares that a force bolt comes to, up to the first monster on
    /// it: a drawbridge breaks as the bolt reaches it, before whoever stands
    /// there is struck.
    // C: part of zap.c weffects, bhit, zap_map (SPE_FORCE_BOLT)
    pub(crate) fn force_bolt_path(
        &mut self,
        dir: Direction,
        events: &mut Vec<GameEvent>,
    ) -> Vec<Coord> {
        const RANGE: usize = 6; // not modelled: rn1(8, 6) (M7)
        let (magic, mut path) = (BridgeMagic::Striking, Vec::new());
        if matches!(dir, Direction::Up | Direction::Down) {
            self.zap_updown(magic, None, dir == Direction::Down, events);
            return path;
        }
        let (dx, dy) = dir.delta();
        let mut at = self.hero_coord();
        while path.len() < RANGE && (dx, dy) != (0, 0) {
            let Some(next) = isok(at.x as i32 + dx as i32, at.y as i32 + dy as i32) else {
                break;
            };
            self.zap_map_bridge(next, magic, events);
            let tile = self.level.get_tile(next);
            if self.ending.game.is_some() || !zap_pos(tile) || closed_door(tile) {
                break;
            }
            path.push(next);
            if self.m_at(next).is_some() {
                break;
            }
            at = next;
        }
        path
    }
}
