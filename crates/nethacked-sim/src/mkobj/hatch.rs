//! Eggs that hatch (C timeout.c `hatch_egg`).

use nethacked_arena::{ActorId, ItemId, ItemLocation};
use nethacked_data::MonsterSound as Ms;
use nethacked_i18n::monnam::{a_monnam, m_monnam};
use nethacked_i18n::{an, ing_suffix, makeplural, HatchedFrom, Messages};
use nethacked_types::Coord;

use super::species::{big_to_little, Mndx};
use crate::events::GameEvent;
use crate::mon_types::MmFlags;
use crate::monmove::gait::gait;
use crate::mvitals::{G_EXTINCT, G_GENOD};
use crate::world::{say, SimulationWorld};

/// What `hatch_egg` knows of the egg that hatches.
struct Hatching {
    egg: ItemId,
    at: Coord,
    mnum: Mndx,
    yours: bool,
    /// Hatched while she was away.
    silent: bool,
    /// She sees the place.
    seen: bool,
}

/// C `cry_sound(mtmp)`: what a hatchling does.
// C: sounds.c cry_sound
fn cry_sound(msound: Ms, eel: bool) -> &'static str {
    match msound {
        Ms::Hiss => "hiss",
        Ms::Roar | Ms::Growl => "growl",
        Ms::Chirp => "chirp",
        Ms::Buzz => "buzz",
        Ms::Sqawk => "screech",
        Ms::Grunt => "grunt",
        Ms::Mumble => "mumble",
        // "chitter": have silent critters make some noise
        _ if eel => "gurgle",
        _ => "chitter",
    }
}

impl SimulationWorld {
    /// C `hatch_egg(arg, timeout)`: the timer of an egg.
    // C: timeout.c hatch_egg
    pub(crate) fn hatch_egg(&mut self, egg: ItemId, timeout: u64, events: &mut Vec<GameEvent>) {
        // sterilized while waiting
        let Some(parent) = self.corpsenm(egg) else {
            return;
        };
        let id = self.ruleset.monsters[parent].id;
        let mnum = (id.and_then(|m| self.species_index(big_to_little(m)))).unwrap_or(parent);
        // the identity of one's father is learned, not innate
        let laid = self.arena.items[egg].enchantment != 0;
        let yours = laid || (!self.hero_female() && self.is_carried(egg) && self.rn2(2) == 0);
        // only can hatch when in the pack, on the floor or carried by a monster
        let Some(at) = self.get_obj_location(egg) else {
            return;
        };
        let silent = timeout != self.scheduler.turn;
        let seen = self.cansee(at) && !silent;
        let hatching = Hatching {
            egg,
            at,
            mnum,
            yours,
            silent,
            seen,
        };
        let (mon, hatchcount) = self.hatchlings(&hatching, events);
        let Some(mon) = mon else {
            return;
        };
        if self.tell_hatching(&hatching, mon, hatchcount > 1, events) && seen {
            self.learn_egg_type(mnum);
        }
        self.egg_is_hatched(egg, at, events);
    }

    /// Makes the hatchlings: one of them, and how many came of the stack.
    // C: part of timeout.c hatch_egg
    fn hatchlings(&mut self, h: &Hatching, events: &mut Vec<GameEvent>) -> (Option<ActorId>, u32) {
        let hatchcount = self.rnd(self.arena.items[h.egg].quantity);
        let def = self.ruleset.monsters[h.mnum].clone();
        if def.is_unique || self.mv_has(h.mnum, G_GENOD | G_EXTINCT) {
            return (None, hatchcount);
        }
        let carried = self.is_carried(h.egg);
        let dragon = def.glyph == 'D';
        let (mut mon, mut left) = (None, hatchcount);
        let flags = MmFlags::NO_MINVENT | MmFlags::NOMSG;
        while left > 0 {
            let place = self.enexto(h.at, &def);
            let made = place.and_then(|cc| self.makemon(Some(h.mnum), Some(cc), flags, events));
            let Some(new) = made else {
                break;
            };
            mon = Some(new);
            // tame if your own egg hatches while you're on the same dungeon
            // level, or any dragon egg which hatches in your inventory
            if ((h.yours && !h.silent) || (carried && dragon))
                && self.tamedog(new, None, false, events)
                && carried
                && !dragon
            {
                self.arena.actors[new].tameness = 20;
            }
            if self.mv_has(h.mnum, G_EXTINCT) {
                break; // just made last one
            }
            left -= 1;
        }
        self.arena.items[h.egg].quantity -= hatchcount - left;
        (mon, hatchcount - left)
    }

    /// What she sees, hears or feels; whether she knows the egg now.
    // C: part of timeout.c hatch_egg
    fn tell_hatching(
        &mut self,
        h: &Hatching,
        mon: ActorId,
        siblings: bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let name = m_monnam(&self.monster_view(mon), self.locale);
        let who = match siblings {
            true => format!("some {}", makeplural(&name)),
            false => an(&name),
        };
        let how = (self.mdat(mon)).map_or("drop".to_string(), |d| {
            Messages::locomotion(gait(d), "drop", self.locale)
        });
        let you = self.you_see();
        match self.arena.items[h.egg].location {
            ItemLocation::CarriedBy(owner) if owner == self.player_id => {
                let line = match h.seen {
                    false => Messages::hatches_unseen(self.you_feel(), &how, self.locale),
                    true => {
                        let from = HatchedFrom::YourPack;
                        Messages::hatches_out_of(you, &who, &how, from, self.locale)
                    }
                };
                say(events, &line);
                self.hatchling_cries(h, mon, siblings, events);
                true // even if you are blind
            }
            ItemLocation::Floor(_) if h.seen => {
                say(events, &Messages::see_hatch(you, &who, self.locale));
                true
            }
            ItemLocation::CarriedBy(owner) if h.seen => {
                let carrier = &self.arena.actors[owner];
                // egg carrying monster might be invisible
                let visible = self.canseemon(carrier)
                    && (carrier.mon.wormno == 0 || self.cansee(carrier.coord));
                let owner = a_monnam(&self.monster_view(owner), self.locale);
                let from = if visible {
                    HatchedFrom::PackOf(&owner)
                } else if self.is_pool(self.arena.actors[mon].coord) {
                    HatchedFrom::Water
                } else {
                    HatchedFrom::Air
                };
                let line = Messages::hatches_out_of(you, &who, &how, from, self.locale);
                say(events, &line);
                visible
            }
            _ => false,
        }
    }

    // C: part of timeout.c hatch_egg
    fn hatchling_cries(
        &mut self,
        h: &Hatching,
        mon: ActorId,
        siblings: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let (msound, class) = (self.mdat(mon)).map_or((Ms::Silent, ' '), |d| (d.msound, d.glyph));
        let deaf = self.deaf();
        if h.yours {
            let cry = ing_suffix(cry_sound(msound, class == ';'));
            let heard = msound != Ms::Silent && !deaf;
            let sure = self.arena.items[h.egg].enchantment != 0;
            let female = self.hero_female();
            let line = Messages::cries_for_you(siblings, &cry, heard, female, sure, self.locale);
            say(events, &line);
        } else if class == 'D' && !deaf {
            let words = Messages::gleep(self.locale);
            say(events, &Messages::verbalize(words, self.locale)); // Mything eggs :-)
        }
    }

    /// The rest of the stack gets a new, short timer; the last egg is gone.
    // C: part of timeout.c hatch_egg
    fn egg_is_hatched(&mut self, egg: ItemId, at: Coord, events: &mut Vec<GameEvent>) {
        if self.arena.items[egg].quantity > 0 {
            let when = self.rnd(12);
            self.attach_egg_hatch_timeout(egg, u64::from(when));
            self.container_weight(egg);
        } else if self.is_carried(egg) {
            self.useup(egg);
        } else {
            self.obj_extract_self(egg);
            self.obfree(egg);
            if let Some(mon) = self.m_at(at).filter(|&m| m != self.player_id) {
                self.hideunder(mon, events);
            }
        }
    }
}
