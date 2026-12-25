//! The hero breaks a wand in two (apply.c `do_break_wand`).

use nethacked_arena::ItemId;
use nethacked_core::{energy::NORMAL_SPEED, Reply};
use nethacked_data::attack_tables::{EXPL_FIERY, EXPL_FROSTY, EXPL_MAGICAL};
use nethacked_data::mondata::nohands;
use nethacked_data::ItemKindId as K;
use nethacked_dungeon::room::rtype::SHOPBASE;
use nethacked_i18n::objnam::{self, ObjView};
use nethacked_i18n::Messages;
use nethacked_types::{Coord, ItemClass, Tile, TrapType};

use crate::attributes::Attr;
use crate::dig::check::{DigBy, DigCheck};
use crate::dig::liquid::liquid_tile;
use crate::end::Killer;
use crate::events::GameEvent;
use crate::mon_types::MmFlags;
use crate::monmove::isok;
use crate::question::MagicAsk;
use crate::ray::c_oclass;
use crate::shk::COST_DSTROY;
use crate::trap::parts::Part;
use crate::trap::pits::DIRS;
use crate::world::{maybe_half_phys, say, SimulationWorld};
use crate::ObjectTimerKind;

/// What breaking a wand does once its charge is known.
enum Breaks {
    /// "But nothing else happens..."
    Nothing,
    /// A ray's wand: one explosion of this damage and colour.
    Explodes(u32, i32),
    /// Every square around her is hit; `dmg` of the explosion before.
    Hits { dmg: u32, objects: bool },
}

impl SimulationWorld {
    /// C `is_fragile` of `do_break_wand`.
    // C: part of apply.c do_break_wand
    fn is_fragile_wand(&self, obj: ItemId) -> bool {
        self.objdescr_is(obj, "balsa") || self.objdescr_is(obj, "glass")
    }

    /// C `do_break_wand(obj)` up to its question: whether she can. No time is
    /// spent; [`Self::break_the_wand`] goes on when she agrees.
    // C: apply.c do_break_wand
    pub(crate) fn do_break_wand(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) -> i32 {
        let loc = self.locale;
        let strength = if self.is_fragile_wand(obj) { 5 } else { 10 };
        if self.youmonst_data().is_some_and(nohands) {
            let name = self.yname_observe(obj);
            say(events, &Messages::break_without_hands(&name, loc));
        } else if !self.freehand() {
            let hand = self.body_part(self.player_id, Part::Hand);
            say(events, &Messages::hands_are_occupied(hand, loc));
        } else if self.acurr(Attr::Str) < strength {
            let name = self.yname_observe(obj);
            say(events, &Messages::no_strength_to_break(&name, loc));
        } else {
            let whose = self.whose(obj);
            let yname = |v: &ObjView, l| objnam::yname(v, whose, l);
            let simple = |v: &ObjView, l| objnam::ysimple_name(v, whose, l);
            let (prefix, last_r) = Messages::sure_to_break(loc);
            let prompt = self.safe_qbuf_observe(prefix, "?", obj, &yname, Some(&simple), last_r);
            self.ask_magic(MagicAsk::BreakWand { wand: obj }, prompt, Vec::new());
        }
        0
    }

    /// The answer to `do_break_wand`'s question: anything but yes keeps the
    /// wand and takes no time.
    // C: apply.c do_break_wand
    pub(crate) fn answer_break_wand(
        &mut self,
        wand: ItemId,
        reply: &Reply,
        events: &mut Vec<GameEvent>,
    ) {
        if *reply == Reply::Yes && self.arena.items.contains_key(wand) {
            self.break_the_wand(wand, events);
            self.scheduler.hero_act(NORMAL_SPEED);
        }
    }

    /// `do_break_wand` once she agreed.
    // C: part of apply.c do_break_wand
    fn break_the_wand(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        let head = self.body_part(self.player_id, Part::Head);
        let (name, fragile) = (self.yname_observe(obj), self.is_fragile_wand(obj));
        let line = Messages::breaks_in_two(&name, head, fragile, self.locale);
        say(events, &line);
        // do this first so that wand is removed from bill
        if self.arena.items[obj].obj.unpaid {
            self.check_unpaid(obj, events); // extra charge for use
            self.costly_alteration(obj, COST_DSTROY, events);
        }
        self.attack.current_wand = Some(obj); // destroy_items might reset this
        self.freeinv(obj, events); // hide it from destroy_items instead...
        self.setnotworn_said(obj, events); // so we need to do this ourselves
        if !self.zappable(obj, events) {
            say(events, Messages::but_nothing_else_happens(self.locale));
            self.discard_broken_wand(events);
            return;
        }
        // successful call to zappable() consumes a charge; put it back
        self.arena.items[obj].enchantment += 1;
        // might have "wrested" a final charge
        if self.arena.items[obj].enchantment == 0 {
            self.arena.items[obj].enchantment = self.rnd(3) as i8;
        }
        let Some(otyp) = self.otyp(obj) else {
            self.discard_broken_wand(events);
            return;
        };
        if otyp == K::WAN_OPENING && self.plight.ustuck.is_some() {
            self.release_hold(events);
            if self.arena.items[obj].obj.dknown {
                self.makeknown(K::WAN_OPENING);
            }
            self.discard_broken_wand(events);
            return;
        }
        match self.broken_wand_does(obj, otyp, events) {
            Breaks::Nothing => {
                say(events, Messages::but_nothing_else_happens(self.locale));
                self.discard_broken_wand(events);
            }
            Breaks::Explodes(dmg, colour) => self.broken_wand_explode(obj, dmg, colour, events),
            Breaks::Hits { dmg, objects } => {
                self.broken_wand_hits(obj, otyp, (dmg, objects), events)
            }
        }
    }

    /// `do_break_wand`'s switch on the kind.
    // not modelled: Soundeffect (M8)
    // C: part of apply.c do_break_wand
    fn broken_wand_does(&mut self, obj: ItemId, otyp: K, events: &mut Vec<GameEvent>) -> Breaks {
        let spe = u32::try_from(self.arena.items[obj].enchantment).unwrap_or(0);
        let dmg = spe * 4;
        match otyp {
            K::WAN_OPENING
            | K::WAN_WISHING
            | K::WAN_NOTHING
            | K::WAN_LOCKING
            | K::WAN_PROBING
            | K::WAN_ENLIGHTENMENT
            | K::WAN_SECRET_DOOR_DETECTION
            | K::WAN_STASIS => Breaks::Nothing,
            K::WAN_DEATH | K::WAN_LIGHTNING => Breaks::Explodes(dmg * 4, EXPL_MAGICAL),
            K::WAN_FIRE => Breaks::Explodes(dmg * 2, EXPL_FIERY),
            K::WAN_COLD => Breaks::Explodes(dmg * 2, EXPL_FROSTY),
            K::WAN_MAGIC_MISSILE => Breaks::Explodes(dmg, EXPL_MAGICAL),
            K::WAN_STRIKING => {
                // we want this before the explosion instead of at the very end
                say(events, Messages::wall_of_force_smashes(self.locale));
                let dmg = self.d(1 + spe, 6); // normally 2d12
                Breaks::Hits { dmg, objects: true }
            }
            K::WAN_CANCELLATION
            | K::WAN_POLYMORPH
            | K::WAN_TELEPORTATION
            | K::WAN_UNDEAD_TURNING => Breaks::Hits { dmg, objects: true },
            _ => Breaks::Hits {
                dmg,
                objects: false,
            },
        }
    }

    /// C `discard_broken_wand()`.
    // C: apply.c discard_broken_wand
    fn discard_broken_wand(&mut self, events: &mut Vec<GameEvent>) {
        // see dozap() and destroy_items()
        if let Some(obj) = self.attack.current_wand.take() {
            if self.arena.items.contains_key(obj) {
                self.delobj(obj, events);
            }
        }
        self.nomul();
    }

    /// C `broken_wand_explode(obj, dmg, expltype)`.
    // C: apply.c broken_wand_explode
    fn broken_wand_explode(
        &mut self,
        obj: ItemId,
        dmg: u32,
        expltype: i32,
        events: &mut Vec<GameEvent>,
    ) {
        let otyp = self.otyp(obj);
        self.wand_explosion(otyp, dmg, expltype, events);
        if self.hero_gone() {
            return; // C does not come back from the hero's death
        }
        if let Some(otyp) = otyp {
            self.makeknown(otyp); // explode describes the effect
        }
        self.discard_broken_wand(events);
    }

    /// The `explode()` of a wand that breaks where she stands.
    // C: part of apply.c do_break_wand
    fn wand_explosion(
        &mut self,
        otyp: Option<K>,
        dmg: u32,
        expltype: i32,
        events: &mut Vec<GameEvent>,
    ) {
        let kind = -otyp.map_or(0, |k| i32::from(k.obj_index().c_otyp()));
        let (at, wand) = (self.hero_coord(), c_oclass(ItemClass::Wand));
        self.explode(at, kind, dmg as i32, wand, expltype, events);
    }

    /// `do_break_wand`'s loop: the magic of the wand in every square around
    /// her, and on herself last.
    // C: part of apply.c do_break_wand
    fn broken_wand_hits(
        &mut self,
        obj: ItemId,
        otyp: K,
        (dmg, objects): (u32, bool),
        events: &mut Vec<GameEvent>,
    ) {
        let o = self.hero_coord(); // C obj->ox, obj->oy
        let dmg = self.rnd(dmg);
        // magical explosion and its visual effect occur before specific effects
        self.wand_explosion(Some(otyp), dmg, EXPL_MAGICAL, events);
        // prepare for potential feedback from polymorph...
        self.zapsetup();
        let (mut shop_damage, mut fillmsg) = (false, false);
        // this makes it hit us last, so that we can see the action first
        for (dx, dy) in DIRS.into_iter().chain([(0, 0)]) {
            if self.hero_gone() {
                return; // C does not come back from the hero's death
            }
            let Some(at) = isok(o.x as i32 + dx, o.y as i32 + dy) else {
                continue;
            };
            self.attack.bhitpos = Some(at);
            if otyp == K::WAN_DIGGING {
                shop_damage |= self.broken_wand_digs(obj, at, &mut fillmsg, events);
            } else if otyp == K::WAN_CREATE_MONSTER {
                // the hero's place creates it near you; `at` might create it
                // in rock
                let here = self.hero_coord();
                self.makemon(None, Some(here), MmFlags::NONE, events);
            } else {
                self.broken_wand_strikes(obj, at, objects, events);
            }
        }
        if self.hero_gone() {
            return;
        }
        // potentially give post zap/break feedback
        self.zapwrapup(events);
        // if player fell thru, this call is a no-op
        if shop_damage {
            self.pay_for_damage("dig into", false, events);
        }
        if otyp == K::WAN_LIGHT {
            self.litroom(true, Some(obj), events); // only needs to be done once
        }
        self.discard_broken_wand(events);
    }

    /// The broken wand's magic on who and what is at `at`: around her a
    /// monster first, so that undead turning does not raise an undead's corpse
    /// and then attack it; where she stands the objects first.
    // not modelled: bot(), the status line is drawn every step (M8)
    // C: part of apply.c do_break_wand
    fn broken_wand_strikes(
        &mut self,
        obj: ItemId,
        at: Coord,
        objects: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let here = at == self.hero_coord();
        if let Some(mon) = self.mon_at(at).filter(|_| !here) {
            self.bhitm(mon, obj, events);
        }
        if objects && !self.arena.items_at_floor(at).is_empty() {
            self.bhitpile(obj, at, 0, events);
        }
        if !here {
            return;
        }
        let damage = self.zapyourself(obj, false, events);
        if damage != 0 && !self.hero_gone() {
            let killer = format!("killed {}self by breaking a wand", self.uhim());
            let damage = maybe_half_phys(damage, self.half_physical_damage());
            self.losehp(damage, Killer::bare(killer), events);
        }
    }

    /// A broken wand of digging at `at`: a pit or a hole, or the liquid that
    /// flows in. Whether a shop was damaged.
    // C: part of apply.c do_break_wand
    fn broken_wand_digs(
        &mut self,
        obj: ItemId,
        at: Coord,
        fillmsg: &mut bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let mut shop_damage = false;
        let dcres = self.dig_check(DigBy::Object, at);
        if !dcres.failed() || dcres == DigCheck::FailBoulder {
            let tile = self.level.get_tile(at);
            let ice = matches!(tile, Tile::Ice { .. });
            if tile.is_wall() || matches!(tile, Tile::Door { .. }) {
                // normally, pits and holes don't anger guards, but they do if
                // it's a wall or door that's being dug
                self.watch_dig(None, at, true, events);
                shop_damage = !self.in_rooms(at, SHOPBASE).is_empty();
            }
            if ice {
                self.spot_stop_timers(at, ObjectTimerKind::MeltIceAway);
            }
            // let liquid flow into the newly created pits
            let typ = self.fillholetyp(at, false);
            if let Some(liquid) = liquid_tile(typ) {
                let lava = liquid.is_lava();
                self.level.set_tile(at, liquid);
                let trap = self.trap_at(at).map(|_| at);
                let line = Messages::holes_quickly_filled(lava, self.locale);
                let first = !std::mem::replace(fillmsg, true);
                self.liquid_flow(at, typ, trap, first.then_some(line), events);
            } else {
                let spe = u32::try_from(self.arena.items[obj].enchantment).unwrap_or(1);
                let undug = !self.can_dig_down() && !self.level.sq(at).candig;
                let pit = self.rn2(spe) < 3 || undug;
                let ttyp = if pit { TrapType::Pit } else { TrapType::Hole };
                self.digactualhole(at, DigBy::Object, ttyp, events);
            }
        }
        self.fill_pit(at, events);
        self.maybe_dunk_boulders(at, events);
        self.recalc_block_point(at);
        shop_damage
    }

    /// C `maybe_dunk_boulders(x, y)`: boulders at `at`, where there is lava
    /// or water now, go into it.
    // C: apply.c maybe_dunk_boulders
    pub(crate) fn maybe_dunk_boulders(&mut self, at: Coord, events: &mut Vec<GameEvent>) {
        while self.is_pool_or_lava(at) {
            let Some(otmp) = self.floor_boulder_at(at) else {
                return;
            };
            self.obj_extract_self(otmp);
            self.boulder_hits_pool(otmp, at, false, events);
        }
    }
}
