//! What the hero is told and what happens when she has come to a level: the last part of C
//! do.c `goto_level`.

use nethacked_core::QuestProgress;
use nethacked_data::MonsterSpeciesId as M;
use nethacked_data::RoleId;
use nethacked_i18n::Messages;

use super::goto::Left;
use crate::end::Killer;
use crate::events::GameEvent;
use crate::world::{maybe_half_phys, say, SimulationWorld};

impl SimulationWorld {
    /// The end of `goto_level`: the lines of the arrival, a Tourist learns
    /// from a new level, the monsters in view are noticed, the room is
    /// entered, the shop of a level seen before is repaired, a fall hurts,
    /// and she looks at what lies here (`pickup(1)`; its window is the
    /// interface's, `here_window`).
    // C: do.c goto_level
    pub(super) fn arrived(
        &mut self,
        new: bool,
        left: &Left,
        falling: bool,
        events: &mut Vec<GameEvent>,
    ) {
        // each `u_on_newpos` on the way here, that of a bubble which took her along too, set
        // `u.ux0`: C's `u.uz0` was still the level she left
        self.plight.set_u0(self.hero_coord());
        self.see_monsters(events); // docrt
        self.maybe_lvltport_feedback(events);
        self.deliver_splev_message(events); // a special level's own
        self.enters_gehennom(left, events);
        self.special_arrival(new, left, events);
        self.temperature_change_msg(left.prev_temperature, left.uz0, events);
        if new && self.role_is(RoleId::Tourist) {
            let difficulty = self.hero_level_difficulty().max(0) as u64;
            crate::end::more_experienced(&mut self.progress, difficulty, 0);
            self.newexplevel(events);
        }
        self.notice_all_mons(true, events);
        self.print_level_annotation(events);
        let here = self.hero_coord();
        events.extend(self.check_special_room(false, here, here));
        self.obj_delivery(true, events); // objects traveling with her
                                         // assume this will always return TRUE when changing level
        let _ = self.in_out_region(here, events);
        if !new {
            self.fix_shop_damage(events);
        }
        if falling {
            let dmg = self.d(left.dist.max(1) as u32, 6) as i32;
            let dmg = maybe_half_phys(dmg, self.half_physical_damage());
            self.losehp(dmg, Killer::by("falling down a mine shaft"), events);
        }
        if self.ending.game.is_none() {
            let _ = self.autopickup(events);
        }
    }

    /// C `maybe_lvltport_feedback()`: "You materialize on a different
    /// level!" before the other lines of the arrival.
    // C: do.c maybe_lvltport_feedback
    pub(crate) fn maybe_lvltport_feedback(&mut self, events: &mut Vec<GameEvent>) {
        let ours = Messages::materialize_on_level(self.locale);
        let post = &mut self.carry.goto.post_msg;
        if let Some(line) = post.take_if(|line| line == ours) {
            say(events, &line);
        }
    }

    /// She comes to Gehennom from outside it: the Valley's lines. That she has been past the
    /// Valley (C `u.uevent.gehennom_entered`) is `dunlev_ureached` of Gehennom.
    // not modelled: the achievement `ACH_HELL`, a bones level's `familiar_level_msg` (M8)
    // C: do.c goto_level
    fn enters_gehennom(&mut self, left: &Left, events: &mut Vec<GameEvent>) {
        if self.in_hell(left.uz0) || !self.at_level(self.dungeon.topology.valley_level) {
            return;
        }
        say(events, Messages::arrive_at_valley(self.locale));
        say(events, Messages::odor_of_burnt_flesh(self.locale));
        if let Some(hear) = self.you_hear() {
            say(events, &Messages::hear_groans_and_moans(hear, self.locale));
        }
    }

    /// The messages and events of a special place.
    // not modelled: the achievements of the endgame, the Mines, Sokoban and the Big Room (M8)
    // C: do.c goto_level
    fn special_arrival(&mut self, new: bool, left: &Left, events: &mut Vec<GameEvent>) {
        let uz = self.u_uz();
        if self.in_endgame() {
            if new && self.at_level(self.dungeon.topology.astral_level) {
                self.final_level(events); // guardian angel, &c
            } else if left.newdungeon && self.hero_has_amulet() {
                self.resurrect(events); // force confrontation with Wizard
            }
        } else if self.In_quest(uz) {
            self.onquest(new, left.uz0, events); // might be reaching locate|goal level
        } else if self.at_level(self.dungeon.topology.knox_level) {
            self.knox_alarm(new, events);
        } else if !self.In_mines(uz) && uz.dnum != self.dungeon.topology.sokoban_dnum {
            if new && self.is_rogue_level() {
                say(events, Messages::older_primitive_world(self.locale));
            }
            self.quest_call(new, left, events);
        }
    }

    /// Fort Ludios wakes; the alarm stops working once Croesus has died.
    // C: do.c goto_level
    fn knox_alarm(&mut self, new: bool, events: &mut Vec<GameEvent>) {
        let croesus = self.ending.died.get(&M::CROESUS).copied();
        if !new && croesus.unwrap_or(0) != 0 {
            return;
        }
        say(events, Messages::penetrated_high_security(self.locale));
        say(events, Messages::shk_alarm_sounds(self.locale));
        for mon in self.fmon() {
            let m = &mut self.arena.actors[mon];
            if m.hp > 0 {
                m.mon.msleeping = false;
            }
        }
    }

    /// The main dungeon's message from her quest leader. She has had it (C `u.uevent.qcalled`)
    /// when the level was made before.
    // not modelled: `qexpelled`, the hero the leader sent away for good (M7)
    // C: do.c goto_level
    fn quest_call(&mut self, new: bool, left: &Left, events: &mut Vec<GameEvent>) {
        let quest = &self.quest_state;
        let over = quest.progress == QuestProgress::Completed || quest.killed_leader;
        if over || self.In_quest(left.uz0) || !self.at_dgn_entrance("The Quest") {
            return;
        }
        let msgid = match new {
            true => "quest_portal", // main "leader needs help" message
            false if self.role_is(RoleId::Rogue) => "quest_portal_demand",
            false => "quest_portal_again",
        };
        self.com_pager(msgid, events);
    }
}

impl SimulationWorld {
    /// What waits for the hero on the Astral Plane: the monsters at peace with her of old, some
    /// rival adventurers, and a guardian angel if she is worthy.
    // C: do.c final_level
    pub(crate) fn final_level(&mut self, events: &mut Vec<GameEvent>) {
        // reset monster hostility relative to player
        for mon in self.fmon() {
            self.reset_hostility(mon);
        }
        // create some player-monsters
        let num = self.rn1(4, 3) as u32;
        self.create_mplayers(num, true, events);
        self.gain_guardian_angel(events);
    }
}
