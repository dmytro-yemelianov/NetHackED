//! C zap.c `zap_over_floor` and `burn_floor_objects`: what a ray does to
//! the square it passes.

use nethacked_arena::{ItemId, ItemLocation};
use nethacked_data::attack_tables::{zaptype, ZT_COLD, ZT_DEATH, ZT_FIRE, ZT_LIGHTNING};
use nethacked_data::ItemKindId as K;
use nethacked_dungeon::room::rtype::SHOPBASE;
use nethacked_i18n::{DoorLoss, Messages};
use nethacked_types::{BranchId, Coord, DoorState, ItemClass, Tile};

use super::{zt_breath, zt_spell};
use crate::events::GameEvent;
use crate::shk::SHOP_DOOR_COST;
use crate::throw::closed_door;
use crate::world::{say, SimulationWorld};

/// C `PHYS_EXPL_TYPE` (hack.h:1471): an explosion of no element.
pub(crate) const PHYS_EXPL_TYPE: i32 = -1;

/// How the ray destroys a closed door (zap.c:5414-5449); `None` when the door
/// takes it.
// C: zap.c zap_over_floor
fn door_loss(kind: i32, damgtype: i32, exploding: Option<K>) -> Option<DoorLoss> {
    match damgtype {
        ZT_FIRE => Some(DoorLoss::Burns),
        ZT_COLD => Some(DoorLoss::Freezes),
        // death spells/wands don't disintegrate
        ZT_DEATH if kind.abs() == zt_breath(ZT_DEATH) => Some(DoorLoss::Disintegrates),
        ZT_LIGHTNING => Some(DoorLoss::Splinters),
        _ => (exploding == Some(K::WAN_STRIKING)).then_some(DoorLoss::CrashesOpen),
    }
}

impl SimulationWorld {
    /// C `zap_over_floor(x, y, type, shopdamage, ignoremon,
    /// exploding_wand_typ)` (zap.c:5141): the ray of `kind` over `at`; the
    /// change to its range (-1000 at a closed door, which takes it). `shopdamage`
    /// is set when the hero's ray breaks the door of a shop.
    // not modelled: what the ray does to the terrain: a web that burns, ice
    // that melts (melt_ice), a pool that boils into a pit (maketrap(), then
    // dotrap() or mintrap()), water or lava that freezes (bury_objs, then
    // start_melt_ice_timeout), a fountain, iron bars with their add_damage and
    // shopdamage, the clouds of steam and of poison gas (create_gas_cloud) (M6)
    // C: zap.c zap_over_floor
    pub(crate) fn zap_over_floor(
        &mut self,
        at: Coord,
        kind: i32,
        shopdamage: &mut bool,
        ignoremon: bool,
        exploding_wand_typ: Option<K>,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        let see_it = self.cansee(at);
        let mut rangemod = 0;
        let damgtype = zaptype(kind) % 10;
        if kind == PHYS_EXPL_TYPE {
            // this won't have any effect on the floor
            return -1000;
        }
        let yourzap = kind >= 0 && exploding_wand_typ.is_none();
        let mut zapverb = "blast"; // breath attack or wand explosion
        let mut exploding = exploding_wand_typ;
        match exploding {
            None if zaptype(kind) < zt_spell(0) => zapverb = "bolt",
            None if zaptype(kind) < zt_breath(0) => zapverb = "spell",
            Some(K::POT_OIL | K::SCR_FIRE) => exploding = None, // "the blast"
            _ => {}
        }
        self.ray_meets_sdoor(at, (see_it, yourzap, zapverb), events);
        if closed_door(self.level.get_tile(at)) {
            rangemod = -1000;
            match door_loss(kind, damgtype, exploding) {
                Some(loss) => {
                    *shopdamage |= self.ray_breaks_door(at, kind >= 0, loss, see_it, events);
                }
                None => {
                    let ray = (see_it, yourzap, zapverb);
                    self.door_takes_ray(ray, exploding.is_some(), events);
                }
            }
        }
        let objects_here = !self.arena.items_at_floor(at).is_empty();
        if objects_here
            && damgtype == ZT_FIRE
            && self.burn_floor_objects(at, false, kind > 0, events) > 0
            && self.couldsee(at)
        {
            say(
                events,
                Messages::ray_puff_of_smoke(self.blind(), self.locale),
            );
        }
        if !ignoremon {
            if let Some(mon) = self.m_at(at) {
                self.wakeup(mon, kind >= 0, events);
            }
        }
        rangemod
    }

    /// `zap_over_floor`'s secret door (zap.c:5396-5408): it is revealed,
    /// converted into a regular door.
    fn ray_meets_sdoor(
        &mut self,
        at: Coord,
        (see_it, yourzap, zapverb): (bool, bool, &str),
        events: &mut Vec<GameEvent>,
    ) {
        let Tile::SecretDoor { locked } = *self.level.get_tile(at) else {
            return;
        };
        self.cvt_sdoor_to_door(at, locked);
        if see_it {
            let line = Messages::ray_reveals_secret_door(yourzap, zapverb, self.locale);
            say(events, &line);
        } else if self.current_branch == BranchId::RogueLevel {
            self.draft_message(false, events); // "You feel a draft." (open doorway)
        }
    }

    /// `zap_over_floor`'s closed door that stays (zap.c:5451-5462).
    // C: zap.c zap_over_floor
    fn door_takes_ray(
        &self,
        (see_it, yourzap, zapverb): (bool, bool, &str),
        exploding: bool,
        events: &mut Vec<GameEvent>,
    ) {
        if see_it && exploding {
            say(events, Messages::door_remains_intact(self.locale));
        } else {
            let line = Messages::door_absorbs(yourzap, zapverb, see_it, self.locale);
            say(events, &line);
        }
    }

    /// `zap_over_floor`'s closed door that is destroyed (zap.c:5463-5488). True
    /// when it is a shop's and the hero, not a monster, broke it.
    // not modelled: picking_at, stop_occupation and reset_pick of a hero who
    // picks its lock (M6)
    // C: zap.c zap_over_floor
    fn ray_breaks_door(
        &mut self,
        at: Coord,
        by_hero: bool,
        loss: DoorLoss,
        see_it: bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let in_shop = !self.in_rooms(at, SHOPBASE).is_empty();
        if in_shop {
            self.add_damage(at, if by_hero { SHOP_DOOR_COST } else { 0 });
        }
        let state = match loss {
            DoorLoss::Splinters | DoorLoss::CrashesOpen => DoorState::Broken,
            _ => DoorState::NoDoor,
        };
        let trapped = false;
        self.level.set_tile(at, Tile::Door { state, trapped });
        self.recalc_block_point(at);
        if see_it {
            say(events, Messages::door_seen_to_break(loss, self.locale));
        } else if let Some(line) = Messages::door_sensed_to_break(loss, self.locale) {
            say(events, line);
        } else if let Some(you) = self.you_hear() {
            say(
                events,
                &Messages::door_heard_to_break(you, loss, self.locale),
            );
        }
        in_shop && by_hero
    }

    /// C `burn_floor_objects(x, y, give_feedback, u_caused)` (zap.c:4598):
    /// scrolls, spellbooks and globs of green slime on `at` burn, each one
    /// on `rn2(3)` 0; the number burned.
    // not modelled: ignite_items, a candle or lamp the fire lights (M7)
    // C: zap.c burn_floor_objects
    pub(crate) fn burn_floor_objects(
        &mut self,
        at: Coord,
        give_feedback: bool,
        u_caused: bool,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        let mut cnt = 0;
        for obj in self.arena.items_at_floor(at) {
            let burnable = match self.oclass(obj) {
                Some(ItemClass::Scroll | ItemClass::Spellbook) => true,
                Some(ItemClass::Food) => self.otyp(obj) == Some(K::GLOB_OF_GREEN_SLIME),
                _ => false,
            };
            if !burnable {
                continue;
            }
            if matches!(self.otyp(obj), Some(K::SCR_FIRE | K::SPE_FIREBALL))
                || self.obj_resists(obj, 2, 100)
            {
                continue;
            }
            let scrquan = self.arena.items[obj].quantity;
            let delquan = (0..scrquan).filter(|_| self.rn2(3) == 0).count() as u32;
            if delquan == 0 {
                continue;
            }
            // save name before potential delobj()
            let names = give_feedback.then(|| self.burnt_names(obj, at, scrquan));
            // useupf(), which charges, only if hero caused damage
            if u_caused {
                self.useupf(obj, delquan, events);
            } else if delquan < scrquan {
                self.arena.items[obj].quantity -= delquan;
                self.set_own_weight(obj);
            } else {
                self.delobj(obj, events);
            }
            cnt += delquan as i32;
            if let Some((one, many)) = names {
                let line =
                    Messages::floor_objects_burn(i64::from(delquan), &one, &many, self.locale);
                say(events, &line);
            }
        }
        cnt
    }

    /// C `useupf(obj, numused)`: `numused` of a floor stack are used up; a
    /// stack with more is split first, so the rest keeps its object.
    // C: invent.c useupf
    pub(crate) fn useupf(&mut self, obj: ItemId, numused: u32, events: &mut Vec<GameEvent>) {
        let otmp = if self.arena.items[obj].quantity > numused {
            self.splitobj(obj, numused)
        } else {
            obj
        };
        let at = match self.arena.items[otmp].location {
            ItemLocation::Floor(c) => Some(c),
            _ => None,
        };
        if let Some(at) = at.filter(|&c| !self.attack.mon_moving && self.costly_spot(c)) {
            // C `strchr(u.urooms, *in_rooms(x, y, 0))`, true for no room
            let room = self.in_rooms(at, 0).first().copied().unwrap_or(0);
            if room == 0 || crate::shk::cstr(&self.hero_rooms.urooms).contains(&room) {
                self.addtobill(otmp, false, false, false, events);
            } else {
                let _ = self.stolen_value(otmp, at, false, false, events);
            }
        }
        self.delobj(otmp, events);
        // not modelled: a hero hidden under the stack, in the form of a hider,
        // hides again (`hideunder`, M7)
    }

    /// `burn_floor_objects`'s names of one and of two of `obj` (zap.c:4625-4632).
    fn burnt_names(&mut self, obj: ItemId, at: Coord, scrquan: u32) -> (String, String) {
        let name = |w: &mut Self, quan: u32| {
            w.arena.items[obj].quantity = quan;
            if at == w.hero_coord() {
                w.xname(obj)
            } else {
                w.distant_name(obj, nethacked_i18n::objnam::xname)
            }
        };
        let one = name(self, 1);
        let many = name(self, 2);
        self.arena.items[obj].quantity = scrquan;
        (one, many)
    }
}
