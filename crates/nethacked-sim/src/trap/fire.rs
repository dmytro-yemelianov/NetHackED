//! The fire trap (C trap.c `trapeffect_fire_trap`, `dofiretrap`), card T1.

use nethacked_arena::{ActorId, ItemId, ItemLocation};
use nethacked_data::{MonsterSpeciesId as M, Prop};
use nethacked_i18n::Messages;
use nethacked_types::{Coord, DamageType};

use super::hit::TrapHit;
use crate::end::Killer;
use crate::events::GameEvent;
use crate::mdeath::KilledHow;
use crate::mon_types::MTrap;
use crate::monmove::lined::M_SEEN_FIRE;
use crate::props::effects::dist2;
use crate::world::{say, SimulationWorld};

/// What fire takes at least from a golem of `max` hit points (C's `alt`), and
/// 0 from anything else.
// C: trap.c trapeffect_fire_trap, dofiretrap
fn golem_burns(id: Option<M>, max: i32) -> i32 {
    match id {
        Some(M::PAPER_GOLEM) => max,
        Some(M::STRAW_GOLEM) => max / 2,
        Some(M::WOOD_GOLEM) => max / 4,
        Some(M::LEATHER_GOLEM) => max / 8,
        _ => 0,
    }
}

impl SimulationWorld {
    /// C `trapeffect_fire_trap(mtmp, trap, trflags)`.
    // C: trap.c trapeffect_fire_trap
    pub(super) fn trapeffect_fire_trap(
        &mut self,
        mon: ActorId,
        trap: Coord,
        events: &mut Vec<GameEvent>,
    ) -> MTrap {
        if mon == self.player_id {
            self.seetrap(trap);
            self.dofiretrap(None, events);
            return MTrap::NotCaught;
        }
        let in_sight = self.trap_in_sight(mon);
        let see_it = self.cansee(trap);
        let orig_dmg = self.d(2, 4) as i32;
        let surface = self.surface(self.arena.actors[mon].coord);
        if in_sight {
            let who = self.monster_view(mon);
            say(
                events,
                &Messages::flame_under_mon(&who, surface, self.locale),
            );
        } else if see_it {
            // evidently `mtmp' is invisible
            let you = self.you_see();
            say(
                events,
                &Messages::see_flame_erupt(you, surface, self.locale),
            );
        }
        let mut killed = false;
        if self.resists_elem(mon, Prop::FireRes) {
            if in_sight {
                // not modelled: shieldeff(mtmp->mx, mtmp->my) (M8)
                let who = self.monster_view(mon);
                say(events, &Messages::mon_is_uninjured(&who, self.locale));
            }
        } else {
            killed = self.fire_trap_burns(mon, orig_dmg, events);
        }
        killed |= self.fire_trap_spreads(mon, (trap, see_it), orig_dmg, events);
        killed |= self.deadmonster(mon);
        if see_it {
            self.seetrap(trap);
        }
        self.mtrap_result(mon, killed)
    }

    /// The flame hits the monster, and lowers the most hit points it can
    /// have; whether it died.
    // C: trap.c trapeffect_fire_trap
    fn fire_trap_burns(&mut self, mon: ActorId, dmg: i32, events: &mut Vec<GameEvent>) -> bool {
        // paper burns very fast, assume straw is tightly packed and burns a
        // bit slower (note: this is inconsistent with mattackm()'s AD_FIRE
        // damage where completelyburns() includes straw golem)
        let id = self.mdat(mon).and_then(|d| d.id);
        let num = dmg.max(golem_burns(id, self.arena.actors[mon].max_hp as i32));
        let hit = TrapHit {
            d_override: num,
            nocorpse: id == Some(M::PAPER_GOLEM),
            ..TrapHit::default()
        };
        if self.thitm(mon, None, hit, events) {
            return true;
        }
        let less = self.rn2(num as u32 + 1);
        let m = &mut self.arena.actors[mon];
        m.max_hp = m.max_hp.saturating_sub(less);
        m.hp = m.hp.min(m.max_hp);
        false
    }

    /// The fire burns what the monster has and what lies on its square, and
    /// melts ice; whether the monster died of it.
    // C: trap.c trapeffect_fire_trap
    fn fire_trap_spreads(
        &mut self,
        mon: ActorId,
        (at, see_it): (Coord, bool),
        orig_dmg: i32,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let mut killed = false;
        // the dead have dropped their pack, but its empty slots still draw
        let burns = self.burnarmor(mon, events) || self.rn2(3) != 0;
        if burns && !self.deadmonster(mon) {
            let xtradmg = self.destroy_items(mon, DamageType::Fire, orig_dmg, events);
            let minvent = self.minvent(mon);
            self.ignite_items(&minvent, events);
            if !self.deadmonster(mon) {
                let m = &mut self.arena.actors[mon];
                m.hp = m.hp.saturating_sub(xtradmg.max(0) as u32);
                if m.hp == 0 {
                    // NOW it's dead
                    let how = KilledHow::Attack(DamageType::Fire);
                    self.monkilled(mon, Some(""), how, events);
                    killed = true;
                }
            }
        }
        let burned = self.burn_floor_objects(at, see_it, false, events);
        if burned != 0 && !see_it && dist2(at, self.hero_coord()) <= 3 * 3 {
            say(events, Messages::smell_smoke(self.locale));
        }
        if self.level.get_tile(at).is_ice() {
            self.melt_ice(at, None, events);
        }
        killed
    }

    /// C `dofiretrap(box)`: fire out of `item`, a box, or out of the floor
    /// under the hero.
    // C: trap.c dofiretrap
    pub(crate) fn dofiretrap(&mut self, item: Option<ItemId>, events: &mut Vec<GameEvent>) {
        let see_it = !self.blind();
        let orig_dmg = self.d(2, 4) as i32;
        let u = self.hero_coord();
        // Bug: for box case, the equivalent of burn_floor_objects() ought to
        // be done upon its contents.
        let from = match item {
            Some(item) => self.xname_observe(item),
            None => self.surface(u).to_string(),
        };
        let boxed = item.is_some();
        // C: `box && !carried(box) ? is_pool(box->ox, box->oy) : Underwater`
        let wet = match item.map(|o| &self.arena.items[o].location) {
            Some(ItemLocation::Floor(at)) => self.is_pool(*at),
            _ => self.plight.uinwater,
        };
        if wet {
            say(events, &Messages::steamy_bubbles(&from, boxed, self.locale));
            if self.fire_resistance() {
                say(events, Messages::you_are_uninjured(self.locale));
            } else {
                let dmg = self.rnd(3) as i32;
                self.losehp(dmg, Killer::by("boiling water"), events);
            }
            return;
        }
        say(events, &Messages::flame_erupts(&from, boxed, self.locale));
        let num = self.fire_trap_scorches(orig_dmg, events);
        if num == 0 {
            say(events, Messages::you_are_uninjured(self.locale));
        } else {
            self.losehp(num, Killer::an("tower of flame"), events); // fire damage
        }
        self.burn_away_slime(events);
        if self.burnarmor(self.player_id, events) || self.rn2(3) != 0 {
            self.destroy_items(self.player_id, DamageType::Fire, orig_dmg, events);
            let invent = self.invent();
            self.ignite_items(&invent, events);
        }
        if !boxed && self.burn_floor_objects(u, see_it, true, events) != 0 && !see_it {
            say(events, Messages::smell_paper_burning(self.locale));
        }
        if self.level.get_tile(u).is_ice() {
            self.melt_ice(u, None, events);
        }
    }

    /// The damage the tower of flame does to the hero; it lowers the most hit
    /// points she can have.
    // C: trap.c dofiretrap
    fn fire_trap_scorches(&mut self, orig_dmg: i32, events: &mut Vec<GameEvent>) -> i32 {
        if self.fire_resistance() {
            // not modelled: shieldeff(u.ux, u.uy) (M8)
            self.monstseesu(M_SEEN_FIRE);
            return self.rn2(2) as i32;
        }
        let num = if self.hero.polymorph.is_some() {
            self.fire_trap_scorches_form(orig_dmg)
        } else {
            self.fire_trap_scorches_hero(events)
        };
        self.monstunseesu(M_SEEN_FIRE);
        num
    }

    /// `dofiretrap`'s polymorphed hero: `u.mh` and `u.mhmax`.
    // C: trap.c dofiretrap
    fn fire_trap_scorches_form(&mut self, dmg: i32) -> i32 {
        let form = self.youmonst_data();
        let (id, mlevel) = form.map_or((None, 0), |d| (d.id, d.level as i32));
        let mhmax = self.arena.actors[self.player_id].max_hp as i32;
        let num = dmg.max(golem_burns(id, mhmax));
        if mhmax > mlevel {
            let less = self.rn2(mhmax.min(num + 1) as u32);
            let you = &mut self.arena.actors[self.player_id];
            you.max_hp = you.max_hp.saturating_sub(less);
        }
        let you = &mut self.arena.actors[self.player_id];
        you.hp = you.hp.min(you.max_hp);
        num
    }

    /// `dofiretrap`'s hero in her own form: `u.uhp` and `u.uhpmax`.
    // C: trap.c dofiretrap
    fn fire_trap_scorches_hero(&mut self, events: &mut Vec<GameEvent>) -> i32 {
        let uhpmin = self.minuhpmax(1);
        let (uhp, olduhpmax) = self.uhp();
        let num = self.d(2, 4) as i32;
        let mut uhpmax = olduhpmax;
        if uhpmax > uhpmin {
            uhpmax -= self.rn2(uhpmax.min(num + 1) as u32) as i32;
        } // note: no 'else' here
        self.set_uhp(uhp, uhpmax);
        if uhpmax < uhpmin {
            self.setuhpmax(olduhpmax.min(uhpmin), false);
            if !self.drain_resistance() {
                self.losexp(None, events); // never fatal when 'drainer' is Null
            }
        }
        num
    }
}
