//! A leprechaun's theft (C steal.c `somegold`, `findgold`, `stealgold`): gold
//! from between the hero's feet or from her purse.

use nethacked_arena::{ActorId, ItemLocation};
use nethacked_data::{mondata, ItemKindId as K};
use nethacked_i18n::monnam::{monnam_cap, y_monnam};
use nethacked_i18n::{makeplural, Messages};
use nethacked_types::LARGEST_INT;

use crate::events::GameEvent;
use crate::mtravel::RLOC_MSG;
use crate::trap::parts::Part;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `somegold(lmoney)`: how much of `lmoney` a thief takes, all of less
    /// than 50, else a random part above a floor that grows with it.
    // C: steal.c somegold
    pub(crate) fn somegold(&mut self, lmoney: u32) -> u32 {
        let igold = lmoney.min(LARGEST_INT) as i32;
        let floor = match igold {
            ..50 => return igold as u32, // all gold
            50..100 => 25,
            100..500 => 50,
            500..1000 => 100,
            1000..5000 => 500,
            5000..10000 => 1000,
            _ => 5000,
        };
        self.rn1((igold - floor + 1) as u32, floor) as u32
    }

    /// C `stealgold(mtmp)`: gold on the hero's square goes first (when it is
    /// more than hers, or 1 in 5), else some of her purse; the thief may
    /// teleport and flees.
    // C: steal.c stealgold
    pub fn stealgold(&mut self, mtmp: ActorId, events: &mut Vec<GameEvent>) {
        let here = self.arena.items_at_floor(self.hero_coord());
        // skip lesser coins on the floor
        let fgold = here
            .into_iter()
            .find(|o| self.otyp(*o) == Some(K::GOLD_PIECE));
        // Do you have real gold? C findgold(gi.invent): the purse
        let ygold = (self.player_gold > 0).then_some(self.player_gold);
        if let Some(fgold) = fgold
            .filter(|g| ygold.is_none_or(|y| self.arena.items[*g].quantity > y) || self.rn2(5) == 0)
        {
            self.arena.set_location(fgold, ItemLocation::Limbo);
            self.add_to_minv(mtmp, fgold, events);
            self.snatch_line(mtmp, events);
            if ygold.is_none() || self.rn2(5) == 0 {
                self.thief_gets_away(mtmp, events);
            }
        } else if let Some(quan) = ygold {
            let def = self.ruleset.item_by_id(K::GOLD_PIECE);
            let gold_price = def.map_or(1, |d| d.cost);
            let tmp = self.somegold(self.player_gold).div_ceil(gold_price);
            // splitobj, then freeinv: the purse's part; not modelled:
            // setnotworn() of quivered gold, the purse being a count (M7)
            let ygold = self.purse_coins(tmp.min(quan));
            self.add_to_minv(mtmp, ygold, events);
            say(events, Messages::purse_lighter(self.locale));
            self.thief_gets_away(mtmp, events);
            // not modelled: disp.botl, the status line is drawn every step
        }
    }

    /// steal.c:76-93: "<Mon> quickly snatches some gold from between your
    /// feet!" ("beneath" for a hero who levitates or flies, "coils" for a
    /// slithy one).
    fn snatch_line(&mut self, mtmp: ActorId, events: &mut Vec<GameEvent>) {
        if let Some(steed) = self.usteed() {
            return self.snatch_from_steed(mtmp, steed, events);
        }
        let feet = makeplural(self.body_part(self.player_id, Part::Foot));
        let coils = self.youmonst_data().is_some_and(mondata::slithy);
        let what = match coils {
            true => "coils",
            // [ avoid "between your rear regions" :-]
            false => feet.strip_prefix("rear ").unwrap_or(&feet),
        };
        let beneath = self.levitation() || self.flying();
        let who = monnam_cap(&self.monster_view(mtmp), self.locale);
        say(
            events,
            &Messages::snatches_gold(&who, beneath, (what, coils), self.locale),
        );
    }

    /// The gold lay between the feet of her steed.
    // C: part of steal.c stealgold
    fn snatch_from_steed(&mut self, mtmp: ActorId, steed: ActorId, events: &mut Vec<GameEvent>) {
        let feet = makeplural(self.body_part(steed, Part::Foot));
        let what = match self.mdat(steed).is_some_and(mondata::slithy) {
            true => "coils",
            false => feet.strip_prefix("rear ").unwrap_or(&feet),
        };
        let whose = y_monnam(&self.monster_view(steed), self.locale);
        let who = monnam_cap(&self.monster_view(mtmp), self.locale);
        let beneath = self.levitation() || self.flying();
        let line = Messages::snatches_gold_from_steed(&who, beneath, (&whose, what), self.locale);
        say(events, &line);
    }

    /// steal.c:95-97, 111-113: the thief teleports if she can, and flees.
    fn thief_gets_away(&mut self, mtmp: ActorId, events: &mut Vec<GameEvent>) {
        if !self.tele_restrict(mtmp, events) {
            self.rloc(mtmp, RLOC_MSG, events);
        }
        self.monflee(mtmp, 0, false, false, events);
    }
}
