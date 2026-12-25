//! What keeps a monster from a square or a place, and what it needs for one
//! (W2; C monmove.c `should_displace`, `undesirable_disp`, `itsstuck`,
//! `m_digweapon_check`, `m_avoid_kicked_loc`, `m_avoid_soko_push_loc`,
//! `can_hide_under_obj`).

use nethacked_arena::{ActorId, ItemId, ItemLocation};
use nethacked_data::mondata::{needspick, tunnels};
use nethacked_data::{ItemKindId as K, Skill};
use nethacked_i18n::monnam::monnam_cap;
use nethacked_i18n::Messages;
use nethacked_types::{Coord, ItemClass, Tile, TrapType};

use super::flags::{ALLOW_M, ALLOW_MDISP};
use super::traps::ttyp;
use crate::events::GameEvent;
use crate::mdeath::sticks;
use crate::mgear::NEED_AXE;
use crate::mon_types::MonSquare;
use crate::props::effects::dist2;
use crate::throw::closed_door;
use crate::world::{say, SimulationWorld};

/// C `enum wpn_chk_flags` (monst.h): `weapon_check` for one that digs.
const NEED_PICK_AXE: u8 = 4;
const NEED_PICK_OR_AXE: u8 = 6;

impl SimulationWorld {
    /// C `itsstuck(mon)`: the hero, in a form that sticks, holds it.
    // C: monmove.c itsstuck
    pub fn itsstuck(&self, mon: ActorId, events: &mut Vec<GameEvent>) -> bool {
        let holds = self.youmonst_data().is_some_and(sticks);
        if !holds || self.plight.ustuck != Some(mon) || self.plight.uswallow {
            return false;
        }
        let who = monnam_cap(&self.monster_view(mon), self.locale);
        say(events, &Messages::cannot_escape_from_you(&who, self.locale));
        true
    }

    /// C `engulfing_u(mon)`: the hero is inside of `mon`.
    // C: monst.h engulfing_u
    pub fn engulfing_u(&self, mon: ActorId) -> bool {
        self.plight.uswallow && self.plight.ustuck == Some(mon)
    }

    /// C `should_displace(mon, data, ggx, ggy)`: a monster in the way is
    /// pushed aside only when no other square is nearer to `goal`.
    // C: monmove.c should_displace
    pub fn should_displace(&mut self, mon: ActorId, data: &[MonSquare], goal: Coord) -> bool {
        let (mut with, mut without): (Option<i64>, Option<i64>) = (None, None);
        for s in data {
            let ndist = dist2(s.at, goal);
            let displaces = self.m_at(s.at).is_some()
                && s.info & ALLOW_MDISP != 0
                && s.info & ALLOW_M == 0
                && !self.undesirable_disp(mon, s.at);
            let shortest = if displaces { &mut with } else { &mut without };
            *shortest = Some(shortest.map_or(ndist, |d| d.min(ndist)));
        }
        with.is_some_and(|w| without.is_none_or(|wo| w < wo))
    }

    /// C `undesirable_disp(mon, x, y)`: `mon` would rather not be where the
    /// monster it pushes aside is: a trap, a cursed object for a pet, a square
    /// it cannot stand on.
    // C: monmove.c undesirable_disp
    pub fn undesirable_disp(&mut self, mon: ActorId, c: Coord) -> bool {
        let trap = self.trap_at(c);
        let m = &self.arena.actors[mon];
        if m.tameness > 0 && !m.mon.isminion {
            // pets avoid a trap the hero has seen, usually
            let hidden = (self.level.traps.get(&c)).is_some_and(|t| !t.tseen);
            if trap.is_some() && !hidden && self.rn2(40) != 0 {
                return true;
            }
            if self.cursed_object_at(c) {
                return true;
            }
        } else if let Some(t) = trap {
            // others avoid a trap they know, usually
            if self.rn2(40) != 0 && self.mon_knows_traps(mon, ttyp(t)) {
                return true;
            }
        }
        // the monster pushed aside may stand where this one cannot
        let own = self.arena.actors[mon].coord;
        let swims_there = self.is_pool(c) && self.is_pool(own);
        !(swims_there || crate::props::accessible_at(self.level.get_tile(c)))
    }

    /// C `m_digweapon_check(mon, nix, niy)`: it takes the pick or the axe it
    /// needs for the square. True when that used its move.
    // C: monmove.c m_digweapon_check
    pub fn m_digweapon_check(
        &mut self,
        mon: ActorId,
        c: Coord,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let rogue = self.is_rogue_level();
        let digs = |d| tunnels(d) && needspick(d);
        if rogue || !self.mdat(mon).is_some_and(digs) {
            return false;
        }
        let mw_tmp = self.arena.actors[mon].mon.mw;
        if self.mwelded(mw_tmp) {
            return false;
        }
        let wields = |skill| mw_tmp.is_some_and(|w| self.is_tool_of(w, skill));
        let tile = self.level.get_tile(c);
        let closed = closed_door(tile);
        if !closed && !self.may_dig(c) {
            return false;
        }
        let need = if closed {
            (!wields(Skill::PickAxe) || !wields(Skill::Axe)).then_some(NEED_PICK_OR_AXE)
        } else if self.is_tree(c) {
            (!wields(Skill::Axe)).then_some(NEED_AXE)
        } else if matches!(
            tile,
            Tile::Stone | Tile::Wall { .. } | Tile::DrawbridgeWall | Tile::SecretCorr
        ) {
            (!wields(Skill::PickAxe)).then_some(NEED_PICK_AXE)
        } else {
            None
        };
        if let Some(need) = need {
            self.arena.actors[mon].mon.weapon_check = need;
        }
        self.arena.actors[mon].mon.weapon_check >= NEED_PICK_AXE && self.mon_wield_item(mon, events)
    }

    /// Whether a friend of the hero has its wits together, and no Conflict:
    /// the start of `m_avoid_kicked_loc` and `m_avoid_soko_push_loc`.
    // C: monmove.c m_avoid_kicked_loc, m_avoid_soko_push_loc
    fn minds_the_hero(&self, mon: ActorId) -> bool {
        let m = &self.arena.actors[mon];
        (m.is_peaceful || m.tameness > 0) && !m.mon.mconf && !m.mon.mstun && !self.conflict()
    }

    /// C `m_avoid_kicked_loc(mon, nx, ny)`: a friend keeps off the square that
    /// the hero next to it has just kicked.
    // C: monmove.c m_avoid_kicked_loc
    pub fn m_avoid_kicked_loc(&self, mon: ActorId, c: Coord) -> bool {
        self.minds_the_hero(mon)
            && self.arena.actors[mon].mon.mcansee
            && self.kickedloc == Some(c)
            && dist2(c, self.hero_coord()) <= 2
    }

    /// C `m_avoid_soko_push_loc(mon, nx, ny)`: in Sokoban a friend keeps off
    /// the square behind a boulder that the hero may push.
    // C: monmove.c m_avoid_soko_push_loc
    pub fn m_avoid_soko_push_loc(&self, mon: ActorId, c: Coord) -> bool {
        let u = self.hero_coord();
        let between = |n: usize, u: usize| {
            let step = (u as i32 - n as i32).signum();
            (n as i32 + step) as usize
        };
        self.sokoban_rules()
            && self.minds_the_hero(mon)
            && dist2(c, u) == 4
            && self.sobj_at(
                K::BOULDER,
                Coord::new_unchecked(between(c.x, u.x), between(c.y, u.y)),
            )
    }

    /// C `can_hide_under_obj(obj)`: a monster can hide under `obj` and what
    /// lies below it: on the floor, not at a trap other than a pit, and not
    /// under fewer than ten coins.
    // C: monmove.c can_hide_under_obj
    pub fn can_hide_under_obj(&self, obj: ItemId) -> bool {
        let Some(ItemLocation::Floor(c)) = self.arena.items.get(obj).map(|o| &o.location) else {
            return false;
        };
        let pit = |t| matches!(t, TrapType::Pit | TrapType::SpikedPit);
        if self.trap_at(*c).is_some_and(|t| !pit(t)) {
            return false;
        }
        let pile = self.arena.items_at_floor(*c).into_iter();
        let mut coinquan = 0;
        for id in pile.skip_while(|id| *id != obj) {
            let otmp = &self.arena.items[id];
            if otmp.class != ItemClass::Coin {
                return true;
            }
            coinquan += otmp.quantity;
            if coinquan >= 10 {
                return true;
            }
        }
        false
    }
}
