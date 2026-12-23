//! A missile's flight over its squares (C mthrowu.c `m_throw`).

use nethacked_arena::{ActorId, ItemId};
use nethacked_data::{mondata, ItemKindId as K};
use nethacked_i18n::{objnam, Messages};
use nethacked_types::{Buc, Coord, ItemClass, Locale, Skill, Tile};

use crate::end::delayed::KILLED_BY;
use crate::events::GameEvent;
use crate::throw::{closed_door, isok, zap_pos};
use crate::weapon::is_ammo;
use crate::world::{maybe_half_phys, say, SimulationWorld};

impl SimulationWorld {
    /// C `m_throw(mon, x, y, dx, dy, range, obj)`: `mon` throws one of
    /// `item` from `from` toward `dx`, `dy`; it flies up to `range` squares
    /// and hits a monster (`ohitmon`) or the hero (`thitu`), or lands.
    // C: mthrowu.c m_throw
    #[allow(clippy::too_many_arguments)]
    pub fn m_throw(
        &mut self,
        mon: ActorId,
        from: Coord,
        dx: i32,
        dy: i32,
        range: i32,
        item: ItemId,
        events: &mut Vec<GameEvent>,
    ) {
        let arw = self.autoreturn_weapon(item);
        let wielded = self.arena.actors[mon].mon.mw == Some(item);
        let tethered = wielded && arw.is_some_and(|a| a.tethered);
        self.attack.bhitpos = Some(from);
        self.attack.notonhead = false;
        let single = self.mthrow_launch(mon, item, events);
        let Some((dx, dy)) = self.mthrow_misfire(mon, single, (dx, dy), events) else {
            return;
        };
        let mut left = Some(single); // hits_bars may destroy it
        if self.mt_flightcheck(&mut left, from, (dx, dy), 0, events) {
            return self.mthrow_drops(left, from, events);
        }
        self.attack.mesg_given = 0;
        let mut draw = self.flight_draw(single, tethered, events);
        let (mut at, mut range, mut blindinc, mut back) = (from, range, 0, false);
        while range > 0 {
            range -= 1;
            at = Coord::new_unchecked((at.x as i32 + dx) as usize, (at.y as i32 + dy) as usize);
            self.attack.bhitpos = Some(at);
            self.draw_flight_at(&mut draw, at);
            if self.cansee(at) {
                self.observe_object(single);
            }
            // not modelled: a shade it passes through (shade_miss, M7)
            if let Some(m) = self.m_at(at) {
                if self.ohitmon(m, single, range, true, events) {
                    break;
                }
            } else if at == self.hero_coord() {
                if let Some(ret) = self.mthrow_at_hero(mon, single, tethered, &mut blindinc, events)
                {
                    back = ret;
                    break;
                }
            }
            if self.mthrow_stops(&mut left, at, (dx, dy), range, events) {
                back = left.is_some() && self.mthrow_ends(single, at, range, tethered, events);
                break;
            }
        }
        draw.end(events);
        if arw.is_some() && back {
            self.return_from_mtoss(mon, single, tethered, events);
        }
        self.attack.mesg_given = 0;
        self.mthrow_blinds(blindinc, events);
        self.attack.thrownobj = None;
    }

    /// Whether the missile of `m_throw` ends its flight at `at`.
    // C: mthrowu.c m_throw
    fn mthrow_stops(
        &mut self,
        left: &mut Option<ItemId>,
        at: Coord,
        delta: (i32, i32),
        range: i32,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let forcehit = i32::from(self.rn2(5) == 0);
        range == 0
            || self.mt_flightcheck(left, at, delta, forcehit, events)
            // thrown objects "sink"
            || matches!(self.level.get_tile(at), Tile::Sink { .. })
    }

    /// The end of `m_throw`: the venom or the pie in the hero's eyes.
    // C: mthrowu.c m_throw
    fn mthrow_blinds(&mut self, blindinc: u32, events: &mut Vec<GameEvent>) {
        if blindinc == 0 {
            return;
        }
        self.plight.ucreamed += blindinc;
        let xtime = self
            .hero
            .afflictions
            .transient
            .blinded
            .saturating_add(blindinc);
        self.make_blinded(xtime, false, events);
        if !self.blind() {
            // Your1(vision_clears): the Eyes of the Overworld
            say(events, Messages::vision_quickly_clears(self.locale));
        }
    }

    /// `m_throw`'s missile that is stopped before it flies, unless iron bars
    /// broke it.
    // C: mthrowu.c m_throw
    fn mthrow_drops(&mut self, obj: Option<ItemId>, at: Coord, events: &mut Vec<GameEvent>) {
        if let Some(obj) = obj {
            self.drop_throw(obj, false, at, events);
        }
    }

    /// C `MT_FLIGHTCHECK(pre, forcehit)`: the square after `at` stops the
    /// missile `obj`: off the map, a wall, a closed door or iron bars.
    /// `forcehit` is 0 before the flight.
    // not modelled: sinks, onto which it drops (M6c)
    // C: mthrowu.c m_throw
    fn mt_flightcheck(
        &mut self,
        obj: &mut Option<ItemId>,
        at: Coord,
        (dx, dy): (i32, i32),
        forcehit: i32,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let next = isok(at.x as isize + dx as isize, at.y as isize + dy as isize);
        let Some(next) = next else {
            return true;
        };
        let tile = self.level.get_tile(next);
        !zap_pos(tile)
            || closed_door(tile)
            || (*tile == Tile::IronBars && self.hits_bars(obj, at, next, forcehit, 0, events))
    }

    /// `m_throw`'s launch: one missile leaves `mon`'s pack (or its hand) and
    /// is free (C `gt.thrownobj`).
    fn mthrow_launch(&mut self, mon: ActorId, item: ItemId, events: &mut Vec<GameEvent>) -> ItemId {
        let single = if self.arena.items[item].quantity == 1 {
            // removed now: the infamous 2^32-1 orcish dagger bug
            if self.arena.actors[mon].mon.mw == Some(item) {
                self.setmnotwielded(mon, item, events);
            }
            item
        } else {
            self.splitobj(item, 1)
        };
        self.obj_extract_self(single);
        self.attack.thrownobj = Some(single);
        self.arena.items[single].obj.owornmask = 0;
        if !self.canseemon(&self.arena.actors[mon]) {
            self.clear_dknown(single);
        }
        single
    }

    /// `m_throw`'s cursed or greased missile that slips; `None` when it
    /// drops at the thrower's feet.
    fn mthrow_misfire(
        &mut self,
        mon: ActorId,
        single: ItemId,
        (dx, dy): (i32, i32),
        events: &mut Vec<GameEvent>,
    ) -> Option<(i32, i32)> {
        let it = &self.arena.items[single];
        let slick = it.buc == Buc::Cursed || it.obj.greased;
        if !(slick && (dx != 0 || dy != 0) && self.rn2(7) == 0) {
            return Some((dx, dy));
        }
        if self.canseemon(&self.arena.actors[mon]) {
            // flags.verbose is on
            let view = self.monster_view(mon);
            let ammo = self
                .weapon_obj(single)
                .is_some_and(|w| is_ammo(w.class, w.skill));
            let line = if ammo {
                Messages::mon_misfires(&view, self.locale)
            } else {
                let slips = self.tobjnam_observe(single, Some("slip"));
                Messages::missile_slips(&slips, &view, self.locale)
            };
            say(events, &line);
        }
        let dx = self.rn2(3) as i32 - 1;
        let dy = self.rn2(3) as i32 - 1;
        if dx == 0 && dy == 0 {
            let at = self.attack.bhitpos.unwrap_or(self.arena.actors[mon].coord);
            self.drop_throw(single, false, at, events);
            return None;
        }
        Some((dx, dy))
    }

    /// `m_throw` on the hero's square: she catches it, or it hits or misses
    /// her. `None`: it flies on; else it stopped, `Some(true)` for a
    /// tethered weapon that flies back.
    fn mthrow_at_hero(
        &mut self,
        mon: ActorId,
        single: ItemId,
        tethered: bool,
        blindinc: &mut u32,
        events: &mut Vec<GameEvent>,
    ) -> Option<bool> {
        if self.moveloop.multi != 0 {
            self.nomul();
        }
        let class = self.arena.items[single].class;
        // hero might be poly'd into a unicorn
        if class == ItemClass::Gem && self.ucatchgem(single, mon, events) {
            return Some(false);
        }
        if !tethered && self.u_catch_thrown_obj(single, events) {
            return Some(false);
        }
        if class == ItemClass::Potion {
            // not modelled: potionhit (M7); the potion is used up there
            self.delobj(single, events);
            return Some(false);
        }
        let oldumort = self.ending.umortality;
        let mut obj = Some(single);
        let hitu = self.mthrow_thitu(mon, &mut obj, events);
        if hitu {
            self.mthrow_hit_effects(single, oldumort, blindinc, events);
        }
        self.stop_occupation(events);
        if !hitu {
            return None;
        }
        if tethered {
            return Some(true); // ready for return journey
        }
        self.drop_throw(single, true, self.hero_coord(), events);
        Some(false)
    }

    /// `m_throw`'s `switch (singleobj->otyp)`: `thitu` with the missile's
    /// to-hit and damage.
    fn mthrow_thitu(
        &mut self,
        mon: ActorId,
        obj: &mut Option<ItemId>,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let Some(single) = *obj else {
            return false;
        };
        match self.otyp(single) {
            Some(K::EGG) if !self.egg_petrifies(single) => false, // C: impossible
            Some(K::EGG | K::CREAM_PIE | K::BLINDING_VENOM) => self.thitu(8, 0, obj, None, events),
            _ => {
                let (hitv, dam) = self.mthrow_hitv(mon, single);
                self.thitu(hitv, dam, obj, None, events)
            }
        }
    }

    /// A cockatrice or chickatrice egg (C `touch_petrifies(&mons[corpsenm])`).
    pub(crate) fn egg_petrifies(&self, egg: ItemId) -> bool {
        self.corpse_def(&self.arena.items[egg])
            .is_some_and(mondata::touch_petrifies)
    }

    /// `m_throw`'s `default:` case: the to-hit and the damage of a missile
    /// thrown at the hero.
    fn mthrow_hitv(&mut self, mon: ActorId, single: ItemId) -> (i32, i32) {
        let Some(wobj) = self.weapon_obj(single) else {
            return (0, 1);
        };
        let target = self.hero_target();
        let mut dam = self.dmgval(&wobj, &target);
        let m = &self.arena.actors[mon];
        let mut hitv = (3 - self.hero_coord().chebyshev_distance(m.coord) as i32).max(-4);
        // [elves get a shooting bonus, orcs don't...]
        if self.mdat(mon).is_some_and(mondata::is_elf) && wobj.skill == Some((Skill::Bow, true)) {
            hitv += 1;
            if self.otyp(self.arena.actors[mon].mon.mw) == Some(K::ELVEN_BOW) {
                hitv += 1;
            }
            if wobj.otyp == Some(K::ELVEN_ARROW) {
                dam += 1;
            }
        }
        if self.youmonst_data().is_some_and(mondata::bigmonst) {
            hitv += 1;
        }
        hitv += 8 + wobj.spe;
        dam = dam.max(1);
        if wobj.otyp != Some(K::ACID_VENOM) {
            dam = maybe_half_phys(dam, self.half_physical_damage());
        }
        (hitv, dam)
    }

    /// What a missile that hit the hero does after `thitu`: poison, a
    /// blinding pie or venom, a cockatrice egg.
    fn mthrow_hit_effects(
        &mut self,
        single: ItemId,
        oldumort: u32,
        blindinc: &mut u32,
        events: &mut Vec<GameEvent>,
    ) {
        let item = &self.arena.items[single];
        let skill = self.weapon_obj(single).and_then(|w| w.skill);
        if item.poisoned && self.is_poisonable(item, skill) {
            let view = self.observed_view(single);
            let name = objnam::xname(&view, Locale::En);
            let knm = objnam::killer_xname(&view);
            let shown = objnam::xname(&view, self.locale);
            let told = Messages::missile_was_poisoned(&shown, self.locale);
            // if damage triggered life-saving, poison is limited to attrib
            // loss (mthrowu.c:750-753)
            let fatal = if self.ending.umortality > oldumort {
                0
            } else {
                10
            };
            self.poisoned(
                (&name, &told),
                (crate::progress::A_STR, &knm),
                (fatal, true),
                events,
            );
        }
        let otyp = self.otyp(single);
        if self.can_blnd_obj(self.player_id, single) {
            *blindinc = self.rnd(25);
            let blind = self.blind();
            // not modelled: the face and eyes of other forms (M7)
            let line = match (otyp, blind) {
                (Some(K::CREAM_PIE), false) => Messages::creamed(self.locale),
                (Some(K::CREAM_PIE), true) => Messages::sticky_face(self.locale),
                (_, false) => Messages::venom_blinds(self.locale),
                (_, true) => {
                    let one = self
                        .youmonst_data()
                        .is_some_and(|d| mondata::eyecount(d) == 1);
                    Messages::eyes_sting(one, self.locale)
                }
            };
            say(events, line);
        }
        if otyp == Some(K::EGG) {
            let stoned = self.hero.afflictions.petrification.is_some();
            // not modelled: a golem form that turns to a stone golem
            // instead (poly_when_stoned, polymon(), M7)
            if !stoned && !self.stone_resistance() {
                self.make_stoned(5, None, KILLED_BY, Some(""), events);
            }
        }
    }

    /// `m_throw` at the end of the path or a wall: "The 2nd arrow misses."
    /// Returns whether a tethered weapon flies back.
    fn mthrow_ends(
        &mut self,
        single: ItemId,
        at: Coord,
        range: i32,
        tethered: bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let shot = &self.attack.m_shot;
        let at_hero = at == self.hero_coord();
        let archer = self.attack.marcher.map(|m| &self.arena.actors[m]);
        let seen = self.cansee(at) || archer.is_some_and(|m| self.canseemon(m));
        if range > 0 && self.cansee(at) && matches!(self.level.get_tile(at), Tile::Sink { .. }) {
            let view = self.observed_view(single);
            let name = objnam::mshot_xname(&view, self.mshot_ordinal(single), self.locale);
            let (many, hallu) = (self.arena.items[single].quantity != 1, self.hallucination());
            let line = Messages::missile_onto_sink(&name, many, hallu, self.locale);
            say(events, &line);
        } else if shot.n > 1 && (self.attack.mesg_given == 0 || !at_hero) && seen {
            let view = self.observed_view(single);
            let name = objnam::mshot_xname(&view, self.mshot_ordinal(single), self.locale);
            say(events, &Messages::missile_misses_alone(&name, self.locale));
        }
        if tethered {
            return true; // ready for return journey
        }
        self.drop_throw(single, false, at, events);
        false
    }
}
