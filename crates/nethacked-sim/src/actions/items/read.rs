//! Reading a scroll or a book (`r`).

use super::*;

impl SimulationWorld {
    pub(crate) fn handle_read(&mut self, idx: usize) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let carried = self.invent();
        if idx < carried.len() {
            let item_id = carried[idx];
            let item = self.arena.items.get(item_id).cloned();
            if let Some(item) = item {
                if self.cannot_read_blind(&item, &mut events) {
                    return events; // C ECMD_OK
                }
                if item.class == ItemClass::Scroll {
                    let mut known = self.doread_scroll(item_id, &item, &mut events); // C gk.known
                    let kind = self.otyp_of(&item);
                    if kind == Some(K::SCR_TELEPORTATION) {
                        known = self.seffect_teleportation(&item, &mut events);
                    } else if kind == Some(K::SCR_REMOVE_CURSE) {
                        self.seffect_remove_curse(&item, &mut events);
                    } else if kind == Some(K::SCR_ENCHANT_WEAPON) {
                        self.seffect_enchant_weapon(&item, &mut events);
                    } else if kind == Some(K::SCR_IDENTIFY) {
                        // the type is known after it: doread_learns adds nothing
                        self.seffect_identify(&item, &mut events);
                    } else if kind == Some(K::SCR_ENCHANT_ARMOR) {
                        // Carried armor stands in for C `some_armor` (no worn slots).
                        let armor = self.invent().into_iter().find_map(|id| {
                            self.arena
                                .items
                                .get(id)
                                .filter(|it| it.class == ItemClass::Armor)
                                .map(|it| (id, it.enchantment, it.clone()))
                        });
                        if let Some((aid, spe, armor_item)) = armor {
                            // C read.c seffect_enchant_armor: is_elven_armor, or a Wizard's
                            // cornuthaum; `oc_magic` of the kind
                            let akind = self.otyp_of(&armor_item);
                            let special = matches!(
                                akind,
                                Some(
                                    K::ELVEN_LEATHER_HELM
                                        | K::ELVEN_MITHRIL_COAT
                                        | K::ELVEN_CLOAK
                                        | K::ELVEN_SHIELD
                                        | K::ELVEN_BOOTS
                                )
                            ) || (self.role_is(RoleId::Wizard)
                                && akind == Some(K::CORNUTHAUM));
                            let magical = resolve_item_def(&armor_item, &self.ruleset)
                                .is_some_and(|def| def.oc_magic);
                            let evaporate_roll = self.draw_enchant(
                                nethacked_core::armor_evaporation_draw(spe, item.buc, special),
                            );
                            // C draws the gain only when the armor survives (read.c:1179).
                            let gain_roll = if nethacked_core::armor_evaporates(
                                spe,
                                item.buc,
                                special,
                                evaporate_roll,
                            ) {
                                0
                            } else {
                                self.draw_enchant(nethacked_core::armor_gain_draw(
                                    spe, item.buc, special, magical,
                                ))
                            };
                            let outcome = nethacked_core::enchant_armor(
                                spe,
                                item.buc,
                                special,
                                magical,
                                evaporate_roll,
                                gain_roll,
                            );
                            if let nethacked_core::EnchantOutcome::Changed(now) = outcome {
                                known = now != spe && self.arena.items[aid].obj.known;
                                // read.c:1115 seffect_enchant_armor: the armor's BUC
                                // follows the scroll (curse / bless / uncurse).
                                if let Some(armor) = self.arena.items.get_mut(aid) {
                                    armor.buc = match (item.buc, armor.buc) {
                                        (Buc::Cursed, _) => Buc::Cursed,
                                        (Buc::Blessed, _) => Buc::Blessed,
                                        (Buc::Uncursed, Buc::Cursed) => Buc::Uncursed,
                                        (Buc::Uncursed, b) => b,
                                    };
                                }
                            }
                            self.armor_enchanted(&item, aid, outcome, &mut events);
                        } else {
                            self.no_armor_to_enchant(&item, &mut events);
                        }
                    } else if kind == Some(K::SCR_CHARGING) {
                        self.seffect_charging(&item, &mut events);
                    } else if kind == Some(K::SCR_GENOCIDE) {
                        self.conducts.genocideless = false;
                        known = self.genocide_scroll_shown(&mut events);
                        match item.buc {
                            Buc::Cursed => {
                                // not modelled: the question (M7); the uncursed
                                // scroll takes the goblins too
                                let goblin = nethacked_data::MonsterSpeciesId::GOBLIN;
                                if let Some(species) = self.species_index(goblin) {
                                    self.reverse_genocide(species, &mut events);
                                }
                            }
                            Buc::Uncursed => {
                                let target =
                                    nethacked_types::GenocideTarget::Species("goblin".to_string());
                                nethacked_core::genocide::apply_genocide(
                                    &mut self.genocide_registry,
                                    target.clone(),
                                );
                                self.wipe_genocided_from_floor(&mut events);
                                events.push(GameEvent::LogMessage {
                                    text:
                                        "You read the scroll of genocide. A species is wiped out!"
                                            .into(),
                                });
                            }
                            Buc::Blessed => {
                                let target = nethacked_types::GenocideTarget::Class('L'); // Lich class for example
                                nethacked_core::genocide::apply_genocide(
                                    &mut self.genocide_registry,
                                    target.clone(),
                                );
                                self.wipe_genocided_from_floor(&mut events);
                                events.push(GameEvent::LogMessage { text: "You read the blessed scroll of genocide. A whole class of monsters is wiped out!".into() });
                            }
                        }
                    }
                    // not modelled: the seffect_* of the other scrolls (M7)
                    if self.pending.is_none() {
                        // or the answer to the question makes the type known
                        self.doread_learns(&item, known);
                    }
                    self.scheduler.hero_act(NORMAL_SPEED);
                } else if item.class == ItemClass::Spellbook {
                    if self.otyp_of(&item) == Some(K::SPE_BOOK_OF_THE_DEAD) {
                        self.deadbook(item_id, &mut events);
                    } else {
                        self.study_book(item_id, &mut events);
                    }
                    self.scheduler.hero_act(NORMAL_SPEED);
                } else {
                    events.push(GameEvent::LogMessage {
                        text: self.silly_thing("read", item_id),
                    });
                }
            }
        } else {
            events.push(GameEvent::LogMessage {
                text: Messages::no_such_object(self.locale).into(),
            });
        }
        events
    }
}
