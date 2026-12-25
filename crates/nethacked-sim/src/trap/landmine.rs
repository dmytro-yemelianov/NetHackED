//! A land mine (C trap.c), card T2.

use nethacked_arena::{ActorId, ItemId};
use nethacked_data::{ItemKindId as K, WornMask};
use nethacked_i18n::Messages;
use nethacked_types::{Coord, DoorState, Tile, TrapType};

use super::effects::{TRAP_EFFECT_FINISHED, TRAP_KILLED_MON};
use super::hit::TrapHit;
use crate::attributes::Attr;
use crate::dig::{MAY_DESTROY, MAY_FRACTURE, MAY_HIT, VIS_EFFECTS};
use crate::end::Killer;
use crate::events::GameEvent;
use crate::helpless::NoMoveMsg;
use crate::mon_types::MTrap;
use crate::mtrap::mintrapflags::{FAILEDUNTRAP, FORCEBUNGLE, FORCETRAP, RECURSIVETRAP};
use crate::world::{maybe_half_phys, say, SimulationWorld};

/// C `WT_ELF / 2U` (`MINE_TRIGGER_WT`): a lighter monster never sets it off.
pub(crate) const MINE_TRIGGER_WT: u32 = 800 / 2;

impl SimulationWorld {
    /// The steed on the mine at `trap`: its `m_id`, and the saddle that lies
    /// there once it is dead. The mine carries the mark `once` meanwhile, as
    /// no other does: C's `recursive_mine`, which prevents a landmine from
    /// killing the steed, throwing you to the ground, and then affecting you
    /// again because it hasn't been deleted yet.
    // C: part of trap.c trapeffect_landmine
    fn steed_on_mine(
        &mut self,
        trap: Coord,
        events: &mut Vec<GameEvent>,
    ) -> (Option<u32>, Option<ItemId>) {
        let steed = self.usteed().and_then(|s| self.arena.actors.get(s));
        let steed_mid = steed.map(|s| s.mon.m_id);
        for on in [true, false] {
            if let Some(t) = self.level.traps.get_mut(&trap) {
                t.once = on;
            }
            if on {
                let _ = self.steedintrap(trap, None, events);
            }
        }
        let pile = self.arena.items_at_floor(self.hero_coord());
        let saddle = pile.into_iter().find(|o| self.otyp(*o) == Some(K::SADDLE));
        (steed_mid, saddle)
    }

    /// C `trapeffect_landmine`.
    // C: trap.c trapeffect_landmine
    pub(crate) fn trapeffect_landmine(
        &mut self,
        mon: ActorId,
        trap: Coord,
        trflags: u32,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        let mut damage = self.rnd(16) as i32;
        // iron shoes protect against much of the damage from the explosion,
        // but you still take some damage (and wound legs)
        if self.wearing_iron_shoes(mon) {
            damage = (damage + 3) / 4;
        }
        if mon != self.player_id {
            return self.mon_on_mine(mon, trap, (trflags, damage), events);
        }
        let forcetrap = trflags & (FORCETRAP | FAILEDUNTRAP) != 0;
        let mut steed_mid = None;
        let mut saddle = None;
        if (self.levitation() || self.flying()) && !forcetrap {
            if !self.floats_over_mine(trap, trflags & FORCEBUNGLE != 0, events) {
                return TRAP_EFFECT_FINISHED;
            }
        } else {
            if self.level.traps.get(&trap).is_some_and(|t| t.once) {
                return TRAP_EFFECT_FINISHED;
            }
            self.feeltrap(trap);
            let yours = self.made_by_hero(trap);
            say(events, &Messages::you_trigger_a_mine(yours, self.locale));
            (steed_mid, saddle) = self.steed_on_mine(trap, events);
            if self.ending.game.is_some() {
                return TRAP_EFFECT_FINISHED;
            }
            for side in [WornMask::W_RINGL, WornMask::W_RINGR] {
                let timex = 41 + self.rn2(35); // rn1(35, 41)
                self.set_wounded_legs(side, timex, events);
            }
            self.exercise(Attr::Dex, false, events);
        }
        // add a pit before calling losehp so bones won't keep the landmine;
        // blow_up_landmine() will remove pit afterwards if inappropriate
        self.mine_becomes_pit(trap);
        let damage = maybe_half_phys(damage, self.half_physical_damage());
        if self.losehp(damage, Killer::an("land mine"), events) {
            return TRAP_EFFECT_FINISHED;
        }
        self.blow_up_landmine(trap, events);
        let here = self.hero_coord();
        self.saddle_after_blast(steed_mid, saddle);
        // fall recursively into the pit...
        if self.trap_at(here).is_some() {
            self.dotrap(here, RECURSIVETRAP, events);
        }
        self.fill_pit(here, events);
        TRAP_EFFECT_FINISHED
    }

    /// The saddle of a steed the mine killed goes to its corpse, wherever the
    /// blast threw that; the blast may have burnt the saddle in lava.
    // C: trap.c trapeffect_landmine
    fn saddle_after_blast(&mut self, steed_mid: Option<u32>, saddle: Option<ItemId>) {
        let saddle = saddle.filter(|s| self.arena.items.contains_key(*s));
        if let (Some(steed_mid), Some(saddle), None) = (steed_mid, saddle, self.usteed()) {
            let fobj: Vec<ItemId> = self.fobj().into_iter().map(|(o, _)| o).collect();
            let _ = self.keep_saddle_with_steedcorpse(steed_mid, &fobj, saddle);
        }
    }

    /// `trap->ttyp = PIT; trap->madeby_u = FALSE`.
    // C: trap.c trapeffect_landmine, blow_up_landmine
    fn mine_becomes_pit(&mut self, trap: Coord) {
        if let Some(t) = self.level.traps.get_mut(&trap) {
            (t.trap_type, t.madeby_u) = (TrapType::Pit, false);
        }
    }

    /// `trapeffect_landmine` of a hero in the air: whether the mine goes off.
    // C: trap.c trapeffect_landmine
    fn floats_over_mine(
        &mut self,
        trap: Coord,
        forcebungle: bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let already_seen = self.level.traps.get(&trap).is_some_and(|t| t.tseen);
        if !already_seen && self.rn2(3) != 0 {
            return false;
        }
        self.feeltrap(trap);
        let (yours, locale) = (self.made_by_hero(trap), self.locale);
        say(
            events,
            Messages::mine_trigger_below(already_seen, yours, locale),
        );
        if already_seen && self.rn2(3) != 0 {
            return false;
        }
        // not modelled: Soundeffect (M8)
        let known = already_seen.then_some(yours);
        say(events, &Messages::mine_set_off(forcebungle, known, locale));
        true
    }

    /// `trapeffect_landmine` of a monster.
    // C: trap.c trapeffect_landmine
    fn mon_on_mine(
        &mut self,
        mon: ActorId,
        trap: Coord,
        (trflags, damage): (u32, i32),
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        // heavier monsters are more likely to set off a land mine; on the
        // other hand, any mon lighter than the trigger weight is immune
        let cwt = self.mdat(mon).map_or(0, |d| d.body_weight);
        if self.rn2(cwt + 1) < MINE_TRIGGER_WT || !self.mon_sets_off_mine(mon, trap, events) {
            return TRAP_EFFECT_FINISHED;
        }
        self.blow_up_landmine(trap, events);
        // explosion might have destroyed a drawbridge; don't dish out more
        // damage if monster is already dead
        let hit = TrapHit {
            d_override: damage,
            ..TrapHit::default()
        };
        // monsters recursively fall into new pit
        let trapkilled = self.dead_monster(mon)
            || self.thitm(mon, None, hit, events)
            || self.mintrap(mon, trflags | FORCETRAP, events) == MTrap::Killed;
        // a boulder may fill the new pit, crushing monster
        self.fill_pit(trap, events); // thitm may have already destroyed the trap
        let trapkilled = trapkilled || self.dead_monster(mon);
        if self.unconscious() {
            self.hero.afflictions.transient.helpless = 1; // multi = -1
            self.moveloop.multi = 0;
            self.moveloop.nomovemsg = Some(NoMoveMsg::ExplosionAwakens);
        }
        match trapkilled {
            true => TRAP_KILLED_MON,
            false => self.trap_result(mon, false),
        }
    }

    /// `trapeffect_landmine`'s lines of a monster at the trigger; whether
    /// one in the air sets the mine off.
    // C: trap.c trapeffect_landmine
    fn mon_sets_off_mine(
        &mut self,
        mon: ActorId,
        trap: Coord,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let (in_sight, locale) = (self.trap_in_sight(mon), self.locale);
        let deaf = self.deaf();
        let who = self.monster_view(mon);
        if self.m_in_air(mon) {
            let already_seen = self.level.traps.get(&trap).is_some_and(|t| t.tseen);
            if in_sight && !already_seen {
                say(events, &Messages::mine_trigger_below_mon(&who, locale));
                self.seetrap(trap);
            }
            if self.rn2(3) != 0 {
                return false;
            }
            if in_sight {
                say(events, Messages::air_sets_mine_off(already_seen, locale));
            }
        } else if in_sight {
            let yours = self.made_by_hero(trap);
            say(
                events,
                &Messages::mon_triggers_a_mine(&who, deaf, yours, locale),
            );
        }
        if !in_sight && !deaf {
            say(events, Messages::explosion_in_the_distance(locale));
        }
        true
    }

    /// C `blow_up_landmine(trap)`: what the explosion does to the square,
    /// whoever set it off.
    // C: trap.c blow_up_landmine
    pub(crate) fn blow_up_landmine(&mut self, trap: Coord, events: &mut Vec<GameEvent>) {
        let old = self.level.get_tile(trap).clone();
        let scflags = MAY_DESTROY | MAY_HIT | MAY_FRACTURE | VIS_EFFECTS;
        let _ = self.scatter(trap, 4, scflags, None, events);
        let _ = self.level.remove_engraving(trap); // del_engr_at
        self.wake_nearto(trap, 400, events);
        let mut tile = self.level.get_tile(trap).clone();
        if let Tile::Door { state, .. } = &mut tile {
            *state = DoorState::Broken;
            self.level.set_tile(trap, tile);
        }
        // a lowered bridge here, or the one whose portcullis this is
        if self.bridge_or_portcullis(trap) {
            if let Some(bridge) = self.find_drawbridge(trap) {
                self.destroy_drawbridge(bridge, events);
            }
        }
        // expected to be null after destruction; or could be null if scatter
        // blew up oil which melted ice
        if self.trap_at(trap).is_some() && (self.is_waterlevel() || self.is_airlevel()) {
            self.deltrap(trap, events); // no pits here
        } else if self.trap_at(trap).is_some() {
            self.mine_leaves_a_hole(trap, events);
        }
        self.fill_pit(trap, events);
        self.maybe_dunk_boulders(trap, events);
        self.recalc_block_point(trap);
        self.spot_checks(trap, &old);
    }

    /// `blow_up_landmine`'s landmine: a pit, or water or lava when they
    /// are near.
    // C: trap.c blow_up_landmine
    fn mine_leaves_a_hole(&mut self, trap: Coord, events: &mut Vec<GameEvent>) {
        let typ = self.fillholetyp(trap, false);
        let liquids = [Tile::Pool, Tile::Moat, Tile::Lava];
        let liquid = liquids.into_iter().find(|t| i32::from(t.typ()) == typ);
        let Some(liquid) = liquid else {
            self.mine_becomes_pit(trap); // resulting pit isn't yours
            self.seetrap(trap); // and it isn't concealed
            return;
        };
        self.level.set_tile(trap, liquid);
        let seen = self.cansee(trap);
        let fillmsg = seen.then(|| Messages::hole_fills_with(self.locale));
        self.liquid_flow(trap, typ, Some(trap), fillmsg, events);
    }

    /// C `keep_saddle_with_steedcorpse(steed_mid, objchn, saddle)`: the
    /// saddle lies down by the corpse of the steed that wore it, which is in
    /// the pile `objchn` or in something there.
    // C: trap.c keep_saddle_with_steedcorpse
    pub(crate) fn keep_saddle_with_steedcorpse(
        &mut self,
        steed_mid: u32,
        objchn: &[ItemId],
        saddle: ItemId,
    ) -> bool {
        for &obj in objchn {
            let omonst = self.arena.items[obj].saved_monster_traits.as_ref();
            let steed = omonst.is_some_and(|t| t.actor.mon.m_id == steed_mid);
            if self.otyp(obj) == Some(K::CORPSE) && steed {
                // move saddle
                if let Some(at) = self.get_obj_location(obj) {
                    self.obj_extract_self(saddle);
                    self.place_object(saddle, at);
                    self.stackobj(saddle, &mut Vec::new());
                }
                return true;
            }
            let inside = self.arena.items_in_container(obj);
            if self.keep_saddle_with_steedcorpse(steed_mid, &inside, saddle) {
                return true;
            }
        }
        false
    }
}
