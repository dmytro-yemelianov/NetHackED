//! Action execution and dispatch across modular domain handlers.

mod apply;
mod burden;
mod dispatch;
pub mod doors;
mod drop;
pub mod engrave;
pub mod equipment;
mod hero_step;
pub(crate) mod impaired;
pub mod inventory;
pub mod items;
mod mirror; // the mirror (apply.c)
pub mod movement;
mod obstacles;
pub mod ranged;
pub mod religion;
mod spot_monster;
pub mod stairs;
pub mod wand;
mod wipeout;
pub(crate) use wipeout::wear_text;
mod wish;

use nethacked_core::{energy::NORMAL_SPEED, ActionAst};
use nethacked_data::artifacts::SPFX_SEARCH;
use nethacked_data::ItemKindId;
use nethacked_i18n::Messages;
use nethacked_types::{Coord, Tile, TrapType};

use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::run::UDir;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// Step the simulation with a player action, processing subsequent
    /// monster turns. An occupation it starts (a meal; a search or rest
    /// with `moveloop.multi` set to its count) runs here a move at a time
    /// until it ends or is interrupted.
    pub fn step_player_action(&mut self, action: ActionAst) -> Vec<GameEvent> {
        self.step_command(action, false)
    }

    /// The hero's command after C's `m` prefix (`iflags.menu_requested`):
    /// a search or a rest next to a monster or in a deadly illness is
    /// forced (`cmd_safety_prevention`); a move is one already.
    pub fn step_menu_requested(&mut self, action: ActionAst) -> Vec<GameEvent> {
        self.step_command(action, true)
    }

    /// One command of the hero, with or without C's `m` prefix.
    fn step_command(&mut self, action: ActionAst, menu_requested: bool) -> Vec<GameEvent> {
        if let Some(events) = self.refuse_while_pending(&action) {
            return events;
        }
        let mut events = self.finish_armor_delay(&action);
        let asked = self.asked_way();
        if asked.is_none() {
            self.begin_command(&action); // else C is still in the step that asks
        }
        let mut refused = Vec::new();
        if self.refuses_unsafe(&action, menu_requested, &mut refused) {
            self.record_events(&refused);
            events.append(&mut refused);
            return events;
        }
        let mut u = UDir {
            menu_requested,
            ..asked.unwrap_or_default()
        };
        events.extend(self.act_toward(action, &mut u));
        self.domove_turns(&mut u, &mut events);
        self.run_occupation(&mut events);
        self.run_canned(&mut events);
        self.migrants_leave();
        events
    }

    /// One command of the hero and the turns it takes.
    pub(crate) fn act(&mut self, action: ActionAst) -> Vec<GameEvent> {
        self.act_toward(action, &mut UDir::default())
    }

    /// One command of the hero, a move's way kept in `u` for the moves that follow it.
    fn act_toward(&mut self, action: ActionAst, u: &mut UDir) -> Vec<GameEvent> {
        let mut events = Vec::new();

        let Some(player) = self.arena.actors.get(self.player_id).cloned() else {
            return events;
        };

        if player.is_dead || self.ending.game.is_some() {
            return events;
        }

        let mut start = self.begin_hero_action();
        let action = self.redirect_action(action);
        let movement_action = matches!(
            action,
            ActionAst::Move(_) | ActionAst::Run(..) | ActionAst::Travel(_) | ActionAst::Retravel
        ) || self.step_asks();
        let turn_asked = self.turn_waits() && matches!(action, ActionAst::Answer(_));
        self.face_command(&action);
        self.dispatch(action, u, &mut events);
        self.hold_time_while_asked(start.0);
        if turn_asked {
            // the answer ran the rest of the turn's loop, which C was in
            start = (
                self.scheduler.hero_energy,
                start.1,
                self.scheduler.hero_speed,
            );
        }
        if self.pending.is_none() {
            self.goto_if_scheduled(&mut events); // C allmain.c:539, after rhack
        }
        self.end_hero_action(start, movement_action, &mut events);
        self.migrants_leave();
        events
    }

    /// C multi < 0 turns the command into waiting.
    fn redirect_action(&mut self, action: ActionAst) -> ActionAst {
        // C multi < 0 (fall_asleep, paralysis): the hero cannot act this turn.
        // An answer is no command: the player gives it, not the hero.
        let answer = matches!(action, ActionAst::Answer(_));
        if self.hero_helpless() && !answer {
            ActionAst::Wait
        } else {
            action
        }
    }

    /// The hero's state before an action: equipment reconciled, then her
    /// energy, the turn and her speed, for [`Self::end_hero_action`].
    pub(crate) fn begin_hero_action(&mut self) -> (u32, u64, u32) {
        self.reconcile_worn();
        if self.vision.full_recalc {
            self.vision_recalc(); // C allmain.c:470
        }
        let now = &self.scheduler;
        (now.hero_energy, now.turn, now.hero_speed)
    }

    /// C `multi < 0`: asleep, paralysed or busy with armour.
    pub(crate) fn hero_helpless(&self) -> bool {
        self.hero.afflictions.transient.helpless > 0
    }

    /// After the hero's action: the monsters' turns and the turn's ticks
    /// when it took time, then the map, luck and the event log.
    pub(crate) fn end_hero_action(
        &mut self,
        (energy_before, turn_before, speed_before): (u32, u64, u32),
        movement_action: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let spent_time = self.scheduler.hero_energy != energy_before && self.ending.game.is_none();
        let owed = self.pay_for_command(energy_before, speed_before, spent_time);

        // C find_ac is a once-per-player-input thing (allmain.c:453), after
        // the monsters' turns: the attacks that follow this action still
        // see the old armor class.
        self.reconcile_worn();

        // Process monster actions and turn scheduler ticks
        // C u.umoved reflects actual walking, including a peaceful swap, rather
        // than a refused move, melee bump, teleport, or stair traversal.
        let moved = movement_action
            && events.iter().any(|event| {
                matches!(event, GameEvent::ActorMoved { actor, from, to }
                    if *actor == self.player_id && from != to)
            });
        if moved {
            self.vision_recalc(); // C hack.c:2972
            self.newsym_monsters_in_view();
        }
        // C cmd.c:3824 after a command that takes time and is not a kick; `domove`
        // after the hero's step
        let kicked = std::mem::take(&mut self.moveloop.kicked_now);
        if spent_time && !kicked {
            self.kickedloc = None;
        }
        let umoved = self.umoved_now(moved, spent_time);
        if self.zapping.bypasses {
            self.clear_bypasses(events);
        }
        if spent_time {
            self.turn_loop(None, umoved, owed, events);
        }

        if spent_time {
            self.update_memory(); // the map as the hero sees it after the monsters move
        }

        if self.scheduler.turn != turn_before
            && self.scheduler.turn > 0
            && self.scheduler.turn % self.luck_timeout_period() == 0
        {
            self.tick_luck_decay();
        }

        // C allmain.c moveloop_core: find_ac before the next command.
        self.reconcile_worn();
        self.find_ac();

        self.record_events(events);
    }

    /// C `u.umoved` for the turn's ticks after an action that `moved` her or
    /// not. While a question holds the action's time, the flag waits with it;
    /// the action that settles the question takes it, once.
    // C: allmain.c moveloop_core
    fn umoved_now(&mut self, moved: bool, spent_time: bool) -> bool {
        let umoved = std::mem::take(&mut self.move_ctx.umoved) || moved;
        self.move_ctx.umoved = umoved && !spent_time && self.pending.is_some();
        umoved
    }

    pub(super) fn handle_search(&mut self) -> Vec<GameEvent> {
        let mut events = Vec::new();
        self.dosearch0(false, &mut events);
        self.scheduler.hero_act(NORMAL_SPEED);
        events
    }

    /// C `dosearch0(aflag)`: around the hero, in C's order (columns, then
    /// rows), a hidden door is found on `!rnl(7 - fund)` and a hidden trap
    /// on `!rnl(8)`. `aflag` is Searching's autosearch. A wielded artifact that searches
    /// adds its enchantment to `fund`, worn lenses 2 while she can see. C has no line for nothing found.
    // C: detect.c dosearch0
    pub(crate) fn dosearch0(&mut self, aflag: bool, events: &mut Vec<GameEvent>) {
        if self.search_inside(aflag, events) {
            return;
        }
        let blade = self.uwep().filter(|&id| self.spec_ability(id, SPFX_SEARCH));
        let lenses = self.otyp(self.worn.ublindf) == Some(ItemKindId::LENSES);
        let help = if lenses && !self.blind() { 2 } else { 0 };
        // C: `rnl(7 - fund)`, fund at most 5
        let fund = (blade.map_or(0, |id| self.spe(id)) + help).min(5);
        let odds = (7 - fund) as u32;
        let here = self.hero_coord();
        for x in here.x.saturating_sub(1)..=here.x + 1 {
            for y in here.y.saturating_sub(1)..=here.y + 1 {
                // C isok: column 0 is never on the map.
                let Some(c) = Coord::new(x, y).filter(|c| c.x >= 1 && *c != here) else {
                    continue;
                };
                if !aflag && (self.blind() || self.visible_region_at(c).is_some()) {
                    self.feel_location(c, events);
                }
                if self.search_spot(c, odds, aflag, events) {
                    return;
                }
            }
        }
    }

    /// One spot of C `dosearch0`: a secret door; else, with `!aflag` (no
    /// autosearch), a monster that hides ([`Self::mfind0`]) or the 'I' of
    /// one gone; else a hidden trap. Whether the search ends here.
    // C: detect.c dosearch0
    fn search_spot(
        &mut self,
        c: Coord,
        odds: u32,
        aflag: bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        if matches!(self.level.get_tile(c), Tile::SecretDoor { .. }) {
            if self.rnl(odds) != 0 {
                return false;
            }
            self.cvt_sdoor_to_door(c);
            self.recalc_block_point(c);
            self.exercise(Attr::Wis, true, events);
            self.nomul();
            self.feel_location(c, events); // make sure it shows up
            say(events, Messages::find_hidden_door(self.locale));
            return false;
        }
        if *self.level.get_tile(c) == Tile::SecretCorr {
            if self.rnl(odds) == 0 {
                self.level.set_tile(c, Tile::Corr);
                self.unblock_point(c);
                self.exercise(Attr::Wis, true, events);
                self.nomul();
                self.feel_newsym(c, events);
                say(events, Messages::find_hidden_passage(self.locale));
            }
            return false;
        }
        let mtmp = self.m_at(c);
        if let Some(mon) = mtmp.filter(|_| !aflag) {
            match self.mfind0(mon, false, events) {
                -1 => return false,
                0 => {}
                _ => return true,
            }
        }
        // an invisible monster may have moved (a blind hero has felt it)
        if !aflag && mtmp.is_none() && !self.blind() {
            self.unmap_invisible(c);
        }
        self.search_trap(c, events)
    }

    /// `dosearch0`'s hidden trap: found on `!rnl(8)`, and a statue trap comes
    /// to life. Whether the search ends here.
    // C: detect.c dosearch0
    fn search_trap(&mut self, c: Coord, events: &mut Vec<GameEvent>) -> bool {
        let Some(trap) = self.level.traps.get(&c).filter(|t| !t.tseen) else {
            return false;
        };
        let kind = trap.trap_type;
        if self.rnl(8) == 0 {
            self.nomul();
            if kind == TrapType::Statue {
                if self
                    .activate_statue_trap(Some(c), c, false, events)
                    .is_some()
                {
                    self.exercise(Attr::Wis, true, events);
                }
                return true;
            }
            self.find_trap(c, kind, events);
        }
        false
    }

    /// C `find_trap(trap)`: the trap is seen, Wis is exercised, "You find
    /// <a trap>.".
    // C: detect.c find_trap
    pub(crate) fn find_trap(&mut self, c: Coord, kind: TrapType, events: &mut Vec<GameEvent>) {
        if let Some(trap) = self.level.traps.get_mut(&c) {
            trap.tseen = true;
        }
        self.exercise(Attr::Wis, true, events);
        self.feel_newsym(c, events);
        // not modelled: the map redrawn without what lies on the trap (M8)
        let name = crate::memory::trapname(kind);
        say(events, &Messages::find_trap(name, self.locale));
    }
}
