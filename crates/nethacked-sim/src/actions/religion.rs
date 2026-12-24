use nethacked_arena::ItemId;
use nethacked_core::energy::NORMAL_SPEED;
use nethacked_core::religion::{clamp_favor, consecrate_water};
use nethacked_data::Prop;
use nethacked_i18n::Messages;
use nethacked_types::{Alignment, Buc, Tile};

use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

mod offer;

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

        match current_tile.altar_of() {
            Some((align, false)) => {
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
            Some((align, true)) => {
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
        let words = Messages::use_my_gift_wisely(self.locale);
        self.godvoice(self.hero_alignment(), Some(words), events);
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

    /// The altar at `at` is `new_align`'s, and a shrine if it was one.
    // not modelled: the rest of offer_different_alignment_altar (M7)
    // part of C `offer_different_alignment_altar` (pray.c)
    fn convert_altar(&mut self, at: nethacked_types::Coord, new_align: Alignment) {
        if let Tile::Altar { align, .. } = self.level.get_tile_mut(at) {
            *align = new_align;
        }
    }

    /// The hero may hear again after a god has spoken or she fainted.
    /// Chance of deafness going away while she was fainted, or if not then.
    // C: part of Hear_again (eat.c)
    pub(crate) fn hear_again(&mut self, _events: &mut [GameEvent]) {
        if self.rn2(2) == 0 {
            // C clears the deafness here without a word
            self.set_itimeout(Prop::Deaf, 0);
        }
    }

    /// A god of `g_align` says `words`, or a line of C's own.
    // C: pray.c godvoice
    pub(crate) fn godvoice(
        &mut self,
        g_align: Alignment,
        words: Option<&str>,
        events: &mut Vec<GameEvent>,
    ) {
        let god = self.align_gname(Some(g_align));
        let voice = self.rn2(4) as usize; // C ROLL_FROM(godvoices)
        say(events, &Messages::godvoice(&god, voice, words, self.locale));
    }
}
