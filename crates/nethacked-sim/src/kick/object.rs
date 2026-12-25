//! The kick of an object on the floor (C dokick.c `kick_object`,
//! `really_kick_object`).

use nethacked_arena::{ActorId, ItemId};
use nethacked_data::mondata::touch_petrifies;
use nethacked_data::{ItemKindId as K, Prop};
use nethacked_dungeon::room::rtype::SHOPBASE;
use nethacked_i18n::objnam::{self, Cxn};
use nethacked_i18n::{capitalize_first, KickLine, Messages};
use nethacked_types::{Coord, ItemClass, TrapType};

use super::direction;
use crate::attributes::Attr;
use crate::dig::{MAY_HIT, VIS_EFFECTS};
use crate::events::GameEvent;
use crate::identify::is_box;
use crate::monmove::isok;
use crate::throw::{closed_door, zap_pos};
use crate::trap::parts::Part;
use crate::world::{say, SimulationWorld};

/// The kick of one object: where it lies, the way, and C's locals.
struct Kicked {
    obj: ItemId,
    at: Coord,
    dir: (i32, i32),
    range: i32,
    slide: bool,
    /// C `shkp` when `costly`.
    shkp: Option<ActorId>,
}

impl SimulationWorld {
    /// C `kick_object(x, y, kickobjnam)`: the top of the pile at `at` is
    /// kicked. `Err` with its `killer_xname` when the kick hurts.
    // C: dokick.c kick_object
    pub(super) fn kick_object(
        &mut self,
        at: Coord,
        dir: (i32, i32),
        events: &mut Vec<GameEvent>,
    ) -> Result<(), String> {
        let Some(&obj) = self.arena.items_at_floor(at).first() else {
            return Ok(());
        };
        let name = self.killer_xname_observe(obj);
        self.attack.kickedobj = Some(obj);
        let done = self.really_kick_object(obj, at, dir, events);
        self.attack.kickedobj = None;
        if done {
            Ok(())
        } else {
            Err(name)
        }
    }

    /// C `really_kick_object(x, y)`: false when the kick hurts her.
    // not modelled: poly_when_stoned (M7); snuff_candle, for the engine's candles do not
    // burn in flight (M7)
    // C: dokick.c really_kick_object
    fn really_kick_object(
        &mut self,
        obj: ItemId,
        at: Coord,
        dir: (i32, i32),
        events: &mut Vec<GameEvent>,
    ) -> bool {
        if self.otyp(obj) == Some(K::BOULDER) || self.is_bc(obj) {
            return false;
        }
        if self.kick_into_trap(at, events) {
            return true;
        }
        if self.h_or_e(Prop::Fumbling) && self.rn2(3) == 0 {
            self.kick_says(KickLine::Clumsy, events);
            return true;
        }
        self.kick_barefoot(obj, events);
        if self.ending.game.is_some() {
            return true;
        }
        let (range, slide) = self.kick_range(obj, at, dir);
        let shkp = self.find_objowner(obj, at);
        let unpaid = self.arena.items[obj].obj.unpaid;
        let shkp =
            shkp.filter(|_| self.costly_spot(at) || (unpaid && self.costly_adjacent(shkp, at)));
        self.say_you_kick(obj, events);
        let k = Kicked {
            obj,
            at,
            dir,
            range,
            slide,
            shkp,
        };
        let tile = self.level.get_tile(at);
        if tile.is_obstructed() || closed_door(tile) {
            return self.kick_loose(&k, events);
        }
        if self.kick_box(&k, events) {
            return true;
        }
        // fragile objects should not be kicked
        if self.breaktest(obj) && self.breaks_known(obj, at, (true, false), events) {
            return true;
        }
        self.kick_away(k, events)
    }

    /// `really_kick_object`: what lies in a pit or a web is out of reach, a
    /// statue trap wakes.
    // C: dokick.c really_kick_object
    fn kick_into_trap(&mut self, at: Coord, events: &mut Vec<GameEvent>) -> bool {
        let Some(kind) = self.trap_at(at) else {
            return false;
        };
        let pit = matches!(kind, TrapType::Pit | TrapType::SpikedPit) && !self.hero_passes_walls();
        let web = kind == TrapType::Web;
        if pit || web {
            if !self.level.traps.get(&at).is_some_and(|t| t.tseen) {
                self.find_trap(at, kind, events);
            }
            let line = Messages::cannot_kick_in_trap(web, self.hallucination(), self.locale);
            say(events, line);
            return true;
        }
        if kind == TrapType::Statue {
            self.activate_statue_trap(Some(at), at, false, events);
            return true;
        }
        false
    }

    /// `really_kick_object`: a cockatrice corpse and no boots.
    // C: dokick.c really_kick_object
    fn kick_barefoot(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        let corpse = self.otyp(obj) == Some(K::CORPSE);
        let petrifies = (self.corpsenm(obj).filter(|_| corpse))
            .is_some_and(|m| touch_petrifies(&self.ruleset.monsters[m]));
        if !petrifies || self.worn.uarmf.is_some() || self.stone_resistance() {
            return;
        }
        let the = Cxn {
            pfx_the: true,
            ..Cxn::default()
        };
        let name = self.corpse_xname(obj, "", the);
        let feet = nethacked_i18n::makeplural(self.body_part(self.player_id, Part::Foot));
        say(events, &Messages::kick_barefoot(&name, &feet, self.locale));
        if self.stone_golem_instead(events) {
            return; // hero has been transformed but kick continues
        }
        // normalize body shape here; foot, not body_part(FOOT)
        let killer = format!("kicking {} barefoot", self.killer_xname_observe(obj));
        self.instapetrify(&killer, events);
    }

    /// `really_kick_object`: how far the object goes, under 2 for one that
    /// does not move, and whether it slides.
    // C: dokick.c really_kick_object
    fn kick_range(&mut self, obj: ItemId, at: Coord, dir: (i32, i32)) -> (i32, bool) {
        let item = &self.arena.items[obj];
        let (quan, gold) = (item.quantity, item.class == ItemClass::Coin);
        let k_owt = if quan > 1 && !gold {
            // 1 item will be split off: the range is for that 1
            self.arena.items[obj].quantity = 1;
            let one = self.weight(obj);
            self.arena.items[obj].quantity = quan;
            one
        } else {
            self.weight(obj)
        };
        let mut range = self.acurrstr() / 2 - k_owt as i32 / 40;
        if self.martial() {
            range += self.rnd(3) as i32;
        }
        let mut slide = false;
        if self.is_pool(at) {
            // you're in the water too; significantly reduce range
            range = range / 3 + 1;
        } else if self.is_airlevel() || self.is_waterlevel() {
            range += self.rnd(3) as i32;
        } else {
            let greased = self.arena.items[obj].obj.greased;
            for slippery in [self.level.get_tile(at).is_ice(), greased] {
                if slippery {
                    range += self.rnd(3) as i32;
                    slide = true;
                }
            }
        }
        // see if the object has a place to move into
        let next = isok(at.x as i32 + dir.0, at.y as i32 + dir.1);
        let open = next.is_some_and(|c| {
            let tile = self.level.get_tile(c);
            zap_pos(tile) && !closed_door(tile)
        });
        // Mjollnir is magically too heavy to kick
        if !open || self.is_art(Some(obj), "ART_MJOLLNIR") {
            range = 1;
        }
        (range, slide)
    }

    fn say_you_kick(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        let gold = self.arena.items[obj].class == ItemClass::Coin;
        let name = match gold {
            true => self.doname_observe(obj),
            false => self.singular_observe(obj, &objnam::doname),
        };
        self.norep(events, &Messages::you_kick(&name, self.locale));
    }

    /// `really_kick_object` of an object inside rock or a closed door.
    // C: dokick.c really_kick_object
    fn kick_loose(&mut self, k: &Kicked, events: &mut Vec<GameEvent>) -> bool {
        let (obj, u) = (k.obj, self.hero_coord());
        let clumsy = !self.martial() && self.rn2(20) as i32 > self.acurr(Attr::Dex);
        let here = self.level.get_tile(u);
        let loose = !(clumsy || here.is_obstructed() || closed_door(here));
        if self.blind() {
            let line = match loose {
                true => KickLine::ItComesLoose,
                false => KickLine::ItStaysPut,
            };
            self.kick_says(line, events);
        } else {
            let name = self.distant_name(obj, objnam::xname);
            let plural = self.is_plural(obj);
            let line = Messages::kicked_loose(&name, plural, loose, self.locale);
            say(events, &line);
        }
        if !loose {
            return self.rn2(3) == 0 || self.martial();
        }
        self.obj_extract_self(obj);
        let shop = self.in_rooms(k.at, SHOPBASE).first().copied().unwrap_or(0);
        let hers = self.costly_spot(u) && self.hero_rooms.urooms.contains(&shop);
        if k.shkp.is_some() && !hers {
            if self.arena.items[obj].obj.no_charge {
                // don't leave no_charge set when outside shop
                self.arena.items[obj].obj.no_charge = false;
            } else {
                self.addtobill(obj, false, false, false, events);
            }
        }
        self.kicked_lands(obj, u, events);
        true
    }

    /// `really_kick_object`: a box may break open. True when that is all.
    // C: dokick.c really_kick_object
    fn kick_box(&mut self, k: &Kicked, events: &mut Vec<GameEvent>) -> bool {
        let obj = k.obj;
        if !self.otyp(obj).is_some_and(is_box) {
            return false;
        }
        let otrp = self.arena.items[obj].trapped;
        if k.range < 2 {
            self.kick_says(KickLine::Thud, events);
        }
        self.container_impact_dmg(obj, k.at, events);
        let locked = self.arena.items[obj].locked;
        let chance = if locked { 5 } else { 3 };
        if self.rn2(chance) == 0 || (self.martial() && self.rn2(2) == 0) {
            if locked {
                self.kick_says(KickLine::BreaksLock, events);
                self.breakchestlock(obj, false, events);
            } else {
                self.kick_says(KickLine::LidSlams, events);
                self.arena.items[obj].obj.lknown = true;
            }
            if otrp {
                self.chest_trap(obj, Part::Leg, false, events);
            }
            return true;
        }
        k.range < 2
    }

    /// `really_kick_object`: the object moves, unless it is too heavy.
    /// `range` is the distance from the hero: 2 moves it by one square.
    // C: dokick.c really_kick_object
    fn kick_away(&mut self, mut k: Kicked, events: &mut Vec<GameEvent>) -> bool {
        let gold = self.arena.items[k.obj].class == ItemClass::Coin;
        if k.range < 2 {
            self.kick_says(KickLine::Thump, events);
            return self.rn2(3) == 0 || self.martial();
        }
        let quan = self.arena.items[k.obj].quantity;
        if quan > 1 && !gold {
            k.obj = self.splitobj(k.obj, 1);
            self.attack.kickedobj = Some(k.obj);
        } else if quan > 1 {
            if self.rn2(20) != 0 {
                self.scatter_coins(&k, events);
                return true;
            }
            if quan > 300 {
                self.kick_says(KickLine::Thump, events);
                return self.rn2(3) == 0 || self.martial();
            }
        }
        if k.slide && !self.blind() {
            let name = capitalize_first(&self.doname_observe(k.obj));
            let (plural, surface) = (self.is_plural(k.obj), self.surface(k.at));
            let line = Messages::slides_across(&name, plural, surface, self.locale);
            say(events, &line);
        }
        self.obj_extract_self(k.obj);
        if let Some(end) = self.kicked_flies(k.obj, direction(k.dir), k.range, events) {
            self.kicked_ends(&k, end, gold, events);
        }
        true
    }

    /// `really_kick_object`: a pile of gold flies apart.
    // C: dokick.c really_kick_object
    fn scatter_coins(&mut self, k: &Kicked, events: &mut Vec<GameEvent>) {
        if !self.deaf() {
            self.kick_says(KickLine::Thwwpingg, events);
        }
        let how = self.rn2(3);
        self.kick_says(KickLine::Coins(how), events);
        let force = self.rnd(3) as i32;
        self.scatter(k.at, force, VIS_EFFECTS | MAY_HIT, Some(k.obj), events);
    }

    /// `really_kick_object`: the flight is over at `end`; the shop's due, and
    /// the floor.
    // C: dokick.c really_kick_object
    fn kicked_ends(&mut self, k: &Kicked, end: Coord, gold: bool, events: &mut Vec<GameEvent>) {
        let (obj, mut shkp) = (k.obj, k.shkp);
        let shop = |w: &Self, c| w.in_rooms(c, SHOPBASE).first().copied().unwrap_or(0);
        let left = !self.costly_spot(end) || shop(self, k.at) != shop(self, end);
        if let Some(keeper) = shkp.filter(|_| left) {
            // kicked from inside shop to somewhere outside shop
            if gold {
                let quan = i64::from(self.arena.items[obj].quantity);
                self.costly_gold(k.at, quan, false, events);
            } else {
                let peaceful = self.arena.actors[keeper].is_peaceful;
                self.stolen_value(obj, k.at, peaceful, false, events);
            }
            shkp = None; // already billed
        }
        if self.flooreffects(obj, end, "fall", events) {
            return;
        }
        if let Some(keeper) = shkp {
            if self.arena.items[obj].obj.unpaid {
                self.subfrombill(obj, keeper, events);
            }
            // if billed for contained gold during kick, get a refund now
            let gtg = match self.has_contents(obj) {
                true => self.contained_gold(obj, true),
                false => 0,
            };
            if gtg > 0 {
                self.donate_gold(gtg, keeper, false, events);
            }
        }
        self.kicked_rests(obj, end, events);
    }

    fn kicked_lands(&mut self, obj: ItemId, at: Coord, events: &mut Vec<GameEvent>) {
        if !self.flooreffects(obj, at, "fall", events) {
            self.kicked_rests(obj, at, events);
        }
    }

    fn kicked_rests(&mut self, obj: ItemId, at: Coord, events: &mut Vec<GameEvent>) {
        self.place_object_with(obj, at, events);
        self.impact_disturbs_zombies(obj, true);
        self.stackobj(obj, events);
    }
}
