//! A missile's flight: C `throwit`, its path (`bhit` for `THROWN_WEAPON`)
//! and the landing.

use nethacked_arena::{ActorId, HowLost, ItemId};
use nethacked_data::{ItemKindId as K, Prop, WornMask};
use nethacked_i18n::Messages;
use nethacked_types::{Coord, DoorState, ItemClass, Skill, Tile};

use super::drawn::FlightDraw;
use super::Shot;
use crate::end::Killer;
use crate::events::GameEvent;
use crate::potion::POTHIT_HERO_THROW;
use crate::weapon::{ammo_and_launcher, WeaponObj};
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
    tile.zap_pos()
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

/// C `IS_SOFT(typ)`: air, clouds, pools, moats and a raised drawbridge's
/// water, where nothing breaks.
pub(crate) fn is_soft(tile: &Tile) -> bool {
    tile.is_pool() || tile.is_air()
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
    /// the hero is inside.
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
        let item = self.arena.items.get(obj);
        let greased = item.is_some_and(|i| i.obj.greased);
        let cursed = item.is_some_and(|i| i.buc == nethacked_types::Buc::Cursed);
        if (cursed || greased) && (shot.dx != 0 || shot.dy != 0) && self.rn2(7) == 0 {
            impaired |= self.throw_slips(&wobj, greased, shot, events);
        }
        self.little_stamina(&wobj, shot, events);
        self.mark_thrown(obj, shot);
        shot.returning = self.auto_return(obj, wep_mask);
        let mut mon = None;
        if let Some(m) = self.engulfer() {
            self.thrown_inside(obj, m, shot);
            mon = Some(m);
        } else if shot.dz != 0 {
            self.throw_vertical(obj, wep_mask, twoweap, impaired, shot, events);
            return;
        } else if wobj.otyp == Some(K::BOOMERANG) && !self.plight.uinwater {
            self.throw_recoil(shot, 1, events);
            match self.boomhit(obj, shot, events) {
                Some(None) => {
                    self.exercise(Attr::Dex, true, events);
                    self.return_throw_to_inv(obj, wep_mask, twoweap, shot, events);
                    shot.throwit_return(true);
                    return;
                }
                Some(Some(m)) => mon = Some(m),
                None => {}
            }
            shot.returning = false;
        } else {
            let (range, urange) = self.throw_range(&wobj, tethered, events);
            mon = self.bhit(obj, shot, (range, tethered), events);
            self.throw_recoil(shot, urange, events); // after bhit, for the hero's place
        }
        self.throwit_mon_hit(mon, obj, shot, events);
        if shot.thrown.is_none() {
            shot.throwit_return(true); // alert shk caught it
            return;
        } else if self.plight.uswallow && !shot.returning {
            self.swallowit(obj, shot, events);
            return;
        }
        self.missile_lands(obj, mon, twoweap, impaired, shot, events);
        shot.throwit_return(false);
    }

    /// dothrow.c:1562-1563: `gt.thrownobj = obj`, lost by throwing
    /// (`LOST_THROWN`).
    // C: part of `throwit` (dothrow.c)
    fn mark_thrown(&mut self, obj: ItemId, shot: &mut Shot) {
        shot.thrown = Some(obj);
        if let Some(item) = self.arena.items.get_mut(obj) {
            item.obj.how_lost = HowLost::Thrown;
        }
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
        let Some(m) = mon.filter(|_| shot.thrown.is_some()) else {
            return;
        };
        self.snuff_candle(obj, events);
        let inside = self.plight.uswallow && !shot.returning;
        self.attack.thrownobj = inside.then_some(obj);
        if self.thitmonst(m, obj, shot, events) {
            shot.thrown = None;
        }
        self.shk_struck_outside(shot.bhitpos, events);
        if inside && self.attack.thrownobj.take().is_none() {
            shot.thrown = None; // xkilled gave it to the engulfer
        }
    }

    /// C `swallowit(obj)`: the missile stays inside the engulfer.
    // C: dothrow.c swallowit
    fn swallowit(&mut self, obj: ItemId, shot: &mut Shot, events: &mut Vec<GameEvent>) {
        shot.thrown = None;
        let own_ball = self.worn.uball == Some(obj);
        if let Some(mon) = self.plight.ustuck.filter(|_| !own_ball) {
            self.mpickobj(mon, obj, events);
        }
    }

    /// C `Confusion || Stunned || Blind || Hallucination || Fumbling`.
    fn throw_impaired(&self) -> bool {
        let fumbling = self.uprop(Prop::Fumbling);
        self.confusion()
            || self.stunned()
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
        let tier = self.calc_capacity(i64::from(wobj.owt));
        if tier > nethacked_core::inventory::EncumbranceTier::Burdened {
            let name = self.obj_name_observe(wobj.id);
            say(events, &Messages::little_stamina(name.obj(), self.locale));
            self.exercise(Attr::Con, false, events);
            (shot.dx, shot.dy, shot.dz) = (0, 0, 1);
        }
    }

    /// C `AutoReturn(o, wmsk)`: the wielded aklys, a Valkyrie's wielded
    /// Mjollnir (whose strength the caller checks) and any boomerang.
    // C: dothrow.c AutoReturn
    pub(super) fn auto_return(&self, obj: ItemId, wmsk: WornMask) -> bool {
        let otyp = self.otyp(obj);
        let mjollnir = self.is_art(Some(obj), "ART_MJOLLNIR")
            && self.role_is(nethacked_data::RoleId::Valkyrie);
        (wmsk.intersects(WornMask::W_WEP) && (otyp == Some(K::AKLYS) || mjollnir))
            || otyp == Some(K::BOOMERANG)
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
            let hitsroof = self.rn2(5) != 0 && !self.plight.uinwater;
            self.toss_up(obj, hitsroof, shot, events);
        } else if let Some(steed) = self.steed_under_potion(obj) {
            // alternative to prayer or wand of opening/spell of knock for
            // dealing with a cursed saddle: throw holy water down
            self.potionhit(steed, obj, POTHIT_HERO_THROW, events);
        } else {
            self.hitfloor(obj, true, events);
        }
    }

    /// `throwit`'s steed, which a potion that is thrown down hits, five times
    /// of six.
    // C: dothrow.c throwit
    fn steed_under_potion(&mut self, obj: ItemId) -> Option<ActorId> {
        let steed = self.hero.mount.as_ref()?.steed_id;
        let potion = self.arena.items[obj].class == ItemClass::Potion;
        (potion && self.rn2(6) != 0).then_some(steed)
    }

    /// C `bhit(u.dx, u.dy, range, THROWN_WEAPON, ...)`, or
    /// `THROWN_TETHERED_WEAPON`: the square the missile `obj` reaches
    /// (`shot.bhitpos`) and the monster there, its way drawn.
    // C: zap.c bhit
    pub(super) fn bhit(
        &mut self,
        obj: ItemId,
        shot: &mut Shot,
        (range, tethered): (i32, bool),
        events: &mut Vec<GameEvent>,
    ) -> Option<ActorId> {
        let mut draw = self.flight_draw(obj, tethered, events);
        let met = self.bhit_walk(obj, shot, range, &mut draw, events);
        draw.end(events);
        self.transient_light_cleanup(events);
        met
    }

    /// `bhit`'s loop, a rock skipping over water on the way.
    // C: zap.c bhit
    fn bhit_walk(
        &mut self,
        obj: ItemId,
        shot: &mut Shot,
        mut range: i32,
        draw: &mut FlightDraw,
        events: &mut Vec<GameEvent>,
    ) -> Option<ActorId> {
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
            if let Some(m) = self.shkcatch_pick(obj, next, events) {
                shot.thrown = None; // alert shk caught it
                return Some(m);
            }
            self.shines_in_flight(obj, next, events);
            if self.bars_stop(obj, shot, events) {
                break;
            }
            let mon = self.actor_at(next).filter(|m| *m != self.player_id);
            let mon = self.skip_rock(&mut skip, (obj, next, range), mon, events);
            let mon = mon.filter(|&m| !self.flies_past(m, obj, next, events));
            if mon.is_some() {
                return mon;
            }
            let tile = self.level.get_tile(next);
            let sink = matches!(tile, Tile::Sink { .. });
            if !zap_pos(tile) || closed_door(tile) {
                let back = isok(x - shot.dx, y - shot.dy);
                shot.bhitpos = back.unwrap_or(next);
                break;
            }
            self.draw_flight_at(draw, next);
            if sink {
                break; // physical objects fall onto sink
            }
            range = self.ball_range(obj, shot, range, events);
        }
        None
    }

    /// `bhit`: a lit object lights the squares it passes.
    // C: part of `bhit` (zap.c)
    pub(super) fn shines_in_flight(&mut self, obj: ItemId, at: Coord, events: &mut Vec<GameEvent>) {
        if self.arena.items[obj].obj.lamplit && !self.blind() {
            self.show_transient_light(Some(obj), at, events);
        }
    }

    /// `throwit`: the missile returns to her hand (`caught`), or fails to.
    // C: dothrow.c throwit
    fn says_returns(&mut self, obj: ItemId, caught: bool, events: &mut Vec<GameEvent>) {
        let name = self.obj_name_observe(obj);
        let line = Messages::missile_returns(name.obj(), name.whose(), caught, self.locale);
        say(events, &line);
    }

    /// The end of `throwit`: a returning missile's catch, breaking, the floor.
    fn missile_lands(
        &mut self,
        obj: ItemId,
        mon: Option<ActorId>,
        twoweap: bool,
        impaired: bool,
        shot: &mut Shot,
        events: &mut Vec<GameEvent>,
    ) {
        if shot.returning {
            if self.rn2(100) != 0 {
                self.sho_obj_return_to_u(obj, shot, events);
                if !impaired && self.rn2(100) != 0 {
                    self.says_returns(obj, true, events);
                    self.catch_missile(obj, twoweap, events);
                } else {
                    self.missed_catch(obj, shot, events);
                }
                return;
            }
            self.says_returns(obj, false, events);
            if self.plight.uswallow {
                self.swallowit(obj, shot, events);
                return;
            }
        }
        let at = shot.bhitpos;
        let soft = is_soft(self.level.get_tile(at));
        // venom breaks even where the ground is soft
        let venom = self.arena.items[obj].class == ItemClass::Venom;
        if (!soft && self.breaktest(obj)) || venom {
            // not modelled: tmp_at of the square it breaks on, where its flight ended (M8)
            self.breakmsg(obj, self.cansee(at), events);
            // where C's erode_obj looks for armor that cracks
            let bhitpos = self.attack.bhitpos.replace(at);
            let gone = self.breakobj(obj, at, true, true, events);
            self.attack.bhitpos = bhitpos;
            if gone {
                return;
            }
        }
        self.splash_of_landing(obj, at, events);
        if self.flooreffects(obj, at, "fall", events) {
            shot.thrown = None;
            return;
        }
        self.obj_no_longer_held(obj, events);
        shot.thrown = None;
        if self.snatched_or_shipped(mon, obj, at, events) {
            return;
        }
        self.place_object_with(obj, at, events);
        if !soft {
            // where the throw began, not where it lands
            self.container_impact_dmg(obj, self.hero_coord(), events);
            self.impact_disturbs_zombies(obj, true);
        }
        self.missile_rests(obj, at, (shot.dx, shot.dy), events);
    }

    /// The end of `throwit`: the missile lies on the square `at`.
    // C: dothrow.c throwit
    fn missile_rests(
        &mut self,
        obj: ItemId,
        at: Coord,
        dir: (isize, isize),
        events: &mut Vec<GameEvent>,
    ) {
        let own_ball = self.worn.uball == Some(obj);
        let shops = self.hero_rooms.ushops[0] != 0 || self.arena.items[obj].obj.unpaid;
        if shops && !own_ball {
            self.check_shop_obj(obj, at, false, events);
        }
        self.stackobj(obj, events);
        if own_ball {
            self.drop_ball(at, dir, events);
        }
        self.vision.full_recalc |= self.obj_sheds_light(obj);
    }

    /// A wielded missile returns to the hand it left (dothrow.c:1718-1727).
    fn catch_missile(&mut self, obj: ItemId, twoweap: bool, events: &mut Vec<GameEvent>) {
        let obj = self.addinv(obj, events);
        self.encumber_msg(events);
        // addinv may have quivered it
        if self.uquiver() == Some(obj) {
            self.set_uquiver(None);
        }
        self.setuwep(Some(obj), events);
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
        let hits = dmg != 0;
        if hits {
            dmg += self.rnd(3) as i32;
        }
        let (name, lev) = (self.obj_name(obj), self.levitation());
        let line = Messages::missed_catch(name.obj(), name.whose(), hits, lev, self.locale);
        say(events, &line);
        if hits {
            if self.oartifact(obj).is_some() {
                self.artifact_hit(None, self.player_id, obj, &mut dmg, 0, events);
            }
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
        if !self.ship_object(obj, self.hero_coord(), false, events) {
            self.dropy(obj, events);
        }
    }
}
