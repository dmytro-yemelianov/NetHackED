//! The quest leader catches the special object she throws him (C `dothrow.c`
//! `special_obj_hits_leader` and its branch of `thitmonst`), and what he says of it (`quest.c`
//! `finish_quest`).

use nethacked_arena::{ActorId, ItemId};
use nethacked_data::{objclass_of, ItemKindId as K};
use nethacked_i18n::monnam::some_monnam_cap;
use nethacked_i18n::{LeaderLine, Messages};

use super::Shot;
use crate::events::GameEvent;
use crate::gods::A_ORIGINAL;
use crate::makemon::STRAT_WAITMASK;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `special_obj_hits_leader(obj, mon)`: the hero's quest artifact, a unique object or an
    /// Amulet she does not know for a fake reaches her quest leader.
    // C: dothrow.c special_obj_hits_leader
    pub(super) fn special_obj_hits_leader(&self, obj: ItemId, mon: ActorId) -> bool {
        let otyp = self.otyp(obj);
        let special = self.is_quest_artifact(obj)
            || otyp.is_some_and(|k| objclass_of(k).unique)
            || (otyp == Some(K::FAKE_AMULET_OF_YENDOR) && !self.arena.items[obj].obj.known);
        special && self.is_quest_leader(self.arena.actors[mon].mon.m_id)
    }

    /// The leader catches `obj`: he keeps what the invocation has used up, or all he is given
    /// when he is angry, and else gives it back. Whether the object is gone from its flight; he
    /// who cannot move catches nothing.
    // C: dothrow.c thitmonst
    pub(super) fn leader_catches(
        &mut self,
        mon: ActorId,
        obj: ItemId,
        shot: &Shot,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let m = &mut self.arena.actors[mon].mon;
        m.msleeping = false;
        m.mstrategy &= !STRAT_WAITMASK;
        if !m.mcanmove {
            return false;
        }
        let what = self.xname_observe(obj);
        let who = some_monnam_cap(&self.monster_view(mon), self.locale);
        let (who, what) = (who.as_str(), what.as_str());
        self.leader_says(LeaderLine::Catches { who, what }, events);
        let peaceful = self.arena.actors[mon].is_peaceful;
        let otyp = self.otyp(obj);
        let used_up = self.plight.uevent.invoked
            && otyp != Some(K::AMULET_OF_YENDOR)
            && otyp.is_some_and(|k| objclass_of(k).unique);
        if used_up || !peaceful {
            // an explanation only if he does not keep it out of anger
            if peaceful && !self.deaf() {
                self.leader_guards_it(obj, events);
            }
            if self.hero_rooms.ushops[0] != 0 || self.is_unpaid(obj) {
                let at = self.arena.actors[mon].coord;
                self.check_shop_obj(obj, at, false, events);
            }
            self.mpickobj(mon, obj, events);
            return true;
        }
        let next2u = self.monnear(mon, self.hero_coord());
        self.finish_quest(Some(obj), events);
        let what = self.xname_observe(obj);
        let who = some_monnam_cap(&self.monster_view(mon), self.locale);
        let (who, what) = (who.as_str(), what.as_str());
        self.leader_says(LeaderLine::GivesBack { who, next2u, what }, events);
        if !next2u {
            self.sho_obj_return_to_u(obj, shot, events);
        }
        self.addinv(obj, events);
        self.encumber_msg(events);
        true
    }

    /// The object is identified first, so that its name is in what he says.
    // C: dothrow.c thitmonst
    fn leader_guards_it(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        self.fully_identify_obj(obj);
        let what = self.xname_observe(obj);
        self.leader_says(LeaderLine::Finished { what: &what }, events);
        let god = self.align_gname(Some(self.gods.ualignbase[A_ORIGINAL]));
        self.leader_says(LeaderLine::WeGuardIt { god: &god }, events);
    }

    /// C `finish_quest(obj)`: the leader takes note of the quest artifact, of another special
    /// `obj` she threw him, or of the Amulet she carries (`None`).
    // C: quest.c finish_quest
    pub(crate) fn finish_quest(&mut self, obj: Option<ItemId>, events: &mut Vec<GameEvent>) {
        if let Some(obj) = obj.filter(|&o| !self.is_quest_artifact(o)) {
            // optional, unlike the end of the quest
            if !self.deaf() {
                self.leader_names_it(obj, events);
            }
            return;
        }
        if self.hero_has_amulet() {
            self.qt_pager("hasamulet", events);
            // he knows the real Amulet and ignores any fake
            if let Some(amulet) = self.m_carrying(self.player_id, K::AMULET_OF_YENDOR) {
                self.fully_identify_obj(amulet);
            }
        } else {
            let thanked = self.quest_state.got_thanks;
            let text = if thanked { "offeredit2" } else { "offeredit" };
            self.qt_pager(text, events);
            // she should have got the bell during the quest
            let bell = self.m_carrying(self.player_id, K::BELL_OF_OPENING);
            if bell.is_none() {
                self.com_pager("quest_complete_no_bell", events);
            }
        }
        self.quest_state.got_thanks = true;
        if let Some(obj) = obj {
            self.quest_state.qcompleted = true; // you did it!
            nethacked_core::return_to_leader_with_artifact(&mut self.quest_state);
            self.fully_identify_obj(obj);
        }
    }

    /// An invocation item, or an Amulet, true or fake, tossed at him.
    // C: quest.c finish_quest
    fn leader_names_it(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        // first, so that the line names it
        self.fully_identify_obj(obj);
        match self.otyp(obj) {
            Some(K::AMULET_OF_YENDOR) => self.qt_pager("hasamulet", events),
            Some(K::FAKE_AMULET_OF_YENDOR) => self.leader_says(LeaderLine::Imitation, events),
            _ => {
                let what = self.xname_observe(obj);
                self.leader_says(LeaderLine::YouFound { what: &what }, events);
            }
        }
    }

    // not modelled: SetVoice (M8)
    fn leader_says(&self, line: LeaderLine<'_>, events: &mut Vec<GameEvent>) {
        say(events, &Messages::leader_line(line, self.locale));
    }
}
