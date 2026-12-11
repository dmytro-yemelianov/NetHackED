use nethacked_arena::{ItemLocation, ItemRecord};
use nethacked_core::energy::NORMAL_SPEED;
use nethacked_core::religion::{clamp_favor, consecrate_water, resolve_sacrifice};
use nethacked_i18n::Messages;
use nethacked_types::{Alignment, Buc, ItemClass, SacrificeResult, Tile};

use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    pub(crate) fn handle_pray(&mut self) -> Vec<GameEvent> {
        let mut events = Vec::new();
        nethacked_core::conducts::record_altar_action(&mut self.conducts);
        let Some(player) = self.arena.actors.get(self.player_id).cloned() else {
            return events;
        };

        let p_coord = player.coord;
        let current_tile = self.level.get_tile(p_coord).clone();

        // 1. Prayer timeout check: Did the player pray too soon?
        if self.divine_state.prayer_timeout > 0 {
            self.divine_state.favor = clamp_favor(self.divine_state.favor - 3);
            let smite_damage = 8u32;
            if let Some(p) = self.arena.actors.get_mut(self.player_id) {
                p.hp = p.hp.saturating_sub(smite_damage).max(1);
            }
            events.push(GameEvent::LogMessage {
                text: Messages::prayer_timeout(self.locale).into(),
            });
            self.scheduler.hero_act(NORMAL_SPEED);
            return events;
        }

        // Safe prayer sets cooldown
        self.divine_state.prayer_timeout = 300;
        self.divine_state.favor = clamp_favor(self.divine_state.favor + 1);

        match current_tile {
            Tile::Altar { align } => {
                let is_coaligned = player.alignment == align;
                if is_coaligned {
                    if let Some(p) = self.arena.actors.get_mut(self.player_id) {
                        p.hp = p.max_hp;
                    }
                    events.push(GameEvent::LogMessage {
                        text: Messages::prayer_coaligned(self.locale).into(),
                    });

                    // Check for water consecration into Holy Water!
                    let carried = self.arena.items_carried_by(self.player_id);
                    for item_id in carried {
                        if let Some(item) = self.arena.items.get_mut(item_id) {
                            if item.name.to_lowercase().contains("potion of water")
                                && item.buc == Buc::Uncursed
                            {
                                item.buc =
                                    consecrate_water(item.buc, true, self.divine_state.favor);
                                events.push(GameEvent::LogMessage {
                                    text: Messages::holy_water_consecrated(self.locale).into(),
                                });
                                break;
                            }
                        }
                    }
                } else if align == Alignment::Neutral {
                    if let Some(p) = self.arena.actors.get_mut(self.player_id) {
                        p.hp = (p.hp + 8).min(p.max_hp);
                    }
                    events.push(GameEvent::LogMessage {
                        text: Messages::prayer_neutral(self.locale).into(),
                    });
                } else {
                    // Wrath from opposing god!
                    let wrath_damage = 6u32;
                    if let Some(p) = self.arena.actors.get_mut(self.player_id) {
                        p.hp = p.hp.saturating_sub(wrath_damage).max(1);
                    }
                    events.push(GameEvent::LogMessage {
                        text: Messages::prayer_wrath(self.locale).into(),
                    });
                }
            }
            Tile::HighAltar { align } => {
                if player.alignment == align {
                    events.push(GameEvent::LogMessage {
                        text: Messages::prayer_high_altar_coaligned(self.locale).into(),
                    });
                } else {
                    events.push(GameEvent::LogMessage {
                        text: Messages::prayer_high_altar_foreign(self.locale).into(),
                    });
                }
            }
            _ => {
                events.push(GameEvent::LogMessage {
                    text: Messages::prayer_general(self.locale).into(),
                });
            }
        }
        self.scheduler.hero_act(NORMAL_SPEED);
        events
    }

    pub(crate) fn handle_sacrifice(&mut self, idx: usize) -> Vec<GameEvent> {
        let mut events = Vec::new();
        nethacked_core::conducts::record_altar_action(&mut self.conducts);
        let Some(player) = self.arena.actors.get(self.player_id).cloned() else {
            return events;
        };

        let p_coord = player.coord;
        let current_tile = self.level.get_tile(p_coord).clone();
        match current_tile {
            Tile::Altar { align } => {
                let carried = self.arena.items_carried_by(self.player_id);
                if idx < carried.len() {
                    let item_id = carried[idx];
                    let item_name = self
                        .arena
                        .items
                        .get(item_id)
                        .map(|i| i.name.clone())
                        .unwrap_or_default();
                    self.setnotworn(item_id);
                    self.arena.destroy_item(item_id);

                    let corpse_nutrition = if item_name.contains("corpse") {
                        250
                    } else {
                        100
                    };
                    let (new_div, sac_res) = resolve_sacrifice(
                        self.divine_state,
                        player.alignment,
                        align,
                        corpse_nutrition,
                    );
                    self.divine_state = new_div;

                    match sac_res {
                        SacrificeResult::AltarConverted(new_align) => {
                            self.level
                                .set_tile(p_coord, Tile::Altar { align: new_align });
                            events.push(GameEvent::LogMessage {
                                text: Messages::altar_converted(&item_name, new_align, self.locale),
                            });
                        }
                        SacrificeResult::FavorIncreased(fav) => {
                            if let Some(p) = self.arena.actors.get_mut(self.player_id) {
                                p.max_hp += 1;
                                p.hp += 1;
                            }
                            events.push(GameEvent::LogMessage {
                                text: Messages::sacrifice_favor_increased(
                                    &item_name,
                                    fav,
                                    self.locale,
                                ),
                            });
                        }
                        SacrificeResult::DivineGift(artifact_name) => {
                            let gift_record = ItemRecord {
                                definition: None,
                                saved_monster_traits: None,
                                artifact_id: self
                                    .ruleset
                                    .artifact_id_for_item(&artifact_name)
                                    .map(str::to_owned),
                                name: artifact_name.clone(),
                                class: ItemClass::Weapon,
                                weight: 30,
                                buc: Buc::Blessed,
                                is_container: false,
                                is_bag_of_holding: false,
                                enchantment: 2,
                                erosion: 0,
                                proofed: true,
                                location: ItemLocation::CarriedBy(self.player_id),
                                corpse_no_revive: false,
                                corpse_species: None,
                                is_ice_box: false,
                                corpse_race: None,
                                corpse_age: 0,
                                rot_threshold: 50,
                                recharged: 0,
                                quantity: 1,
                                poisoned: false,
                                locked: false,
                                trapped: false,
                                trap_known: false,
                            };
                            self.arena.spawn_item(gift_record);
                            events.push(GameEvent::LogMessage {
                                text: Messages::divine_crowning(&artifact_name, self.locale),
                            });
                        }
                    }
                    self.scheduler.hero_act(NORMAL_SPEED);
                } else {
                    events.push(GameEvent::LogMessage {
                        text: Messages::no_sacrifice_item(self.locale).into(),
                    });
                }
            }
            Tile::HighAltar { align } => {
                let carried = self.arena.items_carried_by(self.player_id);
                if idx < carried.len() {
                    let item_id = carried[idx];
                    let is_amulet = self
                        .arena
                        .items
                        .get(item_id)
                        .is_some_and(crate::actions::items::is_real_amulet);
                    if is_amulet {
                        let outcome = nethacked_core::endgame::offer_amulet_on_high_altar(
                            true,
                            player.alignment,
                            align,
                        );
                        match outcome {
                            nethacked_types::AscensionOutcome::Ascended(god_align) => {
                                self.setnotworn(item_id);
                                self.arena.destroy_item(item_id);
                                events.push(GameEvent::LogMessage {
                                    text: Messages::ascension_victory(god_align, self.locale),
                                });
                                self.ascend(&mut events);
                            }
                            nethacked_types::AscensionOutcome::Rejected(reason) => {
                                events.push(GameEvent::LogMessage {
                                    text: Messages::ascension_rejected(&reason, self.locale),
                                });
                                if let Some(p) = self.arena.actors.get_mut(self.player_id) {
                                    p.hp = p.hp.saturating_sub(15).max(1);
                                }
                            }
                        }
                    } else {
                        events.push(GameEvent::LogMessage {
                            text: Messages::high_altar_demands_amulet(self.locale).into(),
                        });
                    }
                    self.scheduler.hero_act(NORMAL_SPEED);
                } else {
                    events.push(GameEvent::LogMessage {
                        text: Messages::no_sacrifice_item(self.locale).into(),
                    });
                }
            }
            _ => {
                events.push(GameEvent::LogMessage {
                    text: Messages::no_altar(self.locale).into(),
                });
            }
        }
        events
    }

    pub(crate) fn handle_donate(&mut self, amount: u32) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let Some(player) = self.arena.actors.get(self.player_id).cloned() else {
            return events;
        };

        // Find a priest on the floor near player (distance <= 6)
        let priest_id = self.arena.actors.iter().find_map(|(id, a)| {
            if !a.is_dead
                && a.name.to_lowercase().contains("priest")
                && a.coord.chebyshev_distance(player.coord) <= 6
            {
                Some(id)
            } else {
                None
            }
        });

        let Some(_pid) = priest_id else {
            events.push(GameEvent::LogMessage {
                text: "There is no priest nearby to receive your donation.".into(),
            });
            return events;
        };

        // C priest.c:612: a hero without gold cannot make an offer.
        if self.player_gold == 0 {
            events.push(GameEvent::LogMessage {
                text: "You do not have enough gold to make a donation.".into(),
            });
            return events;
        }

        // C priest.c:637-643. No `u.ulevelpeak` is tracked; the current level stands in.
        let gold_before = self.player_gold;
        let rn2_101 = self.rn2(101);
        let suggested = nethacked_core::priest_suggested_donation(
            player.level,
            self.priest_cheapskate,
            rn2_101,
        );
        let quan = nethacked_core::priest_donation_quan(gold_before, suggested);
        // `amount == 0` offers the priest's suggested protection amount (`suggested*quan*2`);
        // C `bribe` (minion.c:379-382) caps an offer at the hero's gold.
        let requested = if amount == 0 {
            suggested.saturating_mul(quan).saturating_mul(2)
        } else {
            amount
        };
        let donation = requested.min(gold_before);
        self.player_gold -= donation;

        let outcome =
            nethacked_core::priest_donation_outcome(donation, suggested, quan, self.player_gold);
        match outcome {
            nethacked_core::DonationOutcome::Refused => {
                self.priest_cheapskate += 1;
                events.push(GameEvent::LogMessage {
                    text: "The priest says: 'Thou shalt regret thine action!'".into(),
                });
            }
            nethacked_core::DonationOutcome::Cheapskate => {
                self.priest_cheapskate += 1;
                events.push(GameEvent::LogMessage {
                    text: "The priest says: 'Cheapskate.'".into(),
                });
            }
            nethacked_core::DonationOutcome::Thanks => {
                events.push(GameEvent::LogMessage {
                    text: "The priest thanks you for your contribution to the temple.".into(),
                });
            }
            nethacked_core::DonationOutcome::Clairvoyance => {
                // Clairvoyance is not modelled.
                events.push(GameEvent::LogMessage {
                    text: "The priest says: 'Thou art indeed a pious individual. I bestow upon thee a blessing.'".into(),
                });
            }
            nethacked_core::DonationOutcome::Protection => {
                // C priest.c:688-691: u.ublessed counts only with
                // `HProtection & INTRINSIC`.
                use nethacked_data::props::intrinsic::{FROMOUTSIDE, INTRINSIC};
                let prop = nethacked_data::Prop::Protection;
                if self.uprop(prop).intrinsic & INTRINSIC == 0 {
                    self.set_intrinsic(prop, FROMOUTSIDE);
                }
                let prev_prot = self.divine_protection;
                let mut prot = prev_prot;
                for _ in 0..nethacked_core::protection_purchase_count(donation, suggested) {
                    let roll = nethacked_core::protection_step_roll_bound(prot)
                        .map(|bound| self.rn2(bound) as _)
                        .unwrap_or(0);
                    prot = nethacked_core::protection_purchase_step(prot, roll);
                }
                if prot > prev_prot {
                    let gained = prot - prev_prot;
                    self.divine_protection = prot;
                    events.push(GameEvent::LogMessage {
                        text: format!("You feel much safer! You are granted +{gained} divine AC protection (total: +{prot})."),
                    });
                } else {
                    events.push(GameEvent::LogMessage {
                        text: "The priest says: 'Thy selfless generosity is deeply appreciated.'"
                            .into(),
                    });
                }
            }
            nethacked_core::DonationOutcome::Selfless => {
                events.push(GameEvent::LogMessage {
                    text: "The priest says: 'Thy selfless generosity is deeply appreciated.'"
                        .into(),
                });
            }
        }

        // Uncursing service: if donation >= 200 * level, uncurse cursed items
        let uncurse_threshold = 200 * player.level.max(1);
        if donation >= uncurse_threshold {
            let carried = self.arena.items_carried_by(self.player_id);
            let mut uncursed_count = 0;
            for iid in carried {
                if let Some(item) = self.arena.items.get_mut(iid) {
                    if item.buc == Buc::Cursed {
                        item.buc = nethacked_core::mines::priest_uncurse(item.buc);
                        uncursed_count += 1;
                    }
                }
            }
            if uncursed_count > 0 {
                events.push(GameEvent::LogMessage {
                    text: format!("The priest sprinkles holy water! {uncursed_count} cursed items glow and are uncursed."),
                });
            }
        }

        // NetHackED extra (not C): favor +2, but never for a refused or cheapskate offer.
        if !matches!(
            outcome,
            nethacked_core::DonationOutcome::Refused | nethacked_core::DonationOutcome::Cheapskate
        ) {
            self.divine_state.favor =
                nethacked_core::religion::clamp_favor(self.divine_state.favor + 2);
        }
        self.scheduler.hero_act(NORMAL_SPEED);
        events
    }
}
