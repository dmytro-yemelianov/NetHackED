//! Throwing the hero's gold (C `dothrow.c` `throw_gold`) and the monster that
//! it reaches (`dokick.c` `ghitm`): the greedy catch it, a soldier may take it
//! as a bribe.

use nethacked_arena::{ActorId, ActorRecord, ItemId};
use nethacked_core::ac::ArmorSlot;
use nethacked_data::{MonsterDef, MonsterSpeciesId as Species};
use nethacked_i18n::{GoldThanks, Messages};
use nethacked_types::Direction;

use super::flight::{closed_door, isok, zap_pos};
use super::Shot;
use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};
use crate::Attr;

/// What a soldier wants for a bribe; nothing buys a watchman.
// C: part of `ghitm` (dokick.c)
fn goldreqd(mon: &MonsterDef) -> i64 {
    match mon.id {
        Some(Species::SOLDIER) => 100,
        Some(Species::SERGEANT) => 250,
        Some(Species::LIEUTENANT) => 500,
        Some(Species::CAPTAIN) => 750,
        _ => 0,
    }
}

impl SimulationWorld {
    /// `t$`: throws the gold of the purse, or `count` of it, toward `dir`;
    /// whether time passes. A throw that is cancelled or aimed at the hero
    /// puts the gold back; the draw of its split stays drawn.
    // C: part of `dothrow` and `throw_obj` (dothrow.c)
    pub(crate) fn dothrow_gold(
        &mut self,
        count: Option<u32>,
        dir: Option<Direction>,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        if !self.ok_to_throw(events) {
            return false;
        }
        let Some(gold) = self.getobj_gold(count) else {
            return false;
        };
        let Some(dir) = dir.and_then(|dir| self.getdir(dir, events)) else {
            self.unsplit_purse(gold); // dothrow.c:239, a cancelled direction
            return false;
        };
        self.throw_gold(gold, dir, events)
    }

    /// The gold `obj`, out of the purse, flies toward `dir`. Its range has no
    /// least value, unlike a missile's: too much gold falls at her feet.
    // C: dothrow.c throw_gold
    fn throw_gold(&mut self, obj: ItemId, dir: Direction, events: &mut Vec<GameEvent>) -> bool {
        if dir == Direction::None {
            say(events, Messages::cannot_throw_gold_at_yourself(self.locale));
            self.unsplit_purse(obj);
            return false;
        }
        self.freeinv(obj, events);
        if let Some(mon) = self.engulfer() {
            let into = self.engulfer_entrails(mon);
            say(events, &Messages::gold_disappears_into(&into, self.locale));
            self.add_to_minv(mon, obj, events);
            return true;
        }
        let mut shot = Shot::new(dir, self.hero_coord());
        if shot.dz < 0 {
            self.gold_falls_back(events);
        } else if shot.dz == 0 && self.gold_has_a_way(&shot) {
            let owt = self.arena.items[obj].weight as i32;
            let range = self.acurrstr() / 2 - owt / 40;
            let mon = self.bhit(obj, &mut shot, (range, false), events);
            if !self.arena.items.contains_key(obj) {
                return true; // object is gone
            }
            let gone = match mon {
                Some(mon) => self.ghitm(mon, obj, events), // was it caught?
                None => self.ship_object(obj, shot.bhitpos, false, events),
            };
            if gone {
                return true;
            }
        }
        if self.flooreffects(obj, shot.bhitpos, "fall", events) {
            return true;
        }
        if shot.dz > 0 {
            let surface = self.surface(shot.bhitpos);
            say(events, &Messages::gold_hits(surface, self.locale));
        }
        self.place_object_with(obj, shot.bhitpos, events);
        if self.hero_rooms.ushops[0] != 0 {
            self.sellobj(obj, shot.bhitpos, events);
        }
        self.stackobj(obj, events);
        true
    }

    /// The gold thrown up comes down on the hero's head.
    // C: part of `throw_gold` (dothrow.c)
    fn gold_falls_back(&mut self, events: &mut Vec<GameEvent>) {
        if self.is_airlevel() || self.plight.uinwater || self.is_waterlevel() {
            return;
        }
        let ceiling = self.ceiling(self.hero_coord());
        say(events, &Messages::gold_falls_back(ceiling, self.locale));
        if let Some(uarmh) = self.worn_in(ArmorSlot::Helmet) {
            let helm = self.helm_simple_name(uarmh);
            say(events, &Messages::fortunately_wearing(helm, self.locale));
        }
    }

    /// Whether the gold has a place to move into.
    // C: part of `throw_gold` (dothrow.c)
    fn gold_has_a_way(&self, shot: &Shot) -> bool {
        let (x, y) = (shot.bhitpos.x as isize, shot.bhitpos.y as isize);
        isok(x + shot.dx, y + shot.dy).is_some_and(|next| {
            let tile = self.level.get_tile(next);
            zap_pos(tile) && !closed_door(tile)
        })
    }

    /// `gold` reaches the monster `mtmp`; whether it was caught. Who does not
    /// care for gold is angry about it.
    // C: dokick.c ghitm
    pub(super) fn ghitm(
        &mut self,
        mtmp: ActorId,
        gold: ItemId,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let Some(mon) = self.arena.actors.get(mtmp).cloned() else {
            return false;
        };
        let data = self.ruleset.monster_for_actor(&mon).cloned();
        let flag = |flag| data.as_ref().is_some_and(|d| d.has_flag(flag));
        let (shk, priest, guard) = (mon.mon.isshk, mon.mon.ispriest, mon.mon.isgd);
        if !flag("greedy") && !shk && !priest && !guard && !flag("merc") {
            self.wakeup(mtmp, true, events);
            let name = self.obj_name_observe(gold);
            let who = self.mon_nam(&mon);
            say(
                events,
                &Messages::gold_misses(name.obj(), &who, self.locale),
            );
            return false;
        }
        if !mon.mon.mcanmove {
            self.gold_hits_harmlessly(&mon, gold, events);
            return false;
        }
        let was_sleeping = mon.mon.msleeping;
        self.arena.actors[mtmp].mon.msleeping = false; // indeterminate sleep
        self.finish_meating(mtmp);
        let value = i64::from(self.arena.items[gold].quantity);
        if !guard && self.rn2(4) == 0 {
            self.setmangry(mtmp, true, events); // not always pleasing
        }
        if self.compute_perception().0.contains(&mon.coord) {
            let who = self.mon_nam(&mon);
            let line = if was_sleeping {
                Messages::awakens_and_catches_the_gold(&who, self.locale)
            } else {
                Messages::catches_the_gold(&who, self.locale)
            };
            say(events, &line);
        }
        self.mpickobj(mtmp, gold, events);
        let peaceful = self.arena.actors[mtmp].is_peaceful;
        if shk {
            self.gold_pays_shk(mtmp, value, events);
            return true;
        }
        let thanks = match (data, peaceful) {
            (_, true) if priest => GoldThanks::Contribution,
            (_, false) if priest => GoldThanks::Scum,
            _ if guard => self.guard_takes_gold(peaceful),
            (Some(data), _) if nethacked_data::mondata::is_mercenary(&data) => {
                self.bribe_soldier(mtmp, &data, value)
            }
            _ => return true,
        };
        say(events, Messages::gold_thanks(thanks, self.locale));
        true
    }

    /// What the vault's guard says to gold thrown at him, by what the hero
    /// still has (dokick.c:352).
    // C: dokick.c ghitm
    fn guard_takes_gold(&self, peaceful: bool) -> GoldThanks {
        if self.money_cnt() != 0 {
            GoldThanks::DropTheRest
        } else if self.hidden_gold(true) != 0 {
            GoldThanks::HiddenGold
        } else {
            GoldThanks::MoveAlong { peaceful }
        }
    }

    /// `gold` hits `mon`, who cannot move, too light to do real damage.
    // C: part of `ghitm` (dokick.c)
    fn gold_hits_harmlessly(
        &mut self,
        mon: &ActorRecord,
        gold: ItemId,
        events: &mut Vec<GameEvent>,
    ) {
        if self.canseemon(mon) {
            let name = self.obj_name_observe(gold);
            let who = self.mon_nam(mon);
            let line = Messages::gold_hits_harmlessly(name.obj(), &who, self.locale);
            say(events, &line);
        }
    }

    /// The shopkeeper `shkp` has caught gold of `value`: it pays what was
    /// robbed from him, and the rest of a peaceful one is the hero's credit.
    // C: dokick.c ghitm
    fn gold_pays_shk(&mut self, shkp: ActorId, value: i64, events: &mut Vec<GameEvent>) {
        let Some(robbed) = self.eshk(shkp).map(|e| e.robbed) else {
            return;
        };
        let peaceful = self.arena.actors[shkp].is_peaceful;
        if robbed != 0 {
            let robbed = (robbed - value).max(0);
            let his = self.mhis(shkp);
            say(
                events,
                &Messages::amount_covers_losses(robbed != 0, his, self.locale),
            );
            if let Some(e) = self.arena.actors[shkp].mon.eshk.as_deref_mut() {
                e.robbed = robbed;
            }
            if robbed == 0 {
                self.make_happy_shk(shkp, false, events);
            }
        } else if peaceful {
            let Some(e) = self.arena.actors[shkp].mon.eshk.as_deref_mut() else {
                return;
            };
            e.credit += value;
            let credit = e.credit;
            let unit = self.currency(credit);
            say(
                events,
                &Messages::gold_in_credit(credit, &unit, self.locale),
            );
        } else {
            say(events, Messages::gold_thanks(GoldThanks::Scum, self.locale));
        }
    }

    /// The soldier `mtmp` has caught gold of `value`: what it says, and
    /// whether it is peaceful now.
    // C: part of `ghitm` (dokick.c)
    fn bribe_soldier(&mut self, mtmp: ActorId, data: &MonsterDef, value: i64) -> GoldThanks {
        let was_angry = !self.arena.actors[mtmp].is_peaceful;
        let mut goldreqd = goldreqd(data);
        if goldreqd > 0 && self.rn2(3) != 0 {
            let more = i64::from(self.hero_level()) * i64::from(self.rn2(5));
            goldreqd += (i64::from(self.player_gold) + more) / i64::from(self.acurr(Attr::Cha));
            if value > goldreqd {
                self.arena.actors[mtmp].is_peaceful = true;
            }
        }
        match (self.arena.actors[mtmp].is_peaceful, was_angry) {
            (false, _) if goldreqd > 0 => GoldThanks::NotEnough,
            (false, _) => GoldThanks::NoBribes,
            (true, true) => GoldThanks::ThatShouldDo,
            (true, false) => GoldThanks::Tip {
                lady: self.flags_female(),
            },
        }
    }
}
