//! What a monster picks up from the floor (G3; C mon.c).

use nethacked_arena::{ActorId, ItemId, ItemLocation};
use nethacked_data::mondata::{acidic, touch_petrifies};
use nethacked_data::{ItemKindId as K, Material, MonsterSpeciesId as Pm};
use nethacked_dungeon::RoomType;
use nethacked_i18n::{objnam, Messages};
use nethacked_types::{Coord, ItemClass};

use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `mpickgold(mon)`: `mon` takes the gold where it stands.
    // C: mon.c mpickgold
    pub fn mpickgold(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        let at = self.arena.actors[mon].coord;
        // C: g_at(x, y)
        let mut pile = self.arena.items_at_floor(at).into_iter();
        let Some(gold) = pile.find(|id| self.oclass(*id) == Some(ItemClass::Coin)) else {
            return;
        };
        let material = self.otyp(gold).map(|k| self.oc_material(k));
        self.arena.set_location(gold, ItemLocation::Limbo);
        self.add_to_minv(mon, gold, events);
        if self.cansee(at) && !self.arena.actors[mon].mon.isgd {
            let (view, is_gold) = (self.monster_view(mon), material == Some(Material::Gold));
            let line = Messages::mon_picks_up_gold(&view, is_gold, self.locale);
            say(events, &line);
        }
    }

    /// `*in_rooms(x, y, SHOPBASE)`: `c` is in a shop, its walls and its door
    /// included.
    // C: hack.c in_rooms
    fn in_shop(&self, c: Coord) -> bool {
        self.level.rooms.iter().any(|r| {
            r.room_type == RoomType::Shop
                && (r.x1..=r.x2).contains(&c.x)
                && (r.y1..=r.y2).contains(&c.y)
        })
    }

    /// C `mpickstuff(mon)`: `mon` picks up the first stack it likes where it
    /// stands, or the part of it that it can carry. True when it did.
    // C: mon.c mpickstuff
    pub fn mpickstuff(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) -> bool {
        let m = &self.arena.actors[mon];
        let (at, tame) = (m.coord, m.is_tame);
        let in_shop = self.in_shop(at);
        // prevent shopkeepers from leaving the door of their shop
        // not modelled: which shop is his, ESHK's shoproom and shoplevel (M5c)
        if m.mon.isshk && in_shop {
            return false;
        }
        // non-tame monsters normally don't go shopping
        if !tame && in_shop && self.rn2(25) != 0 {
            return false;
        }
        // item in a pool, but monster can't swim
        if !self.could_reach_item(mon, at) {
            return false;
        }
        for otmp in self.arena.items_at_floor(at) {
            let carryamt = self.amount_to_take(mon, otmp);
            if carryamt == 0 {
                continue;
            }
            // handle cases where the critter can only get some
            let taken = if carryamt == self.arena.items[otmp].quantity {
                otmp
            } else {
                self.splitobj(otmp, carryamt)
            };
            if self.cansee(at) {
                // C names what is left of a split stack. distant_name may have
                // side effects: before the extract from the floor
                let name = self.distant_name(otmp, objnam::doname);
                let view = self.monster_view(mon);
                say(events, &Messages::mon_picks_up(&view, &name, self.locale));
            }
            self.arena.set_location(taken, ItemLocation::Limbo); // remove from floor
            self.mpickobj(mon, taken, events); // may merge and free it
            self.check_gear_next_turn(mon); // let them try to equip it on the next turn
            return true; // pick only one object
        }
        false
    }

    /// How many of the stack the monster wants and can take, 0 for none.
    // C: part of mpickstuff (mon.c)
    fn amount_to_take(&mut self, mon: ActorId, otmp: ItemId) -> u32 {
        // not modelled: is_mines_prize, is_soko_prize, the prizes of the Mines
        // and of Sokoban, which it leaves (M6)
        // Nymphs take everything. Most monsters don't pick up corpses.
        if !self.mon_would_take_item(mon, otmp) {
            return 0;
        }
        let data = self.ruleset.monster_for_actor(&self.arena.actors[mon]);
        if self.otyp(otmp) == Some(K::CORPSE) && data.is_none_or(|d| d.glyph != 'n') {
            // let a handful of corpse types thru to can_carry()
            let thru = self.corpsenm(otmp).is_some_and(|m| {
                let of = &self.ruleset.monsters[m];
                touch_petrifies(of) || of.id == Some(Pm::LIZARD) || acidic(of)
            });
            if !thru {
                return 0;
            }
        }
        if !self.can_touch_safely(mon, otmp) {
            return 0;
        }
        u32::try_from(self.can_carry(mon, otmp)).unwrap_or(0)
    }
}
