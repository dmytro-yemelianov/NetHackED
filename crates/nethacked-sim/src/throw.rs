//! Throwing and firing (C `dothrow.c`).

use nethacked_arena::ItemLocation;
use nethacked_core::{energy::NORMAL_SPEED, ranged::resolve_projectile_impact};
use nethacked_types::Direction;

use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// `t`: throw the carried item at `item`, at most `shotlimit` of a
    /// volley. Not yet: no time passes.
    // C: dothrow.c dothrow
    pub(crate) fn throw(
        &mut self,
        _item: usize,
        _shotlimit: Option<u32>,
        _dir: Direction,
    ) -> Vec<GameEvent> {
        self.not_yet()
    }

    /// `f`: fire the quivered item toward `dir`.
    // C: dothrow.c dofire
    pub(crate) fn fire(&mut self, dir: Direction) -> Vec<GameEvent> {
        self.handle_fire(dir)
    }

    pub fn handle_fire(&mut self, dir: Direction) -> Vec<GameEvent> {
        let mut events = Vec::new();
        // Defend imported/stale quiver state too: canletgo before throwing
        // returns ECMD_OK without damage, transfer, breakage RNG or time.
        if self
            .uquiver()
            .is_some_and(|id| self.selected_suit_is_worn(id))
        {
            return vec![GameEvent::LogMessage {
                text: "You cannot throw something you are wearing.".into(),
            }];
        }
        // With no selected projectile, the AST cannot answer C's refill
        // prompt; dofire/dothrow.c:544-585 cancels without spending time.
        if self.uquiver().is_none() {
            return vec![GameEvent::LogMessage {
                text: nethacked_i18n::Messages::quiver_empty(self.locale).into(),
            }];
        }
        self.scheduler.hero_act(NORMAL_SPEED);

        let quivered_item_opt = self.uquiver();
        if let Some(item_id) = quivered_item_opt {
            let start = self
                .arena
                .actors
                .get(self.player_id)
                .map(|a| a.coord)
                .unwrap();
            let mut current = start;
            let mut target_actor = None;

            for _ in 0..10 {
                if let Some(next) = current.step(dir) {
                    current = next;
                    if let Some(actor_id) = self.actor_at(current) {
                        target_actor = Some(actor_id);
                        break;
                    }
                    if !self.level.is_passable(current) {
                        break;
                    }
                } else {
                    break;
                }
            }

            if let Some(actor_id) = target_actor {
                let damage = 2; // Simple damage for now
                events.push(GameEvent::LogMessage {
                    text: nethacked_i18n::Messages::hit_monster(self.locale).into(),
                });

                let lethal = if let Some(target) = self.arena.actors.get_mut(actor_id) {
                    target.hp = target.hp.saturating_sub(damage);
                    target.hp == 0
                } else {
                    false
                };

                events.push(GameEvent::AttackLanded {
                    attacker: self.player_id,
                    target: actor_id,
                    damage,
                    lethal,
                });

                if lethal {
                    self.arena.actors[actor_id].is_dead = true; // C thitmonst -> killed
                    self.on_actor_killed(self.player_id, actor_id, &mut events);
                } else if actor_id != self.player_id {
                    // C thitmonst -> hmon -> hmon_hitmon (uhitm.c:1923-1926):
                    // `wakeup(mon, TRUE)` -> setmangry.
                    self.setmangry(actor_id, &mut events);
                }

                // Breakage check
                let roll = self.rn2(100) as _;
                if resolve_projectile_impact(25, roll) {
                    events.push(GameEvent::LogMessage {
                        text: nethacked_i18n::Messages::projectile_breaks(self.locale).into(),
                    });
                    self.arena.destroy_item(item_id);
                    self.set_uquiver(None);
                } else {
                    if let Some(item) = self.arena.items.get_mut(item_id) {
                        item.location = ItemLocation::Floor(current);
                    }
                    self.set_uquiver(None);
                }
            } else {
                events.push(GameEvent::LogMessage {
                    text: nethacked_i18n::Messages::projectile_misses(self.locale).into(),
                });
                if let Some(item) = self.arena.items.get_mut(item_id) {
                    item.location = ItemLocation::Floor(current);
                }
                self.set_uquiver(None);
            }
        } else {
            events.push(GameEvent::LogMessage {
                text: nethacked_i18n::Messages::quiver_empty(self.locale).into(),
            });
        }

        events
    }
}
