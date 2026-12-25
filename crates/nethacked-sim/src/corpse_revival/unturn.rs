//! Undead turning at somebody's pack (zap.c `unturn_dead`, `unturn_you`).

use nethacked_arena::{ActorId, ItemId};
use nethacked_data::mondata::{is_undead, nonliving};
use nethacked_data::ItemKindId as K;
use nethacked_i18n::monnam::a_monnam_cap;
use nethacked_i18n::objnam::Cxn;
use nethacked_i18n::Messages;

use crate::attack_state::PlnMsg;
use crate::events::GameEvent;
use crate::monnam::mon_pmname;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `unturn_dead(mon)`: the corpses and the eggs that `mon` carries come
    /// back to life, one of each stack. How many corpses did.
    // C: zap.c unturn_dead
    pub(crate) fn unturn_dead(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) -> i32 {
        let is_u = mon == self.player_id;
        let youseeit = is_u || self.canseemon(&self.arena.actors[mon].clone());
        let pack = match is_u {
            true => self.invent(),
            false => self.minvent(mon),
        };
        let mut res = 0;
        for otmp in pack {
            if !self.arena.items.contains_key(otmp) {
                continue; // not modelled: C's stale otmp2 after a nested death (M8)
            }
            match self.otyp(otmp) {
                Some(K::EGG) => self.revive_egg(otmp),
                Some(K::CORPSE) => res += i32::from(self.unturn_corpse(otmp, youseeit, events)),
                _ => {}
            }
        }
        if is_u && res != 0 {
            self.encumber_msg(events);
        }
        res
    }

    /// `unturn_dead` of one corpse, or of one of a stack.
    // C: part of zap.c unturn_dead
    fn unturn_corpse(&mut self, otmp: ItemId, youseeit: bool, events: &mut Vec<GameEvent>) -> bool {
        // save the name; the object is liable to go away
        let mut what = String::new();
        if youseeit {
            let one_of = self.arena.items[otmp].quantity > 1;
            let whose = self.shk_your(otmp);
            let name = self.corpse_xname(otmp, "", Cxn::default());
            what = Messages::whose_corpse(one_of, &whose, &name, self.locale);
        }
        let corpsenm = self.corpsenm(otmp);
        // norevive applies to revive timer, not to explicit unturn_dead()
        let save_norevive = std::mem::take(&mut self.arena.items[otmp].corpse_no_revive);
        let by_hero = !self.attack.mon_moving;
        let Some(mtmp2) = self.revive(otmp, by_hero, events) else {
            // revival failed; corpse 'otmp' is intact
            if let Some(corpse) = self.arena.items.get_mut(otmp) {
                corpse.corpse_no_revive = save_norevive;
            }
            return false;
        };
        let rec = self.arena.actors[mtmp2].clone();
        let def = self.mdat(mtmp2);
        if youseeit {
            // might get revived as a zombie rather than corpse's monster
            let different_type = self.monsndx(mtmp2) != corpsenm;
            let form = different_type.then(|| mon_pmname(def, &rec));
            // when the glow told of the corpse: "It comes alive"
            let what = match self.last_msg(events) {
                PlnMsg::ObjGlows => None,
                _ => Some(what.as_str()),
            };
            let undead = def.is_some_and(nonliving);
            let line = Messages::comes_alive(what, undead, form.as_deref(), self.locale);
            say(events, &line);
        } else if self.canseemon(&rec) {
            let who = a_monnam_cap(&self.monster_view(mtmp2), self.locale);
            say(events, &Messages::it_suddenly_appears(&who, self.locale));
        }
        true
    }

    /// C `unturn_you()`: undead turning at the hero, or a wand broken.
    // C: zap.c unturn_you
    pub(crate) fn unturn_you(&mut self, events: &mut Vec<GameEvent>) {
        self.unturn_dead(self.player_id, events); // hit carried corpses and eggs
        if !self.youmonst_data().is_some_and(is_undead) {
            say(events, Messages::shudder_in_dread(self.locale));
            return;
        }
        let stunned = self.hero.afflictions.transient.stunned;
        let more = self.stunned();
        let line = Messages::frightened_and_stunned(self.you_feel(), more, self.locale);
        say(events, &line);
        let more = self.rnd(30);
        self.make_stunned(stunned + more, false, events);
    }
}
