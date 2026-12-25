//! Monsters against monsters (P3; C mhitm.c `fightm`, `mdisplacem`).
//!
//! `mattackm` aims by C's `gb.bhitpos` and `gn.notonhead`.

use nethacked_arena::{ActorId, MApType};
use nethacked_core::energy::NORMAL_SPEED;
use nethacked_data::mondata::{is_golem, is_rider, touch_petrifies};
use nethacked_data::{MonsterDef, MonsterSpeciesId as M, Prop, WornMask};
use nethacked_i18n::Messages;

use crate::events::GameEvent;
use crate::makemon::STRAT_WAITMASK;
use crate::mon_types::MAttk;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `fightm(mon)` (mhitm.c): under conflict `mon` attacks the first
    /// living monster next to it, in `fmon`'s order, unless it resists
    /// conflict or the hero holds it. One that holds the hero lets her go one
    /// time in four ("%s releases you!", `rn2(4)`), else it fights nobody.
    /// True when it attacked (it may have died of it); an engulfer of the
    /// hero says false, so that it digests her.
    // C: mhitm.c fightm
    pub fn fightm(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) -> bool {
        // perhaps the monster will resist Conflict
        if self.resist_conflict(mon) {
            return false;
        }
        // perhaps the hero holds it
        if self.plight.ustuck == Some(mon) && self.itsstuck(mon, events) {
            return false;
        }
        let has_u_swallowed = self.engulfing_u(mon);
        for other in self.fmon() {
            // the dead may not be cleaned up yet: one that attacked a
            // cockatrice bare-handed, for instance
            let o = &self.arena.actors[other];
            if other == mon || o.hp == 0 || !self.monnear(mon, o.coord) {
                continue;
            }
            if !self.plight.uswallow && self.plight.ustuck == Some(mon) {
                if self.rn2(4) != 0 {
                    break;
                }
                self.set_ustuck(None);
                let line = Messages::releases_you(&self.monster_view(mon), self.locale);
                say(events, &line);
            }
            return self.fights_neighbour(mon, other, has_u_swallowed, events);
        }
        false
    }

    /// `fightm`'s blow: `mon` attacks `other` and may die of it; an engulfer
    /// of the hero lies that it did nothing. One that was hit and lives
    /// strikes back three times in four (`rn2(4)`) if it has more movement
    /// than `rn2(NORMAL_SPEED)`: it spends a move on it.
    // C: mhitm.c fightm
    fn fights_neighbour(
        &mut self,
        mon: ActorId,
        other: ActorId,
        has_u_swallowed: bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        self.attack.bhitpos = Some(self.arena.actors[other].coord);
        self.attack.notonhead = false;
        let result = self.mattackm(mon, other, events);
        if result.contains(MAttk::AGR_DIED) {
            return true; // mon died
        }
        if has_u_swallowed {
            return false; // so that it digests the hero
        }
        // attacked monsters may hit back, mostly those that resist conflict
        let hit = result.contains(MAttk::HIT) && !result.contains(MAttk::DEF_DIED);
        if hit && self.rn2(4) != 0 {
            // none is left to one knocked back, on this level or off it
            let movement = self.arena.actors.get(other).map_or(0, |m| m.movement);
            if movement > self.rn2(NORMAL_SPEED) as i32 {
                self.arena.actors[other].movement = (movement - NORMAL_SPEED as i32).max(0);
                self.attack.bhitpos = Some(self.arena.actors[mon].coord);
                self.attack.notonhead = false;
                self.mattackm(other, mon, events); // the return attack
            }
        }
        result.contains(MAttk::HIT)
    }

    /// C `mdisplacem(attacker, defender, quietly)` (mhitm.c): `attacker`
    /// pushes `defender` aside and the two swap squares; C's `M_ATTK_*`
    /// answer. It fails one time in seven (`rn2(7)`), as the hero's push of a
    /// pet does, and for a grid bug on a diagonal. The one pushed is
    /// uncovered, wakes, stops waiting and eating; a cockatrice pushed
    /// bare-handed turns the pusher to stone. "%s moves %s out of %s way!"
    /// when the hero sees both, unless `quietly`.
    // C: mhitm.c mdisplacem
    pub fn mdisplacem(
        &mut self,
        attacker: ActorId,
        defender: ActorId,
        quietly: bool,
        events: &mut Vec<GameEvent>,
    ) -> MAttk {
        // sanity checks; could matter if we unexpectedly get a long worm
        if attacker == defender {
            return MAttk::MISS;
        }
        let fx = self.arena.actors[attacker].coord; // its own square
        let tx = self.arena.actors[defender].coord; // where it goes
        if self.m_at(fx) != Some(attacker) || self.m_at(tx) != Some(defender) {
            return MAttk::MISS;
        }
        // the 1 in 7 failure matches the chance in do_attack() for pet
        // displacement
        if self.rn2(7) == 0 {
            return MAttk::MISS;
        }
        // grid bugs cannot displace at an angle
        let grid_bug = self.mdat(attacker).and_then(|d| d.id) == Some(M::GRID_BUG);
        if grid_bug && fx.x != tx.x && fx.y != tx.y {
            return MAttk::MISS;
        }
        self.uncovers(defender, events);
        // the hero observes it if she can spot both
        let vis = self.canspotmon(&self.arena.actors[attacker])
            && self.canspotmon(&self.arena.actors[defender]);
        self.attack.vis = vis; // C's gv.vis, which the blows after it read
        if let Some(stoned) = self.pushes_cockatrice(attacker, defender, vis, quietly, events) {
            return stoned;
        }
        let worm = self.arena.actors[defender].mon.wormno != 0;
        if worm {
            self.remove_worm(defender);
        }
        self.arena.actors[attacker].coord = tx;
        self.arena.actors[defender].coord = fx;
        if worm {
            self.place_worm_tail_randomly(defender, fx); // now put down tail
        }
        // either creature might move into or out of a poison gas cloud
        self.update_monster_region(attacker);
        self.update_monster_region(defender);
        if vis && !quietly {
            let rider = self.mdat(attacker).is_some_and(is_rider);
            let (magr, mdef) = (self.monster_view(attacker), self.monster_view(defender));
            say(
                events,
                &Messages::moves_out_of_way(&magr, &mdef, rider, self.locale),
            );
        }
        MAttk::HIT
    }

    /// The one pushed aside: a hider is uncovered, a mimic's disguise
    /// dropped; it wakes, stops waiting and stops eating.
    // C: mhitm.c mdisplacem
    fn uncovers(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        let m = &mut self.arena.actors[mon].mon;
        // an undetected monster becomes un-hidden if it is displaced
        m.mundetected = false;
        if !matches!(m.m_ap_type, MApType::Nothing | MApType::Monster) {
            self.seemimic(mon, events);
        }
        // wake up the displaced defender
        let m = &mut self.arena.actors[mon].mon;
        m.msleeping = false;
        m.mstrategy &= !STRAT_WAITMASK;
        self.finish_meating(mon);
    }

    /// Pushing a cockatrice aside without gloves, unless it resists stoning:
    /// a golem changes into a stone golem; else it turns to stone and dies,
    /// or an amulet saves it. `None` when no such thing happened.
    // C: mhitm.c mdisplacem
    fn pushes_cockatrice(
        &mut self,
        magr: ActorId,
        mdef: ActorId,
        vis: bool,
        quietly: bool,
        events: &mut Vec<GameEvent>,
    ) -> Option<MAttk> {
        let petrifies = self.mdat(mdef).is_some_and(touch_petrifies);
        if !petrifies
            || self.resists_elem(magr, Prop::StoneRes)
            || self.which_armor(magr, WornMask::W_ARMG).is_some()
        {
            return None;
        }
        if self.poly_when_stoned(magr) {
            self.mon_to_stone(magr, events);
            return Some(MAttk::HIT); // no damage during the polymorph
        }
        if !quietly && self.canspotmon(&self.arena.actors[magr]) {
            let view = self.monster_view(magr);
            if vis {
                let rider = self.mdat(magr).is_some_and(is_rider);
                let whom = self.monster_view(mdef);
                let line = Messages::tries_to_move_out_of_way(&view, &whom, rider, self.locale);
                say(events, &line);
            }
            say(events, &Messages::mon_turns_to_stone(&view, self.locale));
        }
        self.monstone(magr, events);
        let m = &self.arena.actors[magr];
        if m.hp > 0 {
            return Some(MAttk::HIT); // lifesaved
        }
        if m.tameness > 0 && !vis {
            say(events, Messages::peculiarly_sad_feeling(self.locale));
        }
        Some(MAttk::AGR_DIED)
    }

    /// C `poly_when_stoned(ptr)` (mondata.c): a golem other than a stone
    /// golem turns into one, while stone golems are not genocided.
    // C: mondata.c poly_when_stoned
    pub(crate) fn poly_when_stoned(&self, mon: ActorId) -> bool {
        self.poly_when_stoned_ptr(self.mdat(mon))
    }

    /// C `poly_when_stoned(ptr)` of a form, the hero's `gy.youmonst.data` too.
    pub(crate) fn poly_when_stoned_ptr(&self, data: Option<&MonsterDef>) -> bool {
        let stone_golem = self.ruleset.monster_by_id(M::STONE_GOLEM);
        let genod = stone_golem.is_some_and(|d| self.actor_is_genocided(&d.name));
        data.is_some_and(|d| is_golem(d) && d.id != Some(M::STONE_GOLEM)) && !genod
    }
}
