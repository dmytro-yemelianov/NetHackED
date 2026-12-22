//! The shopkeeper's talk (card S1, C shk.c): `shk_chat`, `price_quote`, `shk_embellish`,
//! `getcad`, `cad` and `shop_object`.

use nethacked_arena::{ActorId, ItemId, ItemLocation};
use nethacked_data::mondata::is_demon;
use nethacked_data::objclass_of;
use nethacked_dungeon::room::rtype::SHOPBASE;
use nethacked_i18n::monnam::monnam_cap;
use nethacked_i18n::Messages;
use nethacked_types::{Coord, ItemClass};

use super::Pronoun;
use crate::engulf::um_dist;
use crate::events::GameEvent;
use crate::mkobj::kinds::is_pudding;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `shk_chat(shkp)`: the hero #chats with a shopkeeper: of his bill, her debt or
    /// credit, his mood, his business.
    // not modelled: SetVoice (M8); body_part(ARM) of a hero of another form (M7)
    // C: shk.c shk_chat
    pub fn shk_chat(&mut self, shkp: ActorId, events: &mut Vec<GameEvent>) {
        let loc = self.locale;
        if !self.arena.actors[shkp].mon.isshk {
            let mon = monnam_cap(&self.monster_view(shkp), loc);
            say(events, &Messages::shk_untended_shops(&mon, loc));
            return;
        }
        let Some(e) = self.eshk(shkp) else {
            return;
        };
        let (shk, speaks) = (self.shknam_cap(shkp), !self.deaf() && !self.muteshk(shkp));
        let (robbed, credit, debit, billct) = (e.robbed, e.credit, e.debit, e.billct());
        let (following, customer) = (e.following, e.customer.clone());
        let line = if !self.arena.actors[shkp].is_peaceful {
            let he = self.noit_pronoun(shkp, Pronoun::He);
            Messages::shk_dislikes_customers(&shk, speaks, he, robbed != 0, loc)
        } else if following {
            let plname = self.plname();
            // C strncmp(eshk->customer, svp.plname, PL_NSIZ)
            if customer != plname {
                if speaks {
                    let hello = self.shk_hello(Some(shkp));
                    say(
                        events,
                        &Messages::shk_looking_for(hello, &plname, &customer, false, loc),
                    );
                }
                if let Some(eshk) = self.arena.actors[shkp].mon.eshk.as_deref_mut() {
                    eshk.following = false;
                }
                return;
            }
            if speaks {
                Messages::shk_forgot_to_pay(self.shk_hello(Some(shkp)), &plname, false, loc)
            } else {
                Messages::shk_taps_you(&shk, "arm", loc)
            }
        } else if billct != 0 {
            let total = self.addupbill(shkp) + debit;
            let cur = self.currency(total);
            Messages::shk_bill_comes_to(&shk, speaks, total, &cur, loc)
        } else if debit != 0 {
            let (him, cur) = (self.noit_pronoun(shkp, Pronoun::Him), self.currency(debit));
            Messages::shk_you_owe(&shk, speaks, him, debit, &cur, loc)
        } else if credit != 0 {
            let cur = self.currency(credit);
            Messages::shk_use_credit(&shk, credit, &cur, loc)
        } else if robbed != 0 {
            Messages::shk_recent_robbery(&shk, speaks, loc)
        } else {
            match self.shk_chat_business(shkp, &shk, speaks) {
                Some(line) => line,
                None => return,
            }
        };
        say(events, &line);
    }

    /// C `shk_chat`'s end: a surcharge, his purse, Izchak's sayings, shoplifters.
    // C: shk.c shk_chat
    fn shk_chat_business(&mut self, shkp: ActorId, shk: &str, speaks: bool) -> Option<String> {
        let loc = self.locale;
        if self.eshk(shkp).is_some_and(|e| e.surcharge) {
            let he = self.noit_pronoun(shkp, Pronoun::He);
            return Some(Messages::shk_watching_you(shk, speaks, he, loc));
        }
        // C money_cnt(shkp->minvent)
        let shkmoney: i64 = self
            .minvent(shkp)
            .into_iter()
            .filter(|&o| self.arena.items[o].class == ItemClass::Coin)
            .map(|o| i64::from(self.arena.items[o].quantity))
            .sum();
        if shkmoney < 50 {
            Some(Messages::shk_business(shk, speaks, false, loc))
        } else if shkmoney > 4000 {
            Some(Messages::shk_business(shk, speaks, true, loc))
        } else if self.is_izchak(shkp, false) {
            speaks.then(|| {
                let roll = self.rn2(Messages::IZCHAK_SPEAKS);
                Messages::izchak_speaks(roll, &self.shkname(shkp), loc)
            })
        } else {
            speaks.then(|| Messages::shk_shoplifters(shk, loc))
        }
    }

    /// C `price_quote(first_obj)`: the keeper quotes the price of the goods the hero
    /// looks at, from `first_obj` on along its square: one aloud, more in a list (C's
    /// window, here lines of the log).
    // not modelled: the ball and chain, at no charge (M7); SetVoice (M8)
    // C: shk.c price_quote
    pub fn price_quote(&mut self, first_obj: ItemId, events: &mut Vec<GameEvent>) {
        let rmno = self.inside_shop(self.hero_coord());
        let Some(shkp) = self.shop_keeper(rmno).filter(|&s| self.inhishop(s)) else {
            return;
        };
        let mut goods = self.objects_from(first_obj);
        goods.retain(|&o| self.arena.items[o].class != ItemClass::Coin);
        let (mut cost, mut contentsonly, mut rows) = (0, false, Vec::new());
        for &otmp in &goods {
            (cost, contentsonly) = self.quoted_cost(otmp, shkp);
            let cur = self.currency_of_price(cost);
            let each = self.arena.items[otmp].quantity > 1;
            let price = cur.as_deref().map(|cur| (cost, cur, each));
            let name = self.doname(otmp);
            rows.push(Messages::shk_quote_row(
                &name,
                contentsonly,
                price,
                self.locale,
            ));
        }
        if rows.len() != 1 {
            if !rows.is_empty() {
                say(events, Messages::shk_fine_goods(self.locale));
            }
            rows.iter().for_each(|row| say(events, row));
            return;
        }
        let name = self.doname(first_obj);
        let line = if cost == 0 {
            Messages::shk_quote_no_charge(&name, self.locale)
        } else {
            let cur = self.currency(cost);
            let each = self.arena.items[first_obj].quantity > 1;
            let tail = if contentsonly {
                "."
            } else {
                self.shk_embellish(first_obj, cost)
            };
            Messages::shk_quote_price(&name, contentsonly, cost, &cur, each, tail, self.locale)
        };
        say(events, &line);
    }

    /// `price_quote`: what `otmp` costs with its contents, and whether only they cost.
    // C: shk.c price_quote
    fn quoted_cost(&mut self, otmp: ItemId, shkp: ActorId) -> (i64, bool) {
        let mut cost = if self.arena.items[otmp].obj.no_charge {
            0
        } else {
            self.get_cost(otmp, shkp)
        };
        let own = cost;
        if self.has_contents(otmp) {
            cost += self.contained_cost(otmp, shkp, 0, false, false);
        }
        if is_pudding(self.otyp(otmp)) {
            cost *= self.get_pricing_units(otmp); // always quan 1, vary by wt
        }
        (cost, own == 0 && cost != 0)
    }

    /// `currency(cost)` of a price; none at no charge.
    fn currency_of_price(&mut self, cost: i64) -> Option<String> {
        (cost != 0).then(|| self.currency(cost).to_string())
    }

    /// C's `otmp = first_obj; otmp; otmp = otmp->nexthere`: the objects of the square of
    /// `first_obj`, from it on.
    fn objects_from(&self, first_obj: ItemId) -> Vec<ItemId> {
        let Some(ItemLocation::Floor(at)) = self.arena.items.get(first_obj).map(|o| &o.location)
        else {
            return vec![first_obj];
        };
        let at = *at;
        let here = self.arena.items_at_floor(at);
        let from = here.iter().position(|&o| o == first_obj).unwrap_or(0);
        here[from..].to_vec()
    }

    /// C `shk_embellish(itm, cost)`: the words after a price: a one in three chance of
    /// praise, else an artifact's "one of a kind".
    // C: shk.c shk_embellish
    fn shk_embellish(&mut self, itm: ItemId, cost: i64) -> &'static str {
        let loc = self.locale;
        if self.rn2(3) == 0 {
            let mut choice = self.rn2(5);
            if choice == 0 {
                choice = if cost < 100 {
                    1
                } else if cost < 500 {
                    2
                } else {
                    3
                };
            }
            if choice == 4 && cost < 10 {
                return Messages::shk_embellish(0, false, false, loc);
            }
            let o = self.arena.items[itm].class;
            let magic = match self.otyp(itm) {
                Some(k) if self.oc_name_known(k) => objclass_of(k).magic,
                _ => matches!(
                    o,
                    ItemClass::Amulet
                        | ItemClass::Ring
                        | ItemClass::Wand
                        | ItemClass::Potion
                        | ItemClass::Scroll
                        | ItemClass::Spellbook
                ),
            };
            return Messages::shk_embellish(choice, o == ItemClass::Food, magic, loc);
        }
        let artifact = self.arena.items[itm].artifact_id.is_some();
        Messages::shk_embellish(if artifact { 5 } else { 0 }, false, false, loc)
    }

    /// C `shop_object(x, y)`: the goods at `at` a #chat asks the price of, while their
    /// shopkeeper is in his shop, not angry and able to speak; called by `dotalk` (C1).
    // C: shk.c shop_object
    pub fn shop_object(&mut self, at: Coord) -> Option<ItemId> {
        let rmno = self.in_rooms(at, SHOPBASE).first().copied().unwrap_or(0);
        let shkp = self.shop_keeper(rmno).filter(|&s| self.inhishop(s))?;
        let otmp = self
            .arena
            .items_at_floor(at)
            .into_iter()
            .find(|&o| self.arena.items[o].class != ItemClass::Coin)?;
        // note: otmp might have ->no_charge set, but that's ok
        let notangry = self.arena.actors[shkp].is_peaceful;
        (self.costly_spot(at) && notangry && !self.muteshk(shkp)).then_some(otmp)
    }

    /// C `getcad(shkp, dmgstr, x, y, uinshp, animal, pursue)`: the keeper's outcry at the
    /// damage `dmgstr` done to his shop at `at`, and his pursuit.
    // not modelled: SetVoice (M8)
    // C: shk.c getcad
    #[allow(clippy::too_many_arguments)]
    pub fn getcad(
        &mut self,
        shkp: ActorId,
        dmgstr: &str,
        at: Coord,
        uinshp: bool,
        animal: bool,
        pursue: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let dugwall = dmgstr == "dig into" || dmgstr == "damage";
        let loc = self.locale;
        if self.muteshk(shkp) {
            if animal && !self.mon_helpless(shkp) {
                self.yelp(shkp, events);
            }
        } else {
            let someone = !(pursue || uinshp || !um_dist(self.hero_coord(), at, 1));
            if !self.deaf() {
                if someone {
                    say(events, &Messages::shk_shouts(&self.shknam_cap(shkp), loc));
                }
                say(
                    events,
                    &Messages::shk_how_dare(someone, dmgstr, dugwall, loc),
                );
            } else {
                let angry = Messages::shk_angrytext(self.rn2(Messages::SHK_ANGRYTEXTS), loc);
                let (shk, his) = (self.shknam_cap(shkp), self.noit_pronoun(shkp, Pronoun::His));
                let line =
                    Messages::shk_angry_that(&shk, angry, someone, dmgstr, his, dugwall, loc);
                say(events, &line);
            }
        }
        self.hot_pursuit(shkp, events);
    }

    /// C `cad(altusage)`: what a keeper calls the hero by her form's gender; `altusage`
    /// gives the cry `"Cad!  `.
    // not modelled: mon_nam(&youmonst), called only to snag a string buffer, whose
    // name C overwrites (M8)
    // C: shk.c cad
    pub fn cad(&self, altusage: bool) -> &'static str {
        let gender = if self.youmonst_data().is_some_and(is_demon) {
            3
        } else {
            self.poly_gender()
        };
        Messages::shk_cad(gender, altusage, self.locale)
    }
}
