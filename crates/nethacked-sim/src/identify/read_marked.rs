//! Reading what is written on a thing that is no scroll, book or garment
//! (C `read.c` `doread`).

use nethacked_arena::ItemId;
use nethacked_core::conducts::record_read;
use nethacked_core::energy::NORMAL_SPEED;
use nethacked_data::{pmname, ItemKindId as K, MonGender, MonsterSpeciesId as M, RoleId};
use nethacked_i18n::{objnam, MarkedLine, Messages};

use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

/// C `red_mons[]`: the monsters whose red a marker writes in.
const RED_MONS: [M; 14] = [
    M::FIRE_ANT,
    M::PYROLISK,
    M::HELL_HOUND,
    M::IMP,
    M::LARGE_MIMIC,
    M::LEOCROTTA,
    M::SCORPION,
    M::XAN,
    M::GIANT_BAT,
    M::WATER_MOCCASIN,
    M::FLESH_GOLEM,
    M::BARBED_DEVIL,
    M::MARILITH,
    M::PIRANHA,
];

impl SimulationWorld {
    /// `doread` of a cookie, a conical hat, a credit card, a can of grease, a
    /// marker, the Orb of Fate or a candy bar; false for any other thing.
    // not modelled: a coin's words; her gold is in the purse, which `r` is
    // not offered (M8)
    // C: part of `doread` (read.c)
    pub(crate) fn read_marked(&mut self, id: ItemId, events: &mut Vec<GameEvent>) -> bool {
        let literate = match self.otyp(id) {
            Some(K::FORTUNE_COOKIE) => {
                say(events, MarkedLine::CookieBroken.text(self.locale));
                let sign = self.bcsign(id);
                self.outrumor(sign, events);
                if !self.blind() {
                    record_read(&mut self.conducts);
                }
                self.useup(id);
                self.scheduler.hero_act(NORMAL_SPEED);
                return true;
            }
            Some(K::DUNCE_CAP | K::CORNUTHAUM) if self.role_is(RoleId::Tourist) => {
                self.read_hat(id, events)
            }
            Some(K::CREDIT_CARD) => self.read_card(id, events),
            Some(K::CAN_OF_GREASE) => {
                let can = self.singular_observe(id, &objnam::xname);
                say(events, &Messages::has_no_label(&can, self.locale));
                false
            }
            Some(K::MAGIC_MARKER | K::CANDY_BAR) if self.blind() => {
                say(events, Messages::no_braille_writing(self.locale));
                false
            }
            Some(K::MAGIC_MARKER) => {
                let o_id = self.arena.items[id].obj.o_id as usize;
                let red = pmname(RED_MONS[o_id % RED_MONS.len()], MonGender::Neutral);
                say(events, Messages::it_reads(self.locale));
                say(events, &Messages::marker_label(red));
                true
            }
            Some(K::CANDY_BAR) => match Messages::wrapper_reads(self.spe(id), self.locale) {
                Some(line) => {
                    say(events, &line);
                    true
                }
                None => {
                    say(events, MarkedLine::WrapperBlank.text(self.locale));
                    false
                }
            },
            _ if self.is_art(Some(id), "ART_ORB_OF_FATE") => {
                let line = match self.blind() {
                    true => MarkedLine::EngravedSignature,
                    false => MarkedLine::ItIsSigned,
                };
                say(events, line.text(self.locale));
                say(events, MarkedLine::Odin.text(self.locale));
                true
            }
            _ => return false,
        };
        if literate {
            record_read(&mut self.conducts);
            self.scheduler.hero_act(NORMAL_SPEED);
        }
        true
    }

    /// The word that a tourist finds on one conical hat in three; whether
    /// there is one.
    // C: part of `doread` (read.c)
    fn read_hat(&mut self, id: ItemId, events: &mut Vec<GameEvent>) -> bool {
        let hat = self.simpleonames(id);
        if self.arena.items[id].obj.o_id % 3 != 0 {
            say(events, &Messages::nothing_to_read_on(&hat, self.locale));
            return false;
        }
        let dunce = self.otyp(id) == Some(K::DUNCE_CAP);
        let line = Messages::hat_reads(&hat, dunce, self.blind(), self.locale);
        say(events, &line);
        // the player will recognize the object type, but it does not become a
        // discovery for the hero
        self.trycall(id);
        true
    }

    /// Whose credit card it is, and its number.
    // C: part of `doread` (read.c)
    fn read_card(&mut self, id: ItemId, events: &mut Vec<GameEvent>) -> bool {
        let item = &self.arena.items[id];
        let (o_id, artifact) = (item.obj.o_id, item.artifact_id.is_some());
        if self.blind() {
            say(events, MarkedLine::EmbossedNumbers.text(self.locale));
        } else {
            say(events, Messages::it_reads(self.locale));
            say(events, &Messages::card_issuer(o_id, artifact));
        }
        say(events, &Messages::card_number(o_id));
        true
    }
}
