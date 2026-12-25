//! `doseduce`'s murmur and the seven `mayberem` calls (mhitu.c:2111-2128,
//! 2309-2351): the seducer takes the hero's armor off, asking first when
//! her charisma is high.

use nethacked_arena::{ActorId, ItemId};
use nethacked_core::ac::ArmorSlot;
use nethacked_core::Reply;
use nethacked_i18n::{Endearment, Messages, TakeOffWhy};

use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::question::{MonsterStage, QuestionKind, Seduction, Undress};
use crate::trap::parts::Part;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// The piece of armor the hero wears for `slot` (C `uarmc`, `uarm`, ..).
    pub(crate) fn undress_piece(&self, slot: Undress) -> Option<ItemId> {
        self.worn_in(match slot {
            Undress::Cloak => ArmorSlot::Cloak,
            Undress::Suit => ArmorSlot::Suit,
            Undress::Boots => ArmorSlot::Boots,
            Undress::Gloves => ArmorSlot::Gloves,
            Undress::Shield => ArmorSlot::Shield,
            Undress::Helm => ArmorSlot::Helmet,
            Undress::Shirt => ArmorSlot::Shirt,
        })
    }

    /// The murmur, then `mayberem` from the `from`-th call on (C's order,
    /// [`Undress::ALL`]), then the night: `doseduce`'s result.
    // C: mhitu.c doseduce
    pub(super) fn seduce_undress(
        &mut self,
        mon: ActorId,
        s: &mut Seduction,
        from: usize,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        if from == 0 {
            let suitless = [Undress::Cloak, Undress::Boots, Undress::Gloves];
            let rest = [Undress::Shield, Undress::Helm, Undress::Shirt];
            let naked = suitless
                .iter()
                .chain(&rest)
                .all(|u| self.undress_piece(*u).is_none());
            say(
                events,
                &Messages::murmurs(&s.who, self.deaf(), naked, self.locale),
            );
        }
        for slot in Undress::ALL.into_iter().skip(from) {
            let (cloak, suit) = (
                self.undress_piece(Undress::Cloak),
                self.undress_piece(Undress::Suit),
            );
            let tries = match slot {
                Undress::Suit => cloak.is_none(),
                Undress::Gloves => !s.tried_gloves,
                Undress::Shirt => cloak.is_none() && suit.is_none(),
                _ => true,
            };
            if tries && self.mayberem(mon, s, slot, None, events) {
                return 1;
            }
        }
        self.seduce_night(mon, s, events)
    }

    /// C `mayberem(mon, seducer, obj, str)`: she takes off the piece worn
    /// for `slot`, asking first when `rn2(20) < ACURR(A_CHA)`; the hero may
    /// say no. True while her question waits (`ring`: it is the gloves before
    /// that ring).
    // C: mhitu.c mayberem
    pub(super) fn mayberem(
        &mut self,
        mon: ActorId,
        s: &Seduction,
        slot: Undress,
        ring: Option<ItemId>,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let Some(obj) = self.undress_piece(slot) else {
            return false;
        };
        if self.worn.owornmask(obj).bits() == 0
            || self.carry.goto.utotype != 0
            || !self.m_next2u(mon)
        {
            return false;
        }
        let what = self.undress_name(slot, obj);
        // being deaf overrides confirmation prompt for high charisma
        if self.deaf() {
            say(events, &Messages::takes_off_your(&s.who, what, self.locale));
        } else if (self.rn2(20) as i32) < self.acurr(Attr::Cha) {
            let dear = if self.rn2(2) == 0 {
                Endearment::Lover
            } else if self.rn2(2) == 0 {
                Endearment::Dear
            } else {
                Endearment::Sweetheart
            };
            let prompt = Messages::shall_i_remove(what, dear, self.locale);
            let seduction = s.clone();
            let stage = match ring {
                Some(ring) => MonsterStage::SeduceRing {
                    ring,
                    gloves: true,
                    seduction,
                },
                None => MonsterStage::SeduceArmor { slot, seduction },
            };
            match self.ask_monster(mon, prompt, QuestionKind::YesNo, stage) {
                None => return true,
                Some(reply) if reply != Reply::Yes => return false,
                Some(_) => {}
            }
        } else {
            let why = take_off_why(slot);
            let hair = self.body_part(self.player_id, Part::Hair);
            say(
                events,
                &Messages::take_off_your(what, why, hair, self.locale),
            );
        }
        self.remove_worn_item(obj, true, events);
        false
    }

    /// The name `doseduce` gives `mayberem` for the piece.
    fn undress_name(&self, slot: Undress, obj: ItemId) -> &'static str {
        match slot {
            Undress::Cloak => self.cloak_simple_name(Some(obj)),
            Undress::Suit => self.suit_simple_name(obj),
            Undress::Boots => "boots",
            Undress::Gloves => "gloves",
            Undress::Shield => "shield",
            Undress::Helm => self.helm_simple_name(obj),
            Undress::Shirt => "shirt",
        }
    }
}

/// `mayberem`'s reason for the piece (mhitu.c:2337-2349).
fn take_off_why(slot: Undress) -> TakeOffWhy {
    match slot {
        Undress::Suit => TakeOffWhy::Closer,
        Undress::Cloak | Undress::Shield => TakeOffWhy::InTheWay,
        Undress::Boots => TakeOffWhy::RubFeet,
        Undress::Gloves => TakeOffWhy::TooClumsy,
        Undress::Shirt => TakeOffWhy::Massage,
        Undress::Helm => TakeOffWhy::Hair,
    }
}
