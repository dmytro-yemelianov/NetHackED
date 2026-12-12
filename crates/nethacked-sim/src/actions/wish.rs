//! The wish commands (zap.c `makewish`; the djinni of `#rub`).

use nethacked_arena::{ItemId, ItemLocation};
use nethacked_core::energy::NORMAL_SPEED;
use nethacked_data::ItemKindId;
use nethacked_types::{Buc, Coord, ItemClass};
use rand::Rng;

use super::items::{normalize_wish_name, UNWISHABLE};
use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// The rub of a magic lamp: the djinni's three kinds, or smoke.
    pub(super) fn rub_magic_lamp(&mut self, item_id: ItemId, buc: Buc) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let (res, consumed) = nethacked_core::rub_lamp(true, true, buc, 1000);
        if consumed {
            if let Some(it_mut) = self.arena.items.get_mut(item_id) {
                it_mut.name = "oil lamp".into();
            }
        }

        match res {
            nethacked_core::RubResult::WishGranted => {
                events.push(GameEvent::LogMessage {
                    text: nethacked_i18n::Messages::djinni_wishing(self.locale).into(),
                });
                // Grant an immediate boon / blessed scroll of identify
                let player_c = self
                    .arena
                    .actors
                    .get(self.player_id)
                    .map(|p| p.coord)
                    .unwrap_or(Coord::new_unchecked(1, 1));
                if let Some(gift) = self.ruleset.create_item_record_by_id(
                    ItemKindId::SCR_IDENTIFY,
                    ItemLocation::Floor(player_c),
                    Buc::Blessed,
                ) {
                    self.arena.spawn_item(gift);
                }
            }
            nethacked_core::RubResult::PeacefulDjinni => {
                events.push(GameEvent::LogMessage {
                    text: nethacked_i18n::Messages::djinni_peaceful(self.locale).into(),
                });
            }
            nethacked_core::RubResult::HostileDjinni => {
                events.push(GameEvent::LogMessage {
                    text: nethacked_i18n::Messages::djinni_hostile(self.locale).into(),
                });
                let player_c = self
                    .arena
                    .actors
                    .get(self.player_id)
                    .map(|p| p.coord)
                    .unwrap_or(Coord::new_unchecked(1, 1));
                let spawn_c = player_c
                    .neighbors()
                    .into_iter()
                    .find(|&c| self.level.is_passable(c) && self.actor_at(c).is_none())
                    .unwrap_or(player_c);
                if let Some(mut mon) = self.ruleset.create_monster_record_by_id_with_context(
                    nethacked_data::MonsterSpeciesId::DJINNI,
                    spawn_c,
                    self.monster_spawn_context(),
                    &mut self.rng,
                ) {
                    mon.name = "hostile djinni".into();
                    mon.is_peaceful = false;
                    if let Some(def) = self
                        .ruleset
                        .monster_by_id(nethacked_data::MonsterSpeciesId::DJINNI)
                    {
                        self.set_monster_malign(&mut mon, def);
                    }
                    self.arena.spawn_actor(mon);
                }
            }
            _ => {
                events.push(GameEvent::LogMessage {
                    text: nethacked_i18n::Messages::lamp_smoke(self.locale).into(),
                });
            }
        }
        self.scheduler.hero_act(NORMAL_SPEED);
        events
    }

    pub(crate) fn handle_wish(&mut self, wish_str: String) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let Some(player) = self.arena.actors.get(self.player_id).cloned() else {
            return events;
        };

        // Find carried wand of wishing
        let wow_id = self.invent().into_iter().find(|&id| {
            self.arena
                .items
                .get(id)
                .is_some_and(|it| it.class == ItemClass::Wand && it.name == "wand of wishing")
        });

        let Some(wid) = wow_id else {
            events.push(GameEvent::LogMessage {
                text: "You have no means of wishing.".into(),
            });
            return events;
        };
        {
            let Some(wand_item) = self.arena.items.get_mut(wid) else {
                return events;
            };
            let charges = wand_item.enchantment.max(0) as u32;
            let recharges = wand_item.recharged as u32;
            if let Some(new_w) =
                nethacked_core::artifacts_wands::zap_wand(nethacked_types::WandCharges {
                    charges,
                    recharges,
                })
            {
                wand_item.enchantment = new_w.charges.min(i8::MAX as u32) as i8;
            } else {
                events.push(GameEvent::LogMessage {
                    text: nethacked_i18n::Messages::wish_empty(self.locale).into(),
                });
                self.scheduler.hero_act(NORMAL_SPEED);
                return events;
            }
        }
        nethacked_core::conducts::record_wish(&mut self.conducts);

        if let Some((item_query, ench, buc)) =
            nethacked_core::artifacts_wands::parse_wish(&wish_str)
        {
            let wanted = normalize_wish_name(&item_query);
            let matched_arch = self.ruleset.item(&wanted).cloned();

            match matched_arch {
                Some(arch) if arch.id == Some(ItemKindId::AMULET_OF_YENDOR) => {
                    if let Some(mut fake) = self.ruleset.create_item_record(
                        &arch.name,
                        ItemLocation::Floor(player.coord),
                        buc,
                    ) {
                        fake.name = "cheap plastic imitation of the Amulet of Yendor".into();
                        self.arena.spawn_item(fake);
                    }
                    events.push(GameEvent::LogMessage {
                        text: nethacked_i18n::Messages::wish_granted(
                            "cheap plastic imitation of the Amulet of Yendor",
                            self.locale,
                        ),
                    });
                }
                Some(arch) if arch.id.map(|id| UNWISHABLE.contains(&id)).unwrap_or(false) => {
                    events.push(GameEvent::LogMessage {
                        text: format!(
                            "You feel a vague sense of loss. The {} cannot be wished for.",
                            arch.name
                        ),
                    });
                }
                Some(arch) if arch.id == Some(ItemKindId::CORPSE) => {
                    let rs = std::sync::Arc::clone(&self.ruleset);
                    let (ctx, monster_ctx) =
                        self.item_birth_context(self.current_branch, self.depth, false);
                    let registry = &self.genocide_registry;
                    let location = ItemLocation::Floor(player.coord);
                    if let Some(mut tree) = rs.create_random_item_tree_with_monsters(
                        &arch.name,
                        location.clone(),
                        ctx,
                        &monster_ctx,
                        |d| nethacked_core::genocide::is_genocided(registry, &d.name, d.glyph),
                        |n| self.rng.random_range(0..n),
                    ) {
                        tree.item.buc = buc;
                        // C objnam.c:5148–5169: generic corpse wishes consume
                        // initialization gender, then overwrite spe with zero.
                        tree.item.enchantment = 0;
                        let id = self
                            .attach_generated_item(tree, location)
                            .expect("wished corpse deadline fits the world clock");
                        events.push(GameEvent::LogMessage {
                            text: nethacked_i18n::Messages::wish_granted(
                                &self.arena.items[id].name,
                                self.locale,
                            ),
                        });
                    }
                }
                Some(arch) => {
                    if let Some(mut record) = self.ruleset.create_item_record(
                        &arch.name,
                        ItemLocation::Floor(player.coord),
                        buc,
                    ) {
                        // Wands keep their initial charges; the parsed enchantment applies to other items.
                        if record.class != ItemClass::Wand {
                            record.enchantment = ench;
                        }
                        let spawned_id = self.arena.spawn_item(record);
                        let item_name = self.arena.items.get(spawned_id).unwrap().name.clone();
                        events.push(GameEvent::LogMessage {
                            text: nethacked_i18n::Messages::wish_granted(&item_name, self.locale),
                        });
                    } else {
                        events.push(GameEvent::LogMessage {
                            text: format!("You feel a vague sense of loss. You wished for '{wish_str}', but received nothing."),
                        });
                    }
                }
                None => {
                    events.push(GameEvent::LogMessage {
                        text: format!("You feel a vague sense of loss. You wished for '{wish_str}', but received nothing."),
                    });
                }
            }
        } else {
            events.push(GameEvent::LogMessage {
                text: "Your mind draws a blank. Nothing happens.".into(),
            });
        }
        self.zapnodir_learns(wid); // C zapnodir, after makewish
        self.scheduler.hero_act(NORMAL_SPEED);
        events
    }
}
