//! What the hero is told when she comes to a level of the Quest (C quest.c `onquest`).
//!
//! C keeps flags of what she was told (`first_start`, `first_locate`, `made_goal`); each is set
//! by the first arrival on its level, so they are here whether the level was made now.

use nethacked_arena::{DLevel, ItemId, ItemLocation};
use nethacked_core::{ArtifactLocation, QuestProgress};

use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `onquest()`: her leader's, the locate level's and the nemesis's texts.
    // C: quest.c onquest
    pub(crate) fn onquest(&mut self, new: bool, uz0: DLevel, events: &mut Vec<GameEvent>) {
        // C `Not_firsttime`: she was on this level already
        if self.quest_state.progress == QuestProgress::Completed || uz0 == self.u_uz() {
            return;
        }
        let t = &self.dungeon.topology;
        let (qstart, qlocate, nemesis) = (t.qstart_level, t.qlocate_level, t.nemesis_level);
        if self.at_level(qstart) {
            self.on_start(new, uz0, events);
        } else if self.at_level(qlocate) {
            self.on_locate(new, uz0, events);
        } else if self.at_level(nemesis) {
            self.on_goal(new, events);
        }
    }

    /// C `artitouch(obj)`: the first time her hands are on the Quest's artifact she feels its
    /// power. C's `touched_artifact` is that she has held it.
    // C: quest.c artitouch
    pub(crate) fn artitouch(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        if self.quest_state.artifact_location == ArtifactLocation::CarriedByHero {
            return;
        }
        // in case she hasn't seen it yet, the text tells its name
        self.observe_object(obj);
        self.quest_state.artifact_location = ArtifactLocation::CarriedByHero;
        self.qt_pager("gotit", events);
        self.exercise(Attr::Wis, true, events);
    }

    // not modelled: `not_ready`, how often the leader sent her away: "othertime" (M7)
    // C: quest.c on_start
    fn on_start(&mut self, first: bool, uz0: DLevel, events: &mut Vec<GameEvent>) {
        let uz = self.u_uz();
        if first {
            self.qt_pager("firsttime", events);
        } else if uz0.dnum != uz.dnum || uz0.dlevel < uz.dlevel {
            self.qt_pager("nexttime", events);
        }
    }

    /// The texts make sense only to one who comes from above.
    // C: quest.c on_locate
    fn on_locate(&mut self, first: bool, uz0: DLevel, events: &mut Vec<GameEvent>) {
        let from_above = uz0.dlevel < self.u_uz().dlevel;
        if self.killed_nemesis() || !from_above {
            return;
        }
        let msgid = if first { "locate_first" } else { "locate_next" };
        self.qt_pager(msgid, events);
    }

    // C: quest.c on_goal
    fn on_goal(&mut self, first: bool, events: &mut Vec<GameEvent>) {
        if self.killed_nemesis() {
            return;
        }
        let msgid = match first {
            true => "goal_first",
            false if self.quest_artifact_here() => "goal_next",
            false => "goal_alt",
        };
        self.qt_pager(msgid, events);
    }

    /// C `quest_status.killed_nemesis`.
    pub(crate) fn killed_nemesis(&self) -> bool {
        let progress = self.quest_state.progress;
        nethacked_core::quest_progress_rank(progress)
            >= nethacked_core::quest_progress_rank(QuestProgress::NemesisDefeated)
    }

    /// C `find_quest_artifact` of the floor, the monsters' packs and the buried: whether the
    /// artifact of her quest is on the level, and not hers.
    // C: questpgr.c find_quest_artifact
    fn quest_artifact_here(&self) -> bool {
        self.arena
            .items
            .iter()
            .any(|(id, _)| self.is_quest_artifact(id) && self.lies_here(id))
    }

    /// Whether `obj`, or what holds it, is on this level and not the hero's.
    fn lies_here(&self, obj: nethacked_arena::ItemId) -> bool {
        match self.arena.items[obj].location {
            ItemLocation::InContainer(holder) => self.lies_here(holder),
            ItemLocation::CarriedBy(who) => {
                who != self.player_id && self.arena.actors.get(who).is_some_and(|m| m.hp > 0)
            }
            ItemLocation::Floor(_) | ItemLocation::Buried(_) => true,
            _ => false,
        }
    }
}
