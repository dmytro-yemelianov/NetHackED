//! The hero's death, or her end, with shopkeepers on the level (card P2): C shk.c `paybill`,
//! `inherits`, `set_repo_loc` and `finish_paybill`.

use nethacked_arena::ActorId;
use nethacked_data::mondata::has_head;
use nethacked_i18n::{Messages, Takes};
use nethacked_types::Coord;

use crate::events::GameEvent;
use crate::shk::keeper::Pronoun;
use crate::shk::on_level;
use crate::trap::parts::Part;
use crate::world::{say, SimulationWorld};

/// The place of a shopkeeper in the line for a dead hero's things (`paybill`): the first in this
/// order comes first.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Claim {
    /// `resident`, one who is owed money.
    ResidentOwed,
    Resident,
    Creditor,
    Hostile,
    LocalShk,
    None,
}

impl SimulationWorld {
    /// C `paybill(croaked, silently)`: the shopkeepers take what a dead hero (`croaked` 1; 0: she
    /// quit; -1: she escaped the dungeon) owes them, or all she has. Whether one took her things.
    // C: shk.c paybill
    pub fn paybill(&mut self, croaked: i32, silently: bool, events: &mut Vec<GameEvent>) -> bool {
        // if we escaped from the dungeon, shopkeepers can't reach us
        if croaked < 0 {
            return false;
        }
        self.hero_rooms.repo = None;
        let firstshk = self.first_heir();
        let mut taken = false;
        let mut numsk = 0;
        if let Some(shkp) = firstshk {
            numsk = 1;
            taken = self.inherits(shkp, numsk, (croaked != 0, silently), events);
        }
        // now handle the rest
        for shkp in self.shopkeepers() {
            let local = self.is_local_shk(shkp);
            if Some(shkp) != firstshk {
                numsk += 1;
                taken |= self.inherits(shkp, numsk, (croaked != 0, silently), events);
            }
            if !local {
                self.mongone(shkp, events); // for bones: we don't want a shopless shk around
            }
        }
        taken
    }

    /// Every shopkeeper of the level, as `paybill`'s loops of `next_shkp` meet them.
    fn shopkeepers(&mut self) -> Vec<ActorId> {
        let chain = self.fmon();
        let mut found = Vec::new();
        let mut at = 0;
        while let Some(shkp) = self.next_shkp(&chain[at..], false) {
            found.push(shkp);
            at = 1 + chain.iter().position(|&m| m == shkp).unwrap_or(chain.len());
        }
        found
    }

    /// `on_level(&eshkp->shoplevel, &u.uz)`.
    fn is_local_shk(&self, shkp: ActorId) -> bool {
        self.eshk(shkp)
            .is_some_and(|e| on_level(&e.shoplevel, &self.u_uz()))
    }

    /// `strchr(u.ushops, eshkp->shoproom)`.
    fn hero_in_shop_of(&self, shkp: ActorId) -> bool {
        self.eshk(shkp)
            .is_some_and(|e| self.hero_rooms.ushops.contains(&(e.shoproom as u8)))
    }

    /// The shopkeeper who gets first crack at her things.
    // C: shk.c paybill
    fn first_heir(&mut self) -> Option<ActorId> {
        let mut first: Option<(Claim, ActorId)> = None;
        for shkp in self.shopkeepers() {
            let claim = self.claim_of(shkp);
            let better = first.is_none_or(|(c, _)| {
                claim < c || claim == Claim::ResidentOwed // the last one of those who are owed
            });
            if claim != Claim::None && better {
                first = Some((claim, shkp));
            }
        }
        first.map(|(_, shkp)| shkp)
    }

    fn claim_of(&self, shkp: ActorId) -> Claim {
        let Some(e) = self.eshk(shkp) else {
            return Claim::None;
        };
        let owed = !e.bill.is_empty() || e.debit != 0 || e.robbed != 0;
        let local = self.is_local_shk(shkp);
        if local && self.hero_in_shop_of(shkp) {
            match owed {
                true => Claim::ResidentOwed,
                false => Claim::Resident,
            }
        } else if owed {
            Claim::Creditor
        } else if e.following || self.shk_angry(shkp) {
            Claim::Hostile
        } else if local {
            Claim::LocalShk
        } else {
            Claim::None
        }
    }

    /// C `inherits(shkp, numsk, croaked, silently)`: whether `shkp`, the `numsk`th to come, takes
    /// the hero's things; his bill is cleared.
    // not modelled: `u.ugrave_arise >= LOW_PM`, a hero who rises as a monster, whose things a
    // paid shopkeeper does not inherit so (M8)
    // C: shk.c inherits
    fn inherits(
        &mut self,
        shkp: ActorId,
        numsk: i32,
        (croaked, silently): (bool, bool),
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let m = &mut self.arena.actors[shkp].mon;
        (m.minvis, m.perminvis) = (false, false);
        let uinshop = self.hero_in_shop_of(shkp);
        let has_things = self.player_gold > 0 || !self.invent().is_empty();
        let Some(e) = self.eshk(shkp) else {
            return false;
        };
        let (robbed, debit, following) = (e.robbed, e.debit, e.following);
        let owed = !e.bill.is_empty() || debit != 0 || robbed != 0;
        let home = uinshop && self.inhishop(shkp);
        let angry = self.shk_angry(shkp);
        let mut taken = false;
        if numsk > 1 {
            // first-come already took everything you had
            if self.cansee(self.arena.actors[shkp].coord) && croaked && !silently {
                self.shk_comes_too_late(shkp, events);
            }
            taken = uinshop;
            self.shk_goes_home(shkp, events);
        } else if home && !owed && !angry && !following {
            // you die in the shop, nothing stolen, nothing owed
            taken = has_things;
            if taken && !silently {
                let shk = self.shknam_cap(shkp);
                say(events, &Messages::shk_inherits(&shk, self.locale));
            }
        } else if owed || angry || following {
            if has_things {
                let mut loss = if owed && home {
                    self.addupbill(shkp) + debit
                } else {
                    0
                };
                loss = loss.max(robbed);
                taken = self.shk_takes(shkp, loss, uinshop, silently, events);
            }
            self.shk_goes_home(shkp, events);
        }
        self.setpaid(shkp, events); // clear this shk's bill
        if taken {
            self.set_repo_loc(shkp); // where to put player's invent
        }
        taken
    }

    /// `inherits` of a shopkeeper who comes after another took it all.
    // C: shk.c inherits
    fn shk_comes_too_late(&mut self, shkp: ActorId, events: &mut Vec<GameEvent>) {
        let shakes = self.mdat(shkp).is_some_and(has_head) && self.rn2(2) == 0;
        let head = self.body_part(shkp, Part::Head);
        let his = shakes.then(|| (self.noit_pronoun(shkp, Pronoun::His), head));
        let shk = self.shknam_cap(shkp);
        let (wakes, goes) = (self.mon_helpless(shkp), !self.inhishop(shkp));
        let line = Messages::shk_looks_at_corpse(&shk, wakes, his, goes, self.locale);
        say(events, &line);
    }

    /// `inherits` of one who is owed `loss` or is angry: all of her things, or only the debt when
    /// she dies outside his shop with gold enough. Whether it was all.
    // C: shk.c inherits
    fn shk_takes(
        &mut self,
        shkp: ActorId,
        loss: i64,
        uinshop: bool,
        silently: bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let umoney = self.money_cnt();
        let takes = Takes {
            wakes: self.mon_helpless(shkp),
            comes: !self.m_next2u(shkp),
        };
        let shk = self.shknam_cap(shkp);
        if loss > umoney || loss == 0 || uinshop {
            if let Some(eshkp) = self.eshk_mut(shkp) {
                eshkp.robbed = (eshkp.robbed - umoney).max(0);
            }
            if umoney > 0 {
                self.money2mon(shkp, umoney, events);
            }
            if !silently {
                say(events, &Messages::shk_takes_all(&shk, takes, self.locale));
            }
            return true;
        }
        self.money2mon(shkp, loss, events);
        if !silently {
            let unit = self.currency(loss);
            let you = self.eshk(shkp).is_some_and(|e| e.customer == self.plname());
            let him = self.noit_pronoun(shkp, Pronoun::Him);
            let line =
                Messages::shk_takes_debt(&shk, takes, (loss, &unit), (you, him), self.locale);
            say(events, &line);
        }
        // shopkeeper has now been paid in full
        self.pacify_shk(shkp, false);
        if let Some(eshkp) = self.eshk_mut(shkp) {
            eshkp.following = false;
            eshkp.robbed = 0;
        }
        false
    }

    /// `inherits`' `skip`: "in case we create bones", he is awake and in his shop.
    // C: shk.c inherits
    fn shk_goes_home(&mut self, shkp: ActorId, events: &mut Vec<GameEvent>) {
        self.rouse_shk(shkp, false, events);
        if !self.inhishop(shkp) {
            self.home_shk(shkp, false, events);
        }
    }

    /// C `set_repo_loc(shkp)`: her things go where she lies in his shop; from outside it, its
    /// door or its walls, to the square inside his post.
    // C: shk.c set_repo_loc
    fn set_repo_loc(&mut self, shkp: ActorId) {
        // don't override previous setting
        if self.hero_rooms.repo.is_some() {
            return;
        }
        let mut at = self.hero_coord();
        if !self.hero_in_shop_of(shkp) || self.costly_adjacent(Some(shkp), at) {
            let Some(e) = self.eshk(shkp) else {
                return;
            };
            // the position immediately in front of the door; move in one more space
            let inner = |post: i16, door: i16| (post + (post - door).signum()) as usize;
            at = Coord::new_unchecked(inner(e.shk.x, e.shd.x), inner(e.shk.y, e.shd.y));
        }
        self.hero_rooms.repo = Some((shkp, at));
    }

    /// C `finish_paybill()`: the shopkeeper who took her things has the gold she has left.
    // not modelled: drop_upon_death, which puts her things on the shop's floor
    // at `repo`, and the end's call before bones (M8)
    // C: shk.c finish_paybill
    pub fn finish_paybill(&mut self, events: &mut Vec<GameEvent>) {
        // normally done by savebones(), but that's too late in this case
        self.unleash_all();
        let Some((shkp, _)) = self.hero_rooms.repo else {
            return;
        };
        let umoney = self.money_cnt();
        if umoney > 0 {
            self.money2mon(shkp, umoney, events);
        }
    }
}
