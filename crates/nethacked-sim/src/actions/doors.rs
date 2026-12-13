//! Door opening, closing, kicking, and manual melee attack actions.

use nethacked_arena::ActorId;
use nethacked_core::energy::NORMAL_SPEED;
use nethacked_i18n::Messages;
use nethacked_types::{Coord, DoorState, Tile};

use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `doopen_indir` at an adjacent spot: a closed door is pulled open
    /// or resists; any other door or spot is named, without a turn unless
    /// the hero is confused or stunned.
    // C: lock.c doopen_indir
    pub(crate) fn handle_open_door(&mut self, target_coord: Coord) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let Some(player) = self.arena.actors.get(self.player_id) else {
            return events;
        };
        if !player.coord.is_adjacent(target_coord) {
            return events;
        }
        let text = match self.level.get_tile(target_coord).clone() {
            Tile::Door {
                state: DoorState::Closed,
                trapped,
            } => {
                self.pull_door(target_coord, trapped, &mut events);
                return events;
            }
            Tile::Door { state, .. } => Messages::this_door(state, self.locale),
            _ => Messages::no_door_there(self.locale),
        };
        events.push(GameEvent::LogMessage { text: text.into() });
        // C: `if (Confusion || Stunned) res = ECMD_TIME`, returned here too.
        let t = &self.hero.afflictions.transient;
        if t.confused > 0 || t.stunned > 0 {
            self.scheduler.hero_act(NORMAL_SPEED);
        }
        events
    }

    /// The closed-door arm of `doopen_indir`: `rnl(20)` against the mean of
    /// `ACURRSTR`, Dex and Con. The agent prints "The door opens." for the
    /// `DoorToggled` event (lock.c:906).
    // C: lock.c doopen_indir
    fn pull_door(&mut self, at: Coord, trapped: bool, events: &mut Vec<GameEvent>) {
        if (self.rnl(20) as i32) < self.door_pull_strength() {
            let state = DoorState::Open;
            self.level.set_tile(at, Tile::Door { state, trapped });
            self.unblock_point(at);
            events.push(GameEvent::DoorToggled {
                coord: at,
                new_state: state,
            });
        } else {
            self.exercise(Attr::Str, true, events);
            let text = Messages::door_resists(self.locale).into();
            events.push(GameEvent::LogMessage { text });
        }
        self.scheduler.hero_act(NORMAL_SPEED);
    }

    /// `(ACURRSTR + ACURR(A_DEX) + ACURR(A_CON)) / 3`.
    fn door_pull_strength(&self) -> i32 {
        (self.acurrstr() + self.acurr(Attr::Dex) + self.acurr(Attr::Con)) / 3
    }

    pub(crate) fn handle_close_door(&mut self, target_coord: Coord) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let Some(player) = self.arena.actors.get(self.player_id).cloned() else {
            return events;
        };

        if player.coord.is_adjacent(target_coord) {
            let tile = self.level.get_tile(target_coord).clone();
            if let Tile::Door {
                state: DoorState::Open,
                trapped,
            } = tile
            {
                self.level.set_tile(
                    target_coord,
                    Tile::Door {
                        state: DoorState::Closed,
                        trapped,
                    },
                );
                self.block_point(target_coord);
                events.push(GameEvent::DoorToggled {
                    coord: target_coord,
                    new_state: DoorState::Closed,
                });
                self.scheduler.hero_act(NORMAL_SPEED);
            } else {
                events.push(GameEvent::LogMessage {
                    text: "There is no open door there to close.".into(),
                });
            }
        }
        events
    }

    // not modelled: kick_monster and kickdmg (cluster U-27), so no kick
    // practises martial arts (the use_skill at the end of kickdmg)
    pub(crate) fn handle_kick(&mut self, target_coord: Coord) -> Vec<GameEvent> {
        let mut events = Vec::new();
        // C dokick.c: gk.kickedloc, so that pets avoid the place
        (self.kickedloc, self.moveloop.kicked_now) = (Some(target_coord), true);
        let Some(player) = self.arena.actors.get(self.player_id).cloned() else {
            return events;
        };

        if player.coord.is_adjacent(target_coord) {
            let tile = self.level.get_tile(target_coord).clone();
            if let Tile::Door { state, .. } = tile {
                if state != DoorState::Broken {
                    self.level.set_tile(
                        target_coord,
                        Tile::Door {
                            state: DoorState::Broken,
                            trapped: false,
                        },
                    );
                    self.unblock_point(target_coord);
                    events.push(GameEvent::DoorToggled {
                        coord: target_coord,
                        new_state: DoorState::Broken,
                    });
                    events.push(GameEvent::LogMessage {
                        text: "As you kick the door, it shatters into splinters!".into(),
                    });
                    self.scheduler.hero_act(NORMAL_SPEED);
                }
            } else {
                events.push(GameEvent::LogMessage {
                    text: "WHAMMM!!! You kick the wall!".into(),
                });
                self.scheduler.hero_act(NORMAL_SPEED);
            }
        }
        events
    }

    /// C `do_attack` once the target is known: the hero's muscles are
    /// exercised and the engraving under her rubbed, then `hitum`. Not
    /// modelled: the leprechaun's dodge (`rn2(7)`).
    // C: uhitm.c do_attack
    pub(crate) fn do_attack(&mut self, target: ActorId) -> Vec<GameEvent> {
        let mut events = Vec::new();
        self.exercise(Attr::Str, true, &mut events);
        events.extend(self.u_wipe_engr(3));
        events.extend(self.resolve_combat(self.player_id, target));
        events
    }

    pub(crate) fn handle_melee_attack(&mut self, target_coord: Coord) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let Some(player) = self.arena.actors.get(self.player_id).cloned() else {
            return events;
        };

        if player.coord.is_adjacent(target_coord) {
            if let Some(target_id) = self.actor_at(target_coord) {
                events.extend(self.do_attack(target_id));
                self.scheduler.hero_act(NORMAL_SPEED);
            } else {
                events.push(GameEvent::LogMessage {
                    text: "You swing at empty air.".into(),
                });
                self.scheduler.hero_act(NORMAL_SPEED);
            }
        }
        events
    }
}
