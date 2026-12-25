//! What a burning object does when its timer runs out (C timeout.c
//! `burn_object`): it warns, burns on or is used up.

use nethacked_arena::{ItemId, ItemLocation};
use nethacked_data::ItemKindId as K;
use nethacked_i18n::grammar::{an, s_suffix};
use nethacked_i18n::monnam::monnam_cap;
use nethacked_i18n::{Candles, LightAt, Messages};
use nethacked_types::{Coord, Locale};

use crate::world::say;
use crate::{GameEvent, SimulationWorld};

/// What `burn_object` finds out before it speaks.
#[derive(Clone, Copy)]
struct Burnt {
    obj: ItemId,
    menorah: bool,
    many: bool,
    /// Where it is, unless it is in a container, buried or on its way.
    at: Option<Coord>,
    /// It lies on the floor.
    floor: bool,
    /// The hero sees where it is.
    canseeit: bool,
    /// She feels the heat of the lamp or candle she carries end.
    bytouch: bool,
}

/// How a line names the light in someone's hands.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Named {
    /// `Shk_Your(whose, obj)`.
    Whose,
    /// `Yname2(obj)`.
    Yname2,
}

impl SimulationWorld {
    /// C `burn_object(arg, timeout)`: the timer of a lamp, a candle, the
    /// candelabrum or burning oil that was due on turn `timeout`.
    // C: timeout.c burn_object
    pub(crate) fn burn_object(&mut self, obj: ItemId, timeout: u64, events: &mut Vec<GameEvent>) {
        let otyp = self.otyp(obj);
        let menorah = otyp == Some(K::CANDELABRUM_OF_INVOCATION);
        // timeout while away
        if timeout != self.scheduler.turn {
            let how_long = self.scheduler.turn as i64 - timeout as i64;
            return self.burnt_while_away(obj, how_long, events);
        }
        let at = self.get_obj_location(obj);
        let b = Burnt {
            obj,
            menorah,
            many: match menorah {
                true => self.spe(obj) > 1,
                false => self.arena.items[obj].quantity > 1,
            },
            at,
            floor: matches!(self.arena.items[obj].location, ItemLocation::Floor(_)),
            canseeit: at.is_some_and(|at| !self.blind() && self.cansee(at)),
            bytouch: self.is_carried(obj) && otyp != Some(K::BRASS_LANTERN),
        };
        match otyp {
            Some(K::POT_OIL) => self.oil_burns_away(b, events),
            Some(K::BRASS_LANTERN | K::OIL_LAMP) => self.lamp_burns(b, events),
            _ if menorah || self.is_candle(obj) => self.candles_burn(b, events),
            _ => {} // C impossible: unexpected obj
        }
    }

    /// `burn_object` of an object on a level the hero was away from for
    /// `how_long` turns after its timer.
    // C: part of `burn_object` (timeout.c)
    fn burnt_while_away(&mut self, obj: ItemId, how_long: i64, events: &mut Vec<GameEvent>) {
        if how_long < self.arena.items[obj].obj.age {
            self.arena.items[obj].obj.age -= how_long;
            self.begin_burn(obj, true, events);
            return;
        }
        self.arena.items[obj].obj.age = 0;
        self.end_burn(obj, false);
        if self.otyp(obj) == Some(K::CANDELABRUM_OF_INVOCATION) {
            self.set_spe(obj, 0); // no more candles
            self.set_own_weight(obj);
        } else if self.is_candle(obj) || self.otyp(obj) == Some(K::POT_OIL) {
            // this object isn't carried by the hero, nor is it migrating
            let floor = match self.arena.items[obj].location {
                ItemLocation::Floor(at) => Some(at),
                _ => None,
            };
            self.obj_extract_self(obj);
            self.obfree(obj);
            if let Some(at) = floor {
                self.maybe_unhide_at(at, events);
            }
        }
    }

    /// `an(xname(obj))`, which observes the object.
    // C: part of `burn_object` (timeout.c)
    fn an_xname_observe(&mut self, obj: ItemId) -> String {
        let name = self.xname_observe(obj);
        match self.locale {
            Locale::En => an(&name),
            Locale::Uk => name,
        }
    }

    /// A line about the light where it is: nothing for one that no `case` of
    /// C's switches on `obj->where` names.
    // C: part of `burn_object` (timeout.c)
    fn light_line(
        &mut self,
        b: Burnt,
        named: Named,
        events: &mut Vec<GameEvent>,
        line: impl FnOnce(&mut Self, LightAt) -> String,
    ) {
        if b.at.is_none() {
            return;
        }
        let line = match (b.floor, named) {
            (true, _) => {
                let see = self.you_see();
                line(self, LightAt::Floor(see))
            }
            (false, Named::Whose) => {
                let whose = self.shk_your_cap(b.obj);
                line(self, LightAt::Held(&whose))
            }
            (false, Named::Yname2) => {
                let who = self.yname2_observe(b.obj);
                line(self, LightAt::Held(&who))
            }
        };
        say(events, &line);
    }

    /// A burning potion is used up.
    // C: part of `burn_object` (timeout.c)
    fn oil_burns_away(&mut self, b: Burnt, events: &mut Vec<GameEvent>) {
        if b.canseeit {
            self.light_line(b, Named::Whose, events, |w, at| {
                Messages::oil_burnt_away(at, w.locale)
            });
        }
        self.end_burn(b.obj, false);
        if self.is_carried(b.obj) {
            self.useupall(b.obj);
        } else {
            self.obj_extract_self(b.obj);
            self.obfree(b.obj);
        }
    }

    /// C `see_lamp_flicker(obj, tailer)`, only of a lamp she sees.
    // C: timeout.c see_lamp_flicker
    fn see_lamp_flicker(&mut self, b: Burnt, much: bool, events: &mut Vec<GameEvent>) {
        self.light_line(b, Named::Yname2, events, |w, at| {
            let name = w.floor_name(b);
            Messages::lamp_flickers(at, &name, much, w.locale)
        });
    }

    /// The `an(xname(obj))` of what lies on the floor; a held light is named
    /// already.
    fn floor_name(&mut self, b: Burnt) -> String {
        match b.floor {
            true => self.an_xname_observe(b.obj),
            false => String::new(),
        }
    }

    /// C `lantern_message(obj)`, only of a lantern she sees.
    // C: timeout.c lantern_message
    fn lantern_message(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        let loc = self.locale;
        match self.arena.items[obj].location {
            ItemLocation::CarriedBy(who) if who == self.player_id => {
                say(events, &Messages::lantern_dims(LightAt::Held("Your"), loc));
                if self.hallucination() {
                    say(events, Messages::no_batteries_yet(loc));
                }
            }
            ItemLocation::CarriedBy(mon) => {
                let whose = s_suffix(&monnam_cap(&self.monster_view(mon), loc));
                say(events, &Messages::lantern_dims(LightAt::Held(&whose), loc));
            }
            ItemLocation::Floor(_) => {
                let at = LightAt::Floor(self.you_see());
                say(events, &Messages::lantern_dims(at, loc));
            }
            _ => {}
        }
    }

    /// An oil lamp or a brass lantern warns, and goes out without fuel. Any
    /// other age is that of a lamp which got fuel while it was lit.
    // C: part of `burn_object` (timeout.c)
    fn lamp_burns(&mut self, b: Burnt, events: &mut Vec<GameEvent>) {
        let lantern = self.otyp(b.obj) == Some(K::BRASS_LANTERN);
        let age = self.arena.items[b.obj].obj.age;
        match age {
            150 | 100 | 50 | 25 if !b.canseeit => {}
            150 | 100 | 50 | 25 if lantern => self.lantern_message(b.obj, events),
            150 | 100 | 50 => self.see_lamp_flicker(b, age == 50, events),
            25 => self.light_line(b, Named::Yname2, events, |w, at| {
                let name = w.floor_name(b);
                Messages::lamp_about_to_go_out(at, &name, w.locale)
            }),
            0 => {
                // even if blind you'll know if holding it
                if (b.canseeit || b.bytouch) && lantern {
                    self.light_line(b, Named::Whose, events, |w, at| {
                        Messages::lantern_ran_out(at, w.locale)
                    });
                } else if b.canseeit || b.bytouch {
                    self.light_line(b, Named::Yname2, events, |w, at| {
                        let name = w.floor_name(b);
                        Messages::lamp_gone_out(at, &name, w.locale)
                    });
                }
                self.end_burn(b.obj, false);
            }
            _ => {}
        }
        if age != 0 {
            self.begin_burn(b.obj, true, events);
        }
    }

    /// Candles, or those of the candelabrum, get short and are consumed. Any
    /// other age is that of a candelabrum which got candles while it was lit.
    // C: part of `burn_object` (timeout.c)
    fn candles_burn(&mut self, b: Burnt, events: &mut Vec<GameEvent>) {
        let c = Candles {
            menorah: b.menorah,
            many: b.many,
        };
        let age = self.arena.items[b.obj].obj.age;
        match age {
            75 if b.canseeit => self.light_line(b, Named::Whose, events, |w, at| {
                Messages::candles_get_short(at, c, w.locale)
            }),
            15 if b.canseeit => self.light_line(b, Named::Whose, events, |w, at| {
                Messages::candles_flicker_low(at, c, w.locale)
            }),
            0 => return self.candles_are_consumed(b, events),
            _ => {}
        }
        self.begin_burn(b.obj, true, events);
    }

    /// The candles have burnt down: the candelabrum is empty, others are gone.
    // C: part of `burn_object` (timeout.c)
    fn candles_are_consumed(&mut self, b: Burnt, events: &mut Vec<GameEvent>) {
        // we know even if blind and in our inventory
        if (b.canseeit || b.bytouch) && b.menorah {
            self.light_line(b, Named::Whose, events, |w, at| {
                Messages::candelabrum_dies(at, b.many, w.locale)
            });
        } else if b.canseeit || b.bytouch {
            self.light_line(b, Named::Yname2, events, |w, at| {
                let name = match b.many && b.floor {
                    true => w.xname_observe(b.obj),
                    false => w.floor_name(b),
                };
                Messages::candles_consumed(at, &name, b.many, w.locale)
            });
            let shrieks = self.hallucination();
            if shrieks || !self.blind() {
                say(
                    events,
                    Messages::candle_flame_dies(shrieks, b.many, self.locale),
                );
            }
        }
        self.end_burn(b.obj, false);
        if b.menorah {
            self.set_spe(b.obj, 0); // no candles
            self.set_own_weight(b.obj);
        } else if self.is_carried(b.obj) {
            self.useupall(b.obj);
        } else {
            self.obj_extract_self(b.obj);
            if let Some(at) = b.at.filter(|_| b.floor) {
                self.maybe_unhide_at(at, events);
            }
            self.obfree(b.obj);
        }
    }
}
