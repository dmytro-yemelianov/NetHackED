//! Action execution and dispatch across modular domain handlers.

mod burden;
mod dispatch;
pub mod doors;
mod drop;
pub mod economy;
pub mod engrave;
pub mod equipment;
mod hero_step;
pub mod inventory;
pub(crate) mod item_lifetime_legacy;
pub mod items;
pub mod movement;
pub mod ranged;
pub mod religion;
mod spot_monster;
pub mod stairs;
pub mod wand;
pub(crate) mod wand_legacy;
mod wish;

use nethacked_core::{energy::NORMAL_SPEED, ActionAst};
use nethacked_data::ItemKindId;
use nethacked_i18n::Messages;
use nethacked_types::{Coord, Tile, TrapState, TrapType};

use crate::attributes::Attr;
use crate::events::GameEvent;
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
        self.begin_command(&action);
        let mut refused = Vec::new();
        if self.refuses_unsafe(&action, menu_requested, &mut refused) {
            self.record_events(&refused);
            events.append(&mut refused);
            return events;
        }
        events.extend(self.act(action));
        self.run_occupation(&mut events);
        events
    }

    /// One command of the hero and the turns it takes.
    pub(crate) fn act(&mut self, action: ActionAst) -> Vec<GameEvent> {
        if matches!(action, ActionAst::Pay) && self.billing_settlement_deferred() {
            return Vec::new();
        }
        let mut events = Vec::new();

        let Some(player) = self.arena.actors.get(self.player_id).cloned() else {
            return events;
        };

        if player.is_dead || self.ending.game.is_some() {
            return events;
        }

        let mut start = self.begin_hero_action();
        let action = self.redirect_action(action);
        let movement_action = matches!(action, ActionAst::Move(_));
        let monster_asked = self.monster_asks() && matches!(action, ActionAst::Answer(_));
        self.dispatch(action, &mut events);
        self.hold_time_while_asked(start.0);
        if monster_asked {
            // the answer ran the rest of the monsters' loop, which C was in
            start.0 = self.scheduler.hero_energy;
        }
        self.end_hero_action(start, movement_action, &mut events);
        events
    }

    /// C multi < 0 turns the command into waiting; a confused or stunned
    /// hero's move picks a random direction.
    fn redirect_action(&mut self, action: ActionAst) -> ActionAst {
        let at = self.hero_coord();
        let _ = self.avoid_running_into_trap_or_liquid(at);
        let _ = self.findtravelpath(0);
        let _ = self.u_rooted(&mut Vec::new());
        // C multi < 0 (fall_asleep, paralysis): the hero cannot act this turn.
        // An answer is no command: the player gives it, not the hero.
        let answer = matches!(action, ActionAst::Answer(_));
        let action = if self.hero_helpless() && !answer {
            ActionAst::Wait
        } else {
            action
        };
        // Released C domove refuses overload before impaired_movement
        // (hack.c:2730,2747); a refused move must not draw a direction.
        match action {
            ActionAst::Move(_)
                if self.hero_encumbrance()
                    != nethacked_core::inventory::EncumbranceTier::Overloaded
                    && self.hero_moves_at_random() =>
            {
                use nethacked_types::Direction as D;
                const DIRS: [D; 8] = [
                    D::North,
                    D::NorthEast,
                    D::East,
                    D::SouthEast,
                    D::South,
                    D::SouthWest,
                    D::West,
                    D::NorthWest,
                ];
                ActionAst::Move(DIRS[self.rn2(DIRS.len() as u32) as usize])
            }
            other => other,
        }
    }

    /// `#untrap` on a known trap.
    pub(super) fn handle_untrap(&mut self, coord: Coord, events: &mut Vec<GameEvent>) {
        if let Some(trap) = self.level.traps.get_mut(&coord) {
            if nethacked_core::traps::disarm_trap(trap) {
                events.push(GameEvent::LogMessage {
                    text: nethacked_i18n::Messages::trap_disarmed(self.locale).into(),
                });
            } else {
                let text = if self.locale == nethacked_i18n::Locale::Uk {
                    "Пастку вже знешкоджено."
                } else {
                    "The trap is already disarmed."
                };
                events.push(GameEvent::LogMessage { text: text.into() });
            }
        } else {
            events.push(GameEvent::LogMessage {
                text: nethacked_i18n::Messages::no_trap(self.locale).into(),
            });
        }
        self.scheduler.hero_act(NORMAL_SPEED);
    }

    /// The hero's state before an action: equipment reconciled, then her
    /// energy and the turn, for [`Self::end_hero_action`].
    pub(crate) fn begin_hero_action(&mut self) -> (u32, u64) {
        self.reconcile_worn();
        if self.vision.full_recalc {
            self.vision_recalc(); // C allmain.c:470
        }
        (self.scheduler.hero_energy, self.scheduler.turn)
    }

    /// C `multi < 0`: asleep, paralysed or busy with armour.
    pub(crate) fn hero_helpless(&self) -> bool {
        self.hero.afflictions.transient.helpless > 0
    }

    /// After the hero's action: the monsters' turns and the turn's ticks
    /// when it took time, then the map, luck and the event log.
    pub(crate) fn end_hero_action(
        &mut self,
        (energy_before, turn_before): (u32, u64),
        movement_action: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let spent_time = self.scheduler.hero_energy != energy_before && self.ending.game.is_none();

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
        // C hack.c:2708 after the hero's step, cmd.c:3824 after any other command
        // that takes time and is not a kick
        let kicked = std::mem::take(&mut self.moveloop.kicked_now);
        if movement_action || (spent_time && !kicked) {
            self.kickedloc = None;
        }
        events.extend(self.process_turn_ticks(spent_time, moved));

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

    pub(super) fn handle_search(&mut self) -> Vec<GameEvent> {
        let mut events = Vec::new();
        self.dosearch0(false, &mut events);
        self.scheduler.hero_act(NORMAL_SPEED);
        events
    }

    /// C `dosearch0(aflag)`: around the hero, in C's order (columns, then
    /// rows), a hidden door is found on `!rnl(7 - fund)` and a hidden trap
    /// on `!rnl(8)`. `aflag` is Searching's autosearch. Worn lenses add 2 to
    /// `fund` while she can see. C has no line for nothing found.
    // C: detect.c dosearch0
    pub(crate) fn dosearch0(&mut self, aflag: bool, events: &mut Vec<GameEvent>) {
        if self.search_inside(aflag, events) {
            return;
        }
        // not modelled: a wielded artifact's SPFX_SEARCH (M7)
        let lenses = self.otyp(self.worn.ublindf) == Some(ItemKindId::LENSES);
        let fund = if lenses && !self.blind() { 2 } else { 0 };
        let here = self.hero_coord();
        for x in here.x.saturating_sub(1)..=here.x + 1 {
            for y in here.y.saturating_sub(1)..=here.y + 1 {
                // C isok: column 0 is never on the map.
                let Some(c) = Coord::new(x, y).filter(|c| c.x >= 1 && *c != here) else {
                    continue;
                };
                // not modelled: feel_location when blind and !aflag (display)
                if self.search_spot(c, fund, aflag, events) {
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
        fund: u32,
        aflag: bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        if matches!(self.level.get_tile(c), Tile::SecretDoor { .. }) {
            if self.rnl(7 - fund) != 0 {
                return false;
            }
            self.level.get_tile_mut(c).reveal_secret_door();
            // not modelled: recalc_block_point, feel_location (display)
            self.exercise(Attr::Wis, true, events);
            self.nomul();
            say(events, Messages::find_hidden_door(self.locale));
            return false;
        }
        // not modelled: SCORR (the engine has no hidden corridors, M6)
        let mtmp = self.m_at(c);
        if let Some(mon) = mtmp.filter(|_| !aflag) {
            match self.mfind0(mon, false, events) {
                -1 => return false,
                0 => {}
                _ => return true,
            }
        }
        // an invisible monster may have moved (a blind hero's feel_location
        // is not modelled)
        if !aflag && mtmp.is_none() && !self.blind() {
            self.unmap_invisible(c);
        }
        let Some(trap) = self
            .level
            .traps
            .get(&c)
            .filter(|t| t.state == TrapState::Hidden)
        else {
            return false;
        };
        let kind = trap.trap_type;
        if self.rnl(8) == 0 {
            self.nomul();
            // not modelled: a statue trap's activate_statue_trap, which ends
            // the search (M6)
            self.find_trap(c, kind, events);
        }
        false
    }

    /// C `find_trap(trap)`: the trap is seen, Wis is exercised, "You find
    /// <a trap>.".
    // C: detect.c find_trap
    fn find_trap(&mut self, c: Coord, kind: TrapType, events: &mut Vec<GameEvent>) {
        if let Some(trap) = self.level.traps.get_mut(&c) {
            trap.state = TrapState::Revealed;
        }
        self.exercise(Attr::Wis, true, events);
        // not modelled: feel_newsym and the map redraw (display)
        let name = crate::memory::trapname(kind);
        say(events, &Messages::find_trap(name, self.locale));
    }
}
