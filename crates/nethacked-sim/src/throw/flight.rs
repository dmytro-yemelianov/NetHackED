//! A missile's flight: C `throwit`, its path (`bhit` for `THROWN_WEAPON`)
//! and the landing.

use nethacked_arena::{ActorId, HowLost, ItemId, ItemLocation};
use nethacked_data::{ItemKindId as K, Prop, WornMask};
use nethacked_i18n::Messages;
use nethacked_types::{Coord, DoorState, ItemClass, Skill, Tile, BOLT_LIM};

use super::Shot;
use crate::end::Killer;
use crate::events::GameEvent;
use crate::weapon::{ammo_and_launcher, is_ammo, weapon_type, WeaponObj};
use crate::world::{say, SimulationWorld};
use crate::Attr;

/// C `isok(x, y)`: a square on the map.
pub(crate) fn isok(x: isize, y: isize) -> Option<Coord> {
    if x >= 1 && y >= 0 {
        Coord::new(x as usize, y as usize)
    } else {
        None
    }
}

/// C `ZAP_POS(typ)` (rm.h): `typ >= POOL`, what a zap or a missile passes.
pub(crate) fn zap_pos(tile: &Tile) -> bool {
    !matches!(
        tile,
        Tile::Stone | Tile::Wall { .. } | Tile::SecretDoor { .. }
    )
}

/// C `closed_door(x, y)`.
pub(crate) fn closed_door(tile: &Tile) -> bool {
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
    /// Throw `obj` (out of the inventory) along `shot`, or into the engulfer
    /// the hero is inside. Not modelled: a steed's potion (M7), levitation's
    /// `hurtle` (M6), iron bars and webs on the path (M6), shade_miss (M7),
    /// `flooreffects` (M6), a shopkeeper's catch and shop costs (M5c),
    /// `container_impact_dmg` and light sources (M7).
    // C: dothrow.c throwit
    pub(crate) fn throwit(
        &mut self,
        obj: ItemId,
        wep_mask: WornMask,
        twoweap: bool,
        shot: &mut Shot,
        events: &mut Vec<GameEvent>,
    ) {
        self.check_shop_obj(obj, self.hero_coord(), false, events);
        let Some(wobj) = self.weapon_obj(obj) else {
            return;
        };
        let mut impaired = self.throw_impaired();
        let tethered = wobj.otyp == Some(K::AKLYS) && wep_mask.intersects(WornMask::W_WEP);
        let item = self.arena.items.get(obj);
        let greased = item.is_some_and(|i| i.obj.greased);
        let cursed = item.is_some_and(|i| i.buc == nethacked_types::Buc::Cursed);
        if (cursed || greased) && (shot.dx != 0 || shot.dy != 0) && self.rn2(7) == 0 {
            impaired |= self.throw_slips(&wobj, greased, shot, events);
        }
        self.little_stamina(&wobj, shot, events);
        shot.thrown = Some(obj);
        if let Some(item) = self.arena.items.get_mut(obj) {
            item.obj.how_lost = HowLost::Thrown;
        }
        shot.returning = tethered || wobj.otyp == Some(K::BOOMERANG);
        let mut mon = None;
        if let Some(m) = self.engulfer() {
            // not modelled: the heavy iron ball and its chain (M7)
            mon = Some(m);
            shot.bhitpos = self.arena.actors[m].coord;
            shot.returning = tethered;
        } else if shot.dz != 0 {
            self.throw_vertical(obj, wep_mask, twoweap, impaired, shot, events);
            return;
        } else if wobj.otyp == Some(K::BOOMERANG) {
            match self.boomhit(obj, shot, events) {
                Some(None) => {
                    self.exercise(Attr::Dex, true, events);
                    self.return_throw_to_inv(obj, wep_mask, twoweap, shot, events);
                    return;
                }
                Some(Some(m)) => mon = Some(m),
                None => {}
            }
            shot.returning = false;
        } else {
            let range = self.throw_range(&wobj, tethered, events);
            mon = self.bhit(obj, shot, range, events);
        }
        self.throwit_mon_hit(mon, obj, shot, events);
        if shot.thrown.is_none() {
            return;
        } else if self.plight.uswallow && !shot.returning {
            self.swallowit(obj, shot, events);
            return;
        }
        self.missile_lands(obj, twoweap, impaired, shot, events);
    }

    /// C `throwit_mon_hit(obj, mon)`: the missile hits `mon`. One that kills
    /// the engulfer the hero is inside goes with its belongings (C
    /// `gt.thrownobj`, mon.c xkilled).
    // C: dothrow.c throwit_mon_hit
    fn throwit_mon_hit(
        &mut self,
        mon: Option<ActorId>,
        obj: ItemId,
        shot: &mut Shot,
        events: &mut Vec<GameEvent>,
    ) {
        if let Some(mon) = mon {
            self.hot_pursuit(mon, events);
        }
        let Some(m) = mon else {
            return;
        };
        let inside = self.plight.uswallow && !shot.returning;
        self.attack.thrownobj = inside.then_some(obj);
        if self.thitmonst(m, obj, shot, events) {
            shot.thrown = None;
        }
        if inside && self.attack.thrownobj.take().is_none() {
            shot.thrown = None; // xkilled gave it to the engulfer
        }
    }

    /// C `swallowit(obj)`: the missile stays inside the engulfer.
    // C: dothrow.c swallowit
    fn swallowit(&mut self, obj: ItemId, shot: &mut Shot, events: &mut Vec<GameEvent>) {
        // not modelled: the heavy iron ball (M7)
        shot.thrown = None;
        if let Some(mon) = self.plight.ustuck {
            self.mpickobj(mon, obj, events);
        }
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

    /// A cursed or greased missile misfires or slips (dothrow.c:1526-1547): a
    /// random direction. A cursed one slips only if it is meant to be thrown.
    /// Returns whether it slipped.
    fn throw_slips(
        &mut self,
        wobj: &WeaponObj,
        greased: bool,
        shot: &mut Shot,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let uwep = self.uwep().and_then(|w| self.weapon_obj(w));
        let misfires = ammo_and_launcher(wobj, uwep.as_ref());
        let slips = greased || throwing_weapon(wobj);
        if misfires || slips {
            // Tobjnam (dothrow.c:1530, 1536) names it
            self.observe_for_name(wobj.id);
        }
        let name = self.obj_name(wobj.id);
        if misfires {
            say(
                events,
                &Messages::throw_slips(name.obj(), name.whose(), true, self.locale),
            );
        } else if slips {
            say(
                events,
                &Messages::throw_slips(name.obj(), name.whose(), false, self.locale),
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
        // a moment only: the number stays, as the object stays where it is
        let at = self.arena.items.get(wobj.id).map(|i| i.location.clone());
        if let Some(item) = self.arena.items.get_mut(wobj.id) {
            item.location = ItemLocation::CarriedBy(self.player_id);
        }
        let tier = self.hero_encumbrance();
        if let (Some(item), Some(at)) = (self.arena.items.get_mut(wobj.id), at) {
            item.location = at;
        }
        if tier > nethacked_core::inventory::EncumbranceTier::Burdened {
            let name = self.obj_name_observe(wobj.id);
            say(events, &Messages::little_stamina(name.obj(), self.locale));
            self.exercise(Attr::Con, false, events);
            (shot.dx, shot.dy, shot.dz) = (0, 0, 1);
        }
    }

    /// Up or down (dothrow.c throwit): a returning missile comes back
    /// from the ceiling, anything else goes up and falls, or hits the floor.
    fn throw_vertical(
        &mut self,
        obj: ItemId,
        wep_mask: WornMask,
        twoweap: bool,
        impaired: bool,
        shot: &mut Shot,
        events: &mut Vec<GameEvent>,
    ) {
        if shot.dz < 0 && shot.returning && !impaired {
            let name = self.obj_name_observe(obj);
            say(
                events,
                &Messages::ceiling_returns(name.obj(), name.whose(), self.locale),
            );
            self.return_throw_to_inv(obj, wep_mask, twoweap, shot, events);
        } else if shot.dz < 0 {
            // not modelled: Underwater (M7)
            let hitsroof = self.rn2(5) != 0;
            self.toss_up(obj, hitsroof, shot, events);
        } else {
            self.hitfloor(obj, true, events);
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
    /// missile `obj` reaches (`shot.bhitpos`) and the monster there, a
    /// rock skipping over water on the way.
    // C: zap.c bhit
    pub(super) fn bhit(
        &mut self,
        obj: ItemId,
        shot: &mut Shot,
        mut range: i32,
        events: &mut Vec<GameEvent>,
    ) -> Option<ActorId> {
        self.add_damage(self.hero_coord(), crate::shk::SHOP_DOOR_COST);
        self.pay_for_damage("destroy", false, events);
        let _ = self.shkcatch(obj, self.hero_coord(), events);
        shot.bhitpos = self.hero_coord();
        let mut skip = self.rock_skip(obj, range);
        while range > 0 {
            range -= 1;
            let x = shot.bhitpos.x as isize + shot.dx;
            let y = shot.bhitpos.y as isize + shot.dy;
            let Some(next) = isok(x, y) else {
                break;
            };
            shot.bhitpos = next;
            let mon = self.actor_at(next).filter(|m| *m != self.player_id);
            let mon = self.skip_rock(&mut skip, (obj, next, range), mon, events);
            if let Some(m) = mon {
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

    /// The end of `throwit`: a returning missile's catch, breaking, then the floor.
    fn missile_lands(
        &mut self,
        obj: ItemId,
        twoweap: bool,
        impaired: bool,
        shot: &mut Shot,
        events: &mut Vec<GameEvent>,
    ) {
        if shot.returning {
            if self.rn2(100) != 0 {
                if !impaired && self.rn2(100) != 0 {
                    let name = self.obj_name_observe(obj);
                    say(
                        events,
                        &Messages::missile_returns(name.obj(), name.whose(), true, self.locale),
                    );
                    self.catch_missile(obj, twoweap, events);
                } else {
                    self.missed_catch(obj, shot, events);
                }
                return;
            }
            let name = self.obj_name_observe(obj);
            say(
                events,
                &Messages::missile_returns(name.obj(), name.whose(), false, self.locale),
            );
            if self.plight.uswallow {
                self.swallowit(obj, shot, events);
                return;
            }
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
        self.stackobj(obj, events);
    }

    /// A wielded missile returns to the hand it left (dothrow.c:1718-1727).
    fn catch_missile(&mut self, obj: ItemId, twoweap: bool, events: &mut Vec<GameEvent>) {
        let obj = self.addinv(obj, events);
        self.encumber_msg(events);
        // addinv may have quivered it
        if self.uquiver() == Some(obj) {
            self.set_uquiver(None);
        }
        self.setuwep(Some(obj));
        self.set_twoweap(twoweap);
    }

    /// A returning missile not caught (dothrow.c:1730-1757).
    fn missed_catch(&mut self, obj: ItemId, shot: &mut Shot, events: &mut Vec<GameEvent>) {
        let mut dmg = self.rn2(2) as i32;
        // Tobjnam names it, except for "Something" when blind and no damage
        // (dothrow.c:1733-1742)
        if !(self.blind() && dmg == 0) {
            self.observe_for_name(obj);
        }
        let name = self.obj_name(obj);
        if dmg == 0 {
            let lev = self.levitation();
            say(
                events,
                &Messages::missed_catch(name.obj(), name.whose(), false, lev, self.locale),
            );
        } else {
            dmg += self.rnd(3) as i32;
            let lev = self.levitation();
            say(
                events,
                &Messages::missed_catch(name.obj(), name.whose(), true, lev, self.locale),
            );
            if self.half_physical_damage() {
                dmg = (dmg + 1) / 2;
            }
            // C killer_xname(obj), KILLED_BY (dothrow.c:1747): "an aklys"
            let killer = self.killer_xname_observe(obj);
            self.losehp(dmg, Killer::by(killer), events);
        }
        if self.plight.uswallow {
            self.swallowit(obj, shot, events);
            return;
        }
        self.dropy(obj, events);
    }

    /// C `return_throw_to_inv`: the missile back in the pack, in the slot it
    /// left, or back in the stack it was split from. It merges with no other.
    // C: dothrow.c return_throw_to_inv
    pub(crate) fn return_throw_to_inv(
        &mut self,
        obj: ItemId,
        wep_mask: WornMask,
        twoweap: bool,
        shot: &Shot,
        events: &mut Vec<GameEvent>,
    ) {
        if self.undo_split(obj, shot, events) {
            self.encumber_msg(events);
            return;
        }
        let obj = self.addinv_nomerge(obj, events);
        self.arena.items[obj].obj.nomerge = false;
        // in case addinv() autoquivered
        let wep = WornMask::W_WEP | WornMask::W_SWAPWEP;
        let quivered = self.uquiver() == Some(obj);
        if quivered && (self.owornmask(obj) | wep_mask).intersects(wep) {
            self.set_uquiver(None);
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

    /// Undoes the volley's last split if `obj` is a half of it and the pack
    /// has the other, so that it cannot merge with some other stack. Whether it did.
    // C: dothrow.c return_throw_to_inv
    fn undo_split(&mut self, obj: ItemId, shot: &Shot, events: &mut Vec<GameEvent>) -> bool {
        let Some((child, parent)) = shot.split else {
            return false;
        };
        let other = if obj == child { parent } else { child };
        (obj == child || obj == parent)
            && self.invent().contains(&other)
            && self.unsplitobj(child, parent, events)
    }

    /// C `place_object(obj, x, y)`.
    pub(crate) fn place_object(&mut self, obj: ItemId, at: Coord) {
        self.arena.set_location(obj, ItemLocation::Floor(at));
    }
}
