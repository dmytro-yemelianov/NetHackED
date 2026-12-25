//! What the people of the Quest say (C quest.c): the leader who judges the
//! hero, her nemesis, the guardians, and a prisoner who is set free.
//!
//! C's `cheater` is never read, and `expulsion(TRUE)` has no caller, so that
//! `u.uevent.qexpelled` is never set and `not_ready` never passes 1: none of
//! the three is here.

use nethacked_arena::ActorId;
use nethacked_core::{QuestProgress, QUEST_MIN_ALIGNMENT, QUEST_MIN_LEVEL};
use nethacked_data::{MonsterSound as Ms, MonsterSpeciesId as M};
use nethacked_i18n::Messages;

use crate::attributes::Attr;
use crate::carry_over::utotype;
use crate::events::GameEvent;
use crate::gods::{A_CURRENT, A_ORIGINAL};
use crate::makemon::{STRAT_CLOSE, STRAT_WAITMASK};
use crate::mtravel::levels::helpless;
use crate::peace::alignment_type;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `quest_talk(mon)`: `mon` is next to the hero and may speak to her.
    // C: quest.c quest_talk
    pub(crate) fn quest_talk(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        if self.is_quest_leader(self.arena.actors[mon].mon.m_id) {
            return self.leader_speaks(mon, events);
        }
        match self.mdat(mon).map(|d| d.msound) {
            Some(Ms::Nemesis) => self.nemesis_speaks(events),
            Some(Ms::Djinni) => self.prisoner_speaks(mon, events),
            _ => {}
        }
    }

    /// One who waits for the hero to come close may speak when she has.
    // C: part of dochug (monmove.c)
    pub(crate) fn waiting_quest_talk(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        let m = &self.arena.actors[mon];
        let waits = m.mon.mstrategy & STRAT_CLOSE != 0 && !helpless(m);
        if waits && self.monnear(mon, self.hero_coord()) {
            self.quest_talk(mon, events); // give the leaders a chance to speak
        }
    }

    /// C `quest_chat(mon)`: the hero speaks to one of the Quest.
    // C: quest.c quest_chat
    pub(crate) fn quest_chat(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        if self.is_quest_leader(self.arena.actors[mon].mon.m_id) {
            self.chat_with_leader(mon, events);
            // leader might have become pissed during the chat
            if self.quest_state.pissed_off {
                self.setmangry(mon, false, events);
            }
            return;
        }
        match self.mdat(mon).map(|d| d.msound) {
            Some(Ms::Nemesis) => {
                // the nemesis will do most of the talking, but...
                self.qt_pager("discourage", events);
                self.quest_state.met_nemesis = true;
            }
            Some(Ms::Guardian) => {
                let after = self.has_questart() && self.quest_state.killed_nemesis;
                let msgid = match after {
                    true => "guardtalk_after",
                    false => "guardtalk_before",
                };
                self.qt_pager(msgid, events);
            }
            _ => {} // impossible("quest_chat: Unknown quest character %s.")
        }
    }

    /// C `quest_stat_check(mon)`: whether her nemesis is at her.
    // C: quest.c quest_stat_check
    pub(crate) fn quest_stat_check(&mut self, mon: ActorId) {
        if self.mdat(mon).is_some_and(|d| d.msound == Ms::Nemesis) {
            let near = self.monnear(mon, self.hero_coord());
            self.quest_state.in_battle = near && !helpless(&self.arena.actors[mon]);
        }
    }

    /// C `u.uhave.questart`: the artifact of her Quest is in her pack.
    fn has_questart(&self) -> bool {
        self.invent().into_iter().any(|o| self.is_quest_artifact(o))
    }

    // C: quest.c leader_speaks
    fn leader_speaks(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        // maybe you attacked leader?
        if !self.arena.actors[mon].is_peaceful {
            // not for good: she has to kill him to go questing; told once
            if !self.quest_state.pissed_off {
                self.qt_pager("leader_last", events);
            }
            self.quest_state.pissed_off = true;
            self.arena.actors[mon].mon.mstrategy &= !STRAT_WAITMASK; // end the inaction
        }
        // he might have passed through the portal into the regular dungeon
        if self.is_qstart() && !self.quest_state.pissed_off {
            self.chat_with_leader(mon, events);
        }
    }

    // C: quest.c chat_with_leader
    fn chat_with_leader(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        if !self.arena.actors[mon].is_peaceful || self.quest_state.pissed_off {
            return;
        }
        let artifact = { self.invent().into_iter() }.find(|&o| self.is_quest_artifact(o));
        if self.quest_state.got_thanks {
            if self.hero_has_amulet() {
                self.finish_quest(None, events); // back with the Amulet
            } else {
                self.qt_pager("posthanks", events); // before going for it
            }
        } else if artifact.is_some() {
            self.finish_quest(artifact, events);
        } else if self.quest_state.progress != QuestProgress::Unassigned {
            self.qt_pager("encourage", events);
        } else {
            let met = std::mem::replace(&mut self.quest_state.met_leader, true);
            self.qt_pager(if met { "leader_next" } else { "leader_first" }, events);
            // the rest makes no sense in the regular dungeon
            if self.is_qstart() {
                self.leader_judges(events);
            }
        }
    }

    /// Whether she may have the Quest: the refused go back by the portal.
    // not modelled: the two livelogs (M8)
    // C: part of chat_with_leader (quest.c)
    fn leader_judges(&mut self, events: &mut Vec<GameEvent>) {
        let purity = self.is_pure();
        if self.hero_level() < QUEST_MIN_LEVEL {
            self.qt_pager("badlevel", events);
            self.exercise(Attr::Wis, true, events);
            self.expulsion();
        } else if purity < 0 {
            self.com_pager("banished", events);
            self.quest_state.pissed_off = true;
            self.expulsion();
        } else if purity == 0 {
            self.qt_pager("badalign", events);
            self.exercise(Attr::Wis, true, events);
            self.expulsion();
        } else {
            self.qt_pager("assignquest", events); // You are worthy!
            self.exercise(Attr::Wis, true, events);
            self.quest_state.progress = QuestProgress::Assigned;
        }
    }

    /// C `is_pure(talk)`: 1 for a good record and the alignment she began
    /// with, -1 for a convert, else 0.
    // not modelled: what a wizard-mode hero is told and asked (`wizard`, M8)
    // C: quest.c is_pure
    pub(crate) fn is_pure(&self) -> i32 {
        let original = self.gods.ualignbase[A_ORIGINAL];
        if self.gods.ualignbase[A_CURRENT] != original {
            -1
        } else {
            let own = alignment_type(self.hero_alignment()) == self.ualignbase_original();
            i32::from(own && self.alignment_record >= QUEST_MIN_ALIGNMENT)
        }
    }

    /// C `expulsion(FALSE)`: at the end of the turn she is back at the
    /// portal's other end.
    // C: quest.c expulsion
    fn expulsion(&mut self) {
        let br = *self.dungeon.dungeon_branch("The Quest");
        let here = br.end1.dnum == self.u_uz().dnum;
        let dest = if here { br.end2 } else { br.end1 };
        self.nomul(); // stop running
        self.schedule_goto((dest.dnum, dest.dlevel), utotype::PORTAL, None, None);
    }

    // C: quest.c nemesis_speaks
    fn nemesis_speaks(&mut self, events: &mut Vec<GameEvent>) {
        let quest = &self.quest_state;
        let (made, in_battle) = (quest.made_goal, quest.in_battle);
        let msgid = if in_battle {
            None // he will spit out random maledictions
        } else if self.has_questart() {
            Some("nemesis_wantsit")
        } else if made == 1 || !quest.met_nemesis {
            Some("nemesis_first")
        } else if made < 4 {
            Some("nemesis_next")
        } else if made < 7 {
            Some("nemesis_other")
        } else {
            None
        };
        if let Some(msgid) = msgid {
            self.qt_pager(msgid, events);
        } else if self.rn2(5) == 0 {
            self.qt_pager("discourage", events);
        }
        if !in_battle {
            self.quest_state.made_goal = (made + 1).min(7);
            self.quest_state.met_nemesis = true;
        }
    }

    /// The prisoner who waits for her wakes, at peace.
    // C: quest.c prisoner_speaks
    fn prisoner_speaks(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        let waits = self.arena.actors[mon].mon.mstrategy & STRAT_WAITMASK != 0;
        if !waits || self.mdat(mon).and_then(|d| d.id) != Some(M::PRISONER) {
            return;
        }
        if self.canseemon(&self.arena.actors[mon]) {
            let view = self.monster_view(mon);
            say(events, &Messages::prisoner_speaks(&view, self.locale));
        }
        say(events, Messages::prisoner_is_free(self.locale));
        let m = &mut self.arena.actors[mon];
        m.mon.mstrategy &= !STRAT_WAITMASK;
        m.is_peaceful = true;
        self.adjalign_now(3); // your god is happy...
        self.angry_guards(false, events); // ...but the guards are not
    }
}
