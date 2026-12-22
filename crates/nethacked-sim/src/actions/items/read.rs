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
                        if self.level.rooms.len() > 1 {
                            self.learnscroll(&item);
                            let room_idx = (self.rng.next_u32() as usize) % self.level.rooms.len();
                            let new_c = self.level.rooms[room_idx].center();
                            let old_c = self.hero_coord();
                            self.u_on_newpos(new_c);
                            self.materializes(old_c, new_c, &mut events);
                        }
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
                        self.charging_scroll_shown(&item, &mut events);
                        let wand_id = self.invent().into_iter().find(|&id| {
                            self.arena
                                .items
                                .get(id)
                                .map(|it| it.class == ItemClass::Wand)
                                .unwrap_or(false)
                        });
                        if let Some(wid) = wand_id {
                            let (wand_kind, charges, recharges, wand_blessed) = {
                                let w = self.arena.items.get(wid).unwrap();
                                (
                                    self.otyp_of(w),
                                    w.enchantment.max(0) as u32,
                                    w.recharged as u32,
                                    w.buc == Buc::Blessed,
                                )
                            };
                            // read.c:737: lim = 1 wishing, 8 directional, 15 non-directional.
                            let is_wishing = wand_kind == Some(K::WAN_WISHING);
                            // Catalog `wand_dir` (objects.h oc_dir)
                            let nodir = wand_kind
                                .and_then(|k| self.ruleset.item_by_id(k))
                                .is_some_and(|a| self.wand_is_nodir(a));
                            let lim: u32 = if is_wishing {
                                1
                            } else if nodir {
                                15
                            } else {
                                8
                            };
                            // read.c:741: rn2(343) is drawn only when n > 0 && !wishing
                            // (C short-circuits); then rn1(5, lim-4) and, uncursed, rnd(n).
                            let roll_343 =
                                if nethacked_core::artifacts_wands::recharge_needs_explosion_roll(
                                    recharges, is_wishing,
                                ) {
                                    self.rn2(343)
                                } else {
                                    0
                                };
                            let rn5 = if lim > 1 && item.buc != Buc::Cursed {
                                self.rn2(5)
                            } else {
                                0
                            };
                            let rnd_roll = if lim > 1 && item.buc == Buc::Uncursed {
                                self.rnd(lim - 4 + rn5) as _
                            } else {
                                1
                            };
                            let wand_state = nethacked_types::WandCharges { charges, recharges };
                            match nethacked_core::artifacts_wands::recharge_wand(
                                wand_state,
                                item.buc,
                                lim,
                                is_wishing,
                                wand_blessed,
                                roll_343,
                                rn5,
                                rnd_roll,
                            ) {
                                nethacked_types::RechargeResult::Exploded => {
                                    // read.c:763 wand_explode(obj, rnd(lim)); :2420-2445 dmg = d(n, k)
                                    // with n = max(2, spe + chg).
                                    let chg = self.rnd(lim) as _;
                                    let dice = nethacked_core::artifacts_wands::wand_explode_dice(
                                        charges as i32,
                                        chg,
                                    );
                                    let k = nethacked_data::wand_explode_die_size(wand_kind);
                                    let dmg: i32 = (0..dice).map(|_| self.rnd(k) as i32).sum();
                                    self.overcharged_explodes(wid, &mut events);
                                    self.arena.destroy_item(wid);
                                    let half = self.half_physical_damage();
                                    let dmg = crate::world::maybe_half_phys(dmg, half);
                                    let killer = Killer::an(crate::world::EXPLODING_WAND_KILLER);
                                    self.losehp(dmg, killer, &mut events);
                                }
                                nethacked_types::RechargeResult::Success(new_w) => {
                                    if let Some(w_mut) = self.arena.items.get_mut(wid) {
                                        let charges_now = new_w.charges;
                                        w_mut.enchantment = charges_now.min(i8::MAX as u32) as i8;
                                        w_mut.recharged = new_w.recharges.min(u8::MAX as u32) as u8;
                                    }
                                    self.recharge_glows(&item, wid, charges, lim, &mut events);
                                }
                            }
                        } else {
                            events.push(GameEvent::LogMessage {
                                text: "You have no wands to recharge.".into(),
                            });
                        }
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
                                self.wipe_genocided_from_floor();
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
                                self.wipe_genocided_from_floor();
                                events.push(GameEvent::LogMessage { text: "You read the blessed scroll of genocide. A whole class of monsters is wiped out!".into() });
                            }
                        }
                    }
                    // not modelled: the seffect_* of the other scrolls (M7)
                    self.doread_learns(&item, known);
                    self.scheduler.hero_act(NORMAL_SPEED);
                } else if item.class == ItemClass::Spellbook {
                    if self.otyp_of(&item) == Some(K::SPE_BOOK_OF_THE_DEAD) {
                        self.deadbook_opens(item_id, &mut events);
                        let player_coord = self
                            .arena
                            .actors
                            .get(self.player_id)
                            .map(|p| p.coord)
                            .unwrap_or(Coord::new_unchecked(0, 0));
                        let on_vs = self.vibrating_square == Some(player_coord);
                        self.ritual_progress = nethacked_core::step_ritual(
                            self.ritual_progress,
                            nethacked_core::InvocationStep::ReadBook,
                            on_vs,
                            &self.candelabrum_state,
                        );
                        if nethacked_core::is_sanctum_accessible(self.ritual_progress) {
                            events.push(GameEvent::LogMessage {
                                text: "The cavern trembles violently! A subterranean portal to Moloch's Sanctum opens before you!".into(),
                            });
                        } else if !on_vs {
                            events.push(GameEvent::LogMessage {
                                text: "You recite the eldritch litany of the Book of the Dead, but nothing happens. You are not on the Vibrating Square!".into(),
                            });
                        } else {
                            events.push(GameEvent::LogMessage {
                                text: "You read from the Book of the Dead, but the ritual sequence is incomplete.".into(),
                            });
                        }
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
