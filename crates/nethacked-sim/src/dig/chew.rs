//! A hero whose form eats rock or metal chews her way through (C hack.c
//! `still_chewing`).

use nethacked_arena::ItemId;
use nethacked_data::mondata::{metallivorous, needspick, tunnels};
use nethacked_data::ItemKindId as K;
use nethacked_dungeon::room::rtype::SHOPBASE;
use nethacked_i18n::{ChewDone, ChewTarget, Messages};
use nethacked_types::{Coord, DamageType, DoorState, Tile};

use crate::events::GameEvent;
use crate::monmove::resist::dmgtype;
use crate::shk::SHOP_DOOR_COST;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `tunnels(youmonst.data) && !needspick(youmonst.data)`: she eats
    /// rock, doors and boulders.
    // C: part of hack.c test_move
    pub(crate) fn chews_rock(&self) -> bool {
        self.youmonst_data()
            .is_some_and(|d| tunnels(d) && !needspick(d))
    }

    /// The forms that rust, corrode or eat iron bars.
    // C: part of hack.c test_move
    pub(crate) fn chews_bars(&self) -> bool {
        self.youmonst_data().is_some_and(|d| {
            dmgtype(d, DamageType::Rust) || dmgtype(d, DamageType::Corrode) || metallivorous(d)
        })
    }

    /// C `still_chewing(x, y)`: she chews on the wall, door, bars or boulder
    /// at `at`. Whether it is still in her way.
    // not modelled: livelog of the first meal (M8)
    // C: hack.c still_chewing
    pub(crate) fn still_chewing(&mut self, at: Coord, events: &mut Vec<GameEvent>) -> bool {
        let loc = self.locale;
        let boulder = self.floor_boulder_at(at);
        if self.carry.digging.down {
            self.carry.digging = Default::default(); // not continuing prev dig (w/ pick-axe)
        }
        let what = self.chew_target(at, boulder);
        let bars = *self.level.get_tile(at) == Tile::IronBars;
        // may_dig() checks W_NONDIGGABLE but doesn't handle iron bars
        let hard = !self.may_dig(at) || (bars && self.level.sq(at).nondiggable);
        let eats_metal = self.youmonst_data().is_some_and(metallivorous);
        if boulder.is_none() && hard {
            say(events, Messages::hurt_your_teeth(what, loc));
            self.nomul();
            return true;
        }
        if bars && eats_metal && self.player_nutrition > 1500 {
            // finishing eating via 'morehungry()' doesn't handle choking
            say(events, Messages::too_full_for_bars(loc));
            self.nomul();
            return true;
        }
        if self.chews_on(at, what, events) {
            return true;
        }
        // Okay, you've chewed through something
        self.conducts.food += 1;
        self.player_nutrition += self.rnd(20) as i32;
        if let Some(boulder) = boulder {
            self.delobj(boulder, events); // boulder goes bye-bye
            say(events, Messages::chewed_through(ChewDone::Boulder, loc)); // yum
            self.recalc_block_point(at);
            let tile = self.level.get_tile(at);
            // the location could still block
            if tile.is_obstructed() || tile.is_closed_door() || self.floor_boulder_at(at).is_some()
            {
                self.carry.digging = Default::default(); // reset dig state
                return true;
            }
        } else {
            self.chew_opens(at, eats_metal, events);
        }
        self.carry.digging = Default::default();
        false
    }

    /// What C's lines call the thing at `at`.
    // C: part of hack.c still_chewing
    fn chew_target(&self, at: Coord, boulder: Option<ItemId>) -> ChewTarget {
        let tile = self.level.get_tile(at);
        match boulder {
            Some(_) => ChewTarget::Boulder,
            None if self.is_tree(at) => ChewTarget::Tree,
            None if tile.is_obstructed() => ChewTarget::Rock,
            None if *tile == Tile::IronBars => ChewTarget::Bars,
            None => ChewTarget::Door,
        }
    }

    /// `still_chewing`'s bites: the first, or one more that is not enough.
    // C: part of hack.c still_chewing
    fn chews_on(&mut self, at: Coord, what: ChewTarget, events: &mut Vec<GameEvent>) -> bool {
        let (level, udaminc) = (self.dig_level(), self.progress.udaminc);
        // solid rock takes more work & time to dig through
        let rock = self.level.get_tile(at).is_obstructed() && !self.is_tree(at);
        let digging = &mut self.carry.digging;
        if !digging.chew || digging.pos != Some(at) || digging.level != level {
            (digging.down, digging.chew, digging.warned) = (false, true, false);
            (digging.pos, digging.level) = (Some(at), level);
            digging.effort = if rock { 30 } else { 60 } + udaminc;
            say(events, Messages::start_chewing(what, self.locale));
        } else {
            digging.effort += 30 + udaminc;
            if digging.effort > 100 {
                return false;
            }
            say(events, Messages::continue_chewing(what, self.locale));
        }
        self.watch_dig(None, at, false, events);
        true
    }

    /// `still_chewing`'s end, but for a boulder: the square opens, she is
    /// told, and a shopkeeper wants his wall or his door paid.
    // C: part of hack.c still_chewing
    fn chew_opens(&mut self, at: Coord, eats_metal: bool, events: &mut Vec<GameEvent>) {
        let shopedge = !self.in_rooms(at, SHOPBASE).is_empty();
        let mut dmgtxt = None;
        let done = match self.level.get_tile(at).clone() {
            tile if tile.is_wall() => {
                if shopedge {
                    self.add_damage(at, 10 * i64::from(self.acurrstr())); // SHOP_WALL_DMG
                    dmgtxt = Some("damage");
                }
                self.level.set_tile(at, self.dug_wall(at));
                Some(ChewDone::Wall)
            }
            _ if self.is_tree(at) => {
                self.level.set_tile(at, Tile::Room);
                Some(ChewDone::Tree)
            }
            Tile::IronBars => {
                if eats_metal {
                    // arbitrary amount; unlike proper eating, nutrition is
                    // bestowed in a lump sum at the end
                    let iron_ball = self.ruleset.item_by_id(K::HEAVY_IRON_BALL);
                    let nut = iron_ball.map_or(0, |d| d.weight as i32);
                    self.more_hungry(-nut, events);
                }
                let here = at == self.hero_coord();
                self.dissolve_bars(at, events);
                Some(ChewDone::Bars { here })
            }
            Tile::SecretDoor { trapped, .. } => {
                self.chew_door(at, trapped, "secret door", ChewDone::SecretDoor, events)
            }
            Tile::Door { trapped, .. } => {
                if shopedge {
                    self.add_damage(at, SHOP_DOOR_COST);
                    dmgtxt = Some("break");
                }
                self.chew_door(at, trapped, "door", ChewDone::Door, events)
            }
            _ => {
                self.level.set_tile(at, Tile::Corr);
                Some(ChewDone::Rock)
            }
        };
        self.recalc_block_point(at);
        if let Some(done) = done {
            say(events, Messages::chewed_through(done, self.locale));
        }
        if let Some(dmgtxt) = dmgtxt {
            self.pay_for_damage(dmgtxt, false, events);
        }
    }

    /// The door is broken; a trapped one goes off instead, and leaves none.
    // C: part of hack.c still_chewing
    fn chew_door(
        &mut self,
        at: Coord,
        booby: bool,
        item: &str,
        done: ChewDone,
        events: &mut Vec<GameEvent>,
    ) -> Option<ChewDone> {
        let state = match booby {
            true => DoorState::NoDoor,
            false => DoorState::Broken,
        };
        let trapped = false;
        self.level.set_tile(at, Tile::Door { state, trapped });
        if booby {
            self.b_trapped(item, false, events);
            return None;
        }
        Some(done)
    }
}
