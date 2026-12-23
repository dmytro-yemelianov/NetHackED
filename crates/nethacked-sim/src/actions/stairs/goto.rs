//! The hero changes level (C do.c `goto_level`).

use nethacked_arena::{ActorId, DLevel};
use nethacked_core::inventory::EncumbranceTier;
use nethacked_core::QuestProgress;
use nethacked_data::RoleId;
use nethacked_i18n::{Messages, SelfTouch, StairPassage};
use nethacked_types::{BranchId, TrapRecord, TrapType};

use crate::dungeon::d_level;
use crate::end::{EndHow, Killer};
use crate::events::GameEvent;
use crate::mklev::coord_of;
use crate::peace::alignment_type;
use crate::sight::UTrapType;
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
struct Left {
    /// C's `up`: she goes to a level nearer to the surface.
    up: bool,
    newdungeon: bool,
    /// C's `dist`: how much deeper she goes.
    dist: i32,
    prev_temperature: i32,
    was_in_w_tower: bool,
    /// C `u.uz0`.
    uz0: DLevel,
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
    // not modelled: the endgame and the tutorial, which the hero cannot go
    // back to (`discard_migrations`), and the Wizard's `resurrect` on the
    // Planes (M6c); the quest portal's `com_pager` (M8)
    // not modelled: a bones level's `familiar_level_msg` (M8)
    // C: do.c goto_level
    pub(crate) fn goto_level_by(
        &mut self,
        branch: BranchId,
        depth: usize,
        mut how: Arrival,
        events: &mut Vec<GameEvent>,
    ) {
        // the engine's `depth` of a branch is C's `dunlev(newlevel)`
        // C: dungeon.c dunlev
        let mut depth = depth.min(self.dunlevs_in_dungeon(branch));
        let dist = self.depth(d_level((branch, depth))) - self.cur_depth();
        let left = Left {
            up: dist < 0,
            newdungeon: branch != self.current_branch,
            dist,
            prev_temperature: i32::from(self.level.flags.temperature),
            was_in_w_tower: self.in_w_tower_at(self.hero_coord()),
            uz0: self.u_uz(),
        };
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
        self.leave_level(&left, depth, how.falling, events);
        let from_depth = self.depth;
        let mydogs = self.keepdogs(false, events);
        self.recalc_mapseen(); // recalculate map overview before we leave the level
        self.update_mlstmv();
        self.pack_current_level();
        let by_way = how.at_stairs || how.falling || how.portal;
        self.mapseen_left(left.uz0, d_level((branch, depth)), by_way);
        self.stairway_free_all(); // C do.c:1687, after savelev
        let new = self.enter_level((branch, depth), &left, how, mydogs, events);
        events.push(GameEvent::LevelChanged {
            from_depth,
            to_depth: self.depth,
        });
        self.arrived(new, &left, how.falling, events);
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
        self.obj_delivery(false, events);
        self.losedogs(mydogs, events);
        events.extend(self.level_settled());
        self.collide_on_arrival(events);
        new
    }

    /// The force that may turn a hero who climbs through Gehennom with the Amulet: the level
    /// it sends her to, her own when she only moves on it.
    // not modelled: next_to_u, a pet on a leash (M7)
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
        }
        Some(newlevel.dlevel as usize)
    }

    /// C `dunlev_reached(&u.uz)` of the level she comes to: the deepest she has been on in this
    /// dungeon, or the highest in one that builds up.
    // C: do.c goto_level
    fn level_reached(&mut self) {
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
        let qstart = self.at_level(self.dungeon.topology.qstart_level);
        qstart && self.quest_state.progress == QuestProgress::Unassigned
    }

    /// The level she is on is left: what falls with her, the room, what held
    /// her.
    // not modelled: the ball and chain, `unplacebc` (M7)
    // C: do.c goto_level
    fn leave_level(
        &mut self,
        left: &Left,
        depth: usize,
        falling: bool,
        events: &mut Vec<GameEvent>,
    ) {
        if left.newdungeon && self.at_level(self.dungeon.topology.qstart_level) {
            self.quest_done(events);
        }
        // tethered movement makes level change while trapped feasible
        if self.plight.utrap != 0 && self.plight.utraptype == UTrapType::BuriedBall {
            self.buried_ball_to_punishment(events); // before the old level is saved
        }
        // a box on the floor stays behind, one that is carried goes along
        self.maybe_reset_pick(None);
        self.move_ctx.travelcc = (0, 0); // travel destination cache
        let here = self.hero_coord();
        if falling {
            // assuming this is only trap door or hole
            self.impact_drop(None, here, depth as i16, events);
        }
        let lines = self.check_special_room(true, here, here);
        events.extend(lines); // probably was a trap door
        self.reset_utrap(false, events); // needed in level_tele
        self.fill_pit(here, events);
        self.set_ustuck(None); // clear u.ustuck and u.uswallow
        self.set_uinwater(false, events);
    }

    /// Where the hero comes to the new level: at the portal, by the stairs,
    /// or anywhere, a falling hero with a bump.
    // not modelled: the ball that falls on her, `ballfall` (M7)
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
    /// down them, burdened or fumbling.
    // not modelled: a Punished hero's `drag_down` and ball, and the steed's
    // `dismount_steed` (M7)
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
            StairPassage::Up { verb, great: false }
        } else if self.flying() {
            StairPassage::FlyDown
        } else if self.hero_encumbrance() > EncumbranceTier::Unencumbered || self.fumbling() {
            StairPassage::FallDown
        } else {
            StairPassage::Down
        };
        say(events, &Messages::stair_passage(how, ladder, loc));
        if how == StairPassage::FallDown {
            let dmg = maybe_half_phys(self.rnd(3) as i32, self.half_physical_damage());
            let killer = Killer::by(match ladder {
                true => "falling off a ladder",
                false => "tumbling down a flight of stairs",
            });
            self.losehp(dmg, killer, events);
            if self.ending.game.is_none() {
                self.selftouch(SelfTouch::Falling, events);
            }
        }
    }

    /// The end of `goto_level`: the lines of the arrival, a Tourist learns
    /// from a new level, the monsters in view are noticed, the room is
    /// entered, the shop of a level seen before is repaired, a fall hurts,
    /// and she looks at what lies here (`pickup(1)`; its window is the
    /// interface's, `here_window`).
    // not modelled: the lines and achievements of the Valley, Fort Ludios,
    // the Rogue level and the quest (M6c)
    // C: do.c goto_level
    fn arrived(&mut self, new: bool, left: &Left, falling: bool, events: &mut Vec<GameEvent>) {
        self.maybe_lvltport_feedback(events);
        self.temperature_change_msg(left.prev_temperature, events);
        if new && self.role_is(RoleId::Tourist) {
            let difficulty = self.hero_level_difficulty().max(0) as u64;
            crate::end::more_experienced(&mut self.progress, difficulty, 0);
            self.newexplevel(events);
        }
        self.notice_all_mons(true, events);
        self.print_level_annotation(events); // before the entry message of its room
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
    fn maybe_lvltport_feedback(&mut self, events: &mut Vec<GameEvent>) {
        let ours = Messages::materialize_on_level(self.locale);
        let post = &mut self.carry.goto.post_msg;
        if let Some(line) = post.take_if(|line| line == ours) {
            say(events, &line);
        }
    }
}
