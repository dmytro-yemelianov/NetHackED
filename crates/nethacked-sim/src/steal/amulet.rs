//! What the covetous take (C steal.c `stealamulet`) and what a mimic keeps
//! (`maybe_absorb_item`).

use nethacked_arena::{ActorId, ItemId, ItemLocation};
use nethacked_core::ac::ArmorSlot;
use nethacked_data::{mondata, ItemKindId as K, WornMask};
use nethacked_i18n::grammar::otense;
use nethacked_i18n::monnam::{monnam_cap, some_monnam_cap};
use nethacked_i18n::Messages;
use nethacked_types::ItemClass;

use crate::events::GameEvent;
use crate::mtravel::RLOC_MSG;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `any_quest_artifact(o)`: `oartifact >= ART_ORB_OF_DETECTION`; the
    /// artifacts' kinds follow C's `artilist`, the quest artifacts last.
    fn any_quest_artifact(&self, o: ItemId) -> bool {
        let quest = K::ART_ORB_OF_DETECTION.0..=K::ART_EYE_OF_THE_AETHIOPICA.0;
        self.otyp(o).is_some_and(|k| quest.contains(&k.0))
    }

    /// One of `found`, C's walk that keeps the last one, or picks the
    /// `rnd(n)`th when there are more.
    fn pick_one(&mut self, found: Vec<ItemId>) -> Option<ItemId> {
        match found.len() {
            0 | 1 => found.last().copied(),
            n => Some(found[self.rnd(n as u32) as usize - 1]),
        }
    }

    /// C `stealamulet(mtmp)`: a quest artifact (any role's), else the Amulet,
    /// the Bell, the Book or the Candelabrum, fakes too unless the thief is
    /// the Wizard; outer gear comes off first; the thief may teleport.
    // C: steal.c stealamulet
    pub fn stealamulet(&mut self, mtmp: ActorId, events: &mut Vec<GameEvent>) {
        let pack = self.invent();
        let quest = pack
            .iter()
            .copied()
            .filter(|o| self.any_quest_artifact(*o))
            .collect();
        let mut otmp = self.pick_one(quest);
        if otmp.is_none() {
            let has = |k| pack.iter().any(|o| self.otyp(*o) == Some(k));
            let (real, fake) = if self.hero_has_amulet() {
                (K::AMULET_OF_YENDOR, Some(K::FAKE_AMULET_OF_YENDOR))
            } else if has(K::BELL_OF_OPENING) {
                (K::BELL_OF_OPENING, Some(K::BELL))
            } else if has(K::SPE_BOOK_OF_THE_DEAD) {
                (K::SPE_BOOK_OF_THE_DEAD, None)
            } else if has(K::CANDELABRUM_OF_INVOCATION) {
                (K::CANDELABRUM_OF_INVOCATION, None)
            } else {
                return; // you have nothing of special interest
            };
            let iswiz = self.arena.actors[mtmp].mon.iswiz;
            let wanted = |o: &ItemId| {
                let k = self.otyp(*o);
                k == Some(real) || (k.is_some() && k == fake && !iswiz)
            };
            let found = pack.iter().copied().filter(wanted).collect();
            otmp = self.pick_one(found);
        }
        if let Some(otmp) = otmp {
            self.snatch_amulet(mtmp, otmp, events);
        }
    }

    /// steal.c:736-765: the gear over `otmp` comes off (a cloak, a suit, the
    /// weapons over gloves, gloves over a ring), then `otmp`; the thief takes
    /// it and teleports if she can.
    fn snatch_amulet(&mut self, mtmp: ActorId, otmp: ItemId, events: &mut Vec<GameEvent>) {
        let worn = |w: &Self, s| w.worn_in(s);
        let ring = |w: &Self| w.owornmask(otmp).intersects(WornMask::W_RING);
        let (uarm, uarmu) = (worn(self, ArmorSlot::Suit), worn(self, ArmorSlot::Shirt));
        if let Some(uarmc) =
            worn(self, ArmorSlot::Cloak).filter(|_| Some(otmp) == uarm || Some(otmp) == uarmu)
        {
            self.worn_item_removal(mtmp, uarmc, events);
        }
        if let Some(uarm) = worn(self, ArmorSlot::Suit).filter(|_| Some(otmp) == uarmu) {
            self.worn_item_removal(mtmp, uarm, events);
        }
        let uarmg = worn(self, ArmorSlot::Gloves);
        if Some(otmp) == uarmg || (ring(self) && uarmg.is_some()) {
            if let Some(uwep) = self.uwep() {
                // gloves are about to be unworn; unwield weapon(s) first
                if let Some(swap) = self.uswapwep().filter(|_| self.worn.twoweap()) {
                    self.worn_item_removal(mtmp, swap, events); // clears u.twoweap
                }
                self.worn_item_removal(mtmp, uwep, events);
            }
        }
        if let Some(uarmg) = worn(self, ArmorSlot::Gloves).filter(|_| ring(self)) {
            self.worn_item_removal(mtmp, uarmg, events);
        }
        // finally, steal the target item
        if self.owornmask(otmp).bits() != 0 {
            self.worn_item_removal(mtmp, otmp, events);
        }
        // not modelled: subfrombill, a shop's bill for stolen goods (M5c)
        self.freeinv(otmp);
        let buf = self.doname_observe(otmp);
        events.push(GameEvent::ItemStolen {
            actor: mtmp,
            item: otmp,
        });
        self.mpickobj(mtmp, otmp, events);
        let who = some_monnam_cap(&self.monster_view(mtmp), self.locale);
        say(events, &Messages::steals_obj(&who, &buf, self.locale));
        let teleports = self.mdat(mtmp).is_some_and(mondata::can_teleport);
        if teleports && !self.tele_restrict(mtmp, events) {
            self.rloc(mtmp, RLOC_MSG, events);
        }
        self.encumber_msg(events);
    }

    /// C `maybe_absorb_item(mon, obj, ochance, achance)`: a mimic poked with
    /// `obj` may keep it (`ochance`, `achance` percent for an artifact).
    // not modelled: uball and uchain (M6); touch_artifact, an artifact the
    // mimic cannot touch (M7); body_part(HAND) of a polymorphed hero (M7)
    // C: steal.c maybe_absorb_item
    pub fn maybe_absorb_item(
        &mut self,
        mon: ActorId,
        obj: ItemId,
        (ochance, achance): (u32, u32),
        events: &mut Vec<GameEvent>,
    ) {
        if self.arena.items[obj].class == ItemClass::Rock
            || self.obj_resists(obj, 100 - ochance, 100 - achance)
        {
            return;
        }
        let loc = self.locale;
        if self.arena.items[obj].location == ItemLocation::CarriedBy(self.player_id) {
            if self.owornmask(obj).bits() != 0 {
                self.remove_worn_item(obj, events);
            }
            // not modelled: subfrombill, a shop's bill (M5c)
            let yname = self.yname_observe(obj);
            let line = if self.cansee(self.arena.actors[mon].coord) {
                let who = some_monnam_cap(&self.monster_view(mon), loc);
                let plural = self.arena.items[obj].quantity > 1;
                Messages::absorbs_from_you(&who, &yname, plural, loc)
            } else {
                let are = otense(self.is_plural(obj), "are");
                Messages::pulled_from_your(&yname, &are, self.bimanual(Some(obj)), loc)
            };
            say(events, &line);
            self.freeinv(obj);
            self.encumber_msg(events);
        } else if self.canspotmon(&self.arena.actors[mon]) {
            // not carried; presumably thrown or kicked
            let who = monnam_cap(&self.monster_view(mon), loc);
            let yname = self.yname_observe(obj);
            say(events, &Messages::absorbs(&who, &yname, loc));
        }
        // add to mon's inventory
        self.mpickobj(mon, obj, events);
    }
}
