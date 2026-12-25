//! The hero changes level (C do.c `goto_level`).

use nethacked_arena::{ActorId, DLevel};
use nethacked_core::inventory::EncumbranceTier;
use nethacked_core::{QuestProgress, QUEST_MIN_ALIGNMENT};
use nethacked_i18n::{Messages, SelfTouch, StairPassage};
use nethacked_types::{BranchId, TrapRecord, TrapType};

use crate::dungeon::d_level;
use crate::end::{EndHow, Killer};
use crate::events::GameEvent;
use crate::mklev::coord_of;
use crate::peace::alignment_type;
use crate::splev::themes::LuaThemeGroup;
use crate::steed::Dismount;
use crate::world::{maybe_half_phys, say, SimulationWorld};

/// How the hero comes to the level: C `goto_level`'s arguments.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Arrival {
    pub at_stairs: bool,
    /// C `ga.at_ladder`: the stairs are a ladder.
    pub at_ladder: bool,
    /// By a trap door or a hole: objects tag along, and she is hurt.
    pub falling: bool,
    pub portal: bool,
}

/// What `goto_level` keeps of the level she leaves.
pub(super) struct Left {
    /// C's `up`: she goes to a level nearer to the surface.
    pub up: bool,
    pub newdungeon: bool,
    /// C's `dist`: how much deeper she goes.
    pub dist: i32,
    pub prev_temperature: i32,
    pub was_in_w_tower: bool,
    /// C `u.uz0`.
    pub uz0: DLevel,
}

impl SimulationWorld {
    /// `goto_level` of a hero who falls through the hole she dug, to C's `u.uz.dlevel + 1`.
    // C: do.c goto_level
    pub(crate) fn goto_level_below(&mut self, events: &mut Vec<GameEvent>) {
        let how = Arrival {
            falling: true,
            ..Arrival::default()
        };
        self.goto_level_by(self.current_branch, self.depth + 1, how, events);
    }

    /// C `goto_level(newlevel, at_stairs, falling, portal)` (do.c:1479): her companions leave
    /// the map with her, the level is stored with the turn each of its monsters saw last, the
    /// new one is entered at its stairs, its portal or anywhere, the companions
    /// and the migrants arrive, and then the timers run.
    // not modelled: the tutorial's way in and out, `nh.callback`'s level_leave (M8)
    // C: do.c goto_level
    pub(crate) fn goto_level_by(
        &mut self,
        branch: BranchId,
        depth: usize,
        mut how: Arrival,
        events: &mut Vec<GameEvent>,
    ) {
        // both are of the level asked for, before it is held to those there are
        let dist = self.depth(d_level((branch, depth))) - self.cur_depth();
        let left = Left {
            up: dist < 0,
            newdungeon: branch != self.current_branch,
            dist,
            prev_temperature: i32::from(self.level.flags.temperature),
            was_in_w_tower: self.in_w_tower_at(self.hero_coord()),
            uz0: self.u_uz(),
        };
        // the engine's `depth` of a branch is C's `dunlev(newlevel)`
        // C: dungeon.c dunlev
        let mut depth = depth.min(self.dunlevs_in_dungeon(branch));
        // the first level of the endgame
        if left.newdungeon && branch == BranchId::ElementalPlanes {
            if !self.hero_has_amulet() {
                return; // must have the Amulet
            }
            depth = self.dungeon.topology.earth_level.dlevel as usize;
        }
        if depth == 0 {
            // C new_ledger <= 0
            events.extend(self.end_game(EndHow::Escaped, Killer::default()));
            return;
        }
        if let Some(pushed) = self.mysterious_force(&left, how, events) {
            depth = pushed;
            (how.at_stairs, how.at_ladder) = (false, false);
        }
        // the quest's first level lets her go no further without the
        // leader's go-ahead
        if self.quest_shut() && !left.newdungeon {
            say(events, Messages::force_prevents_descending(self.locale));
            return;
        }
        if (branch, depth) == (self.current_branch, self.depth) {
            return; // this can happen
        }
        let from_depth = self.depth;
        let mydogs = self.level_is_stored((branch, depth), &left, how, events);
        let new = self.enter_level((branch, depth), &left, how, mydogs, events);
        events.push(GameEvent::LevelChanged {
            from_depth,
            to_depth: self.depth,
        });
        if self.ending.game.is_none() {
            self.arrived(new, &left, how.falling, events);
        }
    }

    /// The hero and her companions, who are returned, leave for level `to`, and the level is
    /// stored; on the way into the endgame every level is dropped.
    // C: do.c goto_level
    fn level_is_stored(
        &mut self,
        to: (BranchId, usize),
        left: &Left,
        how: Arrival,
        events: &mut Vec<GameEvent>,
    ) -> Vec<ActorId> {
        self.leave_level(left, to.1, how.falling, events);
        let mydogs = self.keepdogs(false, events);
        self.recalc_mapseen(); // before she leaves the level
        let cant_go_back = left.newdungeon && to.0 == BranchId::ElementalPlanes;
        if cant_go_back {
            self.free_luathemes(LuaThemeGroup::MostThemes);
        } else {
            self.update_mlstmv(); // the monsters are becoming inactive
        }
        self.pack_current_level(&mydogs);
        if cant_go_back {
            self.discard_levels();
        }
        // not by a level teleport: a branch she may have seen
        let by_way = how.at_stairs || how.falling || how.portal;
        self.mapseen_left(left.uz0, d_level(to), by_way);
        self.stairway_free_all(); // C do.c:1687, after savelev
        mydogs
    }

    /// The hero comes to level `to`, stored or made now, with her companions `mydogs`; true
    /// when it is made now.
    // C: do.c goto_level
    fn enter_level(
        &mut self,
        (branch, depth): (BranchId, usize),
        left: &Left,
        how: Arrival,
        mydogs: Vec<ActorId>,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let new = !self
            .stored_levels
            .iter()
            .any(|(k, _)| *k == (branch, depth));
        (self.current_branch, self.depth) = (branch, depth);
        self.carry.goto.utolev = (branch as i16, depth as i16);
        self.carry.goto.utotype = 0;
        self.level_reached();
        events.extend(self.unpack_level(branch, depth));
        self.set_uinwater(false, events);
        self.put_hero_on_level(left, how, events);
        if self.ending.game.is_some() {
            // C: done() does not come back; her companions stay in `gm.mydogs`
            return new;
        }
        self.placebc(events);
        self.obj_delivery(false, events);
        self.losedogs(mydogs, events);
        self.kill_genocided_monsters(events); // for those wiped out while in limbo
        events.extend(self.level_settled());
        self.collide_on_arrival(events);
        self.planes_move(events); // do.c:1832
        if self.vision.full_recalc {
            self.vision_recalc(); // docrt
        }
        new
    }

    /// The force that may turn a hero who climbs through Gehennom with the Amulet: the level
    /// it sends her to, her own when she only moves on it.
    // C: do.c goto_level
    fn mysterious_force(
        &mut self,
        left: &Left,
        how: Arrival,
        events: &mut Vec<GameEvent>,
    ) -> Option<usize> {
        let uz = left.uz0;
        let climbs = self.inhell() && left.up && self.hero_has_amulet();
        let bottom = i32::from(self.dungeon.dunlevs_in_dungeon(uz));
        if !climbs || left.newdungeon || how.portal || i32::from(uz.dlevel) >= bottom - 3 {
            return None;
        }
        if self.rn2(4 + self.mysterious_force_count) != 0 {
            return None;
        }
        // biased against law and towards chaos
        let odds = 3 + alignment_type(self.hero_alignment());
        let mut diff = match odds <= 1 {
            true => 0,
            false => self.rn2(odds as u32) as i32,
        };
        let mut newlevel = uz;
        if diff != 0 {
            self.assign_rnd_level(&mut newlevel, uz, diff);
            // assign_rnd_level() may have used a value less than diff
            diff = i32::from(newlevel.dlevel - uz.dlevel);
            // if inside the tower, stay inside
            if left.was_in_w_tower && !self.On_W_tower_level(newlevel) {
                diff = 0;
            }
        }
        if diff == 0 {
            newlevel = uz;
        }
        say(events, Messages::mysterious_force_surrounds(self.locale));
        self.mysterious_force_count += self.rn2(diff as u32 + 2);
        if newlevel == uz {
            self.safe_teleds(false, events);
            let _ = self.next_to_u(events);
        }
        Some(newlevel.dlevel as usize)
    }

    /// C `dunlev_reached(&u.uz)` of the level she comes to: the deepest she has been on in this
    /// dungeon, or the highest in one that builds up.
    // C: do.c goto_level
    pub(crate) fn level_reached(&mut self) {
        let uz = self.u_uz();
        let up = self.dungeon.builds_up(uz);
        let reached = &mut self.dungeon.dungeons[uz.dnum as usize].dunlev_ureached;
        let further = match up {
            false => uz.dlevel > *reached,
            true => *reached == 0 || uz.dlevel < *reached,
        };
        if further {
            *reached = uz.dlevel;
        }
    }

    /// C `on_level(&u.uz, &qstart_level) && !ok_to_quest()`: the quest's
    /// first level lets nothing further without the leader's go-ahead.
    pub(crate) fn quest_shut(&self) -> bool {
        self.at_level(self.dungeon.topology.qstart_level) && !self.ok_to_quest()
    }

    /// C `ok_to_quest()`: she has the Quest and is still pure, or its giver is dead.
    // C: quest.c ok_to_quest
    fn ok_to_quest(&self) -> bool {
        let quest = &self.quest_state;
        let got = quest.progress != QuestProgress::Unassigned;
        (got && self.is_pure()) || quest.killed_leader
    }

    /// C `is_pure(FALSE) > 0`: her alignment is good and the one she began with.
    // not modelled: a hero who converted, `u.ualignbase[A_CURRENT]` (M7)
    // C: quest.c is_pure
    fn is_pure(&self) -> bool {
        self.alignment_record >= QUEST_MIN_ALIGNMENT
            && alignment_type(self.hero_alignment()) == self.ualignbase_original()
    }

    /// Where the hero comes to the new level: at the portal, by the stairs,
    /// or anywhere, a falling hero with a bump.
    // C: do.c goto_level
    fn put_hero_on_level(&mut self, left: &Left, how: Arrival, events: &mut Vec<GameEvent>) {
        if how.portal && !self.in_endgame() {
            // find the portal on the new level
            let portal = |t: &TrapRecord| t.trap_type == TrapType::MagicPortal;
            let at = self
                .level
                .traps
                .values()
                .find(|t| portal(t))
                .map(|t| t.coord);
            match at {
                Some(at) => {
                    self.seetrap(at);
                    self.u_on_arrival(at);
                    self.earth_sense(events);
                }
                None => self.u_on_rndspot(false, false, events),
            }
        } else if how.at_stairs && !self.in_endgame() {
            self.u_on_stairs(left, how.at_ladder, events);
            self.stair_passage(left.up, how.at_ladder, events);
        } else {
            // trap door or level_tele
            self.u_on_rndspot(left.up, left.was_in_w_tower, events);
            if how.falling {
                if self.punished() && !self.welded_learn(self.worn.uball) {
                    self.ballfall(events);
                }
                if self.ending.game.is_some() {
                    return;
                }
                self.selftouch(SelfTouch::Falling, events);
            }
        }
    }

    /// `goto_level`'s hero who came by the stairs or a ladder: on those back to the level
    /// she left, else on the branch stairs of a new dungeon, else on the level's own.
    // C: do.c goto_level
    fn u_on_stairs(&mut self, left: &Left, at_ladder: bool, events: &mut Vec<GameEvent>) {
        if let Some(stway) = self.stairway_find_from(left.uz0, at_ladder) {
            let mut stairs = self.level.stairs.iter_mut();
            if let Some(s) = stairs.find(|s| **s == stway) {
                s.u_traversed = true;
            }
            self.u_on_arrival(coord_of(&stway));
            self.earth_sense(events);
        } else if left.newdungeon {
            self.u_on_sstairs(i32::from(left.up), events);
        } else if left.up {
            self.u_on_dnstairs(events);
        } else {
            self.u_on_upstairs(events);
        }
    }

    /// `goto_level`'s line of the stairs the hero went by, and her fall
    /// down them, burdened, punished or fumbling.
    // C: do.c goto_level
    fn stair_passage(&mut self, up: bool, ladder: bool, events: &mut Vec<GameEvent>) {
        let loc = self.locale;
        // flags.verbose holds
        let how = if up {
            let verb = match (self.levitation(), self.flying()) {
                (true, _) => "float",
                (false, true) => "fly",
                _ => "climb",
            };
            let great = self.punished() && !self.levitation();
            StairPassage::Up { verb, great }
        } else if self.flying() {
            StairPassage::FlyDown
        } else if self.hero_encumbrance() > EncumbranceTier::Unencumbered
            || self.punished()
            || self.fumbling()
        {
            StairPassage::FallDown
        } else {
            StairPassage::Down
        };
        say(events, &Messages::stair_passage(how, ladder, loc));
        if how == StairPassage::FallDown {
            if self.punished() {
                self.drag_down(events);
                self.ballrelease(false, events);
                if self.ending.game.is_some() {
                    return;
                }
            }
            // falling off steed has its own losehp() call
            if self.usteed().is_some() {
                self.dismount_steed(Dismount::Fell, events);
            } else {
                let dmg = maybe_half_phys(self.rnd(3) as i32, self.half_physical_damage());
                let killer = Killer::by(match ladder {
                    true => "falling off a ladder",
                    false => "tumbling down a flight of stairs",
                });
                self.losehp(dmg, killer, events);
            }
            if self.ending.game.is_none() {
                self.selftouch(SelfTouch::Falling, events);
            }
        }
    }
}
