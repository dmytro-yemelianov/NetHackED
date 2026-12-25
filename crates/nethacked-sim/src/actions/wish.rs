//! The wish (zap.c `makewish`) and who grants it: the wand of wishing and the
//! djinni of a magic lamp (potion.c `djinni_from_bottle`). C asks in the
//! middle of the command; here the question waits in
//! [`PendingQuestion::Wish`], and the answer goes on from there.

use crate::weapon::is_pole;
use nethacked_arena::{ActorId, ItemId};
use nethacked_core::energy::NORMAL_SPEED;
use nethacked_core::{ActionAst, Reply};
use nethacked_data::mondata::nohands;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M};
use nethacked_i18n::{grammar::makeplural, Messages};
use nethacked_types::{Buc, Direction, ItemClass};
use nethacked_types::{ONAME_KNOW_ARTI, ONAME_WISH};

use super::wand::Selection;
use crate::events::GameEvent;
use crate::mon_types::MmFlags;
use crate::question::{PendingQuestion, WishGiver, WishQuestion};
use crate::trap::parts::Part;
use crate::u_init::is_graystone;
use crate::wish::{mungspaces, Wished};
use crate::world::{say, SimulationWorld};

/// C `MAXWISHTRY` (zap.c).
const MAXWISHTRY: u8 = 5;

impl SimulationWorld {
    /// C `makewish`: the hero may wish for an object. The question is asked
    /// and the hero's time is not spent yet: `Self::answer_wish` spends it
    /// once the wish is made, and does what `giver` still does then.
    // C: zap.c makewish
    pub fn makewish(&mut self, giver: WishGiver, events: &mut Vec<GameEvent>) {
        say(events, Messages::may_wish(self.locale));
        self.ask_wish(0, giver);
    }

    /// One turn of `makewish`'s loop, with the line the player typed.
    /// `wizard` is C's debug mode, where a wish has no limits: the replay of
    /// a trace has it and the game never does. Not modelled: the livelog
    /// (`livelog_printf`, M8).
    // C: zap.c makewish
    pub fn wish_for(&mut self, line: &str, wizard: bool) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let Some(PendingQuestion::Wish(WishQuestion { tries, .. })) = self.pending else {
            return events;
        };
        let locale = self.locale;
        if mungspaces(line.bytes()).eq_ignore_ascii_case(b"help") {
            for line in Messages::wish_help(MAXWISHTRY - tries, self.conducts.wishless(), locale) {
                say(&mut events, &line);
            }
            return events; // the question stays, and this was no try
        }
        let Some(PendingQuestion::Wish(WishQuestion { giver, .. })) = self.pending.take() else {
            return events;
        };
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
        if wished == Wished::Refused {
            let hand = self.body_part(self.player_id, Part::Hand);
            let line = Messages::wish_disappears(&makeplural(hand), locale);
            say(&mut events, &line);
        }
        if wizard && wished != Wished::Nothing {
            self.wish_history_add(line);
        }
        if let Wished::Object(otmp) = wished {
            self.grant_wish(otmp, &mut events);
        }
        self.wish_is_over(giver, &mut events);
        events
    }

    /// The end of `makewish`: the wish counts, the hero holds the object if
    /// she can, and the gods take notice.
    // C: zap.c makewish
    fn grant_wish(&mut self, otmp: ItemId, events: &mut Vec<GameEvent>) {
        nethacked_core::conducts::record_wish(&mut self.conducts);
        self.artifact_origin(otmp, ONAME_WISH | ONAME_KNOW_ARTI, events);
        let deadly = !self.u_safe_from_fatal_corpse(otmp);
        if deadly {
            self.arena.items[otmp].obj.wishedfor = true;
        }
        let inside = self.plight.uswallow;
        let slips = self.is_airlevel() || self.plight.uinwater;
        let away = !inside && (self.is_airlevel() || self.is_waterlevel() || self.no_floor_here());
        let verb = Messages::wish_falls_verb(away, slips, deadly, self.locale);
        let it = self.aobjnam_observe(otmp, Some(verb));
        let oops = match inside {
            true => Messages::wish_out_of_reach(&it, self.locale),
            false => Messages::wish_falls(&it, away, deadly, self.locale),
        };
        self.hold_another_object(otmp, Some(oops), None, events);
        let notice = self.rn1(100, 50);
        self.gods.ublesscnt += notice;
    }

    /// C's `levl[u.ux][u.uy].typ < IRONBARS || >= ICE`: rock, water, lava,
    /// ice or a drawbridge, where what falls does not stay with the hero.
    // C: zap.c makewish
    pub(crate) fn no_floor_here(&self) -> bool {
        let tile = self.level.get_tile(self.hero_coord());
        // IRONBARS is 22, ICE 33
        tile.typ() < 22 || tile.typ() >= 33
    }

    /// Whether she is asked for her wish: `wish_is_over` goes on with the
    /// command and spends its time.
    pub(crate) fn wish_is_asked(&self) -> bool {
        matches!(self.pending, Some(PendingQuestion::Wish(_)))
    }

    /// What C does after `makewish` returns, and the time of the command.
    fn wish_is_over(&mut self, giver: WishGiver, events: &mut Vec<GameEvent>) {
        match giver {
            WishGiver::Other => {}
            WishGiver::Debug => return self.encumber_msg(events),
            WishGiver::Wand(wand) => {
                self.zapnodir_learns(wand);
                self.finalize_wand_lifetime(Some(wand), events);
            }
            WishGiver::Engraving {
                wand,
                writing,
                text,
            } => {
                if self.ending.game.is_some() {
                    return; // C: done() does not come back
                }
                self.zapnodir_learns(wand);
                let took = self.engrave_on(*writing, &text, events);
                return self.command_time(took);
            }
            WishGiver::Lamp => self.makeknown(K::MAGIC_LAMP),
            WishGiver::Throne(at) => self.throne_may_vanish(at, events),
            WishGiver::Fountain(at) => self.dryup(at, true, events),
            WishGiver::VladsThrone(at) => self.throne_disintegrates(at, events),
        }
        self.scheduler.hero_act(NORMAL_SPEED);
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
        let mut events = self.handle_zap(wand, Direction::None);
        if matches!(self.pending, Some(PendingQuestion::Wish(_))) {
            events.extend(self.answer_wish(Reply::Text(wish)));
        }
        events
    }

    /// The rub, or what she applies (a pick, an axe, a whip, a polearm, a grapple), that waits for the wield before it, once the hero can act: her next command.
    // C: cmd.c rhack, cmdq_pop; invent.c getobj, the object from the queue
    pub(super) fn run_canned(&mut self, events: &mut Vec<GameEvent>) {
        if !self.hero_in_play() || self.hero_helpless() || self.pending.is_some() {
            return;
        }
        let Some(obj) = self.moveloop.canned_rub.take() else {
            return;
        };
        if let Some(idx) = self.invent().iter().position(|&id| id == obj) {
            let action = if self.applies_after_wield(obj) {
                ActionAst::Apply(idx)
            } else {
                ActionAst::Rub(idx)
            };
            events.extend(self.step_player_action(action));
        }
    }

    /// Whether the command that waits for the wield of `obj` is `#apply`.
    fn applies_after_wield(&self, obj: ItemId) -> bool {
        self.is_pick(obj)
            || self.is_axe(obj)
            || matches!(self.otyp(obj), Some(K::BULLWHIP | K::GRAPPLING_HOOK))
            || self.weapon_obj(obj).is_some_and(|w| is_pole(&w))
    }

    /// `#rub` of the object at `item_index` of the pack.
    // C: apply.c dorub
    pub fn handle_rub(&mut self, item_index: usize) -> Vec<GameEvent> {
        let mut events = Vec::new();
        if self.youmonst_data().is_some_and(nohands) {
            say(&mut events, Messages::cant_rub_without_hands(self.locale));
            return events; // ECMD_OK
        }
        let Some(&obj) = self.invent().get(item_index) else {
            events.push(GameEvent::LogMessage {
                text: "You don't have that item to rub.".into(),
            });
            return events;
        };
        let class = self.arena.items[obj].class;
        if matches!(class, ItemClass::Gem | ItemClass::Food) {
            if is_graystone(self.otyp(obj)) {
                self.use_stone(obj); // the answer takes the move
            } else if self.otyp(obj) == Some(K::LUMP_OF_ROYAL_JELLY) {
                self.use_royal_jelly(obj, &mut events); // so here
            } else {
                self.rub_in_vain(obj, &mut events);
            }
            return events;
        }
        if self.uwep() != Some(obj) {
            if self.wield_tool(obj, Some("rub"), &mut events) {
                self.moveloop.canned_rub = Some(obj); // cmdq_add_ec
                self.scheduler.hero_act(NORMAL_SPEED);
            }
            return events;
        }
        if self.otyp(obj) == Some(K::MAGIC_LAMP) {
            let buc = self.arena.items[obj].buc;
            events.extend(self.rub_magic_lamp(obj, buc));
        } else {
            self.rub_in_vain(obj, &mut events);
            self.scheduler.hero_act(NORMAL_SPEED); // ECMD_TIME
        }
        events
    }

    /// The magic lamp's part of C's `dorub`: one time in three the djinni
    /// comes out, and an unpaid lamp costs its fee, else smoke or nothing.
    /// `_buc` is the lamp's, which the djinni reads himself.
    pub(super) fn rub_magic_lamp(&mut self, lamp: ItemId, _buc: Buc) -> Vec<GameEvent> {
        let mut events = Vec::new();
        if self.arena.items[lamp].enchantment > 0 && self.rn2(3) == 0 {
            self.check_unpaid_usage(lamp, true, &mut events); // unusual item use
                                                              // the lamp changes first: the djinni may be the end of the hero
            self.set_otyp(lamp, K::OIL_LAMP);
            let fuel = self.rn1(500, 1000);
            let item = &mut self.arena.items[lamp];
            item.enchantment = 0;
            item.obj.age = fuel.into();
            if item.obj.lamplit {
                self.begin_burn(lamp, true, &mut events);
            }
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
        let (here, species) = (self.hero_coord(), self.species_index(M::DJINNI));
        let djinni = species.and_then(|m| {
            // makemon's own message is withheld in favor of the one below
            self.makemon(Some(m), Some(here), MmFlags::NOMSG, events)
        });
        let Some(djinni) = djinni else {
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
                self.mongrantswish(djinni, giver, events);
            }
            1 => {
                self.tamedog(djinni, None, false, events);
            }
            2 => self.set_djinni_peace(djinni, true),
            3 => {
                if seen {
                    say(events, Messages::djinni_vanishes(locale));
                }
                self.mongone(djinni, events);
            }
            _ => self.set_djinni_peace(djinni, false),
        }
    }

    /// The monster grants a wish. It goes first, for the wish may be fatal.
    // not modelled: its image shown while the prompt is up (display, M8)
    // C: potion.c mongrantswish
    pub(crate) fn mongrantswish(
        &mut self,
        mon: ActorId,
        giver: WishGiver,
        events: &mut Vec<GameEvent>,
    ) {
        self.mongone(mon, events);
        self.makewish(giver, events);
    }

    /// C `mtmp->mpeaceful = peaceful; set_malign(mtmp)`.
    fn set_djinni_peace(&mut self, djinni: ActorId, peaceful: bool) {
        self.arena.actors[djinni].is_peaceful = peaceful;
        self.set_malign(djinni);
    }
}
