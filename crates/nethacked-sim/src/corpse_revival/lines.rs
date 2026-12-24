//! C `revive_corpse`: a corpse revives, and the hero is told by where it
//! lay: in her hands or pack, on the floor, in a monster's pack or in a
//! container.

use nethacked_arena::{ActorId, ItemId, ItemLocation};
use nethacked_data::mondata::{is_reviver, is_rider};
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M};
use nethacked_i18n::objnam::Cxn;
use nethacked_i18n::{Messages, RiderRise};
use nethacked_types::{Coord, TrapType};

use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::monmove::gait::gait;
use crate::props::effects::dist2;
use crate::world::{say, SimulationWorld};

/// What C's `revive_corpse` knows of the corpse before `revive` takes it.
struct Corpse {
    location: ItemLocation,
    is_uwep: bool,
    chewed: bool,
    cname: String,
    /// C `is_zomb` of a buried one: a zombie's corpse or a reviver's, which
    /// digs itself out of the ground.
    zombie: bool,
    mcarry: Option<ActorId>,
    at: Option<Coord>,
    container: Option<(ItemId, ItemLocation)>,
}

impl SimulationWorld {
    /// C `rider_corpse_revival(obj, remotely)`: a Rider's corpse that she handles comes to life.
    // C: pickup.c rider_corpse_revival
    pub(crate) fn rider_corpse_revival(
        &mut self,
        obj: ItemId,
        remotely: bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let corpse = self.otyp(obj) == Some(K::CORPSE);
        let of = self.corpsenm(obj).filter(|_| corpse);
        if !of.is_some_and(|m| is_rider(&self.ruleset.monsters[m])) {
            return false;
        }
        let line = Messages::corpse_suddenly_moves(remotely, self.locale);
        say(events, line);
        self.revive_corpse(obj, events);
        self.exercise(Attr::Wis, false, events);
        true
    }

    /// C `revive_corpse(corpse)`: the corpse `id` revives, with the line of
    /// where it lay. True when it did.
    // C: do.c revive_corpse
    pub(crate) fn revive_corpse(&mut self, corpse: ItemId, events: &mut Vec<GameEvent>) -> bool {
        let c = self.corpse_before_revival(corpse);
        let Some(mtmp) = self.revive(corpse, false, events) else {
            return false;
        };
        match c.location {
            ItemLocation::CarriedBy(who) if who == self.player_id => {
                let line = match c.is_uwep {
                    true => Messages::corpse_writhes_from_grasp(&c.cname, self.locale),
                    false => Messages::squirming_in_backpack(self.locale).to_string(),
                };
                say(events, &line);
            }
            ItemLocation::Floor(_) => self.revived_from_floor(mtmp, &c, events),
            ItemLocation::CarriedBy(_) => self.revived_from_minvent(mtmp, &c, events),
            ItemLocation::InContainer(_) => self.revived_from_container(mtmp, &c, events),
            ItemLocation::Limbo | ItemLocation::Migrating => {} // C: impossible("revive_corpse: lost corpse")
            ItemLocation::Buried(_) => self.revived_from_the_ground(mtmp, c.zombie, events),
        }
        true
    }

    /// The corpse's place, name and carrier, before it is gone.
    // C: do.c revive_corpse
    fn corpse_before_revival(&mut self, corpse: ItemId) -> Corpse {
        let location = self.arena.items[corpse].location.clone();
        let chewed = self.arena.items[corpse].obj.oeaten != 0;
        let adjective = if chewed {
            Messages::bite_covered(self.locale)
        } else {
            ""
        };
        let singular = Cxn {
            singular: true,
            ..Cxn::default()
        };
        let cname = self.corpse_xname(corpse, adjective, singular);
        // corpsenm is always a valid species for a corpse
        let ptr = self.corpsenm(corpse).map(|m| &self.ruleset.monsters[m]);
        let zombie = ptr.is_some_and(|p| p.glyph == 'Z' || is_reviver(p));
        let not_hero = |who: ActorId| (who != self.player_id).then_some(who);
        let mut mcarry = match location {
            ItemLocation::CarriedBy(who) => not_hero(who),
            _ => None,
        };
        let outer = self.outermost_location(corpse);
        let container = match location {
            ItemLocation::InContainer(sack) => Some((sack, outer.clone())),
            _ => None,
        };
        if let Some((_, ItemLocation::CarriedBy(who))) = &container {
            mcarry = not_hero(*who).or(mcarry);
        }
        let at = match outer {
            ItemLocation::Floor(at) => Some(at),
            ItemLocation::CarriedBy(who) => self.arena.actors.get(who).map(|a| a.coord),
            _ => None,
        };
        Corpse {
            location,
            is_uwep: self.uwep() == Some(corpse),
            chewed,
            cname,
            zombie,
            mcarry,
            at,
            container,
        }
    }

    /// Where the outermost container of `id` is (C `get_container_location`).
    pub(crate) fn outermost_location(&self, id: ItemId) -> ItemLocation {
        let mut location = self.arena.items[id].location.clone();
        let mut seen = vec![id];
        while let ItemLocation::InContainer(parent) = location {
            if seen.contains(&parent) {
                return ItemLocation::Limbo;
            }
            seen.push(parent);
            location = self.arena.items[parent].location.clone();
        }
        location
    }

    /// C `revive_corpse`'s `OBJ_FLOOR`: the hero sees it rise, or its corpse
    /// go.
    fn revived_from_floor(&mut self, mtmp: ActorId, c: &Corpse, events: &mut Vec<GameEvent>) {
        let seen = self.canseemon(&self.arena.actors[mtmp].clone());
        if !(c.at.is_some_and(|at| self.cansee(at)) || seen) {
            return;
        }
        let rider = match self.mdat(mtmp).and_then(|d| d.id) {
            Some(M::DEATH) => RiderRise::Death,
            Some(M::PESTILENCE) => RiderRise::Pestilence,
            Some(M::FAMINE) => RiderRise::Famine,
            _ => RiderRise::None,
        };
        let line = if seen {
            let view = self.monster_view(mtmp);
            Messages::rises_from_the_dead(&view, c.chewed, rider, self.locale)
        } else {
            Messages::corpse_disappears(&c.cname, rider, self.locale)
        };
        say(events, &line);
    }

    /// C `revive_corpse`'s `OBJ_BURIED`: a zombie digs a pit from below; C
    /// calls the others `impossible`.
    // not modelled: Soundeffect (M8)
    // C: do.c revive_corpse
    fn revived_from_the_ground(
        &mut self,
        mtmp: ActorId,
        zombie: bool,
        events: &mut Vec<GameEvent>,
    ) {
        if !zombie {
            return;
        }
        let rec = self.arena.actors[mtmp].clone();
        self.maketrap(rec.coord, TrapType::Pit, events);
        if self.cansee(rec.coord) {
            if let Some(ttmp) = self.level.traps.get_mut(&rec.coord) {
                ttmp.tseen = true;
            }
            let view = self.canspotmon(&rec).then(|| self.monster_view(mtmp));
            say(
                events,
                &Messages::claws_out_of_the_ground(view.as_ref(), self.locale),
            );
        } else if dist2(rec.coord, self.hero_coord()) < 5 * 5 {
            if let Some(hear) = self.you_hear() {
                say(events, &Messages::scratching_noises(hear, self.locale));
            }
        }
        self.fill_pit(rec.coord, events);
    }

    /// C `revive_corpse`'s `OBJ_MINVENT`: the one that carried it drops it.
    fn revived_from_minvent(&mut self, mtmp: ActorId, c: &Corpse, events: &mut Vec<GameEvent>) {
        let rec = self.arena.actors[mtmp].clone();
        if !self.cansee(rec.coord) {
            return;
        }
        let spotted = self.canspotmon(&rec);
        let carrier = c.mcarry.filter(|m| {
            let m = self.arena.actors[*m].clone();
            self.canseemon(&m)
        });
        let line = if let Some(carrier) = carrier {
            let view = self.monster_view(carrier);
            Messages::startled_drops(&view, &c.cname, spotted, self.locale)
        } else if spotted {
            let view = self.monster_view(mtmp);
            Messages::revived_appears(&view, c.chewed, self.locale)
        } else {
            return;
        };
        say(events, &line);
    }

    /// C `revive_corpse`'s `OBJ_CONTAINED`: it gets out of the container.
    fn revived_from_container(&mut self, mtmp: ActorId, c: &Corpse, events: &mut Vec<GameEvent>) {
        let Some((sack, sack_where)) = c.container.clone() else {
            return; // C: impossible("reviving corpse from non-existent container")
        };
        let rec = self.arena.actors[mtmp].clone();
        let mnam = match self.canspotmon(&rec) {
            true => nethacked_i18n::monnam::a_monnam_cap(&self.monster_view(mtmp), self.locale),
            false => Messages::something_cap(self.locale).to_string(),
        };
        let carrier_seen = c.mcarry.is_some_and(|m| {
            let m = self.arena.actors[m].clone();
            self.canseemon(&m)
        });
        let line = match sack_where {
            _ if carrier_seen => {
                let sack = self.yname_observe(sack);
                Messages::writhes_out_of(&mnam, &sack, self.locale)
            }
            ItemLocation::CarriedBy(who) if who == self.player_id => {
                let sack = self.xname_observe(sack);
                let def = Messages::writhes_verb(self.locale);
                let verb = match self.mdat(mtmp) {
                    Some(d) => Messages::locomotion(gait(d), def, self.locale),
                    None => def.to_string(),
                };
                Messages::out_of_sack_in_pack(&mnam, &verb, &sack, self.locale)
            }
            ItemLocation::Floor(_) if c.at.is_some_and(|at| self.cansee(at)) => {
                let sack = self.xname_observe(sack);
                Messages::escapes_from(&mnam, &sack, self.locale)
            }
            _ => return,
        };
        say(events, &line);
    }
}
