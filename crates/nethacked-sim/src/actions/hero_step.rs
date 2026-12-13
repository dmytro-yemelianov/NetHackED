//! The pieces of the hero's step (C `domove`): its cost, swapping places,
//! pushing a boulder, and what happens on the square the hero arrives on.

use nethacked_arena::{ActorId, ItemId, ItemLocation};
use nethacked_core::energy::NORMAL_SPEED;
use nethacked_core::sokoban::PushOutcome;
use nethacked_dungeon::RoomType;
use nethacked_i18n::monnam::swapped_nam;
use nethacked_i18n::Messages;
use nethacked_types::{Coord, Direction, Tile, TrapType};

use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// The energy one hero step costs: a steed's speed sets it, as
    /// `NORMAL_SPEED * 12 / speed`, when that is cheaper than walking.
    pub(crate) fn hero_move_cost(&self) -> u32 {
        let mount_cost = self.hero.mount.as_ref().and_then(|m| {
            self.arena
                .actors
                .get(m.steed_id)
                .map(|s| (NORMAL_SPEED * 12) / s.speed.max(1))
        });
        nethacked_core::ranged::effective_movement_cost(NORMAL_SPEED, mount_cost)
    }

    /// The hero at `hero_from` and `other` at `to` swap places
    /// (C `domove_swap_with_pet`, hack.c:2154-2176).
    pub(crate) fn swap_hero_with(
        &mut self,
        other: ActorId,
        hero_from: Coord,
        to: Coord,
    ) -> [GameEvent; 2] {
        if let Some(m) = self.arena.actors.get_mut(other) {
            m.coord = hero_from;
        }
        self.u_on_newpos(to);
        [
            GameEvent::ActorMoved {
                actor: self.player_id,
                from: hero_from,
                to,
            },
            GameEvent::ActorMoved {
                actor: other,
                from: to,
                to: hero_from,
            },
        ]
    }

    /// The hero displaces a pet (C `domove_swap_with_pet`); it takes a move.
    pub(crate) fn displace_pet(
        &mut self,
        pet_id: ActorId,
        from: Coord,
        to: Coord,
        move_cost: u32,
    ) -> Vec<GameEvent> {
        let mut events = self.swap_hero_with(pet_id, from, to).to_vec();
        self.say_swapped_with(pet_id, &mut events);
        self.scheduler.hero_act(move_cost);
        events
    }

    /// "You swap places with your kitten.", said after the swap. Not modelled:
    /// "frighten", of a monster that is not peaceful (hack.c:2169).
    // C: part of `domove_swap_with_pet` (hack.c)
    pub(super) fn say_swapped_with(&self, mon: ActorId, events: &mut Vec<GameEvent>) {
        let who = swapped_nam(&self.monster_view(mon), true, self.locale);
        say(events, &Messages::swap_places_with(&who, self.locale));
    }

    /// A boulder lying on the floor at `c`.
    pub(crate) fn floor_boulder_at(&self, c: Coord) -> Option<ItemId> {
        self.arena.items.iter().find_map(|(id, item)| {
            (item.location == ItemLocation::Floor(c)
                && self.otyp_of(item) == Some(nethacked_data::ItemKindId::BOULDER))
            .then_some(id)
        })
    }

    /// The hero pushes the boulder at `at` one square towards `dir`
    /// (C `moverock`). A boulder that will not budge costs no time.
    pub(crate) fn push_boulder(
        &mut self,
        boulder_id: ItemId,
        at: Coord,
        dir: Direction,
        move_cost: u32,
    ) -> Vec<GameEvent> {
        let wont_budge = |w: &Self| GameEvent::LogMessage {
            text: Messages::boulder_wont_budge(w.locale).into(),
        };
        let Some(next_c) = at.step(dir) else {
            return vec![wont_budge(self)];
        };
        let is_occupied =
            self.actor_at(next_c).is_some() || self.floor_boulder_at(next_c).is_some();
        let outcome = nethacked_core::sokoban::push_boulder(
            at,
            dir,
            self.level.get_tile(next_c),
            is_occupied,
        );
        let text = match outcome {
            PushOutcome::Moved(new_pos) => {
                self.arena
                    .set_location(boulder_id, ItemLocation::Floor(new_pos));
                Messages::push_boulder(self.locale)
            }
            PushOutcome::FilledPit(pit_pos) => {
                self.arena.destroy_item(boulder_id);
                self.level.set_tile(pit_pos, Tile::Pit { filled: true });
                Messages::boulder_falls_into_pit(self.locale)
            }
            PushOutcome::Blocked => return vec![wont_budge(self)],
        };
        self.scheduler.hero_act(move_cost);
        vec![GameEvent::LogMessage { text: text.into() }]
    }

    /// The hero steps from `from` onto the free square `to` (C `domove`
    /// after `test_move`): engravings, traps and the shop door; it takes a
    /// move.
    pub(crate) fn step_hero_onto(
        &mut self,
        from: Coord,
        to: Coord,
        move_cost: u32,
    ) -> Vec<GameEvent> {
        self.u_on_newpos(to);
        let mut events = vec![GameEvent::ActorMoved {
            actor: self.player_id,
            from,
            to,
        }];
        events.extend(self.smudge_left_engraving(from));
        if let Some(e) = self.level.get_engraving(to) {
            events.push(GameEvent::LogMessage {
                text: Messages::floor_engraving_text(&e.text, self.locale),
            });
        }
        events.extend(self.spring_trap_on_hero(to));
        events.extend(self.leave_shop_unpaid(from, to));
        self.scheduler.hero_act(move_cost);
        events
    }

    /// Stepping off a dust engraving smudges it (C `wipe_engr_at`).
    fn smudge_left_engraving(&mut self, from: Coord) -> Vec<GameEvent> {
        match self.level.smudge_engraving(from) {
            None => vec![],
            Some(Some(remaining_e)) => vec![GameEvent::EngravingDegraded {
                coord: from,
                remaining: Some(remaining_e.text),
            }],
            Some(None) => vec![
                GameEvent::EngravingDegraded {
                    coord: from,
                    remaining: None,
                },
                GameEvent::LogMessage {
                    text: Messages::engraving_wiped_by_footsteps(self.locale).into(),
                },
            ],
        }
    }

    /// A trap at `at` springs on the hero (C `dotrap`).
    fn spring_trap_on_hero(&mut self, at: Coord) -> Vec<GameEvent> {
        // C trap.c check_in_air: Levitation, or Flying && !plunged (a hero
        // stepping on a trap has not plunged)
        let is_flying = self.levitation() || self.flying();
        // C `rn2(5)` seen-trap escape draw, once per encounter (trap.c:3040).
        let rn2_5: u32 = if self.level.traps.contains_key(&at) {
            self.rn2(5) as _
        } else {
            1
        };
        let triggered = self
            .level
            .traps
            .get_mut(&at)
            .and_then(|trap| nethacked_core::traps::trigger_trap(trap, is_flying, rn2_5));
        match triggered {
            Some(kind) => self.trap_springs(kind),
            None => vec![],
        }
    }

    /// What a sprung trap of `kind` does to the hero.
    fn trap_springs(&mut self, kind: TrapType) -> Vec<GameEvent> {
        let locale = self.locale;
        let say = |text: String| GameEvent::LogMessage { text };
        match kind {
            TrapType::Arrow | TrapType::Dart => {
                let mut events = vec![say(Messages::trap_shoots(&format!("{kind:?}"), locale))];
                // C trap.c: thitu(8, .., "arrow"), thitu(7, .., "little dart").
                let missile = if kind == TrapType::Arrow {
                    "arrow"
                } else {
                    "little dart"
                };
                events.extend(self.damage_player(2, missile));
                events
            }
            // Teleport logic omitted for brevity, just send event
            TrapType::Teleport => vec![say(Messages::trap_teleport(locale).into())],
            TrapType::LevelTeleport => vec![say(Messages::trap_level_teleport(locale).into())],
            TrapType::Pit | TrapType::SpikedPit => {
                vec![say(Messages::trap_fall_into_pit(locale).into())]
            }
            _ => vec![say(Messages::trap_trigger_generic(
                &format!("{kind:?}"),
                locale,
            ))],
        }
    }

    /// Leaving a shop with unpaid merchandise angers the shopkeeper.
    fn leave_shop_unpaid(&mut self, from: Coord, to: Coord) -> Vec<GameEvent> {
        let is_shop = |w: &Self, c| {
            w.level
                .room_at(c)
                .map(|r| r.room_type == RoomType::Shop)
                .unwrap_or(false)
        };
        if !is_shop(self, from) || is_shop(self, to) {
            return vec![];
        }
        let has_unpaid = self.invent().iter().any(|id| self.is_unpaid(*id));
        if !has_unpaid {
            return vec![];
        }
        // Turn shopkeeper hostile
        for (_, actor) in self.arena.actors.iter_mut() {
            if actor.name == "shopkeeper" && !actor.is_dead {
                actor.is_peaceful = false;
            }
        }
        vec![GameEvent::LogMessage {
            text: Messages::shopkeeper_shout(self.locale).into(),
        }]
    }
}
