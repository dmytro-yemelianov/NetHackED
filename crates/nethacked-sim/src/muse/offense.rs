//! A monster's offensive items (C muse.c `find_offensive`): the attack
//! wands and horns, the wands that fly, the potions it throws, the scroll of
//! earth and the camera; `offense_use.rs` uses them.

use std::sync::Arc;

use nethacked_arena::{ActorId, ItemId};
use nethacked_data::mondata::{
    amorphous, haseyes, hates_light, is_animal, mindless, nohands, noncorporeal, passes_walls,
    unsolid,
};
use nethacked_data::{ItemKindId as K, MonsterDef, WornMask};
use nethacked_types::{AttackType, BranchId, Coord, DamageType, BOLT_LIM};

use super::defensive::{MUSE_WAN_TELEPORTATION, MUSE_WAN_UNDEAD_TURNING};
use crate::mgear::species::attacktype;
use crate::monmove::isok;
use crate::monmove::lined::{
    M_SEEN_ACID, M_SEEN_COLD, M_SEEN_ELEC, M_SEEN_FIRE, M_SEEN_MAGR, M_SEEN_REFL, M_SEEN_SLEEP,
};
use crate::monmove::resist::dmgtype;
use crate::monmove::wants::can_blow;
use crate::props::accessible_at;
use crate::props::effects::dist2;
use crate::world::SimulationWorld;

// C's `MUSE_*` of the offensive items (muse.c:1272-1289);
// MUSE_WAN_UNDEAD_TURNING (20) is the defensive one's.
pub(super) const MUSE_WAN_DEATH: i32 = 1;
pub(super) const MUSE_WAN_SLEEP: i32 = 2;
pub(super) const MUSE_WAN_FIRE: i32 = 3;
pub(super) const MUSE_WAN_COLD: i32 = 4;
pub(super) const MUSE_WAN_LIGHTNING: i32 = 5;
pub(super) const MUSE_WAN_MAGIC_MISSILE: i32 = 6;
pub(super) const MUSE_WAN_STRIKING: i32 = 7;
// MUSE_SCR_FIRE (8): not modelled, C chooses it only under #if 0
pub(super) const MUSE_POT_PARALYSIS: i32 = 9;
pub(super) const MUSE_POT_BLINDNESS: i32 = 10;
pub(super) const MUSE_POT_CONFUSION: i32 = 11;
pub(super) const MUSE_FROST_HORN: i32 = 12;
pub(super) const MUSE_FIRE_HORN: i32 = 13;
pub(super) const MUSE_POT_ACID: i32 = 14;
// MUSE_WAN_TELEPORTATION (15) is the defensive one's too.
pub(super) const MUSE_POT_SLEEPING: i32 = 16;
pub(super) const MUSE_SCR_EARTH: i32 = 17;
pub(super) const MUSE_CAMERA: i32 = 18;

/// C `nomore(x)` of `find_offensive` (muse.c:1443): the object is done once
/// `x` is the choice (C's `continue`).
macro_rules! nomore {
    ($w:expr, $x:expr) => {
        if $w.attack.muse.has_offense == $x {
            return false;
        }
    };
}

impl SimulationWorld {
    /// C `find_offensive(mon)`: `mon` looks for an item to attack the hero
    /// with. True when it found one, in `attack.muse.offensive` and
    /// `.has_offense`. C's comment says the last viable item wins; C's
    /// `nomore` lets a later item replace the choice only by an earlier test.
    // not modelled: in_your_sanctuary (M5c)
    // C: muse.c find_offensive
    pub fn find_offensive(&mut self, mon: ActorId) -> bool {
        self.attack.muse.offensive = None;
        self.attack.muse.has_offense = 0;
        let rules = Arc::clone(&self.ruleset);
        let Some(mdat) = rules.monster_for_actor(&self.arena.actors[mon]) else {
            return false;
        };
        let peaceful = self.arena.actors[mon].is_peaceful;
        if peaceful || is_animal(mdat) || mindless(mdat) || nohands(mdat) {
            return false;
        }
        if self.plight.uswallow {
            return false;
        }
        let w = &self.worn;
        let gear = [
            w.uwep, w.uarmu, w.uarm, w.uarmh, w.uarms, w.uarmg, w.uarmc, w.uarmf,
        ];
        if dmgtype(mdat, DamageType::Heal) && gear.iter().all(Option::is_none) {
            return false;
        }
        if !self.lined_up(mon) {
            return false;
        }
        let mux = self.mux(mon);
        let reflection_skip = self.m_seenres(mon, M_SEEN_REFL) != 0 || self.monnear(mon, mux);
        let helmet = self.which_armor(mon, WornMask::W_ARMH);
        // this picks the last viable item rather than prioritizing choices
        for obj in self.minvent(mon) {
            if !reflection_skip && !self.offensive_ray(mon, mdat, obj) {
                continue;
            }
            if self.offensive_wand(mon, obj) {
                self.offensive_thrown(mon, mdat, obj, helmet);
            }
        }
        self.attack.muse.has_offense != 0
    }

    /// Sets C's `gm.m.offensive` and `has_offense`.
    fn set_offense(&mut self, obj: ItemId, kind: i32) {
        self.attack.muse.offensive = Some(obj);
        self.attack.muse.has_offense = kind;
    }

    /// `find_offensive`'s rays, for a monster that has not seen the hero
    /// reflect and is not next to her (muse.c:1450-1497); false for C's
    /// `continue`.
    // C: muse.c find_offensive
    fn offensive_ray(&mut self, mon: ActorId, mdat: &MonsterDef, obj: ItemId) -> bool {
        let o = self.otyp(obj);
        let spe = self.arena.items[obj].enchantment > 0;
        let is = |k: K| o == Some(k);
        let un = |w: &Self, mask: u32| w.m_seenres(mon, mask) == 0;
        let blow = can_blow(mdat);
        let awake = !self.hero_helpless(); // C gm.multi >= 0
        nomore!(self, MUSE_WAN_DEATH);
        if is(K::WAN_DEATH) && spe && un(self, M_SEEN_MAGR) {
            self.set_offense(obj, MUSE_WAN_DEATH);
        }
        nomore!(self, MUSE_WAN_SLEEP);
        if is(K::WAN_SLEEP) && spe && awake && un(self, M_SEEN_SLEEP) {
            self.set_offense(obj, MUSE_WAN_SLEEP);
        }
        nomore!(self, MUSE_WAN_FIRE);
        if is(K::WAN_FIRE) && spe && un(self, M_SEEN_FIRE) {
            self.set_offense(obj, MUSE_WAN_FIRE);
        }
        nomore!(self, MUSE_FIRE_HORN);
        if is(K::FIRE_HORN) && spe && blow && un(self, M_SEEN_FIRE) {
            self.set_offense(obj, MUSE_FIRE_HORN);
        }
        nomore!(self, MUSE_WAN_COLD);
        if is(K::WAN_COLD) && spe && un(self, M_SEEN_COLD) {
            self.set_offense(obj, MUSE_WAN_COLD);
        }
        nomore!(self, MUSE_FROST_HORN);
        if is(K::FROST_HORN) && spe && blow && un(self, M_SEEN_COLD) {
            self.set_offense(obj, MUSE_FROST_HORN);
        }
        nomore!(self, MUSE_WAN_LIGHTNING);
        if is(K::WAN_LIGHTNING) && spe && un(self, M_SEEN_ELEC) {
            self.set_offense(obj, MUSE_WAN_LIGHTNING);
        }
        nomore!(self, MUSE_WAN_MAGIC_MISSILE);
        if is(K::WAN_MAGIC_MISSILE) && spe && un(self, M_SEEN_MAGR) {
            self.set_offense(obj, MUSE_WAN_MAGIC_MISSILE);
        }
        true
    }

    /// `find_offensive`'s wands that fly (muse.c:1499-1521); false for C's
    /// `continue`.
    // C: muse.c find_offensive
    fn offensive_wand(&mut self, mon: ActorId, obj: ItemId) -> bool {
        let o = self.otyp(obj);
        let spe = self.arena.items[obj].enchantment > 0;
        let is = |k: K| o == Some(k);
        nomore!(self, MUSE_WAN_UNDEAD_TURNING);
        self.m_use_undead_turning(mon, obj);
        nomore!(self, MUSE_WAN_STRIKING);
        if is(K::WAN_STRIKING) && spe && self.m_seenres(mon, M_SEEN_MAGR) == 0 {
            self.set_offense(obj, MUSE_WAN_STRIKING);
        }
        nomore!(self, MUSE_WAN_TELEPORTATION);
        if is(K::WAN_TELEPORTATION) && spe && self.tele_hero_useful(mon) {
            self.set_offense(obj, MUSE_WAN_TELEPORTATION);
        }
        true
    }

    /// The rest of `find_offensive`'s tests of one object: the potions, the
    /// scroll of earth and the camera (muse.c:1522-1572); false for C's
    /// `continue`.
    // C: muse.c find_offensive
    fn offensive_thrown(
        &mut self,
        mon: ActorId,
        mdat: &MonsterDef,
        obj: ItemId,
        helmet: Option<ItemId>,
    ) -> bool {
        let o = self.otyp(obj);
        let spe = self.arena.items[obj].enchantment > 0;
        let is = |k: K| o == Some(k);
        let un = |w: &Self, mask: u32| w.m_seenres(mon, mask) == 0;
        let awake = !self.hero_helpless(); // C gm.multi >= 0
        nomore!(self, MUSE_POT_PARALYSIS);
        if is(K::POT_PARALYSIS) && awake {
            self.set_offense(obj, MUSE_POT_PARALYSIS);
        }
        nomore!(self, MUSE_POT_BLINDNESS);
        if is(K::POT_BLINDNESS) && !attacktype(mdat, AttackType::Gaze) {
            self.set_offense(obj, MUSE_POT_BLINDNESS);
        }
        nomore!(self, MUSE_POT_CONFUSION);
        if is(K::POT_CONFUSION) {
            self.set_offense(obj, MUSE_POT_CONFUSION);
        }
        nomore!(self, MUSE_POT_SLEEPING);
        if is(K::POT_SLEEPING) && un(self, M_SEEN_SLEEP) {
            self.set_offense(obj, MUSE_POT_SLEEPING);
        }
        nomore!(self, MUSE_POT_ACID);
        if is(K::POT_ACID) && un(self, M_SEEN_ACID) {
            self.set_offense(obj, MUSE_POT_ACID);
        }
        // we can safely put this scroll here since the locations that are in
        // a 1 square radius are a subset of the locations that are in wand or
        // throwing range (in other words, always lined_up())
        nomore!(self, MUSE_SCR_EARTH);
        if is(K::SCR_EARTH) && self.earth_useful(mon, mdat, helmet) {
            self.set_offense(obj, MUSE_SCR_EARTH);
        }
        nomore!(self, MUSE_CAMERA);
        if is(K::EXPENSIVE_CAMERA) && self.camera_useful(mon, spe) {
            self.set_offense(obj, MUSE_CAMERA);
        }
        // not modelled: MUSE_SCR_FIRE, which C has under #if 0
        true
    }

    /// `find_offensive`'s wand of teleportation (muse.c:1510-1520) past the
    /// wand and its charges: it moves a hero without teleport control to a
    /// more vulnerable spot.
    // C: muse.c find_offensive
    fn tele_hero_useful(&self, mon: ActorId) -> bool {
        let u = self.hero_coord();
        // don't give controlled hero a free teleport; same hack as
        // MUSE_WAN_TELEPORTATION_SELF
        !self.teleport_control()
            && self.tele_useful(mon)
            && (self.onscary(u, mon)
                || (self.hero_behind_chokepoint(mon) && self.mon_has_friends(mon))
                || self.mon_likes_objpile_at(mon, u)
                || self.stairway_at(u).is_some())
    }

    /// `find_offensive`'s scroll of earth (muse.c:1550-1561) past the
    /// scroll: the boulder will not hurt `mon` much, or one time in ten,
    /// with the hero next to where it sees.
    // not modelled: Is_rogue_level and Is_earthlevel (M6)
    // C: muse.c find_offensive
    fn earth_useful(&mut self, mon: ActorId, mdat: &MonsterDef, helmet: Option<ItemId>) -> bool {
        let m = &self.arena.actors[mon];
        let (at, mconf, mcansee) = (m.coord, m.mon.mconf, m.mon.mcansee);
        let safe = helmet.is_some_and(|h| self.hard_helmet(h))
            || mconf
            || amorphous(mdat)
            || passes_walls(mdat)
            || noncorporeal(mdat)
            || unsolid(mdat);
        let endgame = self.current_branch == BranchId::AstralPlane; // C In_endgame
        (safe || self.rn2(10) == 0)
            && dist2(at, self.mux(mon)) <= 2
            && mcansee
            && haseyes(mdat)
            && !endgame
    }

    /// `find_offensive`'s expensive camera (muse.c:1564-1571) past the
    /// camera: the flash blinds the hero or hurts her, close by, one time in
    /// six.
    // C: muse.c find_offensive
    fn camera_useful(&mut self, mon: ActorId, spe: bool) -> bool {
        let at = self.arena.actors[mon].coord;
        let hurts = self.youmonst_data().is_some_and(hates_light);
        ((!self.blind() && !self.resists_blnd_hero()) || hurts)
            && dist2(at, self.mux(mon)) <= 2
            && spe
            && self.rn2(6) == 0
    }

    /// C `m_use_undead_turning(mtmp, obj)`: a charged wand of undead turning
    /// is chosen when the hero carries a corpse in open inventory, or one
    /// lies in line from `mon` to her and up to 3 squares beyond.
    // C: muse.c m_use_undead_turning
    fn m_use_undead_turning(&mut self, mon: ActorId, obj: ItemId) {
        let m = &self.arena.actors[mon];
        let b = m.coord;
        let (dx, dy) = (
            (i32::from(m.mon.mux) - b.x as i32).signum(),
            (i32::from(m.mon.muy) - b.y as i32).signum(),
        );
        let u = self.hero_coord();
        let a = (u.x as i32 + dx * 3, u.y as i32 + dy * 3);
        let item = &self.arena.items[obj];
        if !(self.otyp(obj) == Some(K::WAN_UNDEAD_TURNING) && item.enchantment > 0) {
            return;
        }
        // C carrying(CORPSE): the hero's pack, not containers in it
        let carrying = self
            .invent()
            .into_iter()
            .any(|o| self.otyp(o) == Some(K::CORPSE));
        if carrying || self.linedup_callback(a, b, Self::linedup_chk_corpse) {
            self.set_offense(obj, MUSE_WAN_UNDEAD_TURNING);
        }
    }

    /// C `linedup_chk_corpse(x, y)`: a corpse lies at `c`.
    // C: muse.c linedup_chk_corpse
    fn linedup_chk_corpse(&self, c: Coord) -> bool {
        self.sobj_at(K::CORPSE, c)
    }

    /// C `linedup_callback(ax, ay, bx, by, fnc)`: from `b` toward `a`, in a
    /// straight line or a diagonal shorter than `BOLT_LIM`, `fnc` of each
    /// square up to `a`; true when one holds, false at a wall or a closed
    /// door. C leaves `a - b` in `gt.tbx`, `gt.tby`; no caller here reads it.
    // C: mthrowu.c linedup_callback
    pub(crate) fn linedup_callback(
        &self,
        a: (i32, i32),
        b: Coord,
        fnc: impl Fn(&Self, Coord) -> bool,
    ) -> bool {
        let (mut bx, mut by) = (b.x as i32, b.y as i32);
        let (tbx, tby) = (a.0 - bx, a.1 - by);
        // sometimes displacement makes a monster think that you're at its
        // own location; prevent it from throwing and zapping in that case
        if tbx == 0 && tby == 0 {
            return false;
        }
        // straight line, orthogonal to the map or diagonal
        let straight = tbx == 0 || tby == 0 || tbx.abs() == tby.abs();
        if straight && tbx.abs().max(tby.abs()) < BOLT_LIM {
            let (dx, dy) = (tbx.signum(), tby.signum());
            loop {
                // <bx,by> is guaranteed to eventually converge with <ax,ay>
                (bx, by) = (bx + dx, by + dy);
                // blocking_terrain's !isok
                let Some(c) = isok(bx, by) else {
                    return false;
                };
                if self.blocking_terrain(c) {
                    return false;
                }
                if fnc(self, c) {
                    return true;
                }
                if (bx, by) == a {
                    break;
                }
            }
        }
        false
    }

    /// C `hero_behind_chokepoint(mtmp)`: from `mon`'s point of view, both
    /// squares beside the one on its side of the hero are closed.
    // C: muse.c hero_behind_chokepoint
    fn hero_behind_chokepoint(&self, mon: ActorId) -> bool {
        let m = &self.arena.actors[mon];
        let (mux, muy) = (i32::from(m.mon.mux), i32::from(m.mon.muy));
        let dx = (m.coord.x as i32 - mux).signum();
        let dy = (m.coord.y as i32 - muy).signum();
        let (x, y) = (mux + dx, muy + dy);
        // C xytodir, DIR_LEFT2, DIR_RIGHT2 and dirtocoord: the direction
        // turned a quarter to the left and to the right; DIR_ERR, no
        // direction, turns to C's directions 5 and 1
        let (l, r) = if (dx, dy) == (0, 0) {
            ((1, 1), (-1, -1))
        } else {
            ((dy, -dx), (-dy, dx))
        };
        let closed = |(ox, oy): (i32, i32)| {
            isok(x + ox, y + oy).is_none_or(|c| !accessible_at(self.level.get_tile(c)))
        };
        closed(l) && closed(r)
    }

    /// C `mon_has_friends(mtmp)`: a hostile `mon` has another hostile next
    /// to it.
    // C: muse.c mon_has_friends
    fn mon_has_friends(&self, mon: ActorId) -> bool {
        let m = &self.arena.actors[mon];
        if m.tameness > 0 || m.is_peaceful {
            return false;
        }
        let (mx, my) = (m.coord.x as i32, m.coord.y as i32);
        for dx in -1..=1 {
            for dy in -1..=1 {
                let mon2 = isok(mx + dx, my + dy).and_then(|c| self.m_at(c));
                let Some(mon2) = mon2.filter(|m2| *m2 != mon) else {
                    continue;
                };
                let r = &self.arena.actors[mon2];
                if r.tameness == 0 && !r.is_peaceful {
                    return true;
                }
            }
        }
        false
    }

    /// C `mon_likes_objpile_at(mtmp, x, y)`: `mon` would take one of the
    /// top 3 objects at `c`, or there are at least 3.
    // C: muse.c mon_likes_objpile_at
    fn mon_likes_objpile_at(&self, mon: ActorId, c: Coord) -> bool {
        // C's !isok: `c` is the hero's square here
        let pile = self.arena.items_at_floor(c);
        if pile.is_empty() {
            return false;
        }
        // monster likes any of the top 3 items in the pile?
        let mut i = 0;
        for otmp in pile.into_iter().take(3) {
            if self.mon_would_take_item(mon, otmp) {
                return true;
            }
            i += 1;
        }
        // pile is larger than 3 stacks?
        i >= 3
    }
}
