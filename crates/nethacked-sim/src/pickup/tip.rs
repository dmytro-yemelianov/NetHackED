//! `#tip` (C pickup.c `dotip`): which container the hero tips out, and where
//! to. What comes out of it is in `tip_out.rs`.

use nethacked_arena::ItemId;
use nethacked_core::energy::NORMAL_SPEED;
use nethacked_core::Reply;
use nethacked_data::ItemKindId as K;
use nethacked_i18n::objnam::{ansimpleoname, doname};
use nethacked_i18n::{Messages, SpillEnd, Spillage};
use nethacked_types::ItemClass;

use crate::events::GameEvent;
use crate::identify::is_container;
use crate::question::{PendingQuestion, QuestionRow, TipQuestion, TipStage};
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `dotip()`; with `m` before it (`menu_requested`) what lies underfoot
    /// is passed over.
    // C: pickup.c dotip, container_at
    pub(crate) fn dotip(&mut self, menu_requested: bool, events: &mut Vec<GameEvent>) {
        let here = self.hero_coord();
        let mut boxes = self.arena.items_at_floor(here);
        boxes.retain(|&o| self.otyp(o).is_some_and(is_container));
        if !boxes.is_empty() && !menu_requested {
            let line = Messages::cannot_tip_loaded(boxes.len() > 1, self.locale);
            if !self.check_capacity_saying(line, events) && self.able_to_loot(here, false, events) {
                return match boxes[..] {
                    [only] => self.ask_tip_here(only),
                    _ => self.ask_tip_which(boxes),
                };
            }
        }
        self.ask_tip_what();
    }

    fn ask_tip(
        &mut self,
        prompt: String,
        stage: TipStage,
        rows: Vec<QuestionRow>,
        heads: Vec<(usize, String)>,
    ) {
        self.pending = Some(PendingQuestion::Tip(TipQuestion {
            prompt,
            stage,
            rows,
            heads,
        }));
    }

    // C: pickup.c dotip
    fn ask_tip_here(&mut self, cobj: ItemId) {
        let [before, after] = Messages::tip_it_question(self.locale);
        let alt = Some(&ansimpleoname as _);
        let prompt = self.safe_qbuf_observe(before, after, cobj, &doname, alt, "container");
        self.ask_tip(prompt, TipStage::Here(cobj), Vec::new(), Vec::new());
    }

    // C: pickup.c choose_tip_container_menu
    fn ask_tip_which(&mut self, boxes: Vec<ItemId>) {
        let letters = (b'a'..=b'z').chain(b'A'..=b'Z').cycle().map(char::from);
        let named = boxes.iter().zip(letters.clone());
        let mut rows: Vec<_> = named
            .map(|(&item, letter)| QuestionRow {
                item,
                letter,
                text: self.doname_observe(item),
            })
            .collect();
        // no headings but the blank line before what she carries
        let heads = vec![(rows.len(), String::new())];
        if !self.invent().is_empty() {
            // 'i' unless there are so many containers that it is in use
            let letter = match rows.len() {
                0..=8 => 'i',
                n => letters.clone().nth(n).unwrap_or('i'),
            };
            rows.push(QuestionRow {
                item: ItemId::default(),
                letter,
                text: Messages::tip_carried(self.locale).into(),
            });
        }
        let prompt = Messages::tip_which(self.locale).into();
        self.ask_tip(prompt, TipStage::Which(boxes), rows, heads);
    }

    /// `getobj("tip", tip_ok, GETOBJ_PROMPT)`: all of the pack.
    // C: pickup.c dotip
    fn ask_tip_what(&mut self) {
        let rows = self.invent().into_iter().map(|item| QuestionRow {
            item,
            letter: self.inv_letter(item),
            text: self.doname_observe(item),
        });
        let rows = rows.collect();
        let prompt = Messages::tip_what(self.locale).into();
        self.ask_tip(prompt, TipStage::What, rows, Vec::new());
    }

    /// `tipcontainer_gettarget`: the floor, or a container she carries.
    // C: pickup.c tipcontainer_gettarget
    pub(super) fn ask_tip_into(&mut self, bx: ItemId, events: &mut Vec<GameEvent>) {
        let mut rows = vec![QuestionRow {
            item: ItemId::default(),
            letter: '-',
            text: Messages::on_the_floor(self.locale).into(),
        }];
        let mut heads = vec![(1, String::new())];
        let mut hands = None;
        for item in self.invent() {
            let tricks = self.otyp(item) == Some(K::BAG_OF_TRICKS);
            let known =
                tricks && self.arena.items[item].obj.dknown && self.oc_name_known(K::BAG_OF_TRICKS);
            if item == bx || known || !self.otyp(item).is_some_and(is_container) {
                continue;
            }
            // tipping into a container takes free hands, which may be told
            let hands = *hands.get_or_insert_with(|| self.u_handsy(events));
            let text = self.doname_observe(item);
            let record = &self.arena.items[item];
            if !hands || (record.locked && record.obj.lknown) {
                heads.push((rows.len(), format!("    {text}")));
                continue;
            }
            rows.push(QuestionRow {
                item,
                letter: self.inv_letter(item),
                text,
            });
        }
        let prompt = Messages::where_to_tip(&self.doname_observe(bx), self.locale);
        self.ask_tip(prompt, TipStage::Into(bx), rows, heads);
    }

    /// The answer to [`PendingQuestion::Tip`].
    // C: pickup.c dotip, choose_tip_container_menu, tipcontainer
    pub(crate) fn answer_tip(&mut self, reply: Reply) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let Some(PendingQuestion::Tip(q)) = self.pending.take() else {
            return events;
        };
        let row = match (&q.stage, reply) {
            (_, Reply::Quit) => None,
            (TipStage::Here(_), Reply::Yes) => Some(Some(0)),
            (TipStage::Here(_), Reply::No) => Some(None),
            (TipStage::Here(_), _) => {
                self.pending = Some(PendingQuestion::Tip(q));
                return events;
            }
            (_, Reply::Picks(picks)) if picks.iter().all(|(row, _)| *row < q.rows.len()) => {
                Some(picks.first().map(|(row, _)| *row))
            }
            _ => {
                // the menu takes no other answer
                say(&mut events, &q.prompt);
                self.pending = Some(PendingQuestion::Tip(q));
                return events;
            }
        };
        match (q.stage, row) {
            // C goes on from the floor's containers to the pack
            (TipStage::Here(_), Some(None)) => self.ask_tip_what(),
            (TipStage::Here(cobj), Some(Some(_))) => self.ask_tip_into(cobj, &mut events),
            (TipStage::Which(boxes), Some(row)) => match row.and_then(|r| boxes.get(r)) {
                Some(&cobj) => self.ask_tip_into(cobj, &mut events),
                None => self.ask_tip_what(),
            },
            (TipStage::What, Some(Some(row))) => self.tip_carried(q.rows[row].item, &mut events),
            (TipStage::Into(bx), picked) => {
                // an escape leaves it as it is, and takes the time all the same
                if let Some(row) = picked {
                    let target = row.filter(|r| *r > 0).map(|r| q.rows[r].item);
                    self.tipcontainer(bx, target, &mut events);
                }
                self.tip_took_time();
            }
            (TipStage::Here(_) | TipStage::Which(_) | TipStage::What, _) => {}
        }
        events
    }

    fn tip_took_time(&mut self) {
        if self.ending.game.is_none() {
            self.scheduler.hero_act(NORMAL_SPEED);
        }
    }

    /// `dotip` of `cobj`, which the hero carries.
    // not modelled: tiphat, the hero's helmet doffed at someone (M7)
    // C: pickup.c dotip
    fn tip_carried(&mut self, cobj: ItemId, events: &mut Vec<GameEvent>) {
        let otyp = self.otyp(cobj);
        if otyp.is_some_and(is_container) || otyp == Some(K::HORN_OF_PLENTY) {
            return self.ask_tip_into(cobj, events);
        }
        let loc = self.locale;
        if let Some(what) = self.spillage(cobj) {
            let here = self.hero_coord();
            let end = if self.is_pool(here) {
                SpillEnd::Dissipates
            } else if self.level.get_tile(here).is_lava() {
                SpillEnd::BurnsAway
            } else {
                SpillEnd::Stays
            };
            let line = Messages::some_spills(what, self.surface(here), end, loc);
            say(events, &line);
            // the shop's line comes after the spill's
            if what == Spillage::Grease {
                self.consume_obj_charge(cobj, true, events);
            }
            return self.tip_took_time();
        }
        // anything not covered yet
        if self.arena.items[cobj].class == ItemClass::Potion {
            let (name, plural) = (self.xname_observe(cobj), self.is_plural(cobj));
            say(events, &Messages::securely_sealed(&name, plural, loc));
        } else if Some(cobj) == self.worn.uarmh {
            say(events, Messages::not_yet(loc));
        } else if otyp == Some(K::STATUE) {
            say(events, Messages::nothing_interesting_happens(loc));
        } else {
            say(events, Messages::nothing_happens(loc));
        }
    }

    // C: pickup.c dotip
    fn spillage(&self, cobj: ItemId) -> Option<Spillage> {
        let item = &self.arena.items[cobj];
        let lit = item.obj.lamplit;
        match self.otyp(cobj) {
            Some(K::TALLOW_CANDLE | K::WAX_CANDLE) if lit => Some(Spillage::Wax),
            Some(K::POT_OIL) if lit => Some(Spillage::Oil),
            Some(K::OIL_LAMP) if item.obj.age != 0 => Some(Spillage::Oil),
            Some(K::MAGIC_LAMP) if item.enchantment != 0 => Some(Spillage::Oil),
            Some(K::CAN_OF_GREASE) if item.enchantment > 0 => Some(Spillage::Grease),
            Some(K::FOOD_RATION | K::CRAM_RATION | K::LEMBAS_WAFER) => Some(Spillage::Crumbs),
            _ if item.class == ItemClass::Venom => Some(Spillage::Venom),
            _ => None,
        }
    }
}
