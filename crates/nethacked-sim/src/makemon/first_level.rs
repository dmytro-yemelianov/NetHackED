//! The monsters and the shop of the first level (C allmain.c `newgame`).

use nethacked_arena::ItemLocation;
use nethacked_data::ItemKindId;
use nethacked_dungeon::{Room, RoomType};
use nethacked_types::{Buc, Coord};

use crate::world::SimulationWorld;

impl SimulationWorld {
    /// What C's `mklev` puts into the rooms of the first level, with the hero
    /// still nowhere; then she stands on the stairs, and a monster there goes
    /// next to her.
    // not modelled: the shops of C, with their stock (M5c)
    // C: allmain.c newgame
    pub(crate) fn fill_first_level(&mut self) {
        let mut events = Vec::new(); // in_mklev: nothing is told
        let hero = self.hero_coord();
        self.in_mklev = true;
        self.arena.actors[self.player_id].coord = Coord::new_unchecked(0, 0);
        self.fill_rooms_with_monsters(&mut events);
        for room in self.level.rooms.clone() {
            if room.room_type == RoomType::Shop {
                self.create_shopkeeper(room.center(), &mut events);
                self.stock_shop(&room);
            }
        }
        self.in_mklev = false;
        self.arena.actors[self.player_id].coord = hero;
        if let Some(mon) = self.mon_at(hero) {
            self.mnexto(mon, crate::mtravel::RLOC_NOMSG, &mut events);
        }
    }

    /// The merchandise on the floor of a shop, with its price.
    fn stock_shop(&mut self, room: &Room) {
        let items_to_sell = [
            ItemKindId::POT_EXTRA_HEALING,
            ItemKindId::SCR_IDENTIFY,
            ItemKindId::LONG_SWORD,
            ItemKindId::WAN_STRIKING,
            ItemKindId::LEATHER_ARMOR,
        ];
        for (off, kind) in (1..).zip(items_to_sell) {
            let x = (room.x1 + off).min(room.x2.saturating_sub(1));
            let y = (room.y1 + 1).min(room.y2.saturating_sub(1));
            let at = Coord::new_unchecked(x, y);
            if at == room.center() {
                continue;
            }
            let floor = ItemLocation::Floor(at);
            let made = self
                .ruleset
                .create_item_record_by_id(kind, floor, Buc::Uncursed);
            if let Some(item) = made {
                let cost = self.ruleset.item_by_id(kind).map_or(30, |def| def.cost);
                let id = self.arena.spawn_item(item);
                self.shop_goods(id, cost);
            }
        }
    }

    /// The end of C `newgame` (allmain.c:827-850), after the kit: the armor
    /// class it gives, then the monsters the hero notices.
    // not modelled: `com_pager` of the legacy text, an option off in the
    // engine (M8); `welcome` (allmain.c:843), the greeting, which the agent
    // gives (nethacked-agent session.rs `welcome`); `mklev`'s stand-in, the
    // engine's generator (card L2)
    // C: allmain.c newgame
    pub(crate) fn newgame_end(&mut self) {
        self.recompute_hero_ac();
        self.notice_all_mons(true, &mut Vec::new());
    }
}
