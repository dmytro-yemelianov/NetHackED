use nethacked_arena::ItemId;
use nethacked_core::energy::NORMAL_SPEED;
use nethacked_core::religion::{clamp_favor, consecrate_water, resolve_sacrifice};
use nethacked_i18n::Messages;
use nethacked_types::{Alignment, Buc, SacrificeResult, Tile};

use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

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
                    let carried = self.invent();
                    for item_id in carried {
                        let is_water =
                            self.otyp(item_id) == Some(nethacked_data::ItemKindId::POT_WATER);
                        if let Some(item) = self.arena.items.get_mut(item_id) {
                            if is_water && item.buc == Buc::Uncursed {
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

    /// The artifact a god gives: its base type through `mksobj(otyp, TRUE,
    /// FALSE)` (artifact.c `mk_artifact`), its name and history, and then it
    /// lies at the hero's feet. Not modelled (M7): whether there is a gift and
    /// which one, the count of gifts, the prayer timeout, wisdom, and the
    /// weapon skill that a gift opens.
    // part of C `bestow_artifact` (pray.c)
    fn bestow_gift(&mut self, artifact_name: &str, events: &mut Vec<GameEvent>) {
        let rules = std::sync::Arc::clone(&self.ruleset);
        let kind = rules.item(artifact_name).and_then(|def| def.id);
        let Some(art) = rules.artifacts.iter().find(|a| Some(a.item) == kind) else {
            return;
        };
        let id = self.mksobj(art.base, true, false);
        let (item, history) = (&mut self.arena.items[id], &mut self.arena.artifact_history);
        rules.christen_artifact(item, art, history);
        item.enchantment = item.enchantment.max(0);
        item.proofed = true;
        if item.buc == Buc::Cursed {
            self.uncurse(id);
        }
        self.set_own_weight(id);
        self.gift_lands(id, events);
        self.dropy(id, events);
        let god = self.align_gname(Some(self.hero_alignment()));
        let voice = self.rn2(4) as usize; // C ROLL_FROM(godvoices)
        let words = Messages::use_my_gift_wisely(self.locale);
        say(events, &Messages::godvoice(&god, voice, words, self.locale));
        // a hero who sees learns the object and its type
        if !self.hallucination() && !self.blind() {
            self.observe_object(id);
            self.makeknown(art.base);
        }
    }

    /// `at_your_feet` for a god's gift, or into the engulfer the hero is
    /// inside. Not modelled: the feet of another form (M7).
    // part of C `bestow_artifact` and `at_your_feet` (pray.c)
    fn gift_lands(&mut self, id: ItemId, events: &mut Vec<GameEvent>) {
        let what = (!self.blind()).then(|| {
            let named = self.bare_artifactname_observe(id);
            let simple = (!self.hallucination()).then(|| self.ansimpleoname(id));
            Messages::divine_gift(simple.as_deref(), &named, self.locale)
        });
        let line = match self.engulfer() {
            // barrier between you and the floor
            Some(mon) => {
                let into = self.engulfer_stomach_name(mon);
                Messages::drops_into(what.as_deref(), &into, self.locale)
            }
            None => Messages::at_your_feet(what.as_deref(), self.levitation(), self.locale),
        };
        say(events, &line);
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
                let carried = self.invent();
                if idx < carried.len() {
                    let item_id = carried[idx];
                    let corpse = self.otyp(item_id) == Some(nethacked_data::ItemKindId::CORPSE);
                    let item_name = self.cxname_observe(item_id);
                    self.useup(item_id); // C pray.c dosacrifice

                    let corpse_nutrition = if corpse { 250 } else { 100 };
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
                            self.bestow_gift(&artifact_name, &mut events);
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
                let carried = self.invent();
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
        let priest_id = self.fmon().into_iter().find(|id| {
            let a = &self.arena.actors[*id];
            !a.is_dead
                && a.name.to_lowercase().contains("priest")
                && a.coord.chebyshev_distance(player.coord) <= 6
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
                self.buy_protection(donation, suggested, &mut events)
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
            let carried = self.invent();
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

    /// `handle_donate`'s protection: C priest.c:688-691, `u.ublessed`
    /// counts only with `HProtection & INTRINSIC`.
    fn buy_protection(&mut self, donation: u32, suggested: u32, events: &mut Vec<GameEvent>) {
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
                text: "The priest says: 'Thy selfless generosity is deeply appreciated.'".into(),
            });
        }
    }
}
