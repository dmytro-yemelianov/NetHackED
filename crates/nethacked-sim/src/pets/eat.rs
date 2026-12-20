//! A pet's meal (C dogmove.c `dog_nutrition`, `dog_eat`). `tamedog` (P1)
//! needs it, so it came with P1.

use nethacked_arena::{ActorId, ItemId};
use nethacked_data::mondata::tunnels;
use nethacked_data::{ItemKindId as K, MonsterSize, MonsterSpeciesId as M};
use nethacked_i18n::{objnam, Messages};
use nethacked_types::{Coord, ItemClass};

use crate::events::GameEvent;
use crate::mon_types::DogFood;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `dog_nutrition(mtmp, obj)`: what `obj` is worth to `mon`, more for a
    /// smaller pet; it sets the turns of the meal (`meating`).
    // C: dogmove.c dog_nutrition
    pub fn dog_nutrition(&mut self, mon: ActorId, obj: ItemId) -> i32 {
        let item = &self.arena.items[obj];
        let (class, quan, owt) = (item.class, item.quantity, item.weight);
        let oc_nutrition = self.otyp(obj).and_then(|k| self.ruleset.item_by_id(k));
        let oc_nutrition = oc_nutrition.map_or(0, |d| d.nutrition) as i32;
        let (meating, nutrit) = match class {
            ItemClass::Food => self.food_nutrition(mon, obj, oc_nutrition),
            ItemClass::Coin => ((quan / 2000) as i32 + 1, (quan / 20) as i32),
            // an unusual pet, a gelatinous cube eating odd stuff
            _ => ((owt / 20) as i32 + 1, 5 * oc_nutrition),
        };
        self.arena.actors[mon].mon.meating = meating;
        nutrit
    }

    /// `dog_nutrition` of food: a pet takes as long to eat as a human, and
    /// gets more of it.
    // C: dogmove.c dog_nutrition
    fn food_nutrition(&self, mon: ActorId, obj: ItemId, oc_nutrition: i32) -> (i32, i32) {
        let corpse = self
            .corpsenm(obj)
            .filter(|_| self.otyp(obj) == Some(K::CORPSE));
        let (mut meating, mut nutrit) = match corpse {
            Some(m) => {
                let d = &self.ruleset.monsters[m];
                (3 + (d.body_weight >> 6) as i32, d.corpse_nutrition as i32)
            }
            None => (self.oc_delay(obj) as i32, oc_nutrition),
        };
        nutrit *= match self.mdat(mon).map_or(MonsterSize::Medium, |d| d.size) {
            MonsterSize::Tiny => 8,
            MonsterSize::Small => 6,
            MonsterSize::Medium => 5,
            MonsterSize::Large => 4,
            MonsterSize::Huge => 3,
            MonsterSize::Gigantic => 2,
        };
        if self.arena.items[obj].obj.oeaten != 0 {
            meating = self.eaten_stat(meating.max(0) as u32, obj) as i32;
            nutrit = self.eaten_stat(nutrit.max(0) as u32, obj) as i32;
        }
        (meating, nutrit)
    }

    /// C `dog_eat(mtmp, obj, x, y, devour)`: `mon` eats `obj`, which lies
    /// where it stands; `from` is where it stood at the start of its turn.
    /// One of a stack of food, all of anything else. 2 if it died of it,
    /// else 1. `mon_moving` is C's `svc.context.mon_moving`: its own move,
    /// or the hero's food that tames it.
    // C: dogmove.c dog_eat
    pub fn dog_eat(
        &mut self,
        mon: ActorId,
        obj: ItemId,
        from: Coord,
        devour: bool,
        mon_moving: bool,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        let moves = self.scheduler.turn as i64;
        if let Some(edog) = self.arena.actors[mon].mon.edog.as_mut() {
            edog.hungrytime = edog.hungrytime.max(moves);
        }
        let mut nutrit = self.dog_nutrition(mon, obj);
        self.fed(mon, devour, &mut nutrit);
        let bee = self.mdat(mon).and_then(|d| d.id) == Some(M::KILLER_BEE);
        if bee && self.otyp(obj) == Some(K::LUMP_OF_ROYAL_JELLY) {
            let res = self.bee_eat_jelly(mon, obj, events);
            if res >= 0 {
                return res + 1; // bypass the rest, the apport too
            }
        }
        // food items are eaten one at a time; entire stack for other stuff
        let item = &self.arena.items[obj];
        let obj = if item.quantity > 1 && item.class == ItemClass::Food {
            self.splitobj(obj, 1)
        } else {
            obj
        };
        let unpaid = self.arena.items[obj].obj.unpaid;
        self.move_ctx.suppress_price += i32::from(unpaid);
        self.tell_meal(mon, obj, from, devour, events);
        let objnambuf = unpaid.then(|| self.xname_observe(obj));
        self.move_ctx.suppress_price -= i32::from(unpaid);
        self.after_meal(mon, obj, objnambuf, mon_moving, events);
        if self.arena.actors[mon].hp == 0 {
            2
        } else {
            1
        }
    }

    /// The pet is fed: its hunger, confusion, starvation, fear and tameness.
    // C: dogmove.c dog_eat
    fn fed(&mut self, mon: ActorId, devour: bool, nutrit: &mut i32) {
        let m = &mut self.arena.actors[mon];
        if devour {
            if m.mon.meating > 1 {
                m.mon.meating /= 2;
            }
            if *nutrit > 1 {
                *nutrit = *nutrit * 3 / 4;
            }
        }
        m.mon.mconf = false;
        if let Some(edog) = m.mon.edog.as_mut() {
            edog.hungrytime += i64::from(*nutrit);
            if edog.mhpmax_penalty != 0 {
                // no longer starving
                m.max_hp += edog.mhpmax_penalty.max(0) as u32;
                edog.mhpmax_penalty = 0;
            }
        }
        if m.is_fleeing && m.mon.mfleetim > 1 {
            m.mon.mfleetim /= 2;
        }
        let tame = m.tameness;
        if tame < 20 {
            self.set_mtame(mon, tame + 1);
        }
    }

    /// The line of the meal: the pet seen, or the food where it lies. In a
    /// pool the food is not named.
    // not modelled: a sea monster revealed (C's TODO)
    // C: dogmove.c dog_eat
    fn tell_meal(
        &mut self,
        mon: ActorId,
        obj: ItemId,
        from: Coord,
        devour: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let m = &self.arena.actors[mon];
        // not modelled: an Underwater hero (M6)
        if self.is_pool(m.coord) {
            return;
        }
        let seeobj = self.cansee(m.coord);
        let visible = (!m.mon.minvis || self.see_invisible()) && !m.mon.mundetected;
        let sawpet = self.cansee(from) && visible;
        // when a pet in view moves out of it to eat, it is not "it"; an
        // unseen pet that eats visible food is
        if sawpet || (seeobj && self.canspotmon(m)) {
            // distant_name for its side effects even if not printed
            let name = self.distant_name(obj, objnam::doname);
            let view = self.monster_view(mon);
            let line = if self.mdat(mon).is_some_and(tunnels) {
                Messages::pet_digs_in(&view, self.locale)
            } else {
                Messages::pet_eats(Some(&view), devour, &name, self.locale)
            };
            say(events, &line);
        } else if seeobj {
            let name = self.distant_name(obj, objnam::doname);
            say(
                events,
                &Messages::pet_eats(None, devour, &name, self.locale),
            );
        }
    }

    /// After the line: a rust monster spits out what does not rust, any other
    /// pet eats it; its training grows by food the hero handled. `objnambuf`
    /// is the name of a shop's food, which the hero pays for.
    // C: dogmove.c dog_eat
    fn after_meal(
        &mut self,
        mon: ActorId,
        obj: ItemId,
        objnambuf: Option<String>,
        mon_moving: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let rust = self.mdat(mon).and_then(|d| d.id) == Some(M::RUST_MONSTER);
        if rust && self.arena.items[obj].proofed {
            // the object's rustproofing is gone now
            if objnambuf.is_some() {
                self.costly_alteration(obj, crate::shk::COST_DEGRD, events);
            }
            self.arena.items[obj].proofed = false;
            self.arena.actors[mon].mon.mstun = true;
            if self.canseemon(&self.arena.actors[mon]) {
                let name = self.distant_name(obj, objnam::doname);
                // not modelled: flags.verbose, which is on
                let view = self.monster_view(mon);
                say(events, &Messages::mon_spits_out(&view, &name, self.locale));
            }
            return;
        }
        // a reward if it is DOGFOOD and the hero dropped or threw it: she had
        // it if invlet is set
        let handled = self.arena.items[obj].obj.invlet != '\0';
        if self.dogfood(mon, obj) == DogFood::Dogfood && handled {
            let moves = self.scheduler.turn as i64;
            if let Some(edog) = self.arena.actors[mon].mon.edog.as_mut() {
                let since = i64::from(edog.dropdist) + moves - edog.droptime;
                edog.apport += 200_i64.checked_div(since).unwrap_or(0) as i32;
                if edog.apport <= 0 {
                    edog.apport = 1; // C: impossible("dog_eat: pet apport <= 0")
                }
            }
        }
        if let Some(name) = objnambuf {
            // a shop's food the hero threw or kicked: m_consume_obj's obfree
            // bills it
            let oprice = self.unpaid_cost(obj, crate::shk::COST_CONTENTS);
            let cur = self.currency(oprice);
            say(
                events,
                &Messages::pet_food_costs(&name, oprice, &cur, self.locale),
            );
        }
        self.m_consume_obj(mon, obj, mon_moving, events);
    }
}
