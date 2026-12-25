//! A potion that hits the hero or a monster (C `potionhit`).

use nethacked_arena::{ActorId, ItemId};
use nethacked_data::{mondata, ItemKindId as K, MonsterDef, WornMask};
use nethacked_dungeon::room::rtype::SHOPBASE;
use nethacked_i18n::{CrashOn, Messages, PotionLine};
use nethacked_types::{Buc, Coord};

use super::{POTHIT_HERO_THROW, POTHIT_OTHER_THROW};
use crate::attributes::Attr;
use crate::end::Killer;
use crate::events::GameEvent;
use crate::props::effects::dist2;
use crate::trap::parts::Part;
use crate::world::{maybe_half_phys, say, SimulationWorld};

impl SimulationWorld {
    /// C `potionhit(mon, obj, how)`: the potion `obj` breaks on `mon`, who
    /// may be the hero, and is used up; `how` is a `POTHIT_*`.
    // C: potion.c potionhit
    pub(crate) fn potionhit(
        &mut self,
        mon: ActorId,
        obj: ItemId,
        how: i32,
        events: &mut Vec<GameEvent>,
    ) {
        let botlnam = self.bottlename();
        let isyou = mon == self.player_id;
        let at = self.arena.actors[mon].coord;
        let (mut distance, mut saddle) = (0, None);
        if isyou {
            if self.potion_on_her_head(botlnam, how, events) {
                return;
            }
        } else {
            saddle = self.potion_hits_saddle(mon, obj);
            distance = dist2(self.hero_coord(), at);
            self.potion_crashes(mon, botlnam, saddle.is_some(), events);
            let glances = self.rn2(5) != 0;
            let m = &mut self.arena.actors[mon];
            if glances && m.hp > 1 && saddle.is_none() {
                m.hp -= 1;
            }
        }
        // oil doesn't instantly evaporate; neither does a saddle hit
        if self.otyp(obj) != Some(K::POT_OIL) && saddle.is_none() && self.cansee(at) {
            let verb = (self.locale == nethacked_types::Locale::En).then_some("evaporate");
            let name = self.tobjnam_observe(obj, verb);
            say(events, &Messages::potion_evaporates(&name, self.locale));
        }
        if isyou {
            self.potion_on_her(obj, events);
        } else if let Some(saddle) = saddle {
            self.potion_on_saddle(mon, obj, saddle, events);
        } else {
            self.potion_on_monster(mon, obj, how <= POTHIT_HERO_THROW, events);
        }
        if self.ending.game.is_some() {
            return;
        }
        self.potion_spent(obj, at, distance, events);
    }

    /// The bottle on the hero's head; whether it ended the game.
    // C: potion.c potionhit
    fn potion_on_her_head(&mut self, botlnam: &str, how: i32, events: &mut Vec<GameEvent>) -> bool {
        let head = self.body_part(self.player_id, Part::Head);
        let line = Messages::bottle_crashes_on_you(botlnam, head, self.locale);
        say(events, &line);
        let dmg = maybe_half_phys(self.rnd(2) as i32, self.half_physical_damage());
        let what = if how == POTHIT_OTHER_THROW {
            "propelled potion" // scatter
        } else {
            "thrown potion"
        };
        self.losehp(dmg, Killer::an(what), events)
    }

    /// The saddle of `mon`, if this potion hits it: sometimes, and water
    /// more often.
    // C: potion.c potionhit
    fn potion_hits_saddle(&mut self, mon: ActorId, obj: ItemId) -> Option<ItemId> {
        let worn = self.arena.actors[mon].mon.misc_worn_check;
        if worn & WornMask::W_SADDLE.bits() == 0 {
            return None;
        }
        let saddle = self.which_armor(mon, WornMask::W_SADDLE)?;
        let buc = self.arena.items[obj].buc;
        let hit = self.rn2(10) == 0
            || (self.otyp(obj) == Some(K::POT_WATER)
                && ((self.rnl(10) > 7 && buc == Buc::Cursed)
                    || (self.rnl(10) < 4 && buc == Buc::Blessed)
                    || self.rn2(3) == 0));
        hit.then_some(saddle)
    }

    /// "The flask crashes on the newt's head and breaks into shards."
    // C: potion.c potionhit
    fn potion_crashes(
        &mut self,
        mon: ActorId,
        botlnam: &str,
        hit_saddle: bool,
        events: &mut Vec<GameEvent>,
    ) {
        if !self.cansee(self.arena.actors[mon].coord) {
            say(events, PotionLine::Crash.text(self.locale));
            return;
        }
        let on = if hit_saddle {
            CrashOn::Saddle
        } else if !self.mdat(mon).is_some_and(mondata::has_head) {
            CrashOn::Whole
        } else if self.attack.notonhead {
            CrashOn::Body
        } else {
            CrashOn::Head
        };
        let view = self.monster_view(mon);
        let line = Messages::bottle_crashes_on(botlnam, &view, on, self.locale);
        say(events, &line);
    }

    /// What the potion does to the hero it broke on.
    // C: potion.c potionhit
    fn potion_on_her(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        match self.otyp(obj) {
            Some(K::POT_OIL) if self.arena.items[obj].obj.lamplit => {
                self.explode_oil(obj, self.hero_coord(), events);
            }
            Some(K::POT_POLYMORPH) => {
                let strange = Messages::feel_a_little_strange(self.hallucination(), self.locale);
                say(events, strange);
                if !self.unchanging() && !self.antimagic() {
                    self.polyself(0, events); // POLY_NOFLAGS
                }
            }
            Some(K::POT_ACID) if !self.acid_resistance() => {
                let buc = self.arena.items[obj].buc;
                let line = match buc {
                    Buc::Blessed => PotionLine::BurnsALittle,
                    Buc::Cursed => PotionLine::BurnsALot,
                    Buc::Uncursed => PotionLine::Burns,
                };
                say(events, line.text(self.locale));
                let dmg = self.acid_dmg(buc);
                let dmg = maybe_half_phys(dmg, self.half_physical_damage());
                self.losehp(dmg, Killer::an("potion of acid"), events);
            }
            _ => {}
        }
    }

    /// C `d(obj->cursed ? 2 : 1, obj->blessed ? 4 : 8)`.
    pub(super) fn acid_dmg(&mut self, buc: Buc) -> i32 {
        let n = if buc == Buc::Cursed { 2 } else { 1 };
        let sides = if buc == Buc::Blessed { 4 } else { 8 };
        self.d(n, sides) as i32
    }

    /// What the potion does to the saddle of `mon`: water blesses, curses or
    /// wets it; a polymorph is not allowed.
    // C: potion.c potionhit
    fn potion_on_saddle(
        &mut self,
        mon: ActorId,
        obj: ItemId,
        saddle: ItemId,
        events: &mut Vec<GameEvent>,
    ) {
        let m = &self.arena.actors[mon];
        let useeit = !self.blind() && self.canseemon(m) && self.cansee(m.coord);
        let view = self.monster_view(mon);
        let english = self.locale == nethacked_types::Locale::En;
        let mut affected = false;
        if self.otyp(obj) == Some(K::POT_WATER) {
            let glow = self.aobjnam_observe(saddle, english.then_some("glow"));
            let glows = Messages::saddle_glows(&view, &glow, self.locale);
            affected = self.H2Opotion_dip(obj, saddle, useeit, &glows, events);
        }
        if useeit && !affected {
            let get = self.aobjnam_observe(saddle, english.then_some("get"));
            say(events, &Messages::saddle_gets_wet(&view, &get, self.locale));
        }
    }

    /// The end of `potionhit`: who is near breathes it, the shop's bill, and
    /// the potion is gone.
    // C: potion.c potionhit
    fn potion_spent(&mut self, obj: ItemId, at: Coord, distance: i64, events: &mut Vec<GameEvent>) {
        let near = distance == 0 || {
            let dex = self.acurr(Attr::Dex);
            distance < 3 && self.rn2(((1 + dex) / 2) as u32) == 0
        };
        // potionbreathe() does its own docall()
        if near && self.takes_vapors() {
            self.potionbreathe(obj, events);
        } else if self.arena.items[obj].obj.dknown && self.cansee(at) {
            self.trycall(obj);
        }
        if self.hero_rooms.ushops[0] != 0 && self.arena.items[obj].obj.unpaid {
            let here = self.hero_coord();
            let shop = self.in_rooms(here, SHOPBASE).first().copied();
            match shop.and_then(|room| self.shop_keeper(room)) {
                None => self.arena.items[obj].obj.unpaid = false,
                // thrown by a monster
                Some(shkp) if self.attack.mon_moving => self.subfrombill(obj, shkp, events),
                Some(shkp) => {
                    let peaceful = self.arena.actors[shkp].is_peaceful;
                    self.stolen_value(obj, here, peaceful, false, events);
                }
            }
        }
        self.obfree(obj);
    }

    /// Whether the rule `is` holds of `mon`'s kind.
    pub(super) fn mon_is(&self, mon: ActorId, is: fn(&MonsterDef) -> bool) -> bool {
        self.mdat(mon).is_some_and(is)
    }
}
