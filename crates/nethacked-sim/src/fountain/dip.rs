//! A dip into a fountain (fountain.c `dipfountain`, `wash_hands`).

use std::sync::Arc;

use nethacked_arena::ItemId;
use nethacked_data::{ItemKindId as K, Prop, WornMask};
use nethacked_i18n::{makeplural, DipLine as Line, Messages, MonHand};
use nethacked_types::{Alignment, Buc, Tile};

use crate::events::GameEvent;
use crate::mgear::species::mon_hand;
use crate::terrain::damage::{ER_DESTROYED, ER_GREASED, ER_NOTHING};
use crate::terrain::dunlevs_in_dungeon;
use crate::trap::parts::Part;
use crate::world::{say, SimulationWorld};
use crate::Attr;

impl SimulationWorld {
    /// C `dipfountain(obj)`: `obj` goes into the fountain the hero stands
    /// on; `None` is C's `&hands_obj`, her hands.
    // C: fountain.c dipfountain
    pub(crate) fn dipfountain(&mut self, obj: Option<ItemId>, events: &mut Vec<GameEvent>) {
        if self.levitation() {
            self.floating_above("fountain", events);
            return;
        }
        if let Some(sword) = obj.filter(|obj| self.lady_acts(*obj)) {
            self.lady_of_the_lake(sword, events);
            return;
        }
        let er = match obj.filter(|obj| self.worn.uarmg != Some(*obj)) {
            None => self.wash_hands(events),
            obj => self.water_damage(obj, None, true, events),
        };
        if er == ER_DESTROYED || (er != ER_NOTHING && self.rn2(2) == 0) {
            return; // no further effect
        }
        self.dip_fate(obj, er, events);
        let here = self.hero_coord();
        self.dryup(here, true, events);
    }

    /// Whether a long sword brings the Lady of the Lake, who gives Excalibur
    /// once.
    // C: part of `dipfountain` (fountain.c)
    fn lady_acts(&mut self, obj: ItemId) -> bool {
        if self.otyp(obj) != Some(K::LONG_SWORD) || self.hero_level() < 5 {
            return false;
        }
        let odds = if self.role_named("Knight") { 6 } else { 30 };
        // once upon a time it was possible to poly N daggers into N swords
        if self.rn2(odds) != 0 {
            return false;
        }
        let o = &self.arena.items[obj];
        if o.quantity != 1 || o.artifact_id.is_some() {
            return false;
        }
        self.register_existing_artifacts();
        !self.arena.artifact_history.contains("ART_EXCALIBUR")
    }

    /// The Lady of the Lake blesses the sword of a lawful hero, or curses it.
    // not modelled: the livelog of the gift and of its denial (M8)
    // C: part of `dipfountain` (fountain.c)
    fn lady_of_the_lake(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        let lawful = self.hero_alignment() == Alignment::Lawful;
        if lawful {
            // Be *REAL* nice
            say(events, Line::HandReaches.text(self.locale));
            say(events, Line::HandRetreats.text(self.locale));
            let rules = Arc::clone(&self.ruleset);
            let excalibur = rules.artifacts.iter().find(|a| a.id == "ART_EXCALIBUR");
            if let Some(a) = excalibur {
                let history = &mut self.arena.artifact_history;
                rules.christen_artifact(&mut self.arena.items[obj], a, history);
            }
            // oname: can't dual-wield with artifact as secondary weapon
            if self.uswapwep() == Some(obj) {
                self.untwoweapon(events);
            }
            if self.uwep() == Some(obj) {
                let mut worn = self.worn_parts();
                worn.set_artifact_intrinsic(obj, true, WornMask::W_WEP);
            }
            // if obj is owned by a shop, increase your bill
            if self.arena.items[obj].obj.unpaid {
                self.alter_cost(obj, 0);
            }
            // not modelled: discover_artifact(ART_EXCALIBUR), the list of the
            // artifacts she knows (M7)
            self.bless(obj);
            let o = &mut self.arena.items[obj];
            (o.erosion, o.obj.oeroded2) = (0, 0);
            o.proofed = true;
        } else {
            // Ha!  Trying to cheat her.
            say(events, Line::FreezingMist.text(self.locale));
            say(events, Line::FountainDisappears.text(self.locale));
            self.curse(obj);
            if self.arena.items[obj].enchantment > -6 && self.rn2(3) == 0 {
                self.arena.items[obj].enchantment -= 1;
            }
            self.arena.items[obj].proofed = false;
        }
        self.exercise(Attr::Wis, lawful, events);
        let here = self.hero_coord();
        self.set_levltyp(here, Tile::Room);
        if self.in_town(here) {
            self.angry_guards(false, events);
        }
    }

    /// What the fountain does once `obj` is wet; `er` tells how it took it.
    // C: part of `dipfountain` (fountain.c)
    fn dip_fate(&mut self, obj: Option<ItemId>, er: i32, events: &mut Vec<GameEvent>) {
        let loc = self.locale;
        let buc = obj.map(|obj| self.arena.items[obj].buc);
        match self.rnd(30) {
            16 => {
                if let Some(obj) = obj.filter(|_| buc != Some(Buc::Cursed)) {
                    self.curse(obj); // coins stay as they are
                }
            }
            17..=20 => match obj.filter(|_| buc == Some(Buc::Cursed)) {
                Some(obj) => {
                    if !self.blind() {
                        say(events, Line::Glows.text(loc));
                    }
                    self.uncurse(obj);
                }
                None => say(events, Line::Loss.text(loc)),
            },
            21 => self.dowaterdemon(events),
            22 => self.dowaternymph(events),
            23 => self.dowatersnakes(events),
            24 if !self.fountain_is_looted() => self.dofindgem(events),
            24 | 25 => self.dogushforth(0, events),
            26 => {
                let arm = self.body_part(self.player_id, Part::Arm);
                say(events, &Messages::tingling_runs_up(arm, loc));
            }
            27 => say(events, Line::Chill.text(loc)),
            28 => self.urge_to_bathe(events),
            29 => self.coins_in_fountain(events),
            _ if er == ER_NOTHING => say(events, Line::Nothing.text(loc)),
            _ => {}
        }
    }

    /// Some of the hero's gold is lost in the fountain.
    // C: part of `dipfountain` (fountain.c)
    fn urge_to_bathe(&mut self, events: &mut Vec<GameEvent>) {
        say(events, Line::Bath.text(self.locale));
        let money = self.player_gold;
        if money > 10 {
            // Might get rounded up as fountains don't pay change; a gold
            // piece is the only coin
            let loss = self.somegold(money) / 10;
            self.player_gold -= loss.min(money);
            say(events, Line::LostGold.text(self.locale));
            self.set_fountain_looted(false);
            self.exercise(Attr::Wis, false, events);
        }
    }

    /// Coins on the bottom: the more the closer she is to the surface.
    // C: part of `dipfountain` (fountain.c)
    fn coins_in_fountain(&mut self, events: &mut Vec<GameEvent>) {
        if self.fountain_is_looted() {
            return;
        }
        self.set_fountain_looted(true);
        let below = dunlevs_in_dungeon(self.current_branch) - self.dunlev();
        let amount = self.rnd((below as u32 + 1) * 2) + 5;
        let here = self.hero_coord();
        self.mkgold(amount, here);
        if !self.blind() {
            say(events, Line::Coins.text(self.locale));
        }
        self.exercise(Attr::Wis, true, events);
    }

    /// C `fingers_or_gloves(TRUE)`: "gloves" or "gauntlets", else "fingers".
    // C: do_wear.c fingers_or_gloves
    pub(super) fn fingers_or_gloves(&self) -> String {
        match self.worn.uarmg {
            Some(uarmg) => self.gloves_simple_name(Some(uarmg)).into(),
            None => makeplural(self.body_part(self.player_id, Part::Finger)),
        }
    }

    /// C `wash_hands()`: dipping `-` in a fountain, a pool or a sink. What
    /// became of her gloves.
    // C: fountain.c wash_hands
    pub(crate) fn wash_hands(&mut self, events: &mut Vec<GameEvent>) -> i32 {
        let hand = self.youmonst_data().map_or(MonHand::Hand, mon_hand);
        let (uarmg, was_glib) = (self.worn.uarmg, self.glib());
        let line = Messages::you_wash_hands(uarmg.is_some(), hand, self.locale);
        say(events, &line);
        if was_glib {
            self.set_itimeout(Prop::Glib, 0);
            let line = Messages::slippery(&self.fingers_or_gloves(), false, self.locale);
            say(events, &line);
        }
        let res = self.water_damage(uarmg, None, true, events);
        // not what ER_GREASED is for, but dipfountain only asks whether it is
        // ER_DESTROYED or ER_NOTHING, so it works
        if was_glib && res == ER_NOTHING {
            return ER_GREASED;
        }
        res
    }
}
