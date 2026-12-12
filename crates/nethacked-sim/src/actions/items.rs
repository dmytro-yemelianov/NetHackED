//! Item usage: Quaff potions, Read scrolls/spellbooks, Cast spells, Zap wands, Dip in water.

use nethacked_arena::ItemId;
use nethacked_core::{buc::WaterType, energy::NORMAL_SPEED, SpellKind};
use nethacked_data::{ItemKindId as K, RoleId};
use nethacked_dungeon::trace_beam_path;
use nethacked_i18n::Messages;
use nethacked_types::{Buc, Coord, Direction, ItemClass};
use rand::RngCore;

use super::equipment::resolve_item_def;
use crate::end::Killer;
use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

/// Lowercase, trim and drop a leading article from a wish query.
pub fn normalize_wish_name(query: &str) -> String {
    let lower = query.trim().to_lowercase();
    for article in ["a ", "an ", "the "] {
        if let Some(rest) = lower.strip_prefix(article) {
            return rest.trim().to_string();
        }
    }
    lower
}

impl SimulationWorld {
    /// Draws one C enchant roll from `self.rng` in the range of `draw`
    /// (`rn2(n)`: `0..n`, `rnd(n)`: `1..=n`); no draw yields 0.
    pub(crate) fn draw_enchant(&mut self, draw: nethacked_core::EnchantDraw) -> u32 {
        match draw {
            nethacked_core::EnchantDraw::None => 0,
            nethacked_core::EnchantDraw::Rn2(n) => self.rn2(n.max(1)),
            nethacked_core::EnchantDraw::Rnd(n) => self.rnd(n.max(1)),
        }
    }

    pub(crate) fn handle_dip(
        &mut self,
        item_index: usize,
        into_water: WaterType,
    ) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let carried = self.invent();
        if item_index < carried.len() {
            let item_id = carried[item_index];
            if self.arena.items.contains_key(item_id) {
                self.dip_into_water(item_id, into_water, &mut events);
                self.scheduler.hero_act(NORMAL_SPEED);
            }
        } else {
            events.push(GameEvent::LogMessage {
                text: "You don't have that item to dip.".into(),
            });
        }
        events
    }

    pub fn handle_rub(&mut self, item_index: usize) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let carried = self.invent();
        if item_index >= carried.len() {
            events.push(GameEvent::LogMessage {
                text: "You don't have that item to rub.".into(),
            });
            return events;
        }

        let item_id = carried[item_index];
        let item = self.arena.items.get(item_id).cloned();
        if let Some(item) = item {
            let kind = self.otyp_of(&item);
            let is_magic = kind == Some(K::MAGIC_LAMP);
            let is_oil = kind == Some(K::OIL_LAMP);

            if is_magic {
                events.extend(self.rub_magic_lamp(item_id, item.buc));
            } else if is_oil {
                events.push(GameEvent::LogMessage {
                    text: nethacked_i18n::Messages::lamp_smoke(self.locale).into(),
                });
                self.scheduler.hero_act(NORMAL_SPEED);
            } else {
                self.rub_in_vain(item_id, &mut events);
            }
        }

        events
    }

    pub fn handle_dip_potion(&mut self, reagent_idx: usize, target_idx: usize) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let carried = self.invent();
        if reagent_idx < carried.len() && target_idx < carried.len() && reagent_idx != target_idx {
            let reagent_id = carried[reagent_idx];
            let target_id = carried[target_idx];
            let (reagent, target) = (self.otyp(reagent_id), self.otyp(target_id));

            if self.arena.items.get(reagent_id).is_some()
                && self.arena.items.get(target_id).is_some()
            {
                if let Some(result) = nethacked_data::mix_alchemy(reagent, target)
                    .and_then(|kind| self.ruleset.item_by_id(kind))
                    .map(|def| def.name.clone())
                {
                    self.potions_mix(target_id, reagent_id, &result, &mut events);
                    self.scheduler.hero_act(NORMAL_SPEED);
                } else {
                    say(&mut events, Messages::interesting(self.locale));
                }
            }
        } else {
            events.push(GameEvent::LogMessage {
                text: "Invalid items to mix.".into(),
            });
        }
        events
    }

    pub(crate) fn handle_quaff(&mut self, idx: usize) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let carried = self.invent();
        if idx < carried.len() {
            let item_id = carried[idx];
            let item = self.arena.items.get(item_id).cloned();
            if let Some(item) = item {
                if item.class == ItemClass::Potion {
                    self.useup(item_id); // C potion.c dodrink
                    let kind = self.otyp_of(&item);
                    // The old Rust law: every healing potion gives 10 HP (C potion.c
                    // peffect_healing, extra_healing and full_healing are not ported)
                    if matches!(
                        kind,
                        Some(K::POT_HEALING | K::POT_EXTRA_HEALING | K::POT_FULL_HEALING)
                    ) {
                        if let Some(p) = self.arena.actors.get_mut(self.player_id) {
                            p.hp = (p.hp + 10).min(p.max_hp);
                        }
                        events.push(GameEvent::LogMessage {
                            text: "You quaff the potion. You feel much better!".into(),
                        });
                    } else if kind == Some(K::POT_POLYMORPH) {
                        // Apply polymorph to self. Save the current (actor)
                        // HP as the base form first: it is restored on
                        // rehumanize (C polymon sets only u.mh, polyself.c:872).
                        if let Some(p) = self.arena.actors.get(self.player_id) {
                            if self.hero.polymorph.is_none() {
                                Self::sync_hero_form_from_actor(&mut self.hero, p);
                            }
                        }
                        self.hero.polymorph = Some(nethacked_types::PolymorphForm {
                            monster_id: 1, // Dummy id
                            hp: 20,
                            max_hp: 20,
                            duration: 100,
                        });
                        if let Some(p) = self.arena.actors.get_mut(self.player_id) {
                            p.hp = 20;
                            p.max_hp = 20;
                        }
                        events.push(GameEvent::LogMessage {
                            text: "You feel a change coming over you... you polymorph!".into(),
                        });
                    } else if kind == Some(K::POT_ACID) {
                        self.peffect_acid(item.buc, &mut events);
                    } else {
                        self.dopotion(&item, &mut events);
                    }
                    self.scheduler.hero_act(NORMAL_SPEED);
                } else {
                    events.push(GameEvent::LogMessage {
                        text: self.silly_thing("drink", item_id),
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

    /// The genocided monsters leave the current floor.
    fn wipe_genocided_from_floor(&mut self) {
        let mut to_remove = Vec::new();
        for (aid, actor) in self.arena.actors.iter() {
            if !actor.is_player && self.actor_is_genocided(&actor.name) {
                to_remove.push(aid);
            }
        }
        for aid in to_remove {
            self.remove_actor_dropping_items(aid);
        }
    }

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
                                let summon_count =
                                    nethacked_core::genocide::cursed_genocide_summon_count();
                                let player_c = self
                                    .arena
                                    .actors
                                    .get(self.player_id)
                                    .map(|p| p.coord)
                                    .unwrap_or(Coord::new_unchecked(1, 1));
                                for _ in 0..summon_count {
                                    let spawn_c = player_c
                                        .neighbors()
                                        .into_iter()
                                        .find(|&c| {
                                            self.level.is_passable(c) && self.actor_at(c).is_none()
                                        })
                                        .unwrap_or(player_c);
                                    if let Some(mut mon) =
                                        self.ruleset.create_monster_record_by_id_with_context(
                                            nethacked_data::MonsterSpeciesId::GOBLIN,
                                            spawn_c,
                                            self.monster_spawn_context(),
                                            &mut self.rng,
                                        )
                                    {
                                        mon.name = "hostile goblin".into();
                                        mon.is_peaceful = false;
                                        if let Some(def) = self
                                            .ruleset
                                            .monster_by_id(nethacked_data::MonsterSpeciesId::GOBLIN)
                                        {
                                            self.set_monster_malign(&mut mon, def);
                                        }
                                        self.arena.spawn_actor(mon);
                                    }
                                }
                                events.push(GameEvent::LogMessage {
                                    text:
                                        "You read the cursed scroll of genocide. Monsters appear!"
                                            .into(),
                                });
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

    pub(crate) fn handle_cast(&mut self, spell_index: usize, dir: Direction) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let Some(player) = self.arena.actors.get(self.player_id).cloned() else {
            return events;
        };

        if spell_index < self.known_spells.len() {
            let (spell, _) = self.known_spells[spell_index];
            let cost = nethacked_core::magic::mana_cost(spell);
            if self.player_pw < cost {
                events.push(GameEvent::LogMessage {
                    text: format!(
                        "You don't have enough mana! Requires {} Pw, you have {}.",
                        cost, self.player_pw
                    ),
                });
            } else {
                self.player_pw -= cost;
                match spell {
                    SpellKind::ForceBolt | SpellKind::MagicMissile => {
                        let path = trace_beam_path(&self.level, player.coord, dir, 6);
                        events.push(GameEvent::BeamPropagated { path: path.clone() });
                        let spell_damage = if spell == SpellKind::ForceBolt {
                            18
                        } else {
                            14
                        };
                        for coord in path {
                            if let Some(target_id) = self.actor_at(coord) {
                                if target_id != self.player_id {
                                    if let Some(target) = self.arena.actors.get_mut(target_id) {
                                        target.hp = target.hp.saturating_sub(spell_damage);
                                        if target.hp == 0 {
                                            target.is_dead = true;
                                        }
                                        events.push(GameEvent::AttackLanded {
                                            attacker: self.player_id,
                                            target: target_id,
                                            damage: spell_damage,
                                            lethal: target.is_dead,
                                        });
                                    }
                                    if self.arena.actors.get(target_id).is_some_and(|t| t.is_dead) {
                                        self.on_actor_killed(
                                            self.player_id,
                                            target_id,
                                            &mut events,
                                        );
                                    }
                                    // C bhitm (zap.c:552-554, force bolt) and buzz
                                    // (zap.c:4948, magic missile): a surviving
                                    // target is woken with `wakeup(mon, TRUE)`.
                                    if self.arena.actors.get(target_id).is_some_and(|t| !t.is_dead)
                                    {
                                        self.setmangry(target_id, &mut events);
                                    }
                                    break;
                                }
                            }
                        }
                        events.push(GameEvent::LogMessage {
                            text: format!("You cast {spell:?}!"),
                        });
                    }
                    SpellKind::CureLightWounds => {
                        if let Some(p) = self.arena.actors.get_mut(self.player_id) {
                            p.hp = (p.hp + 12).min(p.max_hp);
                        }
                        events.push(GameEvent::LogMessage {
                            text: "You cast Cure Light Wounds! Your wounds close.".into(),
                        });
                    }
                    SpellKind::ExtraHealing => {
                        if let Some(p) = self.arena.actors.get_mut(self.player_id) {
                            p.hp = (p.hp + 30).min(p.max_hp);
                        }
                        events.push(GameEvent::LogMessage {
                            text: "You cast Extra Healing! Divine vitality surges through you."
                                .into(),
                        });
                    }
                }
                self.scheduler.hero_act(NORMAL_SPEED);
            }
        } else {
            events.push(GameEvent::LogMessage {
                text: "You do not know that spell.".into(),
            });
        }
        events
    }

    pub(crate) fn handle_zap_wand(&mut self, dir: Direction, energy: u32) -> Vec<GameEvent> {
        super::wand_legacy::zap(self, super::wand::Selection::First, dir, energy)
    }

    pub(crate) fn handle_zap_selected_wand(
        &mut self,
        item_index: u32,
        expected_item: Option<ItemId>,
        dir: Direction,
        energy: u32,
    ) -> Vec<GameEvent> {
        super::wand_legacy::zap(
            self,
            super::wand::Selection::Selected {
                index: item_index,
                expected: expected_item,
            },
            dir,
            energy,
        )
    }
}

/// C `otyp == FAKE_AMULET_OF_YENDOR`, the plastic imitation.
pub fn is_fake_amulet(item: &nethacked_arena::ItemRecord) -> bool {
    matches!(&item.definition,
        Some(nethacked_types::ItemDefinition::Vanilla(symbol)) if symbol == K::FAKE_AMULET_OF_YENDOR.c_name())
}

/// True only for the genuine Amulet of Yendor (not the wished-for plastic imitation).
pub fn is_real_amulet(item: &nethacked_arena::ItemRecord) -> bool {
    // C `otyp == AMULET_OF_YENDOR`; the plastic one is FAKE_AMULET_OF_YENDOR
    matches!(&item.definition,
        Some(nethacked_types::ItemDefinition::Vanilla(symbol)) if symbol == K::AMULET_OF_YENDOR.c_name())
}
