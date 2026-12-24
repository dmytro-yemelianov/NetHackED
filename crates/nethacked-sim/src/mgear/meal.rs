//! What a meal does to the monster that eats it (G3; C mon.c, eat.c, muse.c,
//! invent.c).

use nethacked_arena::{ActorId, ItemId, ItemLocation};
use nethacked_data::attack_tables::EXPL_FIERY;
use nethacked_data::mondata::{can_teleport, control_teleport, haseyes, is_giant, telepathic};
use nethacked_data::{ItemKindId as K, MonsterDef, MonsterSpeciesId as Pm, Prop};
use nethacked_i18n::{Fading, MealGift, Messages};
use nethacked_types::DamageType;

use super::props::res_to_mr;
use crate::events::GameEvent;
use crate::mkobj::species::Mndx;
use crate::world::{say, SimulationWorld};

use crate::mdeath::{NC_SHOW_MSG, NO_NC_FLAGS};

/// What an object is as food, looked up before the object is gone.
struct Meal {
    /// `polyfood(obj)`: the flesh of a shapeshifter.
    poly: bool,
    /// A glob of green slime.
    slimer: bool,
    /// `mlevelgain(obj)`: a wraith's.
    grow: bool,
    /// `mhealup(obj)`: a nurse's.
    heal: bool,
    /// A carrot.
    eyes: bool,
    /// `mstoning(obj)`.
    mstone: bool,
    /// A pyrolisk's egg, which explodes.
    pyroegg: bool,
    /// The species of a corpse, which may give an intrinsic.
    corpse: Option<Mndx>,
}

impl SimulationWorld {
    // C: the head of m_consume_obj (mon.c); obj.h polyfood, mlevelgain, mhealup
    fn meal_of(&self, otmp: ItemId) -> Meal {
        let otyp = self.otyp(otmp);
        let ofood = matches!(otyp, Some(K::CORPSE | K::EGG | K::TIN));
        let corpsenm = self.corpsenm(otmp).filter(|_| ofood);
        let species = corpsenm.and_then(|m| self.ruleset.monsters[m].id);
        let poly = corpsenm.is_some_and(|m| {
            let attacks = &self.ruleset.monsters[m].attacks;
            self.pm_to_cham(m).is_some() || attacks.iter().any(|a| a.ad == DamageType::Polymorph)
        });
        Meal {
            poly,
            slimer: otyp == Some(K::GLOB_OF_GREEN_SLIME),
            grow: species == Some(Pm::WRAITH),
            heal: species == Some(Pm::NURSE),
            eyes: otyp == Some(K::CARROT),
            mstone: self.mstoning(otmp),
            pyroegg: self.is_pyrolisk_egg(otmp),
            corpse: corpsenm.filter(|_| otyp == Some(K::CORPSE)),
        }
    }

    /// An egg of a pyrolisk.
    // C: mon.c m_consume_obj, meatobj (pyroegg)
    pub(super) fn is_pyrolisk_egg(&self, otmp: ItemId) -> bool {
        let species = self
            .corpsenm(otmp)
            .and_then(|m| self.ruleset.monsters[m].id);
        self.otyp(otmp) == Some(K::EGG) && species == Some(Pm::PYROLISK)
    }

    /// C `delobj(obj)`: the object and what is in it are gone, unless it
    /// resists everything.
    // C: invent.c delobj
    pub(crate) fn delobj(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        self.delobj_core(obj, false, events);
    }

    /// C `delobj_core(obj, force)`: with `force` also what resists.
    // C: invent.c delobj_core
    pub(crate) fn delobj_core(&mut self, obj: ItemId, force: bool, events: &mut Vec<GameEvent>) {
        // obj_resists(obj,0,0) protects the Amulet, the invocation tools, and
        // Rider corpses
        if !force && self.obj_resists(obj, 0, 0) {
            self.arena.items[obj].obj.in_use = false; // in case caller has set this
            return;
        }
        if let ItemLocation::Floor(at) = self.arena.items[obj].location {
            self.arena.set_location(obj, ItemLocation::Limbo);
            self.maybe_unhide_at(at, events);
        }
        self.obfree(obj);
    }

    /// C `m_consume_obj(mon, otmp)`: `mon` consumes an object; it may heal,
    /// grow up, change its shape or die of it. `meating` is not changed.
    /// `mon_moving` is C's `svc.context.mon_moving`, for [`Self::newcham`].
    // C: mon.c m_consume_obj
    pub fn m_consume_obj(
        &mut self,
        mon: ActorId,
        otmp: ItemId,
        mon_moving: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let m = &self.arena.actors[mon];
        let ispet = m.is_tame;
        // non-pet: Heal up to the object's weight in hp
        if !ispet && m.hp < m.max_hp {
            let def = self.otyp(otmp).and_then(|k| self.ruleset.item_by_id(k));
            self.healmon(mon, def.map_or(0, |d| d.weight) as i32, 0);
        }
        self.meatbox(mon, otmp, events);
        if self.is_bc(otmp) {
            return self.bound_iron_eaten(otmp, events);
        }
        let vis = self.canseemon(&self.arena.actors[mon]);
        let meal = self.meal_of(otmp);
        self.delobj(otmp, events); // munch
        if meal.poly || meal.slimer {
            let slime = Some(Pm::GREEN_SLIME);
            let mut all = self.ruleset.monsters.iter();
            let to = all.position(|d| d.id == slime).filter(|_| meal.slimer);
            let flags = if vis { NC_SHOW_MSG } else { NO_NC_FLAGS };
            self.newcham(mon, to, flags, mon_moving, events);
        }
        if meal.grow {
            let m = &self.arena.actors[mon];
            let data = self.ruleset.monster_for_actor(m);
            let limit = data.map_or(0, |d| d.level) + 15;
            if !ispet || m.level < limit {
                self.grow_up(mon, None, events);
            }
        }
        if meal.mstone {
            self.eats_stoning(mon, vis, events);
        }
        if meal.heal {
            let mhpmax = self.arena.actors[mon].max_hp as i32;
            self.healmon(mon, mhpmax, 0);
        }
        if meal.eyes || meal.heal {
            self.mcureblindness(mon, events);
        }
        let species = meal.corpse.and_then(|m| self.ruleset.monsters[m].id);
        let mimics = [Pm::SMALL_MIMIC, Pm::LARGE_MIMIC, Pm::GIANT_MIMIC].map(Some);
        if ispet && mimics.contains(&species) {
            self.quickmimic(mon, events);
        }
        if meal.pyroegg {
            let at = self.arena.actors[mon].coord;
            let dam = self.d(3, 6) as i32;
            self.explode(at, -11, dam, 0, EXPL_FIERY, events);
        }
        if let Some(corpse) = meal.corpse {
            self.mon_givit(mon, corpse, events);
        }
    }

    /// The monster ate the ball or the chain of a punished hero, which frees her.
    // C: mon.c m_consume_obj
    fn bound_iron_eaten(&mut self, otmp: ItemId, events: &mut Vec<GameEvent>) {
        let ball = self.worn.uball == Some(otmp);
        self.unpunish(events); // frees uchain
        if ball {
            self.delobj(otmp, events);
        }
    }

    /// The monster ate the flesh of a cockatrice or of Medusa.
    // C: part of m_consume_obj (mon.c); mondata.c poly_when_stoned
    fn eats_stoning(&mut self, mon: ActorId, vis: bool, events: &mut Vec<GameEvent>) {
        if self.poly_when_stoned(mon) {
            self.mon_to_stone(mon, events);
            return;
        }
        if self.mon_resists_elem(mon, Prop::StoneRes) {
            return;
        }
        if vis {
            let view = self.monster_view(mon);
            say(events, &Messages::mon_turns_to_stone(&view, self.locale));
        }
        self.monstone(mon, events);
    }

    /// C `mcureblindness(mon, verbos)`: `mon` sees again. `verbos` is
    /// `canseemon(mon)`.
    // C: muse.c mcureblindness
    pub(crate) fn mcureblindness(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        let m = &mut self.arena.actors[mon].mon;
        if m.mcansee {
            return;
        }
        (m.mcansee, m.mblinded) = (true, 0);
        let m = &self.arena.actors[mon];
        let eyes = self.ruleset.monster_for_actor(m).is_some_and(haseyes);
        if eyes && self.canseemon(m) {
            let view = self.monster_view(mon);
            say(events, &Messages::mon_can_see_again(&view, self.locale));
        }
    }

    /// C `corpse_intrinsic(ptr)`: one of the properties a corpse may give, at
    /// random; -1 stands for the strength of a giant, 0 for none.
    // C: eat.c corpse_intrinsic
    pub(crate) fn corpse_intrinsic(&mut self, species: Mndx) -> i32 {
        let ptr = &self.ruleset.monsters[species];
        let conveys_str = is_giant(ptr);
        let possible: Vec<Prop> = Prop::ALL
            .iter()
            .copied()
            .filter(|p| intrinsic_possible(*p, ptr))
            .collect();
        let (mut count, mut prop) = if conveys_str { (1, -1) } else { (0, 0) };
        for i in possible {
            count += 1;
            // a 1 in count chance of replacing the old choice with this one
            if self.rn2(count) == 0 {
                prop = i as i32;
            }
        }
        // if strength is the only candidate, give it 50% chance
        if conveys_str && count == 1 && self.rn2(2) == 0 {
            prop = 0;
        }
        prop
    }

    /// C `should_givit(type, ptr)`: the corpse gives its property; the higher
    /// the level of the dead, the more often. `None` is C's -1, a giant's
    /// strength, which takes the default chance.
    // C: eat.c should_givit
    pub(crate) fn should_givit(&mut self, prop: Option<Prop>, species: Mndx) -> bool {
        let ptr = &self.ruleset.monsters[species];
        let (mlevel, id) = (ptr.level, ptr.id);
        // some intrinsics are easier to get than others
        let chance = match prop {
            Some(Prop::PoisonRes) => {
                let stings = matches!(id, Some(Pm::KILLER_BEE | Pm::SCORPION));
                if stings && self.rn2(4) == 0 {
                    1
                } else {
                    15
                }
            }
            Some(Prop::Teleport) => 10,
            Some(Prop::TeleportControl) => 12,
            Some(Prop::Telepat) => 1,
            _ => 15,
        };
        mlevel > self.rn2(chance)
    }

    /// C `mon_givit(mon, ptr)`: maybe give an intrinsic to the monster from
    /// eating a corpse of `corpse` that confers it.
    // C: mon.c mon_givit
    pub fn mon_givit(&mut self, mon: ActorId, corpse: Mndx, events: &mut Vec<GameEvent>) {
        let prop = self.corpse_intrinsic(corpse);
        if self.arena.actors[mon].is_dead {
            return;
        }
        if self.ruleset.monsters[corpse].id == Some(Pm::STALKER) {
            self.eats_stalker(mon, events);
            return;
        }
        if prop == 0 {
            return; // no intrinsic from this corpse
        }
        // -1 is a giant's strength, which no monster is given
        let prop = Prop::ALL.iter().find(|p| **p as i32 == prop).copied();
        if !self.should_givit(prop, corpse) {
            return; // failed die roll
        }
        if let Some(prop) = prop {
            self.mon_give_prop(mon, prop, events);
        }
    }

    /// Only permanent invisibility is possible for a monster; it cannot see
    /// invisible by it, as the hero can.
    // C: part of mon_givit (mon.c)
    fn eats_stalker(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        let m = &self.arena.actors[mon];
        if !m.mon.perminvis || m.mon.invis_blkd {
            let before = self.canseemon(m).then(|| self.monster_view(mon));
            self.mon_set_minvis(mon, false);
            if let Some(view) = before {
                let m = &self.arena.actors[mon];
                let how = if !self.canspotmon(m) {
                    Fading::Vanishes
                } else if m.mon.invis_blkd {
                    Fading::Flickers
                } else {
                    Fading::Invisible
                };
                say(events, &Messages::mon_fades(&view, how, self.locale));
            }
        }
        // no timeout but will eventually wear off
        self.arena.actors[mon].mon.mstun = true;
    }

    /// C `mon_give_prop(mon, prop)`: `mon` gets a resistance. Pets don't have
    /// all the fields that the hero does, so it can't get all the same
    /// intrinsics.
    // C: mon.c mon_give_prop
    pub fn mon_give_prop(&mut self, mon: ActorId, prop: Prop, events: &mut Vec<GameEvent>) {
        let gift = match prop {
            Prop::FireRes => MealGift::Fire,
            Prop::ColdRes => MealGift::Cold,
            Prop::SleepRes => MealGift::Sleep,
            Prop::DisintRes => MealGift::Disintegration,
            Prop::ShockRes => MealGift::Shock,
            Prop::PoisonRes => MealGift::Poison,
            _ => return, // can't give it
        };
        let intrinsic = res_to_mr(prop);
        // Don't give message if it already had this property intrinsically,
        // but still do grant the intrinsic if it only had it from mresists.
        let data = self.ruleset.monster_for_actor(&self.arena.actors[mon]);
        let mresists = data.map_or(0, |d| d.resists.0);
        let m = &mut self.arena.actors[mon].mon;
        let had = (mresists | m.mintrinsics.0) & intrinsic != 0;
        m.mintrinsics.0 |= intrinsic;
        if !had && self.canseemon(&self.arena.actors[mon]) {
            let view = self.monster_view(mon);
            say(
                events,
                &Messages::mon_gains_resistance(&view, gift, self.locale),
            );
        }
    }
}

/// C `intrinsic_possible(type, ptr)`: the corpse of `ptr` can give `prop`.
// C: eat.c intrinsic_possible
pub fn intrinsic_possible(prop: Prop, ptr: &MonsterDef) -> bool {
    match prop {
        Prop::Teleport => can_teleport(ptr),
        Prop::TeleportControl => control_teleport(ptr),
        Prop::Telepat => telepathic(ptr),
        // fire, cold, sleep, disintegration, shock, poison, acid and stone
        _ => ptr.conveys.0 & res_to_mr(prop) != 0,
    }
}
