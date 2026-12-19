//! A monster cures its stoning or its sliming (C muse.c `munstone`,
//! `mon_consume_unstone`, `munslime`, `muse_unslime`, `cures_sliming`,
//! `green_mon`).

use nethacked_arena::{ActorId, ItemId};
use nethacked_core::energy::NORMAL_SPEED;
use nethacked_data::attack_tables::EXPL_FIERY;
use nethacked_data::mondata::{
    haseyes, is_animal, is_floater, mindless, nohands, nonliving, slimeproof,
};
use nethacked_data::ItemKindId as K;
use nethacked_i18n::monnam::pronoun_gender;
use nethacked_i18n::Messages;
use nethacked_types::{AttackType, Coord, DamageType, ItemClass, TrapState, TrapType};

use crate::events::GameEvent;
use crate::makemon::STRAT_WAITFORU;
use crate::mdeath::{KilledHow, XKILL_NOCONDUCT, XKILL_NOMSG};
use crate::monmove::gait::gait;
use crate::monmove::isok;
use crate::monmove::wants::can_blow;
use crate::mtrap::mintrapflags::FORCETRAP;
use crate::props::accessible_at;
use crate::ray::{c_oclass, exclam};
use crate::world::{say, SimulationWorld};

/// C `CLR_GREEN`, `CLR_BRIGHT_GREEN` (color.h:16, :24).
const CLR_GREEN: u8 = 2;
const CLR_BRIGHT_GREEN: u8 = 10;

impl SimulationWorld {
    /// C `munslime(mon, by_you)`: `mon`, turning to slime, burns it away by
    /// its fire breath, an item, or a fire trap under or next to it. True
    /// when it tried.
    // C: muse.c munslime
    pub fn munslime(&mut self, mon: ActorId, by_you: bool, events: &mut Vec<GameEvent>) -> bool {
        let Some(mptr) = self.mdat(mon) else {
            return false;
        };
        if slimeproof(mptr) || self.busy_or_helpless(mon) {
            return false;
        }
        let fire =
            |a: &nethacked_types::Attack| a.at == AttackType::Breath && a.ad == DamageType::Fire;
        let breathes = mptr.attacks.iter().any(fire);
        let (muses, mmove) = (!is_animal(mptr) && !mindless(mptr), mptr.speed);
        self.arena.actors[mon].mon.mstrategy &= !STRAT_WAITFORU;
        let m = &self.arena.actors[mon];
        // its own fire breath; not a bite, a gaze or an explosion of fire
        if !m.is_cancelled && m.mspec_used == 0 && breathes {
            return self.muse_unslime(mon, None, None, by_you, events);
        }
        // the criteria of use_defensive
        if !muses {
            return false;
        }
        let cure = self
            .minvent(mon)
            .into_iter()
            .find(|o| self.cures_sliming(mon, *o));
        if let Some(obj) = cure {
            return self.muse_unslime(mon, Some(obj), None, by_you, events);
        }
        match self.fire_trap_near(mon, mmove) {
            Some(t) => self.muse_unslime(mon, None, Some(t), by_you, events),
            None => false,
        }
    }

    /// `munslime`'s fire trap: the one under `mon`, else one around it, the
    /// squares looked at in C's shuffle (`rn1(nxy - idx, idx)` each) until
    /// one has a fire trap.
    // C: muse.c munslime
    fn fire_trap_near(&mut self, mon: ActorId, mmove: u32) -> Option<Coord> {
        let m = &self.arena.actors[mon];
        let here = m.coord;
        let mut t = self.trap_at(here).map(|k| (here, k));
        if t.is_none_or(|(_, k)| k != TrapType::Fire) && mmove != 0 && !m.mon.mtrapped {
            let hero = self.hero_coord();
            let mut xy = Vec::new();
            for x in here.x as i32 - 1..=here.x as i32 + 1 {
                for y in here.y as i32 - 1..=here.y as i32 + 1 {
                    let Some(c) = isok(x, y) else { continue };
                    let open = accessible_at(self.level.get_tile(c));
                    if open && self.m_at(c).is_none() && c != hero {
                        xy.push(c);
                    }
                }
            }
            let nxy = xy.len();
            for idx in 0..nxy {
                let ridx = self.rn1((nxy - idx) as u32, idx as i32) as usize;
                xy.swap(idx, ridx);
                t = self.trap_at(xy[idx]).map(|k| (xy[idx], k));
                if t.is_some_and(|(_, k)| k == TrapType::Fire) {
                    break;
                }
            }
        }
        t.filter(|(_, k)| *k == TrapType::Fire).map(|(c, _)| c)
    }

    /// C `muse_unslime(mon, obj, trap, by_you)`: `mon` burns its slime away
    /// on the fire trap `trap`, else with `obj` (a scroll of fire, a potion
    /// of oil, a wand or a horn of fire), else (C's `STRANGE_OBJECT`) with
    /// its own fire breath; it uses its next move. False when a confused
    /// monster wasted its scroll.
    // C: muse.c muse_unslime
    fn muse_unslime(
        &mut self,
        mon: ActorId,
        obj: Option<ItemId>,
        trap: Option<Coord>,
        by_you: bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let otyp = obj.and_then(|o| self.otyp(o));
        let mut vis = self.canseemon(&self.arena.actors[mon]);
        let (mut res, mut dmg) = (true, 0);
        if vis {
            let view = self.monster_view(mon);
            let ooze = self.green_mon(mon);
            say(events, &Messages::starts_turning(&view, ooze, self.locale));
        }
        // -4: sliming, a quiet loss of speed
        self.mon_adjust_speed(mon, -4, None, events);
        match (trap, obj) {
            (Some(t), _) => self.unslime_by_trap(mon, t, vis, events),
            (None, None) => dmg = self.unslime_by_breath(mon, vis, by_you, events),
            (None, Some(o)) if otyp == Some(K::SCR_FIRE) => {
                (vis, res) = self.unslime_by_scroll(mon, o, vis, by_you, events);
            }
            (None, Some(o)) if otyp == Some(K::POT_OIL) => {
                (dmg, vis) = self.unslime_by_oil(mon, o, vis, events);
            }
            (None, Some(o)) => {
                if otyp == Some(K::FIRE_HORN) {
                    self.mplayhorn(mon, o, true, events);
                } else {
                    self.mzapwand(mon, o, true, events);
                }
                // -1: the monster's wand of fire; 2 dice
                dmg = self.zhitm(mon, if by_you { 1 } else { -1 }, 2, events).0;
            }
        }
        self.unslime_after(mon, otyp, (dmg, vis, res, by_you), events);
        res
    }

    /// `muse_unslime`'s fire trap: `mon` steps onto it (without `rloc`) and
    /// sets it off.
    // C: muse.c muse_unslime
    // not modelled: newsym of the two squares (display)
    fn unslime_by_trap(&mut self, mon: ActorId, tc: Coord, vis: bool, events: &mut Vec<GameEvent>) {
        let seen = self
            .level
            .traps
            .get(&tc)
            .is_some_and(|t| t.state == TrapState::Revealed);
        let view = vis.then(|| self.monster_view(mon));
        let from = self.arena.actors[mon].coord;
        if from == tc {
            if let Some(view) = &view {
                say(
                    events,
                    &Messages::triggers_fire_trap(view, seen, self.locale),
                );
            }
        } else {
            self.arena.actors[mon].coord = tc; // remove_monster, place_monster
            events.push(GameEvent::ActorMoved {
                actor: mon,
                from,
                to: tc,
            });
            // it won't happen: worms don't cure their slime
            if self.arena.actors[mon].mon.wormno != 0 {
                self.worm_move(mon);
            }
            if let Some(view) = &view {
                let ptr = self.mdat(mon);
                let over = ptr.is_some_and(is_floater);
                let g = ptr.map_or(nethacked_i18n::Gait::Walks, gait);
                let verb = Messages::locomotion(g, Messages::move_verb(self.locale), self.locale);
                let line = Messages::moves_onto_fire_trap(view, &verb, over, seen, self.locale);
                say(events, &line);
            }
        }
        self.mintrap(mon, FORCETRAP, events);
    }

    /// `muse_unslime`'s fire breath on itself: the damage of `zhitm`.
    // C: muse.c muse_unslime
    fn unslime_by_breath(
        &mut self,
        mon: ActorId,
        vis: bool,
        by_you: bool,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        if vis {
            let view = self.monster_view(mon);
            say(
                events,
                &Messages::breathes_fire_on_itself(&view, self.locale),
            );
        }
        if self.rn2(3) == 0 {
            self.arena.actors[mon].mspec_used = self.rn1(10, 5) as u8;
        }
        // -21: the monster's fire breath; 1 die
        self.zhitm(mon, if by_you { 21 } else { -21 }, 1, events).0
    }

    /// `muse_unslime`'s scroll of fire: a confused monster wastes it (C's
    /// `vis` and `res` become false), else it explodes around `mon`.
    // C: muse.c muse_unslime
    fn unslime_by_scroll(
        &mut self,
        mon: ActorId,
        obj: ItemId,
        vis: bool,
        by_you: bool,
        events: &mut Vec<GameEvent>,
    ) -> (bool, bool) {
        self.mreadmsg(mon, obj, events);
        let at = self.arena.actors[mon].coord;
        if self.arena.actors[mon].mon.mconf {
            if self.cansee(at) {
                say(events, Messages::pretty_fire(self.locale));
            }
            if vis {
                self.trycall(obj);
            }
            self.m_useup(mon, obj, events); // after trycall
            return (false, false); // no makeknown below; not cured
        }
        let dmg = (2 * (self.rn1(3, 3) + 2 * self.bcsign(obj)) + 1) / 3;
        self.m_useup(mon, obj, events); // before explode
                                        // -11: the monster's fireball; by_you: the hero's for the others
        let expltype = if by_you { -EXPL_FIERY } else { EXPL_FIERY };
        self.explode(at, -11, dmg, c_oclass(ItemClass::Scroll), expltype, events);
        (vis, true) // explode applied the damage
    }

    /// `muse_unslime`'s potion of oil, lit (it takes both actions) and
    /// drunk: C's `d(3, 4)`, and whether the hero sees it now.
    // C: muse.c muse_unslime
    // not modelled: begin_burn, the light of the burning potion (M6)
    fn unslime_by_oil(
        &mut self,
        mon: ActorId,
        obj: ItemId,
        vis: bool,
        events: &mut Vec<GameEvent>,
    ) -> (i32, bool) {
        let was_lit = self.arena.items[obj].obj.lamplit;
        let obj = match self.arena.items[obj].quantity > 1 {
            true => self.splitobj(obj, 1),
            false => obj,
        };
        let view = self.monster_view(mon);
        let saw_lit = vis && !was_lit;
        if saw_lit {
            let name = self.ansimpleoname(obj);
            say(events, &Messages::mon_ignites(&view, &name, self.locale));
        }
        // a burning potion may make it seen
        let vis = vis || self.canseemon(&self.arena.actors[mon]);
        if vis {
            if !self.unaware() {
                self.observe_object(obj); // the hero watches it drink
            }
            let who = match saw_lit {
                true => pronoun_gender(&view, false).he(self.locale).to_string(),
                false => nethacked_i18n::monnam::monnam_cap(&view, self.locale),
            };
            let name = self.simpleonames(obj);
            say(events, &Messages::quaffs_burning(&who, &name, self.locale));
            self.makeknown(K::POT_OIL);
        }
        // C's [**TEMP** (different from hero)], never taken off its hit points
        let dmg = self.d(3, 4) as i32;
        self.m_useup(mon, obj, events);
        (dmg, vis)
    }

    /// The end of `muse_unslime`: death or a burn by the fire, the slime
    /// gone, the item known, and its next move used up. `how` is C's `dmg`,
    /// `vis`, `res` and `by_you`.
    // C: muse.c muse_unslime
    fn unslime_after(
        &mut self,
        mon: ActorId,
        otyp: Option<K>,
        how: (i32, bool, bool, bool),
        events: &mut Vec<GameEvent>,
    ) {
        let (dmg, vis, res, by_you) = how;
        let view = self.monster_view(mon);
        // zhitm hurts but does not kill: a wand or a horn of fire may
        if dmg != 0 && self.deadmonster(mon) {
            if by_you {
                // its own line, not xkilled's "You kill"
                if vis {
                    let nonliving = self.mdat(mon).is_some_and(nonliving);
                    say(
                        events,
                        &Messages::killed_by_the_fire(&view, nonliving, self.locale),
                    );
                }
                self.xkilled(mon, XKILL_NOMSG | XKILL_NOCONDUCT, events);
            } else {
                self.monkilled(
                    mon,
                    Some("fire"),
                    KilledHow::Attack(DamageType::Fire),
                    events,
                );
            }
        } else if dmg != 0 && vis {
            say(
                events,
                &Messages::mon_is_burned(&view, exclam(dmg), self.locale),
            );
        }
        if vis {
            if res && !self.deadmonster(mon) {
                say(events, &Messages::mon_slime_burned_away(&view, self.locale));
            }
            if let Some(k) = otyp {
                self.makeknown(k);
            }
        }
        let moves = self.scheduler.turn as i64;
        let a = &mut self.arena.actors[mon];
        a.movement = a.movement.saturating_sub(NORMAL_SPEED);
        a.mon.mlstmv = moves;
    }

    /// C `cures_sliming(mon, obj)`: a scroll of fire for one that sees and
    /// has hands, a potion of oil for one with hands, a charged wand of fire,
    /// or a charged horn of fire it can blow.
    // C: muse.c cures_sliming
    fn cures_sliming(&self, mon: ActorId, obj: ItemId) -> bool {
        let Some(mdat) = self.mdat(mon) else {
            return false;
        };
        let spe = self.arena.items[obj].enchantment;
        match self.otyp(obj) {
            Some(K::SCR_FIRE) => {
                haseyes(mdat) && self.arena.actors[mon].mon.mcansee && !nohands(mdat)
            }
            Some(K::POT_OIL) => !nohands(mdat),
            // no hands needed to zap
            Some(K::WAN_FIRE) => spe > 0,
            Some(K::FIRE_HORN) => can_blow(mdat) && spe > 0,
            _ => false,
        }
    }

    /// C `green_mon(mon)`: its colour on the map is green; never to a
    /// hallucinating hero.
    // C: muse.c green_mon
    fn green_mon(&self, mon: ActorId) -> bool {
        if self.hallucination() {
            return false;
        }
        self.mdat(mon)
            .is_some_and(|d| matches!(d.color, CLR_GREEN | CLR_BRIGHT_GREEN))
    }
}
