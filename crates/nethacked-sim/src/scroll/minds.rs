//! The scrolls that work on minds, and the spells like them: confuse monster,
//! scare monster, create monster, taming and amnesia.

use nethacked_arena::{ActorId, ItemId};
use nethacked_data::MonsterSpeciesId as M;
use nethacked_i18n::{Amnesia, HandGlow, Messages};
use nethacked_types::{Buc, ItemClass};

use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::monmove::isok;
use crate::ray::c_oclass;
use crate::trap::parts::Part;
use crate::world::{say, SimulationWorld};
use nethacked_i18n::grammar::makeplural;

/// C `NOTELL` (hack.h), of `resist`.
const NOTELL: i32 = 0;

impl SimulationWorld {
    /// Her touch confuses for a while; who is not human, or reads a cursed
    /// scroll, is confused herself.
    // C: read.c seffect_confuse_monster
    pub(crate) fn seffect_confuse_monster(&mut self, sobj: ItemId, events: &mut Vec<GameEvent>) {
        let (buc, class) = (self.arena.items[sobj].buc, self.arena.items[sobj].class);
        let (blessed, loc) = (buc == Buc::Blessed, self.locale);
        let unseen = self.blind() || self.invisible(); // altfeedback
        let hands = makeplural(self.body_part(self.player_id, Part::Hand));
        // C: mlet != S_HUMAN
        let human = self.youmonst_data().is_none_or(|d| d.glyph == '@');
        if !human || buc == Buc::Cursed {
            if !self.confusion() {
                let feel = self.you_feel();
                say(events, &Messages::feel_confused_now(feel, loc));
            }
            self.confused_longer(events);
        } else if self.confusion() {
            if blessed {
                let head = self.body_part(self.player_id, Part::Head);
                say(events, &Messages::surrounds_your_head(head, unseen, loc));
                self.make_confused(0, true, events);
                return;
            }
            let line = match unseen {
                true => Messages::hands_tingle(&hands, None, loc),
                false => Messages::hands_glow(&hands, HandGlow::BeginPurple, loc),
            };
            say(events, &line);
            self.confused_longer(events);
        } else {
            let more = self.hero.umconf != 0;
            let line = match (unseen, blessed) {
                (true, false) => {
                    Messages::hands_tingle(&hands, Some(if more { " even more" } else { "" }), loc)
                }
                (true, true) if more => {
                    Messages::hands_tingle(&hands, Some(" even more sharply"), loc)
                }
                (true, true) => Messages::hands_tingle(&hands, Some(" very sharply"), loc),
                (false, true) => Messages::hands_glow(&hands, HandGlow::Brilliant(more), loc),
                (false, false) if more => Messages::hands_glow(&hands, HandGlow::Intensifies, loc),
                (false, false) => Messages::hands_glow(&hands, HandGlow::BeginRed, loc),
            };
            say(events, &line);
            // scroll vs spell
            let scroll = if class == ItemClass::Scroll { 3 } else { 0 };
            let incr = match blessed {
                false => scroll + self.rnd(2),
                true => scroll + self.rn1(8, 2) as u32,
            };
            // after a while, repeated uses become less effective
            self.hero.umconf += if self.hero.umconf >= 40 { 1 } else { incr };
        }
    }

    /// `make_confused(HConfusion + rnd(100), FALSE)`.
    fn confused_longer(&mut self, events: &mut Vec<GameEvent>) {
        let long = self.hero.afflictions.transient.confused + self.rnd(100);
        self.make_confused(long, false, events);
    }

    /// Those she sees flee, or a cursed scroll and a confused reading wake
    /// them.
    // C: read.c seffect_scare_monster
    pub(crate) fn seffect_scare_monster(&mut self, sobj: ItemId, events: &mut Vec<GameEvent>) {
        let (buc, class) = (self.arena.items[sobj].buc, self.arena.items[sobj].class);
        let wakes = self.confusion() || buc == Buc::Cursed;
        let mut ct = 0;
        for mtmp in self.fmon() {
            let m = &self.arena.actors[mtmp];
            if m.is_dead || !self.cansee(m.coord) {
                continue;
            }
            if wakes {
                let m = &mut self.arena.actors[mtmp];
                m.is_fleeing = false;
                m.mon.mfrozen = 0;
                m.mon.msleeping = false;
                m.mon.mcanmove = true;
            } else if !self.resist(mtmp, c_oclass(class), 0, NOTELL, events) {
                self.monflee(mtmp, 0, false, false, events);
            }
            if self.arena.actors[mtmp].tameness == 0 {
                ct += 1; // pets don't laugh at you
            }
        }
        if class == ItemClass::Scroll || ct == 0 {
            if let Some(hear) = self.you_hear() {
                let line = Messages::hear_wailing(hear, wakes, ct == 0, self.locale);
                say(events, &line);
            }
        }
    }

    /// C's `gk.known`: she saw what came. (C's note: we ask for
    /// identification only if the monsters are not visible.)
    // C: read.c seffect_create_monster
    pub(crate) fn seffect_create_monster(
        &mut self,
        sobj: ItemId,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let buc = self.arena.items[sobj].buc;
        let confused = self.confusion();
        let mut cnt = 1;
        if confused || buc == Buc::Cursed {
            cnt += 12;
        }
        if buc != Buc::Blessed && self.rn2(73) == 0 {
            cnt += self.rnd(4);
        }
        let blob = self.species_index(M::ACID_BLOB).filter(|_| confused);
        self.create_critters(cnt, blob, events)
    }

    /// Those near her become tame or peaceful, or with a cursed scroll angry.
    /// C's `gk.known`.
    // C: read.c seffect_taming
    pub(crate) fn seffect_taming(&mut self, sobj: ItemId, events: &mut Vec<GameEvent>) -> bool {
        let (mut candidates, mut results, mut vis_results) = (0, 0, 0);
        if let Some(mon) = self.plight.ustuck.filter(|_| self.plight.uswallow) {
            candidates = 1;
            results = self.maybe_tame(mon, sobj, events);
            vis_results = results;
        } else {
            let bd: i32 = if self.confusion() { 5 } else { 1 };
            let here = self.hero_coord();
            for (i, j) in (-bd..=bd).flat_map(|i| (-bd..=bd).map(move |j| (i, j))) {
                let Some(at) = isok(here.x as i32 + i, here.y as i32 + j) else {
                    continue;
                };
                let steed = self.usteed().filter(|_| at == here);
                let Some(mtmp) = self.m_at(at).or(steed) else {
                    continue;
                };
                candidates += 1;
                let res = self.maybe_tame(mtmp, sobj, events);
                results += res;
                if self.canspotmon(&self.arena.actors[mtmp]) {
                    vis_results += res;
                }
            }
        }
        let line = match results {
            0 => Messages::nothing_interesting(candidates != 0, self.locale),
            _ => Messages::neighborhood_is(vis_results != 0, results > 0, self.locale),
        };
        say(events, line);
        vis_results > 0
    }

    /// 1 when `mtmp` turned friendlier, -1 when it is peaceful no longer.
    // C: read.c maybe_tame
    fn maybe_tame(&mut self, mtmp: ActorId, sobj: ItemId, events: &mut Vec<GameEvent>) -> i32 {
        let (buc, class) = (self.arena.items[sobj].buc, self.arena.items[sobj].class);
        let state = |w: &Self| {
            let m = &w.arena.actors[mtmp];
            (m.is_peaceful, m.tameness)
        };
        let (was_peaceful, was_tame) = state(self);
        if buc == Buc::Cursed {
            self.setmangry(mtmp, false, events);
            return -i32::from(was_peaceful && !state(self).0);
        }
        // tamedog calls make_happy_shk but does not tame a shopkeeper, so
        // call it even if taming gets resisted
        let isshk = self.arena.actors[mtmp].mon.isshk;
        if !self.resist(mtmp, c_oclass(class), 0, NOTELL, events) || isshk {
            self.tamedog(mtmp, Some(sobj), false, events);
        }
        let (peaceful, tame) = state(self);
        i32::from((!was_peaceful && peaceful) || was_tame != tame)
    }

    // C: read.c seffect_amnesia
    pub(crate) fn seffect_amnesia(&mut self, sobj: ItemId, events: &mut Vec<GameEvent>) -> bool {
        let all_spells = self.arena.items[sobj].buc != Buc::Blessed;
        self.forget(all_spells, events);
        let name = &self.arena.actors[self.player_id].name;
        // typed: read.c seffect_amnesia tests what the player called herself
        let maud = name
            .get(..4)
            .is_some_and(|n| n.eq_ignore_ascii_case("Maud"));
        let line = if self.hallucination() {
            Amnesia::Released
        } else if maud {
            Amnesia::Inward
        } else if self.rn2(2) != 0 {
            Amnesia::WhoWasMaud
        } else {
            Amnesia::ThinkingOfMaud
        };
        say(events, Messages::amnesia(line, self.locale));
        self.exercise(Attr::Wis, false, events);
        true
    }

    /// C `forget(howmuch)`: the felt ball and chain, some skill, the monsters
    /// she has seen, and with `all_spells` (`ALL_SPELLS`) her spells.
    // C: read.c forget
    fn forget(&mut self, all_spells: bool, events: &mut Vec<GameEvent>) {
        if self.punished() {
            self.ball_chain.bc_felt = 0; // forget felt ball&chain
        }
        if all_spells {
            self.losespells(events);
        }
        let n = self.rnd(if all_spells { 5 } else { 3 }) as i32;
        self.drain_weapon_skill(n, events);
        // forget having seen monsters (affects recognizing unseen ones by sound)
        let (steed, stuck) = (self.usteed(), self.plight.ustuck);
        for mtmp in self.fmon() {
            if Some(mtmp) != steed && Some(mtmp) != stuck {
                self.arena.actors[mtmp].mon.meverseen = false;
            }
        }
        for m in &mut self.migrating {
            m.actor.mon.meverseen = false;
        }
    }
}
