//! A monster eats what lies under it (G3; C mon.c). What the meal does to it
//! is in `meal.rs`.

use nethacked_arena::{ActorId, ItemId, ItemLocation};
use nethacked_data::mondata::{flesh_petrifies, is_rider, slimeproof, touch_petrifies, vegan};
use nethacked_data::{ItemKindId as K, Material, MonsterSpeciesId as Pm, Prop};
use nethacked_i18n::{objnam, MealSound, Messages};
use nethacked_types::{Buc, ItemClass};

use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

/// What C `meatmetal`, `meatobj` and `meatcorpse` return, with C's numbers
/// (mon.c:1459, 1655).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub enum EatResult {
    /// It ate nothing.
    Nothing = 0,
    /// It ate; its move goes on (`postmov`, monmove.c:1663-1680).
    Ate = 1,
    /// It died of the meal, which ends the move. Only `meatmetal` says so:
    /// `meatobj` and `meatcorpse` ask for a monster without `data`
    /// (mon.c:1634, 1712), and nothing in C clears that field, so a monster
    /// that died of the meal comes back from them as `Ate`.
    Died = 2,
}

/// What a monster that eats everything does with an object.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fate {
    Left,
    /// The corpse of a Rider, which rises when it is touched.
    Rider,
    Engulfed,
    Eaten,
}

impl SimulationWorld {
    /// C `You_hear` of a meal out of sight.
    // C: pline.c You_hear
    fn you_hear_a_meal(&self, sound: MealSound, events: &mut Vec<GameEvent>) {
        let unaware = self.unaware();
        if self.h_or_e(Prop::Deaf) && !unaware {
            return;
        }
        say(
            events,
            &Messages::you_hear_a_meal(sound, self.hearing(), self.locale),
        );
    }

    /// "The rust monster eats an iron chain!", for an object in the hero's
    /// sight.
    // C: part of meatmetal, meatobj, meatcorpse (mon.c)
    fn mon_eats(&mut self, mon: ActorId, obj: ItemId, events: &mut Vec<GameEvent>) {
        let name = self.distant_name(obj, objnam::doname);
        let view = self.monster_view(mon);
        say(events, &Messages::mon_eats(&view, &name, self.locale));
    }

    /// C `mstoning(obj)`: the flesh of it turns the eater to stone.
    // C: mon.c mstoning
    pub(super) fn mstoning(&self, obj: ItemId) -> bool {
        // ofood(obj)
        matches!(self.otyp(obj), Some(K::CORPSE | K::EGG | K::TIN))
            && self
                .corpsenm(obj)
                .is_some_and(|m| flesh_petrifies(&self.ruleset.monsters[m]))
    }

    /// Objects that choke, and poisoned ones.
    // C: part of meatmetal, meatobj (mon.c)
    fn bad_for(&self, mon: ActorId, obj: ItemId) -> bool {
        matches!(
            self.otyp(obj),
            Some(K::AMULET_OF_STRANGULATION | K::RIN_SLOW_DIGESTION)
        ) || (self.arena.items[obj].poisoned && !self.resists_elem(mon, Prop::PoisonRes))
    }

    /// C `meatmetal(mon)`: maybe it eats a metallic object, not just gold.
    // C: mon.c meatmetal
    pub fn meatmetal(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) -> EatResult {
        let m = &self.arena.actors[mon];
        // If a pet, eating is handled separately, in dog.c
        if m.is_tame {
            return EatResult::Nothing;
        }
        let at = m.coord;
        let data = self.ruleset.monster_for_actor(m);
        let rust_monster = data.is_some_and(|d| d.id == Some(Pm::RUST_MONSTER));
        // Eats topmost metal object if it is there
        for otmp in self.arena.items_at_floor(at) {
            let Some(material) = self.otyp(otmp).map(|k| self.oc_material(k)) else {
                continue;
            };
            // Don't eat indigestible/choking/inappropriate objects
            if (rust_monster && material != Material::Iron) || self.bad_for(mon, otmp) {
                continue;
            }
            let metallic = (Material::Iron..=Material::Mithril).contains(&material);
            if !metallic || self.obj_resists(otmp, 5, 95) || !self.mon_may_touch(otmp, mon) {
                continue;
            }
            if rust_monster && self.arena.items[otmp].proofed {
                self.spits_out(mon, otmp, events);
                continue;
            }
            if self.cansee(at) {
                self.mon_eats(mon, otmp, events);
            } else {
                self.you_hear_a_meal(MealSound::Crunching, events);
            }
            let owt = self.arena.items[otmp].weight;
            self.arena.actors[mon].mon.meating = (owt / 2 + 1) as i32;
            self.m_consume_obj(mon, otmp, true, events); // in its own move
            if self.arena.actors[mon].is_dead {
                return EatResult::Died;
            }
            // Left behind a pile?
            if self.rnd(25) < 3 {
                self.mksobj_at(K::ROCK, at, true, false);
            }
            return EatResult::Ate;
        }
        EatResult::Nothing
    }

    /// A rust monster takes a rustproof object in its mouth: the object is
    /// rustproof no more, and it eats the next one.
    // C: part of meatmetal (mon.c)
    fn spits_out(&mut self, mon: ActorId, otmp: ItemId, events: &mut Vec<GameEvent>) {
        let vis = self.canseemon(&self.arena.actors[mon]);
        if vis {
            self.mon_eats(mon, otmp, events);
        }
        self.arena.items[otmp].proofed = false;
        self.arena.actors[mon].mon.mstun = true;
        if vis {
            let name = self.distant_name(otmp, objnam::doname);
            let view = self.monster_view(mon);
            say(events, &Messages::mon_spits_out(&view, &name, self.locale));
        }
    }

    /// What a gelatinous cube does with an object.
    // C: part of meatobj (mon.c)
    fn fate_under_cube(&mut self, mon: ActorId, otmp: ItemId) -> Fate {
        // avoid special items; once hero picks them up, they'll cease being special
        if self.is_achievement_prize(otmp) {
            return Fate::Left;
        }
        let (otyp, class) = (self.otyp(otmp), self.oclass(otmp));
        let resists_ston = self.resists_elem(mon, Prop::StoneRes);
        let of = self.corpsenm(otmp).map(|m| &self.ruleset.monsters[m]);
        if otyp == Some(K::CORPSE) {
            if of.is_some_and(is_rider) {
                return Fate::Rider;
            }
            if of.is_some_and(touch_petrifies) && !resists_ston {
                return Fate::Left;
            }
        }
        // don't engulf boulders and statues or ball&chain
        // normally mtmp won't have stepped onto scare monster scroll, but if
        // it does, don't eat or engulf that
        if class == Some(ItemClass::Rock) || self.is_bc(otmp) || otyp == Some(K::SCR_SCARE_MONSTER)
        {
            return Fate::Left;
        }
        let organic = otyp.is_some_and(|k| self.oc_material(k) <= Material::Wood);
        let eater = self.ruleset.monster_for_actor(&self.arena.actors[mon]);
        let slimeproof = eater.is_some_and(slimeproof);
        if !organic
            || self.obj_resists(otmp, 5, 95)
            || !self.mon_may_touch(otmp, mon)
            || self.bad_for(mon, otmp)
            // cockatrice corpses handled above; this catches eggs
            || (self.mstoning(otmp) && !resists_ston)
            || (otyp == Some(K::GLOB_OF_GREEN_SLIME) && !slimeproof)
        {
            Fate::Engulfed
        } else {
            Fate::Eaten
        }
    }

    /// C `meatobj(mon)`: a gelatinous cube eats the organic objects under it
    /// and engulfs the others.
    // C: mon.c meatobj
    pub fn meatobj(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) -> EatResult {
        let m = &self.arena.actors[mon];
        // If a pet, eating is handled separately, in dog.c
        if m.is_tame {
            return EatResult::Nothing;
        }
        let (at, original) = (m.coord, m.species.clone());
        let (mut count, mut ecount, mut buf) = (0, 0, String::new());
        for otmp in self.arena.items_at_floor(at) {
            match self.fate_under_cube(mon, otmp) {
                // Rider corpse isn't just inedible; can't engulf it either
                Fate::Rider if self.revive_corpse(otmp, events) => break,
                Fate::Left | Fate::Rider => {}
                Fate::Engulfed => {
                    ecount += 1;
                    // distant_name for its side effects even if it is not shown
                    let name = self.distant_name(otmp, objnam::doname);
                    if ecount <= 2 && self.cansee(at) {
                        let name = (ecount == 1).then_some(name);
                        let view = self.monster_view(mon);
                        buf = Messages::mon_engulfs(&view, name.as_deref(), self.locale);
                    }
                    self.arena.set_location(otmp, ItemLocation::Limbo);
                    self.mpickobj(mon, otmp, events); // slurp
                }
                Fate::Eaten => {
                    count += 1;
                    let pyroegg = self.is_pyrolisk_egg(otmp);
                    self.devour(mon, otmp, events);
                    // in case it polymorphed or died
                    let m = &self.arena.actors[mon];
                    if m.is_dead || m.species != original {
                        return EatResult::Ate;
                    }
                    // the egg's explosion can burn up the next object, so stop
                    if pyroegg {
                        break;
                    }
                }
            }
            // Engulf & devour is instant, so don't set meating
        }
        if ecount > 0 {
            if self.cansee(at) && !buf.is_empty() {
                say(events, &buf);
            } else {
                let several = ecount > 1;
                let sounds = [MealSound::Slurping, MealSound::SeveralSlurping];
                self.you_hear_a_meal(sounds[usize::from(several)], events);
            }
        }
        if count > 0 || ecount > 0 {
            EatResult::Ate
        } else {
            EatResult::Nothing
        }
    }

    /// The cube eats one object.
    // C: part of meatobj (mon.c)
    fn devour(&mut self, mon: ActorId, otmp: ItemId, events: &mut Vec<GameEvent>) {
        if self.cansee(self.arena.actors[mon].coord) {
            self.mon_eats(mon, otmp, events);
            let scroll = self.oclass(otmp) == Some(ItemClass::Scroll);
            if scroll && self.objdescr_is(otmp, "YUM YUM") {
                let blessed = self.arena.items[otmp].buc == Buc::Blessed;
                say(events, Messages::yum(blessed, self.locale));
            }
        } else {
            self.you_hear_a_meal(MealSound::Slurping, events);
        }
        self.m_consume_obj(mon, otmp, true, events); // in its own move
    }

    /// C `meatcorpse(mon)`: a purple worm or another corpse eater eats one
    /// corpse.
    // C: mon.c meatcorpse
    pub fn meatcorpse(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) -> EatResult {
        let m = &self.arena.actors[mon];
        // if a pet, eating is handled separately, in dog.c
        if m.is_tame {
            return EatResult::Nothing;
        }
        let at = m.coord;
        // skips past any globs
        for otmp in self.arena.items_at_floor(at) {
            if self.otyp(otmp) != Some(K::CORPSE) {
                continue;
            }
            let Some(corpse) = self.corpsenm(otmp).map(|m| &self.ruleset.monsters[m]) else {
                continue;
            };
            // skip some corpses: ignore veggy corpse even if omnivorous,
            // don't eat harmful corpses.
            let harmful = flesh_petrifies(corpse) && !self.resists_elem(mon, Prop::StoneRes);
            if vegan(corpse) || harmful {
                continue;
            }
            if is_rider(corpse) {
                if self.revive_corpse(otmp, events) {
                    break;
                }
                continue; // unlike a corpse that did rise
            }
            let otmp = if self.arena.items[otmp].quantity > 1 {
                self.splitobj(otmp, 1)
            } else {
                otmp
            };
            if self.cansee(at) && self.canseemon(&self.arena.actors[mon]) {
                self.mon_eats(mon, otmp, events);
            } else {
                self.you_hear_a_meal(MealSound::Masticating, events);
            }
            self.m_consume_obj(mon, otmp, true, events); // in its own move
            return EatResult::Ate;
        }
        EatResult::Nothing
    }

    /// C `meatbox(mon, otmp)`: `mon` eats the container `otmp`; a gelatinous
    /// cube engulfs what is in it, from others it falls to the floor.
    // C: mon.c meatbox
    pub fn meatbox(&mut self, mon: ActorId, otmp: ItemId, events: &mut Vec<GameEvent>) {
        let contents = self.arena.items_in_container(otmp);
        if contents.is_empty() {
            return;
        }
        let m = &self.arena.actors[mon];
        let at = m.coord;
        let data = self.ruleset.monster_for_actor(m);
        let engulf_contents = data.is_some_and(|d| d.id == Some(Pm::GELATINOUS_CUBE));
        if !engulf_contents && self.cansee(at) {
            let name = self.distant_name(otmp, objnam::xname);
            let surface = self.surface(at);
            say(
                events,
                &Messages::contents_spill_out(&name, surface, self.locale),
            );
        }
        for cobj in contents {
            let frozen = self.corpse_freeze_snapshot(cobj);
            self.arena.set_location(cobj, ItemLocation::Limbo);
            // C: removed_from_icebox(cobj)
            self.apply_corpse_freeze_transitions(frozen);
            if engulf_contents {
                self.mpickobj(mon, cobj, events);
            } else if !self.flooreffects(cobj, at, "", events) {
                self.place_object_with(cobj, at, events);
            }
        }
    }
}
