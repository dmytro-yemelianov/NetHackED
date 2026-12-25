//! A monster's bullwhip against the hero's weapon (C muse.c `find_misc` and
//! `use_misc`, `MUSE_BULLWHIP`).

use nethacked_arena::{ActorId, ItemId};
use nethacked_data::{ItemKindId as K, Material};
use nethacked_i18n::Messages;

use crate::events::GameEvent;
use crate::props::effects::dist2;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// `find_misc`'s bullwhip: a hostile `mon` wields it against a hero who
    /// wields a weapon, next to it where it takes her to be, and could let
    /// it go; `rn2(5)` keeps it from trying each turn.
    // C: muse.c find_misc
    pub(super) fn whip_disarms(&mut self, mon: ActorId, obj: ItemId) -> bool {
        let Some(uwep) = self.uwep().filter(|_| !self.arena.actors[mon].is_peaceful) else {
            return false;
        };
        if self.rn2(5) != 0 {
            return false;
        }
        let m = &self.arena.actors[mon];
        let hero = self.hero_coord();
        let next2u = dist2(m.coord, hero) < 3;
        if m.mon.mw != Some(obj) || self.mux(mon) != hero || !next2u || self.plight.uswallow {
            return false;
        }
        let quiet = &mut Vec::new(); // C canletgo(obj, "") says nothing
        self.canletgo(uwep, "", quiet)
            || (self.worn().twoweap()
                && self.uswapwep().is_some_and(|w| self.canletgo(w, "", quiet)))
    }

    /// `use_misc`'s bullwhip: `mon` tries to take the hero's weapon; `rn2(4)`
    /// says where it goes: nowhere, under `mon`, under the hero or into
    /// `mon`'s pack.
    // C: muse.c use_misc
    // not modelled: body_part(HAND) of a polymorphed hero (M7)
    pub(super) fn misc_bullwhip(
        &mut self,
        mon: ActorId,
        vismon: bool,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        let mut where_to = self.rn2(4);
        let quiet = &mut Vec::new(); // C canletgo(obj, "") says nothing
        let uwep = self.uwep();
        let other = match uwep {
            None => true,
            Some(w) => {
                !self.canletgo(w, "", quiet)
                    || (self.worn().twoweap()
                        && self.uswapwep().is_some_and(|s| self.canletgo(s, "", quiet))
                        && self.rn2(2) != 0)
            }
        };
        // none: it shouldn't happen after find_misc
        let Some(obj) = (if other { self.uswapwep() } else { uwep }) else {
            return 0;
        };
        let the_weapon = self.the_xname(obj);
        let hands = self.bimanual(Some(obj));
        let view = self.monster_view(mon);
        if vismon {
            say(
                events,
                &Messages::flicks_bullwhip(&view, hands, self.locale),
            );
        }
        if self.otyp(obj) == Some(K::HEAVY_IRON_BALL) {
            let line = Messages::whip_wraps(vismon, &the_weapon, true, self.locale);
            say(events, &line);
            return 1;
        }
        let line = Messages::whip_wraps(vismon, &the_weapon, false, self.locale);
        say(events, &line); // C urgent_pline
        if self.welded_learn(Some(obj)) {
            let bknown = self.arena.items[obj].obj.bknown;
            let line = Messages::whip_welded(self.is_plural(obj), hands, bknown, self.locale);
            say(events, &line);
            where_to = 0;
        }
        if where_to == 0 {
            say(events, Messages::whip_slips_free(self.locale)); // not `The_whip'
            return 1;
        }
        let silver = self.otyp(obj).map(|k| self.oc_material(k)) == Some(Material::Silver);
        if where_to == 3 && self.mon_hates_silver(mon) && silver {
            // it won't catch a silver weapon: at the hero's feet instead
            where_to = 2;
        }
        self.remove_worn_item(obj, false, events);
        self.freeinv(obj, events);
        self.whip_lands(mon, obj, where_to, (&the_weapon, hands), events);
        1
    }

    /// Where the whip takes `obj`: 1 under `mon`, 2 under the hero, 3 into
    /// `mon`'s pack.
    // C: muse.c use_misc
    fn whip_lands(
        &mut self,
        mon: ActorId,
        obj: ItemId,
        where_to: u32,
        (the_weapon, hands): (&str, bool),
        events: &mut Vec<GameEvent>,
    ) {
        let view = self.monster_view(mon);
        match where_to {
            1 => {
                let line = Messages::whip_yanks_from(&view, the_weapon, hands, self.locale);
                say(events, &line);
                self.place_object_with(obj, self.arena.actors[mon].coord, events);
            }
            2 => {
                let surface = self.surface(self.hero_coord());
                let line = Messages::whip_yanks_to(&view, the_weapon, surface, self.locale);
                say(events, &line);
                self.dropy(obj, events);
            }
            _ => {
                say(
                    events,
                    &Messages::whip_snatches(&view, the_weapon, self.locale),
                );
                self.mpickobj(mon, obj, events);
            }
        }
    }
}
