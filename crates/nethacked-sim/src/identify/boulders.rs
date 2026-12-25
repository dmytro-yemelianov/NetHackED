//! The boulders of a scroll of earth (read.c `seffect_earth`).

use nethacked_arena::{ActorId, ItemId, ItemRecord};
use nethacked_data::mondata::{amorphous, noncorporeal, passes_walls, unsolid};
use nethacked_data::{ItemKindId as K, MonsterDef, WornMask};
use nethacked_i18n::monnam::{mon_nam, monnam_cap};
use nethacked_i18n::Messages;
use nethacked_types::{Buc, Coord, Tile};

use crate::end::Killer;
use crate::events::GameEvent;
use crate::monmove::isok;
use crate::seduce::sex_of;
use crate::throw::closed_door;
use crate::trap::parts::{mbodypart, Part};
use crate::world::{maybe_half_phys, say, SimulationWorld};

/// Whether a boulder hits `m`, and does not go through it.
fn solid(m: &MonsterDef) -> bool {
    !amorphous(m) && !passes_walls(m) && !noncorporeal(m) && !unsolid(m)
}

impl SimulationWorld {
    /// `seffect_earth`: boulders fall around the hero, unless the scroll is
    /// cursed, and on her, unless it is blessed. C's `gk.known`.
    // C: read.c seffect_earth
    pub(crate) fn seffect_earth(&mut self, sobj: &ItemRecord, events: &mut Vec<GameEvent>) -> bool {
        let (blessed, cursed) = (sobj.buc == Buc::Blessed, sobj.buc == Buc::Cursed);
        let confused = self.confusion();
        let plane = self.in_endgame() && !self.is_earthlevel();
        if self.is_rogue_level() || !self.has_ceiling() || plane {
            return false;
        }
        self.earth_rumbles(blessed, events);
        self.sokoban_guilt(events);
        let mut nboulders = 0;
        if !cursed {
            for at in self.squares_under_boulders() {
                let fell = self.drop_boulder_on_monster(at, confused, true, events);
                nboulders += i32::from(fell);
            }
        }
        // Attack the player
        if !blessed {
            self.drop_boulder_on_player(confused, !cursed, true, false, events);
        } else if nboulders == 0 {
            say(events, Messages::no_other_boulders(self.locale));
        }
        true
    }

    /// `seffect_earth`'s line, which identifies the scroll.
    // C: part of read.c seffect_earth
    fn earth_rumbles(&mut self, blessed: bool, events: &mut Vec<GameEvent>) {
        let loc = self.locale;
        if self.plight.uswallow {
            if let Some(hear) = self.you_hear() {
                say(events, &Messages::hear_rumbling(hear, loc));
            }
        } else if !self.avoid_ceiling() {
            let what = self.ceiling(self.hero_coord());
            say(events, &Messages::ceiling_rumbles_you(what, blessed, loc));
        } else {
            say(events, Messages::avalanche_of_boulders(blessed, loc));
        }
    }

    /// The squares round the hero where a boulder can fall.
    // C: part of read.c seffect_earth
    fn squares_under_boulders(&self) -> Vec<Coord> {
        let u = self.hero_coord();
        let (ux, uy) = (u.x as i32, u.y as i32);
        let around =
            (ux - 1..=ux + 1).flat_map(|x| (uy - 1..=uy + 1).filter_map(move |y| isok(x, y)));
        let open = |c: &Coord| {
            let tile = self.level.get_tile(*c);
            let air = matches!(tile, Tile::Air | Tile::Cloud);
            !closed_door(tile) && !tile.is_obstructed() && !air && *c != u
        };
        around.filter(open).collect()
    }

    /// The boulder that falls, or a confused reader's few rocks.
    fn falling_boulder(&mut self, confused: bool) -> ItemId {
        let kind = if confused { K::ROCK } else { K::BOULDER };
        let otmp2 = self.mksobj(kind, false, false);
        let quan = if confused { self.rn1(5, 2) as u32 } else { 1 };
        self.arena.items[otmp2].quantity = quan;
        self.set_own_weight(otmp2);
        otmp2
    }

    /// What is left of the drop: the boulder lies at `at`, or fills or breaks
    /// what is there.
    fn boulder_lands(&mut self, otmp2: ItemId, at: Coord, events: &mut Vec<GameEvent>) {
        if !self.flooreffects(otmp2, at, "fall", events) {
            self.place_object_with(otmp2, at, events);
            self.stackobj(otmp2, events);
        }
    }

    /// C `drop_boulder_on_player(confused, helmet_protects, byu,
    /// skip_uswallow)`: a swallowed hero's engulfer takes it for her, unless
    /// `skip_uswallow`.
    // C: read.c drop_boulder_on_player
    pub fn drop_boulder_on_player(
        &mut self,
        confused: bool,
        helmet_protects: bool,
        byu: bool,
        skip_uswallow: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let u = self.hero_coord();
        if self.plight.uswallow && !skip_uswallow {
            self.drop_boulder_on_monster(u, confused, byu, events);
            return;
        }
        let otmp2 = self.falling_boulder(confused);
        let mut dmg = 0;
        if self.youmonst_data().is_none_or(solid) {
            let what = self.doname_observe(otmp2);
            say(events, &Messages::hit_by_falling(&what, self.locale));
            let you = self.hero_target();
            dmg = self.boulder_damage(otmp2, &you);
            if let Some(uarmh) = self.worn.uarmh.filter(|_| helmet_protects) {
                if self.hard_helmet(uarmh) {
                    say(events, Messages::fortunately_hard_helmet(self.locale));
                    dmg = dmg.min(2);
                } else {
                    let hat = self.yname2_observe(uarmh);
                    say(events, &Messages::does_not_protect_you(&hat, self.locale));
                }
            }
        }
        self.wake_nearto(u, 4 * 4, events);
        // Must be before the losehp(), for bones files
        self.boulder_lands(otmp2, u, events);
        if dmg != 0 {
            let half = self.half_physical_damage();
            self.losehp(
                maybe_half_phys(dmg, half),
                Killer::an("scroll of earth"),
                events,
            );
        }
    }

    /// `dmgval(otmp2, mon) * otmp2->quan`.
    fn boulder_damage(&mut self, otmp2: ItemId, target: &crate::weapon::Target) -> i32 {
        let quan = self.arena.items[otmp2].quantity as i32;
        let wobj = self.weapon_obj(otmp2);
        wobj.map_or(0, |w| self.dmgval(&w, target)) * quan
    }

    /// C `drop_boulder_on_monster(x, y, confused, byu)`: a boulder falls at
    /// `at` and on the monster there; `byu` when the hero read the scroll. One
    /// inside whom the hero is and who cannot be hit lets it through to her.
    // C: read.c drop_boulder_on_monster
    pub fn drop_boulder_on_monster(
        &mut self,
        at: Coord,
        confused: bool,
        byu: bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let otmp2 = self.falling_boulder(confused);
        // Find the monster here (won't be player)
        let mtmp = self.m_at(at);
        if let Some(mtmp) = mtmp.filter(|m| self.mdat(*m).is_some_and(solid)) {
            self.boulder_hits_monster(otmp2, mtmp, byu, events);
            self.wake_nearto(at, 4 * 4, events);
        } else if mtmp.is_some_and(|m| self.engulfing_u(m)) {
            self.obfree(otmp2);
            // fall through to player
            self.drop_boulder_on_player(confused, true, false, true, events);
            return true;
        }
        self.boulder_lands(otmp2, at, events);
        true
    }

    /// `drop_boulder_on_monster` for the monster under it.
    // C: part of read.c drop_boulder_on_monster
    fn boulder_hits_monster(
        &mut self,
        otmp2: ItemId,
        mtmp: ActorId,
        byu: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let loc = self.locale;
        let helmet = self.which_armor(mtmp, WornMask::W_ARMH);
        self.boulder_hits_line(otmp2, mtmp, events);
        let target = self.weapon_target(&self.arena.actors[mtmp]);
        let mut mdmg = self.boulder_damage(otmp2, &target);
        if let Some(helmet) = helmet {
            let hard = self.hard_helmet(helmet);
            if self.canspotmon(&self.arena.actors[mtmp]) {
                self.its_helmet_line(mtmp, helmet, hard, events);
            } else if hard {
                if let Some(hear) = self.you_hear() {
                    say(events, &Messages::hear_clanging(hear, loc));
                }
            }
            if hard {
                mdmg = mdmg.min(2);
            }
        }
        let hp = &mut self.arena.actors[mtmp].hp;
        *hp = hp.saturating_sub(mdmg.max(0) as u32);
        if self.arena.actors[mtmp].hp > 0 {
            self.wakeup(mtmp, byu, events);
        } else if byu {
            self.killed(mtmp, events);
        } else {
            let who = monnam_cap(&self.monster_view(mtmp), loc);
            say(events, &Messages::monster_is_killed(&who, loc));
            self.mondied(mtmp, events);
        }
    }

    /// "The jackal is hit by a boulder!", seen or heard from inside.
    // C: part of read.c drop_boulder_on_monster
    fn boulder_hits_line(&mut self, otmp2: ItemId, mtmp: ActorId, events: &mut Vec<GameEvent>) {
        let loc = self.locale;
        let m = &self.arena.actors[mtmp];
        let (at, minvis) = (m.coord, m.mon.minvis);
        if self.cansee(at) {
            let who = monnam_cap(&self.monster_view(mtmp), loc);
            let what = self.doname_observe(otmp2);
            say(events, &Messages::monster_hit_by_boulder(&who, &what, loc));
            if minvis && !self.canspotmon(&self.arena.actors[mtmp]) {
                self.map_invisible(at);
            }
        } else if self.engulfing_u(mtmp) {
            let stomach = self.mdat(mtmp).map(|d| mbodypart(d, Part::Stomach));
            let head = self.body_part(self.player_id, Part::Head);
            if let (Some(hear), Some(stomach)) = (self.you_hear(), stomach) {
                let who = mon_nam(&self.monster_view(mtmp), loc);
                let line = Messages::hear_hit_over_head(hear, &who, stomach, head, loc);
                say(events, &line);
            }
        }
    }

    /// The helmet of a monster she spots, whether it helped.
    // C: part of read.c drop_boulder_on_monster
    fn its_helmet_line(
        &mut self,
        mtmp: ActorId,
        helmet: ItemId,
        hard: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let loc = self.locale;
        let view = self.monster_view(mtmp);
        let line = if hard {
            Messages::fortunately_its_hard_helmet(&mon_nam(&view, loc), loc)
        } else {
            let hat = self.xname_observe(helmet);
            let him = sex_of(self.mon_gender(mtmp)).him(loc);
            Messages::its_hat_does_not_protect(&monnam_cap(&view, loc), &hat, him, loc)
        };
        say(events, &line);
    }
}
