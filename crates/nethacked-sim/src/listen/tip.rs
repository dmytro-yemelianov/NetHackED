//! The hero tips her hat to someone (C sounds.c).

use nethacked_arena::{ActorId, ItemId, MApType};
use nethacked_data::mondata::{humanoid, is_silent};
use nethacked_data::{ItemKindId as K, WornMask};
use nethacked_dungeon::level::Posed;
use nethacked_i18n::{monnam, Messages, TipLine};
use nethacked_types::{Coord, BOLT_LIM};

use crate::events::GameEvent;
use crate::monmove::isok;
use crate::mtravel::levels::helpless;
use crate::mtravel::STRAT_WAITMASK;
use crate::question::Aim;
use crate::uhitm::Shown;
use crate::world::{say, SimulationWorld};

/// Whom the hat is tipped to: C's variables after its loop.
#[derive(Default)]
struct Greeted {
    at: Option<Coord>,
    mtmp: Option<ActorId>,
    vismon: bool,
    unseen: bool,
    statue: bool,
}

impl SimulationWorld {
    /// C `tiphat()` up to its direction: whether it took time, which it
    /// does where she learns of a curse.
    // C: sounds.c tiphat
    pub(crate) fn tiphat(&mut self, events: &mut Vec<GameEvent>) -> bool {
        let Some(uarmh) = self.worn.uarmh else {
            return false;
        };
        let res = !self.bknown(uarmh);
        if self.cursed(uarmh, events) {
            return res;
        }
        let prompt = Messages::tip_hat_at_whom(self.locale).to_string();
        self.ask_aim(prompt, None, Aim::TipHat);
        false
    }

    /// The rest of `tiphat()`: whether it took time.
    // C: sounds.c tiphat
    pub(crate) fn tiphat_aimed(
        &mut self,
        dir: Option<(i32, i32, i32)>,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let Some(uarmh) = self.worn.uarmh else {
            return false;
        };
        let Some((dx, dy, dz)) = dir else {
            // she knows now that it is not cursed, and might have before
            return !self.bknown(uarmh);
        };
        let loc = self.locale;
        let hat = self.helm_simple_name(uarmh);
        say(events, &Messages::tip_hat(TipLine::Doffs(hat), loc));
        if (dx, dy) != (0, 0) {
            let met = self.tipped_to(dx, dy);
            self.answers_the_hat(met, events);
            return true;
        }
        match self.usteed().filter(|_| dz > 0) {
            Some(steed) if helpless(&self.arena.actors[steed]) => {
                let who = monnam::monnam_cap(&self.monster_view(steed), loc);
                say(events, &Messages::doesnt_notice(&who, loc));
            }
            Some(steed) => {
                self.domonnoise(steed, events);
            }
            None if dz != 0 => {
                let line = Messages::tip_hat(TipLine::NoOne { up: dz < 0 }, loc);
                say(events, &line);
            }
            None => say(events, &Messages::tip_hat(TipLine::Lout, loc)),
        }
        true
    }

    /// The first creature, or what looks like one, in the direction.
    // C: part of tiphat (sounds.c)
    fn tipped_to(&self, dx: i32, dy: i32) -> Greeted {
        let here = self.hero_coord();
        let mut met = Greeted::default();
        for range in 1..=BOLT_LIM + 1 {
            let to = isok(here.x as i32 + range * dx, here.y as i32 + range * dy);
            let Some(at) = to.filter(|c| range <= 1 || self.couldsee(*c)) else {
                break;
            };
            met = self.greeted_at(at);
            let hallu = met.statue && self.hallucination();
            // an unseen monster next to her answers if it can
            let near = range == 1
                && met.mtmp.is_some_and(|m| {
                    let quiet = self.mdat(m).is_none_or(is_silent);
                    self.responsive_mon_at(at.x as i32, at.y as i32).is_some() && !quiet
                });
            let tile = self.level.get_tile(at);
            let open = tile.accessible() || *tile == nethacked_types::Tile::IronBars;
            if met.vismon || met.unseen || hallu || near || !open {
                break;
            }
        }
        met
    }

    // C: part of tiphat (sounds.c)
    fn greeted_at(&self, at: Coord) -> Greeted {
        let mut mtmp = self.m_at(at);
        let mut vismon = mtmp.is_some_and(|m| self.canseemon(&self.arena.actors[m]));
        let glyph = self.glyph_at(at);
        let unseen = matches!(glyph, Shown::Invisible);
        let statue_otyp = u32::from(K::STATUE.obj_index().c_otyp());
        let glyph_is_statue = match glyph {
            Shown::Object(o) => self.otyp(o) == Some(K::STATUE),
            Shown::Posed(Posed::Object { otyp, .. }) => otyp == statue_otyp,
            _ => false,
        };
        let on_top = self.arena.items_at_floor(at).first().copied();
        let real = |o: ItemId| self.otyp(o) == Some(K::STATUE);
        let statue = glyph_is_statue || (!vismon && !unseen && on_top.is_some_and(real));
        let posed = |m: ActorId| {
            let shape = self.arena.actors[m].mon.m_ap_type;
            matches!(shape, MApType::Furniture | MApType::Object)
        };
        if vismon && mtmp.is_some_and(posed) {
            (vismon, mtmp) = (false, None);
        }
        Greeted {
            at: Some(at),
            mtmp,
            vismon,
            unseen,
            statue,
        }
    }

    // C: part of tiphat (sounds.c)
    fn answers_the_hat(&mut self, met: Greeted, events: &mut Vec<GameEvent>) {
        let loc = self.locale;
        let Greeted {
            at,
            mtmp,
            vismon,
            unseen,
            statue,
        } = met;
        if unseen || (statue && self.hallucination()) {
            say(events, &Messages::tip_hat(TipLine::Ignored { unseen }, loc));
            return;
        }
        let (Some(at), Some(mtmp)) = (at, mtmp) else {
            say(events, Messages::nothing_happens(loc));
            return;
        };
        let view = self.monster_view(mtmp);
        if self.responsive_mon_at(at.x as i32, at.y as i32).is_none() {
            match vismon {
                true => say(events, &Messages::seems_not_to_notice(&view, loc)),
                false => say(events, Messages::nothing_happens(loc)),
            }
            return;
        }
        // if this monster is waiting for something, prod it into action
        self.arena.actors[mtmp].mon.mstrategy &= !STRAT_WAITMASK;
        let who = monnam::monnam_cap(&view, loc);
        let person = vismon && self.mdat(mtmp).is_some_and(humanoid);
        if person && self.arena.actors[mtmp].is_peaceful && !self.conflict() {
            self.returns_the_hat(mtmp, &who, events);
        } else if person {
            self.gestures_rudely(&who, events);
        } else if at.is_adjacent(self.hero_coord()) && !self.deaf() && self.domonnoise(mtmp, events)
        {
            if !vismon {
                self.map_invisible(at);
            }
        } else if vismon {
            say(events, &Messages::tip_hat(TipLine::NoResponse(&who), loc));
        } else {
            say(events, Messages::nothing_happens(loc));
        }
    }

    // C: part of tiphat (sounds.c)
    fn returns_the_hat(&mut self, mtmp: ActorId, who: &str, events: &mut Vec<GameEvent>) {
        let loc = self.locale;
        let Some(otmp) = self.which_armor(mtmp, WornMask::W_ARMH) else {
            say(events, &Messages::tip_hat(TipLine::Waves(who), loc));
            return;
        };
        let (his, hat) = (self.mhis(mtmp), self.helm_simple_name(otmp));
        let line = if self.is_cursed(otmp) {
            self.set_bknown(otmp, true);
            TipLine::Grasps(who, his, hat)
        } else {
            TipLine::Tips(who, his, hat)
        };
        say(events, &Messages::tip_hat(line, loc));
    }

    // C: part of tiphat (sounds.c)
    fn gestures_rudely(&mut self, who: &str, events: &mut Vec<GameEvent>) {
        let deaf = self.deaf();
        let which = if deaf {
            self.rn1(2, 1)
        } else {
            self.rn2(3) as i32
        };
        let once = deaf || which > 0 || self.rn2(3) != 0;
        let twice = (!once).then(|| self.rn1(2, 1) as usize);
        let line = TipLine::Rude(who, which as usize, twice);
        say(events, &Messages::tip_hat(line, self.locale));
    }
}
