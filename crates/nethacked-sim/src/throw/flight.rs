//! A missile's flight: C `throwit`, its path (`bhit` for `THROWN_WEAPON`),
//! the boomerang's (`boomhit`) and the landing.

use nethacked_arena::{ActorId, ItemId, ItemLocation};
use nethacked_data::{ItemKindId as K, Prop, WornMask};
use nethacked_i18n::Messages;
use nethacked_types::{Coord, DoorState, ItemClass, Skill, Tile};

use super::Shot;
use crate::end::Killer;
use crate::events::GameEvent;
use crate::weapon::{ammo_and_launcher, is_ammo, weapon_type, WeaponObj};
use crate::world::{say, SimulationWorld};
use crate::Attr;

/// C `BOLT_LIM`.
const BOLT_LIM: i32 = 8;

/// C `isok(x, y)`: a square on the map.
fn isok(x: isize, y: isize) -> Option<Coord> {
    if x >= 1 && y >= 0 {
        Coord::new(x as usize, y as usize)
    } else {
        None
    }
}

/// C `ZAP_POS(typ)`: a missile can pass.
fn zap_pos(tile: &Tile) -> bool {
    !matches!(
        tile,
        Tile::Stone | Tile::Wall { .. } | Tile::SecretDoor { .. }
    )
}

/// C `closed_door(x, y)`.
fn closed_door(tile: &Tile) -> bool {
    matches!(
        tile,
        Tile::Door {
            state: DoorState::Closed | DoorState::Locked,
            ..
        }
    )
}

/// C `IS_SOFT(typ)`: pools, moats and a raised drawbridge's water, where
/// nothing breaks (air and clouds are not engine terrain).
pub(crate) fn is_soft(tile: &Tile) -> bool {
    matches!(
        tile,
        Tile::Moat | Tile::Pool { frozen: false } | Tile::Drawbridge { open: false }
    )
}

/// C `throwing_weapon(obj)` (dothrow.c:1432): missiles, spears, piercing
/// blades that are not swords (daggers and knives but the athame, scalpel
/// and worm tooth, objects.h `oc_dir`), the war hammer and the aklys.
pub(crate) fn throwing_weapon(obj: &WeaponObj) -> bool {
    let missile = crate::weapon::is_missile(obj.class, obj.skill);
    let spear = obj.class == ItemClass::Weapon && obj.skill == Some((Skill::Spear, false));
    let pierce_blade = obj.class == ItemClass::Weapon
        && matches!(obj.skill, Some((Skill::Dagger | Skill::Knife, false)))
        && !matches!(obj.otyp, Some(K::ATHAME | K::SCALPEL | K::WORM_TOOTH));
    missile || spear || pierce_blade || matches!(obj.otyp, Some(K::WAR_HAMMER | K::AKLYS))
}

impl SimulationWorld {
    /// Throw `obj` (out of the inventory) along `shot`. Not modelled: an
    /// engulfer (`u.uswallow`, M5), a steed's potion (M7), levitation's
    /// `hurtle` (M6), iron bars, webs and shade_miss on the path (M5),
    /// `flooreffects` (M4), a shopkeeper's catch and shop costs (M5),
    /// `container_impact_dmg`, `stackobj` and light sources.
    // C: dothrow.c throwit
    pub(crate) fn throwit(
        &mut self,
        obj: ItemId,
        wep_mask: WornMask,
        twoweap: bool,
        shot: &mut Shot,
        events: &mut Vec<GameEvent>,
    ) {
        let Some(wobj) = self.weapon_obj(obj) else {
            return;
        };
        let mut impaired = self.throw_impaired();
        let tethered = wobj.otyp == Some(K::AKLYS) && wep_mask.intersects(WornMask::W_WEP);
        let cursed = self
            .arena
            .items
            .get(obj)
            .is_some_and(|i| i.buc == nethacked_types::Buc::Cursed);
        // not modelled: greased objects (M4)
        if cursed && (shot.dx != 0 || shot.dy != 0) && self.rn2(7) == 0 {
            impaired |= self.throw_slips(&wobj, shot, events);
        }
        self.little_stamina(&wobj, shot, events);
        shot.thrown = Some(obj);
        shot.returning = tethered || wobj.otyp == Some(K::BOOMERANG);
        let mut mon = None;
        if shot.dz != 0 {
            if shot.dz < 0 && shot.returning && !impaired {
                let name = self.obj_name(obj);
                say(events, &Messages::ceiling_returns(name.obj(), self.locale));
                self.return_throw_to_inv(obj, wep_mask, twoweap, events);
            } else if shot.dz < 0 {
                // not modelled: Underwater (M7)
                let hitsroof = self.rn2(5) != 0;
                self.toss_up(obj, hitsroof, shot, events);
            } else {
                self.hitfloor(obj, true, events);
            }
            return;
        } else if wobj.otyp == Some(K::BOOMERANG) {
            match self.boomhit(obj, shot, events) {
                Some(None) => {
                    self.exercise(Attr::Dex, true, events);
                    self.return_throw_to_inv(obj, wep_mask, twoweap, events);
                    return;
                }
                Some(Some(m)) => mon = Some(m),
                None => {}
            }
            shot.returning = false;
        } else {
            let range = self.throw_range(&wobj, tethered, events);
            mon = self.bhit(shot, range);
        }
        // C throwit_mon_hit
        if let Some(m) = mon {
            if self.thitmonst(m, obj, shot, events) {
                shot.thrown = None;
            }
        }
        if shot.thrown.is_none() {
            return;
        }
        self.missile_lands(obj, wep_mask, twoweap, impaired, shot, events);
    }

    /// C `Confusion || Stunned || Blind || Hallucination || Fumbling`.
    fn throw_impaired(&self) -> bool {
        let t = &self.hero.afflictions.transient;
        let fumbling = self.uprop(Prop::Fumbling);
        t.confused > 0
            || t.stunned > 0
            || self.blind()
            || self.hallucination()
            || fumbling.intrinsic != 0
            || fumbling.extrinsic != 0
    }

    /// A cursed missile slips or misfires (dothrow.c:1526-1547): a random
    /// direction. Returns whether it slipped.
    fn throw_slips(
        &mut self,
        wobj: &WeaponObj,
        shot: &mut Shot,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let uwep = self.uwep().and_then(|w| self.weapon_obj(w));
        let name = self.obj_name(wobj.id);
        if ammo_and_launcher(wobj, uwep.as_ref()) {
            say(
                events,
                &Messages::throw_slips(name.obj(), true, self.locale),
            );
        } else if throwing_weapon(wobj) {
            say(
                events,
                &Messages::throw_slips(name.obj(), false, self.locale),
            );
        } else {
            return false;
        }
        shot.dx = self.rn2(3) as isize - 1;
        shot.dy = self.rn2(3) as isize - 1;
        if shot.dx == 0 && shot.dy == 0 {
            shot.dz = 1;
        }
        true
    }

    /// A weak hero burdened by the missile drops it (dothrow.c:1550-1560).
    fn little_stamina(&mut self, wobj: &WeaponObj, shot: &mut Shot, events: &mut Vec<GameEvent>) {
        let Some(p) = self.arena.actors.get(self.player_id) else {
            return;
        };
        let weak = p.hp < 10 && p.hp != p.max_hp && wobj.owt > p.hp * 2;
        if !(weak && (shot.dx != 0 || shot.dy != 0 || shot.dz < 1)) {
            return;
        }
        // C calc_capacity(obj->owt): the load with the missile still held
        let at = self.arena.items.get(wobj.id).map(|i| i.location.clone());
        if let Some(item) = self.arena.items.get_mut(wobj.id) {
            item.location = ItemLocation::CarriedBy(self.player_id);
        }
        let tier = self.hero_encumbrance();
        if let (Some(item), Some(at)) = (self.arena.items.get_mut(wobj.id), at) {
            item.location = at;
        }
        if tier > nethacked_core::inventory::EncumbranceTier::Burdened {
            let name = self.obj_name(wobj.id);
            say(events, &Messages::little_stamina(name.obj(), self.locale));
            self.exercise(Attr::Con, false, events);
            (shot.dx, shot.dy, shot.dz) = (0, 0, 1);
        }
    }

    /// The missile's range (dothrow.c:1614-1672). Not modelled: the heavy
    /// iron ball, a boulder and Mjollnir (M6, M7), levitation (M6).
    fn throw_range(
        &mut self,
        wobj: &WeaponObj,
        tethered: bool,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        let uwep = self.uwep().and_then(|w| self.weapon_obj(w));
        let launched = ammo_and_launcher(wobj, uwep.as_ref());
        let crossbowing = launched && weapon_type(uwep.as_ref()) == Some(Skill::Crossbow);
        let urange = if crossbowing { 18 } else { self.acurrstr() } / 2;
        let mut range = (urange - (wobj.owt / 40) as i32).max(1);
        if is_ammo(wobj.class, wobj.skill) {
            if launched {
                range = if crossbowing { BOLT_LIM } else { range + 1 };
            } else if wobj.class != ItemClass::Gem {
                range /= 2;
                // C skill_name(weapon_type(obj)), weapon_descr(obj)
                let (launcher, descr) = match wobj.skill {
                    Some((Skill::Bow, _)) => ("bow", "arrow"),
                    Some((Skill::Crossbow, _)) => ("crossbow", "bolt"),
                    _ => ("sling", "weapon"),
                };
                let line = Messages::throw_by_hand(launcher, descr, self.locale);
                say(events, &line);
            }
        }
        if tethered {
            // C isqrt(AKLYS_LIM * AKLYS_LIM)
            range = range.min(BOLT_LIM / 2);
        }
        range
    }

    /// C `bhit(u.dx, u.dy, range, THROWN_WEAPON, ...)`: the square the
    /// missile reaches (`shot.bhitpos`) and the monster there.
    // C: zap.c bhit
    fn bhit(&mut self, shot: &mut Shot, range: i32) -> Option<ActorId> {
        shot.bhitpos = self.hero_coord();
        for _ in 0..range.max(0) {
            let x = shot.bhitpos.x as isize + shot.dx;
            let y = shot.bhitpos.y as isize + shot.dy;
            let Some(next) = isok(x, y) else {
                break;
            };
            shot.bhitpos = next;
            if let Some(m) = self.actor_at(next).filter(|m| *m != self.player_id) {
                return Some(m);
            }
            let tile = self.level.get_tile(next);
            if !zap_pos(tile) || closed_door(tile) {
                let back = isok(x - shot.dx, y - shot.dy);
                shot.bhitpos = back.unwrap_or(next);
                break;
            }
        }
        None
    }

    /// The end of `throwit`: a returning missile's catch, breaking, then
    /// the floor.
    fn missile_lands(
        &mut self,
        obj: ItemId,
        wep_mask: WornMask,
        twoweap: bool,
        impaired: bool,
        shot: &mut Shot,
        events: &mut Vec<GameEvent>,
    ) {
        if shot.returning {
            if self.rn2(100) != 0 {
                if !impaired && self.rn2(100) != 0 {
                    let name = self.obj_name(obj);
                    say(
                        events,
                        &Messages::missile_returns(name.obj(), true, self.locale),
                    );
                    self.return_throw_to_inv(obj, wep_mask, twoweap, events);
                } else {
                    self.missed_catch(obj, events);
                }
                return;
            }
            let name = self.obj_name(obj);
            say(
                events,
                &Messages::missile_returns(name.obj(), false, self.locale),
            );
        }
        let at = shot.bhitpos;
        let soft = is_soft(self.level.get_tile(at));
        if !soft && self.breaktest(obj) {
            self.breakmsg(obj, true, events);
            self.breakobj(obj, at, true, true, events);
            return;
        }
        if soft {
            let heavy = self.arena.items.get(obj).is_some_and(|i| i.weight > 9);
            say(events, Messages::splash_or_plop(heavy, self.locale));
        }
        shot.thrown = None;
        self.place_object(obj, at);
    }

    /// A returning missile not caught (dothrow.c:1730-1757).
    fn missed_catch(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        let mut dmg = self.rn2(2) as i32;
        let name = self.obj_name(obj);
        if dmg == 0 {
            let lev = self.levitation();
            say(
                events,
                &Messages::missed_catch(name.obj(), false, lev, self.locale),
            );
        } else {
            dmg += self.rnd(3) as i32;
            let lev = self.levitation();
            say(
                events,
                &Messages::missed_catch(name.obj(), true, lev, self.locale),
            );
            if self.half_physical_damage() {
                dmg = (dmg + 1) / 2;
            }
            // C killer_xname(obj), KILLED_BY: "an aklys"
            let killer = self
                .arena
                .items
                .get(obj)
                .map(|i| i.name.clone())
                .unwrap_or_default();
            self.losehp(dmg, Killer::an(killer), events);
        }
        let here = self.hero_coord();
        self.place_object(obj, here);
    }

    /// C `return_throw_to_inv`: the missile back in the pack, in the slot
    /// it left. Not modelled: `unsplitobj` (the engine does not merge
    /// stacks, M4).
    // C: dothrow.c return_throw_to_inv
    pub(crate) fn return_throw_to_inv(
        &mut self,
        obj: ItemId,
        wep_mask: WornMask,
        twoweap: bool,
        events: &mut Vec<GameEvent>,
    ) {
        if let Some(item) = self.arena.items.get_mut(obj) {
            item.location = ItemLocation::CarriedBy(self.player_id);
        }
        if wep_mask.intersects(WornMask::W_WEP) && self.uwep().is_none() {
            self.setuwep(Some(obj));
        } else if wep_mask.intersects(WornMask::W_SWAPWEP) && self.uswapwep().is_none() {
            self.set_uswapwep(Some(obj));
        } else if wep_mask.intersects(WornMask::W_QUIVER) && self.uquiver().is_none() {
            self.set_uquiver(Some(obj));
        }
        if twoweap && !self.worn().twoweap() {
            self.set_twoweap(true);
        }
        self.encumber_msg(events);
    }

    /// C `place_object(obj, x, y)`.
    pub(crate) fn place_object(&mut self, obj: ItemId, at: Coord) {
        if let Some(item) = self.arena.items.get_mut(obj) {
            item.location = ItemLocation::Floor(at);
        }
    }

    /// The boomerang's curved path: `Some(None)` when the hero catches it,
    /// `Some(Some(mon))` for the monster it stops at, `None` when it falls.
    /// Not modelled: the left-handed hero's clockwise path (handedness),
    /// sinks.
    // C: zap.c boomhit
    fn boomhit(
        &mut self,
        obj: ItemId,
        shot: &mut Shot,
        events: &mut Vec<GameEvent>,
    ) -> Option<Option<ActorId>> {
        const XDIR: [isize; 8] = [-1, -1, 0, 1, 1, 1, 0, -1];
        const YDIR: [isize; 8] = [0, -1, -1, -1, 0, 1, 1, 1];
        let spe = self
            .arena
            .items
            .get(obj)
            .map_or(0, |i| i32::from(i.enchantment));
        let mut nhits = (spe + 1).max(1);
        shot.bhitpos = self.hero_coord();
        let mut i = (0..8)
            .find(|&k| XDIR[k] == shot.dx && YDIR[k] == shot.dy)
            .unwrap_or(0) as isize;
        // URIGHTY: counterclockwise
        for ct in 0..10 {
            i = i.rem_euclid(8);
            let (dx, dy) = (XDIR[i as usize], YDIR[i as usize]);
            let x = shot.bhitpos.x as isize + dx;
            let y = shot.bhitpos.y as isize + dy;
            let Some(next) = isok(x, y) else {
                break;
            };
            shot.bhitpos = next;
            if let Some(m) = self.actor_at(next).filter(|m| *m != self.player_id) {
                // not modelled: m_respond (a shrieker's shriek, M5)
                let was = nhits;
                nhits -= 1;
                if was < 0 {
                    return Some(Some(m));
                }
                if self.thitmonst(m, obj, shot, events) {
                    shot.thrown = None;
                }
                if shot.thrown.is_none() {
                    break;
                }
            }
            let tile = self.level.get_tile(next);
            if !zap_pos(tile) || closed_door(tile) {
                shot.bhitpos = isok(x - dx, y - dy).unwrap_or(next);
                break;
            }
            if next == self.hero_coord() {
                let fumbling = self.uprop(Prop::Fumbling);
                let fumbles = fumbling.intrinsic != 0 || fumbling.extrinsic != 0;
                if fumbles || self.rn2(20) as i32 >= self.acurr(Attr::Dex) {
                    self.boomerang_hits_hero(obj, spe, shot, events);
                    break;
                }
                say(events, Messages::boomerang_line(true, self.locale));
                return Some(None);
            }
            if ct % 5 != 0 {
                i -= 1; // C DIR_LEFT
            }
        }
        None
    }

    /// C `thitu(10 + obj->spe, dmgval(obj, &youmonst), &obj, "boomerang")`
    /// from `boomhit`, then `endmultishot(TRUE)`.
    fn boomerang_hits_hero(
        &mut self,
        obj: ItemId,
        spe: i32,
        shot: &mut Shot,
        events: &mut Vec<GameEvent>,
    ) {
        let Some(wobj) = self.weapon_obj(obj) else {
            return;
        };
        let me = self.hero_target();
        let dam = self.dmgval(&wobj, &me);
        let dam = if self.half_physical_damage() {
            (dam + 1) / 2
        } else {
            dam
        };
        // C thitu (mthrowu.c:75): u.uac + tlev <= rnd(20) misses
        let ac = self.arena.actors.get(self.player_id).map_or(10, |p| p.ac);
        let tlev = 10 + spe;
        let dieroll = self.rnd(20) as i32;
        if ac + tlev <= dieroll {
            let close = ac + tlev > dieroll - 2;
            say(
                events,
                &Messages::thitu_miss("a boomerang", close, self.locale),
            );
        } else {
            say(
                events,
                &Messages::thitu_hit("a boomerang", dam, self.locale),
            );
            self.losehp(dam, Killer::an("boomerang"), events);
        }
        self.endmultishot(shot, true, events);
    }
}
