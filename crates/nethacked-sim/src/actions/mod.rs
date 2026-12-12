//! Action execution and dispatch across modular domain handlers.

mod burden;
#[cfg(feature = "owner-runtime")]
pub mod command_frame;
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
        if let Some(events) = self.refuse_while_pending(&action) {
            return events;
        }
        let mut events = self.finish_armor_delay(&action);
        self.begin_command(&action);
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

        let start = self.begin_hero_action();
        let action = self.redirect_action(action);
        let movement_action = matches!(action, ActionAst::Move(_));
        self.dispatch(action, &mut events);
        self.hold_time_while_asked(start.0);
        self.end_hero_action(start, movement_action, &mut events);
        events
    }

    /// C multi < 0 turns the command into waiting; a confused or stunned
    /// hero's move picks a random direction.
    fn redirect_action(&mut self, action: ActionAst) -> ActionAst {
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

    /// Runs one command: moves, doors, fights, stairs and the pack.
    fn dispatch(&mut self, action: ActionAst, events: &mut Vec<GameEvent>) {
        match action {
            ActionAst::Move(dir) => events.extend(self.handle_move(dir)),
            ActionAst::OpenDoor(coord) => events.extend(self.handle_open_door(coord)),
            ActionAst::CloseDoor(coord) => events.extend(self.handle_close_door(coord)),
            ActionAst::Kick(coord) => events.extend(self.handle_kick(coord)),
            ActionAst::MeleeAttack(coord) => events.extend(self.handle_melee_attack(coord)),
            ActionAst::Descend => events.extend(self.handle_descend()),
            ActionAst::Ascend => events.extend(self.handle_ascend()),
            ActionAst::PickUp => events.extend(self.handle_pickup()),
            ActionAst::Drop(idx) => events.extend(self.dodrop(idx, None)),
            ActionAst::DropCount { item, count } => events.extend(self.dodrop(item, Some(count))),
            ActionAst::PutInContainer {
                item_index,
                container_index,
            } => events.extend(self.handle_put_in_container(item_index, container_index)),
            ActionAst::TakeFromContainer {
                container_index,
                item_index,
            } => events.extend(self.handle_take_from_container(container_index, item_index)),
            ActionAst::Dip {
                item_index,
                into_water,
            } => events.extend(self.handle_dip(item_index, into_water)),
            other => self.dispatch_use(other, events),
        }
    }

    /// Runs one command: using items, magic, prayer, shops and the rest.
    fn dispatch_use(&mut self, action: ActionAst, events: &mut Vec<GameEvent>) {
        match action {
            ActionAst::Quaff(idx) => events.extend(self.handle_quaff(idx)),
            ActionAst::Read(idx) => events.extend(self.handle_read(idx)),
            ActionAst::Eat(idx) => events.extend(self.doeat(idx)),
            ActionAst::Cast { spell_index, dir } => {
                events.extend(self.handle_cast(spell_index, dir))
            }
            ActionAst::ZapWand { dir, energy } => events.extend(self.handle_zap_wand(dir, energy)),
            ActionAst::ZapSelectedWand {
                item_index,
                expected_item,
                dir,
                energy,
            } => {
                events.extend(self.handle_zap_selected_wand(item_index, expected_item, dir, energy))
            }
            ActionAst::CancelZapSelection => events.push(GameEvent::LogMessage {
                text: nethacked_i18n::Messages::never_mind(self.locale).into(),
            }),
            ActionAst::Wish(wish_str) => events.extend(self.handle_wish(wish_str)),
            ActionAst::Pray => events.extend(self.handle_pray()),
            ActionAst::Sacrifice(idx) => events.extend(self.handle_sacrifice(idx)),
            ActionAst::Pay => events.extend(self.handle_pay()),
            ActionAst::Engrave { text, medium } => events.extend(self.handle_engrave(text, medium)),
            ActionAst::Rub(idx) => events.extend(self.handle_rub(idx)),
            ActionAst::PriceCheck(idx) => events.extend(self.handle_price_check(idx)),
            ActionAst::Donate(amt) => events.extend(self.handle_donate(amt)),
            ActionAst::Apply(idx) => events.extend(self.handle_apply(idx)),
            ActionAst::Mount(actor_id) => events.extend(self.handle_mount(actor_id)),
            ActionAst::Dismount => events.extend(self.handle_dismount()),
            ActionAst::Search => events.extend(self.handle_search()),
            ActionAst::Untrap(coord) => self.handle_untrap(coord, events),
            ActionAst::Wait => {
                self.scheduler.hero_act(NORMAL_SPEED);
            }
            ActionAst::CallType { item, name } => self.call_type(item, &name, events),
            ActionAst::NameItem { item, name } => self.name_item(item, &name, events),
            ActionAst::CallFloor { name, at } => self.namefloorobj(at, &name, events),
            ActionAst::RenameDiscovery { obj, name } => {
                self.rename_disco(nethacked_data::ObjIdx(obj), &name, events);
            }
            // M4's dropping and picking commands: the rules come with their
            // cards (K3, V2); until then they say so, in no time.
            ActionAst::PickUpSome { .. } | ActionAst::Adjust { .. } => {
                events.push(GameEvent::LogMessage {
                    text: nethacked_i18n::Messages::not_yet(self.locale).into(),
                })
            }
            ActionAst::Answer(reply) => events.extend(self.handle_answer(reply)),
            other => self.dispatch_equipment(other, events),
        }
    }

    /// Runs one command of wearing, wielding, throwing and the skills.
    fn dispatch_equipment(&mut self, action: ActionAst, events: &mut Vec<GameEvent>) {
        match action {
            ActionAst::Wield(idx) => events.extend(self.wield(idx)),
            ActionAst::Wear(idx) => events.extend(self.wear(idx)),
            ActionAst::Remove(idx) => events.extend(self.take_off(idx)),
            ActionAst::Quiver(idx) => events.extend(self.quiver(idx)),
            ActionAst::Fire(dir) => events.extend(self.fire(dir)),
            ActionAst::PutOn { item, hand } => events.extend(self.put_on(item, hand)),
            ActionAst::TakeOff(idx) => events.extend(self.take_off_worn(idx)),
            ActionAst::TakeOffAll(items) => events.extend(self.take_off_all(items)),
            ActionAst::WieldHands => events.extend(self.wield_hands()),
            ActionAst::WieldCount { item, count } => events.extend(self.wield_count(item, count)),
            ActionAst::QuiverEmpty => events.extend(self.quiver_empty()),
            ActionAst::QuiverCount { item, count } => events.extend(self.quiver_count(item, count)),
            ActionAst::Swap => events.extend(self.swap_weapon()),
            ActionAst::TwoWeapon => events.extend(self.two_weapon()),
            ActionAst::Throw {
                item,
                count,
                shotlimit,
                dir,
            } => events.extend(self.throw(item, count, shotlimit, dir)),
            ActionAst::FireRefill {
                item,
                count,
                shotlimit,
                dir,
            } => events.extend(self.fire_refill(item, count, shotlimit, dir)),
            ActionAst::Enhance(skill) => events.extend(self.enhance(skill)),
            other => debug_assert!(false, "{other:?} belongs to dispatch"),
        }
    }

    /// `#untrap` on a known trap.
    fn handle_untrap(&mut self, coord: Coord, events: &mut Vec<GameEvent>) {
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

    fn handle_search(&mut self) -> Vec<GameEvent> {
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
    pub(crate) fn dosearch0(&mut self, _aflag: bool, events: &mut Vec<GameEvent>) {
        // not modelled: u.uswallow's "What are you looking for? The exit?"
        // (engulfing, M5) and a wielded artifact's SPFX_SEARCH (M7)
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
                self.search_spot(c, fund, events);
            }
        }
    }

    /// One spot of C `dosearch0`: a secret door, else a hidden trap.
    // C: detect.c dosearch0
    fn search_spot(&mut self, c: Coord, fund: u32, events: &mut Vec<GameEvent>) {
        if matches!(self.level.get_tile(c), Tile::SecretDoor { .. }) {
            if self.rnl(7 - fund) != 0 {
                return;
            }
            self.level.get_tile_mut(c).reveal_secret_door();
            // not modelled: recalc_block_point, feel_location (display)
            self.exercise(Attr::Wis, true, events);
            self.nomul();
            say(events, Messages::find_hidden_door(self.locale));
            return;
        }
        // not modelled: SCORR (the engine has no hidden corridors, M6); with
        // !aflag, mfind0 on a hiding monster and unmap_invisible (M5)
        let Some(trap) = self
            .level
            .traps
            .get(&c)
            .filter(|t| t.state == TrapState::Hidden)
        else {
            return;
        };
        let kind = trap.trap_type;
        if self.rnl(8) == 0 {
            self.nomul();
            // not modelled: a statue trap's activate_statue_trap (M6)
            self.find_trap(c, kind, events);
        }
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
