//! A hero who steals in the form of a thief (C uhitm.c `steal_it`,
//! `theft_petrifies`).

use nethacked_arena::{ActorId, ItemId};
use nethacked_data::mondata::touch_petrifies;
use nethacked_data::{ItemKindId as K, WornMask};
use nethacked_i18n::monnam::monnam_cap;
use nethacked_i18n::objnam::Cxn;
use nethacked_i18n::Messages;
use nethacked_types::{Attack, ItemClass};

use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `theft_petrifies(otmp)`: the corpse she stole turned her to stone;
    /// apparently it wasn't fatal after all.
    // C: uhitm.c theft_petrifies
    fn theft_petrifies(&mut self, otmp: ItemId, events: &mut Vec<GameEvent>) -> bool {
        let corpse = self.otyp(otmp) == Some(K::CORPSE);
        let what = self.corpsenm(otmp).filter(|_| corpse);
        let stony = what.is_some_and(|m| touch_petrifies(&self.ruleset.monsters[m]));
        if self.worn.uarmg.is_some() || !stony || self.stone_resistance() {
            return false;
        }
        // stealing this corpse is fatal...
        let an = Cxn {
            article: true,
            ..Cxn::default()
        };
        let name = self.corpse_xname(otmp, "stolen", an);
        self.instapetrify(&name, events);
        true
    }

    /// C `steal_it(mdef, mattk)`: the hero uses a theft attack against a
    /// monster. If the target is wearing body armor, take all of its
    /// possessions; otherwise, take one object.
    // C: uhitm.c steal_it
    pub(crate) fn steal_it(&mut self, mdef: ActorId, mattk: &Attack, events: &mut Vec<GameEvent>) {
        let pack = self.minvent(mdef);
        let coins = |w: &Self, o: ItemId| w.arena.items[o].class == ItemClass::Coin;
        if pack.is_empty() || (pack.len() == 1 && coins(self, pack[0])) {
            return; // nothing to take
        }
        // look for worn body armor
        let willing = self.could_seduce(self.player_id, mdef, Some(mattk)) != 0
            && self.arena.actors[mdef].mon.mcanmove;
        let ustealo = self.which_armor(mdef, WornMask::W_ARM).filter(|_| willing);
        if ustealo.is_some() {
            self.steal_line(mdef, events); // we will be taking everything
        }
        while self.hero.upolyd() {
            // gold is not stolen, so that steal-item isn't a superset of
            // steal-gold; C keeps the armor for the last
            let gold = self.findgold(mdef);
            let left = self.minvent(mdef).into_iter();
            let mut left = left.filter(|o| Some(*o) != gold);
            let Some(otmp) = left.clone().find(|o| Some(*o) != ustealo).or(left.next()) else {
                break;
            };
            if let Some(gold) = gold {
                // C takes it out of the pack and puts it back, first of all
                self.obj_extract_self(gold);
                self.mpickobj(mdef, gold, events);
            }
            if !self.steal_one(mdef, otmp, ustealo, events) || ustealo.is_none() {
                break;
            }
        }
    }

    /// C `steal_it`'s line of a victim who gives up everything.
    // C: part of uhitm.c steal_it
    fn steal_line(&mut self, mdef: ActorId, events: &mut Vec<GameEvent>) {
        let whom = self.mon_nam(&self.arena.actors[mdef]);
        let gold = self.findgold(mdef).is_some();
        let same = self.gender(mdef) == i32::from(self.hero.mfemale);
        let nymph = self.youmonst_data().is_some_and(|d| d.glyph == 'n'); // S_NYMPH
        let (he, his) = (self.mhe(mdef), self.mhis(mdef));
        let line = match same && nymph {
            true => Messages::you_charm(&whom, he, his, gold, self.locale),
            false => Messages::you_seduce(&whom, he, his, self.locale),
        };
        say(events, &line);
    }

    /// One object of `steal_it`. Whether she may go on stealing.
    // C: part of uhitm.c steal_it
    fn steal_one(
        &mut self,
        mdef: ActorId,
        otmp: ItemId,
        ustealo: Option<ItemId>,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let wielded = self.arena.actors[mdef].mon.mw == Some(otmp);
        let gloves = self.which_armor(mdef, WornMask::W_ARMG) == Some(otmp);
        // this would take place when doname() formats the object for the
        // hold_another_object() call, but we want to do it before otmp gets
        // removed from mdef's inventory
        if self.arena.items[otmp].artifact_id.is_some() && !self.blind() {
            self.find_artifact(otmp);
        }
        // take the object away from the monster
        self.extract_from_minvent(mdef, otmp, true, false, events);
        if Some(otmp) == ustealo {
            let who = monnam_cap(&self.monster_view(mdef), self.locale);
            let his = self.mhis(mdef);
            say(
                events,
                &Messages::finishes_taking_off(&who, his, self.locale),
            );
        }
        // give the object to the character
        let what = self.doname_observe(otmp);
        let dropped = Messages::snatched_but_dropped(&what, self.locale);
        let steal = Messages::you_steal(self.locale);
        let held = self.hold_another_object(otmp, Some(dropped), Some(steal), events);
        // might have dropped otmp, and it might have broken or left level
        let Some(otmp) = held.filter(|o| self.arena.items.contains_key(*o)) else {
            return true;
        };
        if self.theft_petrifies(otmp, events) {
            return false; // stop thieving even though hero survived
        }
        // more take-away handling, after theft message
        if wielded {
            self.possibly_unwield(mdef, false, events);
        } else if gloves {
            self.mselftouch(mdef, None, true, events);
            return !self.deadmonster(mdef); // it's now a statue
        }
        true
    }
}
