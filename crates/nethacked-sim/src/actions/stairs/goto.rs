//! The hero changes level (C do.c `goto_level`).

use nethacked_core::inventory::EncumbranceTier;
use nethacked_data::RoleId;
use nethacked_i18n::{Messages, StairPassage};
use nethacked_types::BranchId;

use crate::end::Killer;
use crate::events::GameEvent;
use crate::terrain::dunlevs_in_dungeon;
use crate::world::{maybe_half_phys, say, SimulationWorld};

impl SimulationWorld {
    /// C `goto_level(newlevel, at_stairs, falling, ...)` (do.c:1479): her
    /// companions leave the map with her, the level is stored with the turn
    /// each of its monsters saw last, `branch`, `depth` is entered at its up
    /// stairs (`up_stairs`) or its down stairs if she came by the stairs, the
    /// companions and the migrants arrive, and then the timers run.
    // not modelled: the endgame and the tutorial, which the hero cannot go
    // back to (`discard_migrations`), and the Wizard's `resurrect` on the
    // Planes; the quest portal's `com_pager` (M8)
    // not modelled: a magic portal's `seetrap`, and the fall down a mine
    // shaft (`losehp`, `selftouch`) (M6)
    // not modelled: a bones level's `familiar_level_msg` (M8)
    // C: do.c goto_level
    pub(crate) fn goto_level(
        &mut self,
        branch: BranchId,
        depth: usize,
        up_stairs: bool,
        events: &mut Vec<GameEvent>,
    ) {
        self.goto_level_by(branch, depth, up_stairs, (true, false), events);
    }

    /// `goto_level` of a hero who climbs and whom the mysterious force
    /// pushes down to `depth` of Gehennom: C clears `at_stairs` (do.c:1571).
    // C: do.c goto_level
    pub(crate) fn goto_level_pushed(&mut self, depth: usize, events: &mut Vec<GameEvent>) {
        self.goto_level_by(BranchId::Gehennom, depth, true, (false, false), events);
    }

    /// `goto_level` of a hero who falls through the hole she dug: C's
    /// `u.uz.dlevel + 1`, which the engine counts down where the branch climbs.
    // C: do.c goto_level
    pub(crate) fn goto_level_below(&mut self, events: &mut Vec<GameEvent>) {
        let up = nethacked_core::branch::builds_up(self.current_branch);
        let depth = if up { self.depth - 1 } else { self.depth + 1 };
        self.goto_level_by(self.current_branch, depth, false, (false, true), events);
    }

    /// [`Self::goto_level`] with C's `at_stairs` and `falling`.
    // C: do.c goto_level
    fn goto_level_by(
        &mut self,
        branch: BranchId,
        depth: usize,
        up_stairs: bool,
        (at_stairs, falling): (bool, bool),
        events: &mut Vec<GameEvent>,
    ) {
        let depth = depth.min(dunlevs_in_dungeon(branch));
        let newdungeon = branch != self.current_branch;
        if falling {
            // assuming this is only trap door or hole
            self.impact_drop(None, self.hero_coord(), depth as i16, events);
        }
        // probably was a trap door
        let here = self.hero_coord();
        let lines = self.check_special_room(true, here, here);
        events.extend(lines);
        self.reset_utrap(false, events); // needed in level_tele
                                         // not modelled: fill_pit, the boulder over the pit she leaves (E1)
        self.set_ustuck(None); // clear u.ustuck and u.uswallow
        self.set_uinwater(false, events);
        let from_depth = self.depth;
        let mydogs = self.keepdogs(false, events);
        self.update_mlstmv();
        self.pack_current_level();
        self.stairway_free_all(); // C do.c:1687, after savelev
        let new = !self
            .stored_levels
            .iter()
            .any(|(k, _)| *k == (branch, depth));
        (self.current_branch, self.depth) = (branch, depth);
        events.extend(self.unpack_level(branch, depth));
        self.set_uinwater(false, events);
        if at_stairs {
            self.u_on_stairs(up_stairs, newdungeon);
            self.stair_passage(!up_stairs, events);
        } else {
            // trap door or level_tele: C's `up`, which only a climbing hero
            // the mysterious force pushes down keeps here (do.c:1541)
            self.u_on_rndspot(true, events);
        }
        self.losedogs(mydogs, events);
        events.extend(self.level_settled());
        self.collide_on_arrival(events);
        events.push(GameEvent::LevelChanged {
            from_depth,
            to_depth: self.depth,
        });
        self.arrived(new, events);
    }

    /// `goto_level`'s hero who came by the stairs: on those back to the level
    /// she left (the engine's stand-in for `stairway_find_from(&u.uz0)`: the
    /// new level's up stairs if she went down, its down stairs if up), else
    /// on the branch stairs of a new dungeon, else on the other stairs.
    // C: do.c goto_level
    fn u_on_stairs(&mut self, up_stairs: bool, newdungeon: bool) {
        let level = &self.level;
        let stway = if up_stairs {
            level.stairs_up
        } else {
            level.stairs_down
        };
        if stway.x != 0 {
            self.u_on_arrival(stway);
        } else if newdungeon {
            self.u_on_sstairs(i32::from(!up_stairs));
        } else if up_stairs {
            self.u_on_upstairs();
        } else {
            self.u_on_dnstairs();
        }
    }

    /// `goto_level`'s line of the stairs the hero went by, and her fall
    /// down them, burdened or fumbling. The engine has no ladders.
    // not modelled: a Punished hero's `drag_down` and ball, the steed's
    // `dismount_steed`, and `selftouch` of a cockatrice corpse (M7)
    // C: do.c goto_level
    fn stair_passage(&mut self, up: bool, events: &mut Vec<GameEvent>) {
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
        say(events, &Messages::stair_passage(how, false, loc));
        if how == StairPassage::FallDown {
            let dmg = maybe_half_phys(self.rnd(3) as i32, self.half_physical_damage());
            let killer = Killer::by("tumbling down a flight of stairs");
            self.losehp(dmg, killer, events);
        }
    }

    /// The end of `goto_level`: a Tourist learns from a new level, the
    /// monsters in view are noticed, the room is entered, the shop of a
    /// level seen before is repaired, and she looks at what lies here
    /// (`pickup(1)`; its window is the interface's, `here_window`).
    // C: do.c goto_level
    fn arrived(&mut self, new: bool, events: &mut Vec<GameEvent>) {
        if new && self.role_is(RoleId::Tourist) {
            let difficulty = self.hero_level_difficulty().max(0) as u64;
            crate::end::more_experienced(&mut self.progress, difficulty, 0);
            self.newexplevel(events);
        }
        self.notice_all_mons(true, events);
        let here = self.hero_coord();
        events.extend(self.check_special_room(false, here, here));
        if !new {
            self.fix_shop_damage(events);
        }
        let _ = self.autopickup(events);
    }
}
