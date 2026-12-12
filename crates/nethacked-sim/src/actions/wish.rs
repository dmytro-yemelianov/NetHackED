//! The wish (zap.c `makewish`) and who grants it: the wand of wishing and the
//! djinni of a magic lamp (potion.c `djinni_from_bottle`). C asks in the
//! middle of the command; here the question waits in
//! [`PendingQuestion::Wish`], and the answer goes on from there.

use std::sync::Arc;

use nethacked_arena::{ActorId, ItemId};
use nethacked_core::energy::NORMAL_SPEED;
use nethacked_core::Reply;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M};
use nethacked_i18n::Messages;
use nethacked_types::{Buc, Direction, Tile};

use super::{wand::Selection, wand_legacy};
use crate::events::GameEvent;
use crate::question::{PendingQuestion, WishGiver};
use crate::wish::{mungspaces, Wished};
use crate::world::{say, SimulationWorld};

/// C `MAXWISHTRY` (zap.c).
const MAXWISHTRY: u8 = 5;

impl SimulationWorld {
    /// C `makewish`: the hero may wish for an object. The question is asked
    /// and the hero's time is not spent yet: [`Self::answer_wish`] spends it
    /// once the wish is made, and does what `giver` still does then.
    // C: zap.c makewish
    pub fn makewish(&mut self, giver: WishGiver, events: &mut Vec<GameEvent>) {
        say(events, Messages::may_wish(self.locale));
        self.ask_wish(0, giver);
    }

    /// Not modelled: `resume_wish`, for a terminal that is gone, and the menu
    /// of earlier wishes (debug mode).
    // C: zap.c makewish
    fn ask_wish(&mut self, tries: u8, giver: WishGiver) {
        self.pending = Some(PendingQuestion::Wish {
            tries,
            prompt: Messages::what_wish(tries > 0, self.locale).into(),
            giver,
        });
    }

    /// The answer to the wish's question: Escape is an empty line, which is a
    /// wish for anything. An answer of another kind asks again.
    pub(crate) fn answer_wish(&mut self, reply: Reply) -> Vec<GameEvent> {
        match reply {
            Reply::Text(line) => self.wish_for(&line, false),
            Reply::Quit => self.wish_for("", false),
            Reply::Yes | Reply::No | Reply::Picks(_) => {
                let mut events = Vec::new();
                if let Some(view) = self.pending_question() {
                    say(&mut events, &view.text);
                }
                events
            }
        }
    }

    /// One turn of `makewish`'s loop, with the line the player typed.
    /// `wizard` is C's debug mode, where a wish has no limits: the replay of
    /// a trace has it and the game never does. Not modelled: the livelog and
    /// the history of wishes (`livelog_printf`, `wish_history_add`, M8).
    // C: zap.c makewish
    pub fn wish_for(&mut self, line: &str, wizard: bool) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let Some(PendingQuestion::Wish { tries, giver, .. }) = self.pending else {
            return events;
        };
        let locale = self.locale;
        if mungspaces(line.bytes()).eq_ignore_ascii_case(b"help") {
            for line in Messages::wish_help(MAXWISHTRY - tries, self.conducts.wishless, locale) {
                say(&mut events, &line);
            }
            return events; // the question stays, and this was no try
        }
        self.pending = None;
        let mut wished = self.readobjnam(Some(line), wizard);
        if wished == Wished::NoMatch {
            say(&mut events, Messages::nothing_fits(locale));
            if tries + 1 < MAXWISHTRY {
                self.ask_wish(tries + 1, giver);
                return events;
            }
            say(&mut events, Messages::enough_tries(locale));
            wished = self.readobjnam(None, wizard);
        }
        if let Wished::Object(otmp) = wished {
            self.grant_wish(otmp, &mut events);
        }
        self.wish_is_over(giver, &mut events);
        events
    }

    /// The end of `makewish`: the wish counts, the hero holds the object if
    /// she can, and the gods take notice. Not modelled: the origin of an
    /// artifact (`artifact_origin`, M7).
    // C: zap.c makewish
    fn grant_wish(&mut self, otmp: ItemId, events: &mut Vec<GameEvent>) {
        nethacked_core::conducts::record_wish(&mut self.conducts);
        let deadly = !self.u_safe_from_fatal_corpse(otmp);
        if deadly {
            self.arena.items[otmp].obj.wishedfor = true;
        }
        // not modelled: "slip" and "out of your reach", on the air level, in
        // the water (M6) and inside a monster (M5)
        let away = self.no_floor_here();
        let verb = Messages::wish_falls_verb(away, deadly, self.locale);
        let it = self.aobjnam_observe(otmp, Some(verb));
        let oops = Messages::wish_falls(&it, away, deadly, self.locale);
        self.hold_another_object(otmp, Some(oops), None, events);
        let notice = self.rn1(100, 50);
        self.divine_state.prayer_timeout += notice as u32;
    }

    /// C's `levl[u.ux][u.uy].typ < IRONBARS || >= ICE`: rock, water, lava,
    /// ice or a drawbridge, where what falls does not stay with the hero.
    // C: zap.c makewish
    fn no_floor_here(&self) -> bool {
        matches!(
            self.level.get_tile(self.hero_coord()),
            Tile::Stone
                | Tile::Wall { .. }
                | Tile::SecretDoor { .. }
                | Tile::Drawbridge { .. }
                | Tile::Moat
                | Tile::Pool { .. }
                | Tile::Lava
        )
    }

    /// What C does after `makewish` returns, and the time of the command.
    fn wish_is_over(&mut self, giver: WishGiver, events: &mut Vec<GameEvent>) {
        match giver {
            WishGiver::Other => {}
            WishGiver::Wand(wand) => {
                self.zapnodir_learns(wand);
                wand_legacy::turn_to_dust(self, wand, events);
            }
            WishGiver::Lamp => self.makeknown(K::MAGIC_LAMP),
        }
        self.scheduler.hero_act(NORMAL_SPEED);
    }

    /// The zap of a wand of wishing, its charge spent: a hero out of luck
    /// gets no wish and learns nothing.
    // C: zap.c zapnodir
    pub(super) fn zap_wishing(&mut self, wand: ItemId, events: &mut Vec<GameEvent>) {
        if self.player_luck + (self.rn2(5) as i32) < 0 {
            say(events, Messages::unfortunately_nothing(self.locale));
            wand_legacy::turn_to_dust(self, wand, events);
            self.scheduler.hero_act(NORMAL_SPEED);
            return;
        }
        self.makewish(WishGiver::Wand(wand), events);
    }

    /// The `wish` text action: zaps the hero's wand of wishing and answers the
    /// first question with `wish`.
    pub(crate) fn handle_wish(&mut self, wish: String) -> Vec<GameEvent> {
        let is_wishing = |id: &ItemId| self.otyp(*id) == Some(K::WAN_WISHING);
        let Some(index) = self.invent().iter().position(is_wishing) else {
            let mut events = Vec::new();
            say(&mut events, Messages::no_means_of_wishing(self.locale));
            return events;
        };
        let wand = Selection::Selected {
            index: index as u32,
            expected: None,
        };
        let mut events = wand_legacy::zap(self, wand, Direction::None, 0);
        if matches!(self.pending, Some(PendingQuestion::Wish { .. })) {
            events.extend(self.answer_wish(Reply::Text(wish)));
        }
        events
    }

    /// The magic lamp's part of C's `dorub`: one time in three the djinni
    /// comes out, else smoke or nothing. `_buc` is the lamp's, which the
    /// djinni reads himself. Not modelled: wielding the lamp first and a
    /// shop's fee (`wield_tool`, `check_unpaid_usage`, M5), and a lit lamp
    /// that burns on as oil (`begin_burn`, M7).
    pub(super) fn rub_magic_lamp(&mut self, lamp: ItemId, _buc: Buc) -> Vec<GameEvent> {
        let mut events = Vec::new();
        if self.arena.items[lamp].enchantment > 0 && self.rn2(3) == 0 {
            // the lamp changes first: the djinni may be the end of the hero
            self.set_otyp(lamp, K::OIL_LAMP);
            let fuel = self.rn1(500, 1000);
            let item = &mut self.arena.items[lamp];
            item.enchantment = 0;
            item.obj.age = fuel.into();
            self.djinni_from_bottle(lamp, WishGiver::Lamp, &mut events);
            if self.pending.is_none() {
                self.wish_is_over(WishGiver::Lamp, &mut events);
            }
            return events;
        }
        let line = if self.rn2(2) != 0 {
            Messages::puff_of_smoke(self.blind(), self.locale)
        } else {
            Messages::rub_nothing_happens(self.locale)
        };
        say(&mut events, line);
        self.scheduler.hero_act(NORMAL_SPEED);
        events
    }

    /// C `djinni_from_bottle(obj)`: a djinni comes out of the lamp `obj` and
    /// grants a wish, is peaceful, leaves or attacks, by a draw and by the
    /// lamp's curse. A wish leaves its question pending, for `giver`. Not
    /// modelled: a hallucinating hero's name for him (`a_monnam`, M7).
    // C: potion.c djinni_from_bottle
    pub(crate) fn djinni_from_bottle(
        &mut self,
        obj: ItemId,
        giver: WishGiver,
        events: &mut Vec<GameEvent>,
    ) {
        let locale = self.locale;
        let Some(djinni) = self.makemon_by_hero(M::DJINNI) else {
            say(events, Messages::bottle_is_empty(locale));
            return;
        };
        // he may have found no place in her sight
        let seen = self.compute_perception().1.contains(&djinni);
        for line in Messages::djinni_emerges(self.blind(), seen, locale) {
            say(events, line);
        }
        let chance = match (self.rn2(5), self.arena.items[obj].buc) {
            (4, Buc::Blessed) => self.rnd(4),
            (_, Buc::Blessed) => 0,
            (0, Buc::Cursed) => self.rn2(4),
            (_, Buc::Cursed) => 4,
            (chance, Buc::Uncursed) => chance,
        };
        // 0,1,2,3,4:  b=80%,5,5,5,5; nc=20%,20,20,20,20; c=5%,5,5,5,80
        say(events, Messages::djinni_says(chance, locale));
        match chance {
            0 => {
                // C mongrantswish: he goes first, for the wish may be fatal
                self.arena.destroy_actor(djinni);
                self.makewish(giver, events);
            }
            // not modelled: tamedog (M7), so the grateful one is peaceful
            1 | 2 => self.set_djinni_peace(djinni, true),
            3 => {
                if seen {
                    say(events, Messages::djinni_vanishes(locale));
                }
                self.arena.destroy_actor(djinni);
            }
            _ => self.set_djinni_peace(djinni, false),
        }
    }

    /// C `mtmp->mpeaceful = peaceful; set_malign(mtmp)`.
    fn set_djinni_peace(&mut self, djinni: ActorId, peaceful: bool) {
        let rules = Arc::clone(&self.ruleset);
        let Some(def) = rules.monster_by_id(M::DJINNI) else {
            return;
        };
        let mut rec = self.arena.actors[djinni].clone();
        rec.is_peaceful = peaceful;
        self.set_monster_malign(&mut rec, def);
        self.arena.actors[djinni] = rec;
    }
}
