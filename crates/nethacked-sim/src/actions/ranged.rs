use nethacked_arena::ActorId;
use nethacked_core::{energy::NORMAL_SPEED, ranged::can_mount};
use nethacked_types::MountState;

use crate::{events::GameEvent, world::SimulationWorld};

impl SimulationWorld {
    pub fn handle_mount(&mut self, actor_id: ActorId) -> Vec<GameEvent> {
        let mut events = Vec::new();
        self.scheduler.hero_act(NORMAL_SPEED);

        if let Some(target) = self.arena.actors.get(actor_id) {
            if can_mount(target.is_tame, true) {
                // simplified saddle check
                if true {
                    let player = &mut self.hero;
                    player.mount = Some(MountState {
                        steed_id: actor_id,
                        saddle_equipped: true,
                    });
                    events.push(GameEvent::LogMessage {
                        text: nethacked_i18n::Messages::mount_steed(self.locale).into(),
                    });
                }
            } else {
                events.push(GameEvent::LogMessage {
                    text: nethacked_i18n::Messages::cannot_mount(self.locale).into(),
                });
            }
        }

        events
    }

    pub fn handle_dismount(&mut self) -> Vec<GameEvent> {
        let mut events = Vec::new();
        self.scheduler.hero_act(NORMAL_SPEED);

        if true {
            let player = &mut self.hero;
            if player.mount.is_some() {
                player.mount = None;
                events.push(GameEvent::LogMessage {
                    text: nethacked_i18n::Messages::dismount_steed(self.locale).into(),
                });
            } else {
                events.push(GameEvent::LogMessage {
                    text: nethacked_i18n::Messages::not_mounted(self.locale).into(),
                });
            }
        }

        events
    }
}
