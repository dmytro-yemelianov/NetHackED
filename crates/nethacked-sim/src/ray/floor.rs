//! C zap.c `zap_over_floor` and `burn_floor_objects`: what a ray does to
//! the square it passes.

use nethacked_arena::{ItemId, ItemLocation};
use nethacked_data::attack_tables::{zaptype, ZT_FIRE};
use nethacked_data::ItemKindId as K;
use nethacked_i18n::Messages;
use nethacked_types::{BranchId, Coord, ItemClass, Tile};

use super::{zt_breath, zt_spell};
use crate::events::GameEvent;
use crate::throw::closed_door;
use crate::world::{say, SimulationWorld};

/// C `PHYS_EXPL_TYPE` (hack.h:1471): an explosion of no element.
pub(crate) const PHYS_EXPL_TYPE: i32 = -1;

impl SimulationWorld {
    /// C `zap_over_floor(x, y, type, shopdamage, ignoremon,
    /// exploding_wand_typ)` (zap.c:5141): the ray of `kind` over `at`; the
    /// change to its range (-1000 at a closed door, which takes it).
    // not modelled: what the ray does to the terrain: a web that burns, ice
    // that melts (melt_ice), a pool that boils into a pit (maketrap(), then
    // dotrap() or mintrap()), water or lava that freezes (bury_objs, then
    // start_melt_ice_timeout), a fountain, iron bars, the clouds of steam
    // and of poison gas (create_gas_cloud); a door that it breaks (M6)
    // C: zap.c zap_over_floor
    pub(crate) fn zap_over_floor(
        &mut self,
        at: Coord,
        kind: i32,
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
            self.ray_meets_door(
                kind,
                damgtype,
                (see_it, yourzap, zapverb),
                exploding,
                events,
            );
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

    /// `zap_over_floor`'s closed door (zap.c:5409-5476): fire, frost,
    /// lightning and disintegration break it (M6); it absorbs the rest.
    // not modelled: add_damage of a shop's bars and door that the ray breaks (M6)
    // C: zap.c zap_over_floor
    fn ray_meets_door(
        &mut self,
        kind: i32,
        damgtype: i32,
        (see_it, yourzap, zapverb): (bool, bool, &str),
        exploding: Option<K>,
        events: &mut Vec<GameEvent>,
    ) {
        use nethacked_data::attack_tables::{ZT_COLD, ZT_DEATH, ZT_LIGHTNING};
        let breaks = match damgtype {
            ZT_FIRE | ZT_COLD | ZT_LIGHTNING => true,
            // death spells/wands don't disintegrate
            ZT_DEATH => kind.abs() == zt_breath(ZT_DEATH),
            _ => exploding == Some(K::WAN_STRIKING),
        };
        if breaks {
            // not modelled: the door that the ray destroys, its line, the
            // shop's bill and stop_occupation() of a hero picking its lock
            // (M6)
            return;
        }
        let line = if !see_it {
            Messages::door_absorbs(yourzap, zapverb, false, self.locale)
        } else if exploding.is_some() {
            Messages::door_remains_intact(self.locale).to_string()
        } else {
            Messages::door_absorbs(yourzap, zapverb, true, self.locale)
        };
        say(events, &line);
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
