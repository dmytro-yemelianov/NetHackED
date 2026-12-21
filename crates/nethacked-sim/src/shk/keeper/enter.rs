//! The hero enters and leaves a shop (card S1, C shk.c): `u_entered_shop`,
//! `deserted_shop`, `u_left_shop`, `remote_burglary`, `rob_shop` and `pick_pick`.

use nethacked_arena::{ActorId, ItemId, MApType};
use nethacked_data::mondata::haseyes;
use nethacked_data::ItemKindId as K;
use nethacked_dungeon::room::rtype::SHOPBASE;
use nethacked_i18n::monnam::y_monnam;
use nethacked_i18n::Messages;
use nethacked_types::Coord;

use super::{room_index, Pronoun};
use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `u_entered_shop(enterstring)`: the hero comes into the shop `enterstring[0]`;
    /// its keeper greets her, or she finds it deserted.
    // C: shk.c u_entered_shop
    pub(crate) fn u_entered_shop(&mut self, enterstring: [u8; 5], events: &mut Vec<GameEvent>) {
        let rmno = enterstring[0];
        if rmno == 0 {
            return;
        }
        let Some(shkp) = self.shop_keeper(rmno) else {
            // C compares the two pointers into in_rooms' one buffer: they differ when the
            // two squares are in a different number of shops
            let here = self.in_rooms(self.hero_coord(), SHOPBASE).len();
            if !self.found_empty(rmno) && here != self.in_rooms(self.plight.u0(), SHOPBASE).len() {
                self.deserted_shop(rmno, events);
            }
            // C Strcpy(empty_shops, u.ushops)
            self.hero_rooms.empty_shops = self.hero_rooms.ushops;
            self.hero_rooms.ushops[0] = 0;
            return;
        };
        if !self.inhishop(shkp) {
            // dump core when referenced: C's bill_p of -1000
            if let Some(e) = self.arena.actors[shkp].mon.eshk.as_deref_mut() {
                e.bill_left = true;
            }
            if !self.found_empty(rmno) {
                self.deserted_shop(rmno, events);
            }
            self.hero_rooms.empty_shops = self.hero_rooms.ushops;
            self.hero_rooms.ushops[0] = 0;
            return;
        }
        // C eshkp->bill_p = &(eshkp->bill[0])
        if let Some(e) = self.arena.actors[shkp].mon.eshk.as_deref_mut() {
            e.bill_left = false;
        }
        // not modelled: record_achievement(ACH_SHOP) (M8)
        self.new_customer(shkp);
        if self.muteshk(shkp) || self.eshk(shkp).is_some_and(|e| e.following) {
            return; // no dialog
        }
        if self.invis() {
            self.shk_senses_invisible(shkp, events);
            return;
        }
        let rt = self
            .svr_room(room_index(rmno as i8))
            .map_or(0, |r| i32::from(r.rtype));
        self.shk_greets(shkp, rt, events);
        // can't do anything about blocking if teleported in
        if self.inside_shop(self.hero_coord()) == 0 {
            self.shk_bars_tools(shkp, events);
        }
    }

    /// C `strchr(empty_shops, *enterstring)`: the shop `rmno` is one of those she was
    /// in when she last found a shop deserted.
    // C: part of shk.c u_entered_shop
    fn found_empty(&self, rmno: u8) -> bool {
        let shops = &self.hero_rooms.empty_shops;
        shops.iter().take_while(|&&c| c != 0).any(|&c| c == rmno)
    }

    /// C `u_entered_shop`: a keeper whose customer was another (or who never had one)
    /// takes the hero as a new one.
    // C: shk.c u_entered_shop
    fn new_customer(&mut self, shkp: ActorId) {
        let plname = self.plname();
        let Some(eshkp) = self.arena.actors[shkp].mon.eshk.as_deref_mut() else {
            return;
        };
        // C strncmpi(eshkp->customer, svp.plname, PL_NSIZ)
        let other = !eshkp.customer.eq_ignore_ascii_case(&plname);
        if (eshkp.visitct == 0 || !eshkp.customer.is_empty()) && other {
            eshkp.visitct = 0;
            eshkp.following = false;
            eshkp.customer = plname;
            self.pacify_shk(shkp, true);
        }
    }

    /// C `u_entered_shop` of an invisible hero.
    // C: shk.c u_entered_shop
    fn shk_senses_invisible(&mut self, shkp: ActorId, events: &mut Vec<GameEvent>) {
        let shk = self.shknam_cap(shkp);
        say(events, &Messages::shk_senses_presence(&shk, self.locale));
        if !self.deaf() && !self.muteshk(shkp) {
            // not modelled: SetVoice (M8)
            say(events, Messages::shk_invisible_not_welcome(self.locale));
        } else {
            let he = self.noit_pronoun(shkp, Pronoun::He);
            say(events, &Messages::shk_stands_firm(&shk, he, self.locale));
        }
    }

    /// C `u_entered_shop`'s greeting of a shop of type `rt`, by the keeper's mood.
    // not modelled: SetVoice (M8)
    // C: shk.c u_entered_shop
    fn shk_greets(&mut self, shkp: ActorId, rt: i32, events: &mut Vec<GameEvent>) {
        let (loc, plname, shtype) = (self.locale, self.plname(), Self::shtype_name(rt));
        let (shk, shks) = (
            self.shknam_cap(shkp),
            nethacked_i18n::grammar::s_suffix(&self.shkname(shkp)),
        );
        let speaks = !self.deaf() && !self.muteshk(shkp);
        let Some(e) = self.eshk(shkp) else {
            return;
        };
        let (surcharge, robbed) = (e.surcharge, e.robbed);
        let line = if !self.arena.actors[shkp].is_peaceful {
            if speaks {
                Messages::shk_dare_return(&plname, &shks, shtype, loc)
            } else {
                let angry = Messages::shk_angrytext(self.rn2(Messages::SHK_ANGRYTEXTS), loc);
                let his = self.noit_pronoun(shkp, Pronoun::His);
                Messages::shk_seems_angry_return(&shk, angry, his, shtype, loc)
            }
        } else if surcharge {
            if speaks {
                // not modelled: mbodypart(shkp, EYE) of a keeper of another form (M7)
                Messages::shk_back_again(&plname, "eye", loc)
            } else {
                Messages::shk_atmosphere_unwelcoming(&shks, shtype, loc)
            }
        } else if robbed != 0 {
            if !self.deaf() {
                Messages::shk_mutters_imprecations(&shk, loc)
            } else {
                let his = self.noit_pronoun(shkp, Pronoun::His);
                Messages::shk_combing_inventory(&shk, his, loc)
            }
        } else {
            let again = self.eshk(shkp).is_some_and(|e| e.visitct > 0);
            if let Some(eshkp) = self.arena.actors[shkp].mon.eshk.as_deref_mut() {
                eshkp.visitct += 1;
            }
            if speaks {
                let hello = self.shk_hello(Some(shkp));
                Messages::shk_welcome(hello, &plname, again, &shks, shtype, loc)
            } else {
                Messages::shk_you_enter(&shks, shtype, again, loc)
            }
        };
        say(events, &line);
    }

    /// C `u_entered_shop`: a keeper bars the door to a hero with a digging tool or a
    /// steed, and gets an extra move to do it.
    // not modelled: SetVoice (M8)
    // C: shk.c u_entered_shop
    fn shk_bars_tools(&mut self, shkp: ActorId, events: &mut Vec<GameEvent>) {
        let not_upset = !self.eshk(shkp).is_some_and(|e| e.surcharge);
        let speaks = !self.deaf() && !self.muteshk(shkp);
        let (pick, mattock) = (
            self.carrying(K::PICK_AXE),
            self.carrying(K::DWARVISH_MATTOCK),
        );
        let steed = self.hero.mount.as_ref().map(|m| m.steed_id);
        let (shk, loc) = (self.shknam_cap(shkp), self.locale);
        let should_block = if pick.is_some() || mattock.is_some() {
            let cnt = match (pick, mattock) {
                (Some(_), Some(_)) => 2,
                (Some(_), None) => self.invent_count(K::PICK_AXE),
                _ => self.invent_count(K::DWARVISH_MATTOCK),
            };
            if pick.is_none() && !self.blind() {
                self.makeknown(K::DWARVISH_MATTOCK);
            }
            let tool = Messages::shk_dig_tool(pick.is_some(), mattock.is_some(), loc);
            let line = if speaks {
                Messages::shk_leave_tool_outside(tool, cnt, not_upset, loc)
            } else {
                Messages::shk_hesitant_tool(&shk, not_upset, tool, cnt, loc)
            };
            say(events, &line);
            true
        } else if let Some(steed) = steed {
            let steed = y_monnam(&self.monster_view(steed), loc);
            let line = if speaks {
                Messages::shk_leave_steed_outside(&steed, not_upset, loc)
            } else {
                Messages::shk_refuses_steed(&shk, not_upset, &steed, loc)
            };
            say(events, &line);
            true
        } else {
            let here = self.hero_coord();
            self.fast()
                && (self.sobj_at(K::PICK_AXE, here) || self.sobj_at(K::DWARVISH_MATTOCK, here))
        };
        if should_block {
            self.dochug(shkp, events); // shk gets extra move
        }
    }

    /// C's count of `u_entered_shop` (shk.c:870-877): the stacks of `otyp` in the pack,
    /// from the first that `carrying` finds on.
    fn invent_count(&self, otyp: K) -> i64 {
        self.invent()
            .into_iter()
            .filter(|&o| self.otyp(o) == Some(otyp))
            .count() as i64
    }

    /// C `deserted_shop(enterstring)`: "This shop appears to be deserted." and its
    /// kin, by the monsters there the hero sees.
    // C: shk.c deserted_shop
    fn deserted_shop(&mut self, rmno: u8, events: &mut Vec<GameEvent>) {
        let Some(r) = self.svr_room(room_index(rmno as i8)) else {
            return;
        };
        let (lx, hx, ly, hy) = (r.x1 + 1, r.x2 - 1, r.y1 + 1, r.y2 - 1);
        let (mut m, mut n) = (0, 0);
        for x in lx..=hx {
            for y in ly..=hy {
                let c = Coord::new_unchecked(x, y);
                if c == self.hero_coord() {
                    continue;
                }
                if let Some(mtmp) = self.m_at(c) {
                    n += 1;
                    let rec = &self.arena.actors[mtmp];
                    let plain = matches!(rec.mon.m_ap_type, MApType::Nothing | MApType::Monster);
                    if self.sensemon(rec) || (plain && self.canseemon(rec)) {
                        m += 1;
                    }
                }
            }
        }
        if self.blind() && !(self.blind_telepat() || self.detect_monsters()) {
            n += 1; // force feedback to be less specific
        }
        say(
            events,
            &Messages::shk_shop_deserted(m < n, n == 0, self.locale),
        );
    }

    /// C `u_left_shop(leavestring, newlev)`: the hero steps out of a shop (or onto its
    /// door) with the keeper's goods: he reminds her, or she robs him.
    // C: shk.c u_left_shop
    pub(crate) fn u_left_shop(
        &mut self,
        leavestring: [u8; 5],
        newlev: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let u0_edge = self.level.sq(self.plight.u0()).edge;
        // IF the hero has just left the shop's door (or is still there), and leavestring
        // is empty, there is nothing to say yet
        if leavestring[0] == 0 && (!self.level.sq(self.hero_coord()).edge || u0_edge) {
            return;
        }
        let rmno = if leavestring[0] != 0 {
            leavestring[0]
        } else {
            self.hero_rooms.ushops0[0]
        };
        let Some(shkp) = self.shop_keeper(rmno).filter(|&s| self.inhishop(s)) else {
            return; // shk died, teleported, changed levels...
        };
        let Some(e) = self.eshk(shkp) else {
            return;
        };
        if e.billct() == 0 && e.debit == 0 {
            return; // no unpaid items or debts
        }
        if leavestring[0] == 0 && !self.muteshk(shkp) {
            // the hero is on the door: a reminder
            let not_upset = !e.surcharge;
            let line = if !self.deaf() && !self.muteshk(shkp) {
                // not modelled: SetVoice (M8)
                Messages::shk_pay_before_leaving(&self.plname(), not_upset, self.locale)
            } else {
                Messages::shk_need_to_pay(&self.shknam_cap(shkp), not_upset, self.locale)
            };
            say(events, &line);
            return;
        }
        if self.rob_shop(shkp, events) {
            self.call_kops(shkp, !newlev && u0_edge, events);
        }
    }

    /// C `remote_burglary(x, y)`: the hero took an unpaid object out of the shop at `at`
    /// from afar (a grappling hook, a pet, a teleport).
    // C: shk.c remote_burglary
    pub fn remote_burglary(&mut self, at: Coord, events: &mut Vec<GameEvent>) {
        let rmno = self.in_rooms(at, SHOPBASE).first().copied().unwrap_or(0);
        let Some(shkp) = self.shop_keeper(rmno).filter(|&s| self.inhishop(s)) else {
            return; // shk died, teleported, changed levels...
        };
        if self
            .eshk(shkp)
            .is_some_and(|e| e.billct() == 0 && e.debit == 0)
        {
            return; // no unpaid items or debts
        }
        if self.rob_shop(shkp, events) {
            // [might as well always call kops here]
            self.call_kops(shkp, false, events);
        }
    }

    /// C `rob_shop(shkp)`: the hero leaves with the bill unpaid: her credit covers it,
    /// or she stole it and the keeper pursues. True for a robbery.
    // not modelled: the livelog line of the theft, with the keeper's shkname (M8)
    // C: shk.c rob_shop
    fn rob_shop(&mut self, shkp: ActorId, events: &mut Vec<GameEvent>) -> bool {
        self.rouse_shk(shkp, true, events);
        let owed = self.addupbill(shkp);
        let Some(e) = self.eshk(shkp) else {
            return false;
        };
        let (credit, mut total) = (e.credit, owed + e.debit);
        if credit >= total {
            let cur = self.currency(credit);
            say(
                events,
                &Messages::shk_credit_covers_bill(credit, &cur, self.locale),
            );
            total = 0; // credit gets cleared by setpaid()
        } else {
            say(events, Messages::shk_escaped_without_paying(self.locale));
            total -= credit;
        }
        self.setpaid(shkp, events);
        if total == 0 {
            return false;
        }
        // by this point, we know an actual robbery has taken place
        if let Some(eshkp) = self.arena.actors[shkp].mon.eshk.as_deref_mut() {
            eshkp.robbed += total;
        }
        let cur = self.currency(total);
        say(
            events,
            &Messages::shk_stole_merchandise(total, &cur, self.locale),
        );
        self.shk_adjalign(false);
        self.hot_pursuit(shkp, events);
        true
    }

    /// C `pick_pick(obj)`: the hero picked up a digging tool of her own in a shop.
    // C: shk.c pick_pick
    pub fn pick_pick(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        let is_pick = matches!(self.otyp(obj), Some(K::PICK_AXE | K::DWARVISH_MATTOCK));
        if self.is_unpaid(obj) || !is_pick {
            return;
        }
        let rmno = self.hero_rooms.ushops[0];
        let Some(shkp) = self.shop_keeper(rmno).filter(|&s| self.inhishop(s)) else {
            return;
        };
        // if you bring a sack of N picks into a shop to sell, and drop them, no
        // N messages: one a move
        let moves = self.scheduler.turn;
        if std::mem::replace(&mut self.hero_rooms.pickmovetime, moves) == moves {
            return;
        }
        let line = if !self.deaf() && !self.muteshk(shkp) {
            // not modelled: SetVoice (M8)
            Messages::shk_sneaky_pick(self.cad(false), self.locale)
        } else {
            let eyes = self.mdat(shkp).is_some_and(haseyes);
            Messages::shk_glares_at_pick(&self.shknam_cap(shkp), eyes, self.locale)
        };
        say(events, &line);
    }
}
