//! What a zap does to the objects of a square (zap.c `bhitpile`, `bhito`).

use nethacked_arena::{ItemId, ItemLocation};
use nethacked_data::mondata::{hides_under, nonliving, type_is_pname};
use nethacked_data::{ItemKindId as K, RoleId};
use nethacked_i18n::monnam::{monnam_cap, noname_monnam, Article};
use nethacked_i18n::{grammar, Messages};
use nethacked_types::{Buc, Coord, ItemClass, TrapType};

use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::identify::{is_box, is_container};
use crate::mkobj::CorpstatFlags;
use crate::world::{say, SimulationWorld};

/// What `bhito` says of an object: `res`, and whether the wand is learned.
type Hit = (i32, bool);

impl SimulationWorld {
    /// C `bhitpile(obj, bhito, tx, ty, zz)`: the wand `obj` hits each object
    /// on the square; how many it did something to. `zz` is C's `u.dz`.
    // not modelled: recreate_pile_at, the boulders that a polymorph left under
    // others (M8)
    // C: zap.c bhitpile
    pub(super) fn bhitpile(
        &mut self,
        obj: ItemId,
        at: Coord,
        zz: i32,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        let Some(&topofpile) = self.arena.items_at_floor(at).first() else {
            return 0;
        };
        let hidingunder =
            zz != 0 && self.plight.uundetected && self.youmonst_data().is_some_and(hides_under);
        let mut first = true;
        if matches!(self.otyp(obj), Some(K::WAN_STRIKING | K::SPE_FORCE_BOLT)) {
            if self.trap_at(at) == Some(TrapType::Statue)
                && (self.activate_statue_trap(Some(at), at, true, events)).is_some()
            {
                self.learnwand(obj);
            }
            // the top item was a statue which activated
            first = self.arena.items_at_floor(at).first() == Some(&topofpile);
        }
        self.zapping.poly_zapped = -1;
        let mut hitanything = 0;
        for otmp in self.arena.items_at_floor(at) {
            if hidingunder {
                // down skips the item she hides under, up skips all the others
                let covers = std::mem::take(&mut first);
                if covers == (zz > 0) {
                    continue;
                }
            }
            let item = self.arena.items.get(otmp);
            if item.is_some_and(|item| item.location == ItemLocation::Floor(at)) {
                hitanything += self.bhito(otmp, obj, events);
            }
            if self.ending.game.is_some() {
                return hitanything;
            }
        }
        if self.zapping.poly_zapped >= 0 {
            if let Some(&top) = self.arena.items_at_floor(at).first() {
                self.create_polymon(top, self.zapping.poly_zapped, events);
            }
        }
        if hidingunder {
            self.maybe_unhide_at(at, events); // the pile might be gone
            self.plight.uundetected &= !self.arena.items_at_floor(at).is_empty();
        }
        self.fill_pit(at, events);
        hitanything
    }

    /// C `bhito(obj, otmp)`: the wand or the spell `otmp` hits the object
    /// `obj`; nonzero if it had any effect.
    // C: zap.c bhito
    pub fn bhito(&mut self, obj: ItemId, otmp: ItemId, events: &mut Vec<GameEvent>) -> i32 {
        if obj == otmp {
            return 0;
        }
        let item = &mut self.arena.items[obj].obj;
        if item.bypass {
            if self.zapping.bypasses {
                return 0;
            }
            item.bypass = false;
        }
        let Some(wand) = self.otyp(otmp) else {
            return 0;
        };
        let (res, learn_it) = if self.worn.uball == Some(obj) {
            (0, false)
        } else if self.worn.uchain == Some(obj) {
            let opens = matches!(wand, K::WAN_OPENING | K::SPE_KNOCK);
            if opens {
                self.unpunish(events);
            }
            (i32::from(opens), opens)
        } else {
            self.bhito_by_kind(obj, otmp, wand, events)
        };
        if learn_it {
            self.learnwand(otmp);
        }
        res
    }

    /// `bhito`'s switch.
    // C: part of zap.c bhito
    fn bhito_by_kind(
        &mut self,
        obj: ItemId,
        otmp: ItemId,
        wand: K,
        events: &mut Vec<GameEvent>,
    ) -> Hit {
        match wand {
            K::WAN_POLYMORPH | K::SPE_POLYMORPH => self.bhito_polymorph(obj, otmp, events),
            K::WAN_PROBING => self.bhito_probing(obj, events),
            K::WAN_STRIKING | K::SPE_FORCE_BOLT => self.bhito_striking(obj, events),
            K::WAN_CANCELLATION | K::SPE_CANCELLATION => {
                self.cancel_item(obj, events);
                (1, false)
            }
            K::SPE_DRAIN_LIFE => {
                self.drain_item(Some(obj), true, events);
                (1, false)
            }
            K::WAN_TELEPORTATION | K::SPE_TELEPORT_AWAY => {
                let from = self.get_obj_location(obj);
                self.rloco(obj, events);
                if let Some(from) = from {
                    self.maybe_unhide_at(from, events);
                }
                (1, false)
            }
            K::WAN_MAKE_INVISIBLE => (1, false),
            K::WAN_UNDEAD_TURNING | K::SPE_TURN_UNDEAD => self.bhito_undead(obj, events),
            K::WAN_OPENING | K::SPE_KNOCK | K::WAN_LOCKING | K::SPE_WIZARD_LOCK => {
                let res = self.otyp(obj).is_some_and(is_box) && self.boxlock(obj, otmp, events);
                (i32::from(res), res)
            }
            K::SPE_STONE_TO_FLESH => (self.stone_to_flesh_obj(obj, events), false),
            _ => (0, false), // slow and speed monster, nothing, the healing spells
        }
    }

    /// `bhito` of polymorph.
    // not modelled: livelog_printf of the first one (M8)
    // C: part of zap.c bhito
    fn bhito_polymorph(&mut self, obj: ItemId, otmp: ItemId, events: &mut Vec<GameEvent>) -> Hit {
        if self.obj_unpolyable(obj) {
            return (0, false);
        }
        self.conducts.polypiles += 1; // KMH, conduct
        if self.otyp(obj).is_some_and(is_box) {
            self.boxlock(obj, otmp, events);
        }
        if !self.obj_shudders(obj) {
            self.poly_obj(obj, None, events);
            return (1, false);
        }
        let here = self.hero_coord();
        let cover = self.arena.items_at_floor(here).first() == Some(&obj)
            && self.plight.uundetected
            && self.youmonst_data().is_some_and(hides_under);
        let seen = (self.get_obj_location(obj)).is_some_and(|c| self.cansee(c));
        self.do_osshock(obj, events);
        if cover {
            // eek - your cover might have been blown
            self.plight.uundetected = !self.arena.items_at_floor(here).is_empty();
        }
        (1, seen)
    }

    /// `bhito` of probing.
    // C: part of zap.c bhito
    fn bhito_probing(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) -> Hit {
        let mut res = !self.dknown(obj);
        self.observe_object(obj); // now "seen (up close)"
        let otyp = self.otyp(obj);
        if otyp.is_some_and(is_container) || otyp == Some(K::STATUE) {
            self.probe_container(obj, events);
            res = true;
        } else if otyp == Some(K::TIN) {
            let state = &mut self.arena.items[obj].obj;
            // don't learn wand if tin is already known
            res |= !state.known || !state.cknown;
            (state.known, state.cknown) = (true, true);
        } else if otyp == Some(K::EGG) {
            // an unhatchable egg stays just "an egg"
            res |= !self.arena.items[obj].obj.known && self.corpsenm(obj).is_some();
            self.arena.items[obj].obj.known = true;
        }
        (i32::from(res), res)
    }

    /// `bhito` of probing a container or a statue.
    // not modelled: rndmonnam for a hallucinated cat (M8)
    // C: part of zap.c bhito
    fn probe_container(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        let loc = self.locale;
        let item = &mut self.arena.items[obj];
        (item.obj.cknown, item.obj.lknown) = (true, true);
        let trapped = item.trapped;
        if self.otyp(obj).is_some_and(is_box) && !self.arena.items[obj].trap_known {
            if trapped {
                let it = self.tobjnam_en(obj, "are");
                say(events, &Messages::box_trapped(&it, loc));
            }
            self.arena.items[obj].trap_known = true;
        }
        let contents = self.arena.items_in_container(obj);
        if self.is_schroedingers_box(obj) {
            let name = self.the_xname(obj);
            say(events, &Messages::cat_or_corpse(&name, "cat", loc));
            self.arena.items[obj].obj.cknown = false;
        } else if contents.is_empty() {
            let it = self.tobjnam_en(obj, "are");
            say(events, &Messages::box_empty(&it, loc));
        } else {
            for o in contents {
                self.observe_object(o); // "seen", even if blind
            }
            self.display_cinventory(obj, events);
        }
    }

    /// `bhito` of striking.
    // not modelled: rndmonnam for a hallucinated statue (M8)
    // C: part of zap.c bhito
    fn bhito_striking(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) -> Hit {
        let Some(at) = self.get_obj_location(obj) else {
            return (0, false);
        };
        // learn the type if you see or hear something break
        let learn_it = self.cansee(at) || !self.deaf();
        let boulder = self.otyp(obj) == Some(K::BOULDER);
        if !boulder && self.otyp(obj) != Some(K::STATUE) {
            let broke = match self.attack.mon_moving {
                true => self.breaks(obj, at, events),
                false => self.hero_breaks(obj, at, events),
            };
            return (0, learn_it && broke);
        }
        if boulder || self.break_statue(obj, at, events) {
            if !self.cansee(at) {
                if let Some(you_hear) = self.you_hear() {
                    say(events, &Messages::hears_crumbling(you_hear, self.locale));
                }
            } else if boulder {
                say(events, Messages::boulder_falls_apart(self.locale));
            } else {
                say(events, &Messages::statue_shatters("statue", self.locale));
            }
        }
        if boulder {
            self.fracture_rock(obj);
        }
        (1, learn_it)
    }

    /// C `break_statue(obj)`: the statue at `at` becomes rocks, what was in it
    /// falls out. False if it was a statue trap, which came alive.
    // C: zap.c break_statue
    pub(crate) fn break_statue(
        &mut self,
        obj: ItemId,
        at: Coord,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        if self.trap_at(at) == Some(TrapType::Statue)
            && (self.activate_statue_trap(Some(at), at, true, events)).is_some()
        {
            return false;
        }
        for item in self.arena.items_in_container(obj) {
            self.place_object(item, at);
        }
        let historic = self.arena.items[obj].enchantment & CorpstatFlags::HISTORIC != 0;
        if !self.attack.mon_moving && self.role_is(RoleId::Archaeologist) && historic {
            say(
                events,
                &Messages::guilty_of_statue(self.you_feel(), self.locale),
            );
            self.adjalign_now(-1);
        }
        self.arena.items[obj].enchantment = 0;
        self.fracture_rock(obj);
        true
    }

    /// `bhito` of undead turning.
    // C: part of zap.c bhito
    fn bhito_undead(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) -> Hit {
        if self.otyp(obj) == Some(K::EGG) {
            self.revive_egg(obj);
        }
        if self.otyp(obj) != Some(K::CORPSE) {
            return (1, false);
        }
        let corpsenm = self.corpse_revive_type(obj);
        let corpsname = self.cxname_singular_observe(obj);
        let at = self.get_obj_location(obj);
        // explicit revival magic overrides timer-based no-revive
        let save_norevive = std::mem::take(&mut self.arena.items[obj].corpse_no_revive);
        let Some(mtmp) = self.revive(obj, true, events) else {
            if let Some(corpse) = self.arena.items.get_mut(obj) {
                corpse.corpse_no_revive = save_norevive;
            }
            return (0, false);
        };
        let learn_it = self.tell_resurrected(mtmp, corpsenm, &corpsname, at, events);
        if learn_it {
            self.exercise(Attr::Wis, true, events);
        }
        (1, learn_it)
    }

    /// `bhito` of undead turning: how she knows that the corpse came alive;
    /// true if that shows the wand.
    // C: part of zap.c bhito
    fn tell_resurrected(
        &mut self,
        mtmp: nethacked_arena::ActorId,
        corpsenm: Option<usize>,
        corpsname: &str,
        at: Option<Coord>,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let loc = self.locale;
        let ptr = corpsenm.map(|m| &self.ruleset.monsters[m]);
        let pname = ptr.is_some_and(type_is_pname);
        let unliving = ptr.is_some_and(nonliving);
        let spotted = self.canspotmon(&self.arena.actors[mtmp]);
        let view = self.monster_view(mtmp);
        let learns = !self.attack.mon_moving || self.attack.zap_oseen;
        if at.is_some_and(|c| self.cansee(c)) {
            if spotted {
                let who = noname_monnam(&view, Article::The, loc);
                say(events, &Messages::is_resurrected(&who, loc));
                return learns;
            }
            let name = match pname {
                true => corpsname.to_string(),
                false => nethacked_i18n::capitalize_first(&grammar::the(corpsname)),
            };
            say(events, &Messages::corpse_is_gone(&name, loc));
            return false;
        }
        // couldn't see corpse's location
        let mut learn_it = false;
        if self.role_is(RoleId::Healer) && !unliving {
            if let Some(you_hear) = self.you_hear() {
                let name = match pname {
                    true => corpsname.to_string(),
                    false => grammar::an(corpsname),
                };
                let what = Some(name.as_str()).filter(|_| !self.hallucination());
                say(events, &Messages::hears_reviving(you_hear, what, loc));
                learn_it = learns;
            }
        }
        if spotted {
            let who = monnam_cap(&view, loc);
            say(events, &Messages::raised_appears(&who, loc));
        }
        learn_it
    }

    /// C `obj_shudders(obj)`: the object is polymorphed out of existence.
    // C: zap.c obj_shudders
    fn obj_shudders(&mut self, obj: ItemId) -> bool {
        let item = &self.arena.items[obj];
        if self.zapping.bypasses && item.obj.bypass {
            return false;
        }
        let odds = match (item.class, item.buc) {
            (ItemClass::Wand, _) | (_, Buc::Cursed) => 3,
            (_, Buc::Blessed) => 12,
            (_, Buc::Uncursed) => 8,
        };
        // adjust for "large" quantities of identical things
        let odds = if item.quantity > 4 { odds / 2 } else { odds };
        self.rn2(odds) == 0
    }

    /// C `revive_egg(obj)`: an egg that can hatch begins to.
    // C: zap.c revive_egg
    pub(super) fn revive_egg(&mut self, obj: ItemId) {
        let alive = |m: &usize| !self.dead_species(*m, true);
        if self.corpsenm(obj).filter(alive).is_some() {
            self.attach_egg_hatch_timeout(obj, 0);
        }
    }

    /// C `corpse_revive_type(obj)`: the species that the corpse was.
    // C: mkobj.c corpse_revive_type
    fn corpse_revive_type(&self, obj: ItemId) -> Option<usize> {
        let traits = self.arena.items[obj].saved_monster_traits.as_ref();
        let def = traits.and_then(|t| self.ruleset.monster_for_actor(&t.actor));
        let was = def.and_then(|d| d.id.and_then(|id| self.species_index(id)));
        was.or_else(|| self.corpsenm(obj))
    }

    /// C `SchroedingersBox(obj)`.
    // C: obj.h SchroedingersBox
    pub(super) fn is_schroedingers_box(&self, obj: ItemId) -> bool {
        self.otyp(obj) == Some(K::LARGE_BOX) && self.arena.items[obj].enchantment == 1
    }
}
