//! A punished hero drops or throws her ball (C ball.c `drop_ball`).

use nethacked_arena::ItemId;
use nethacked_data::{ItemKindId as K, WornMask};
use nethacked_i18n::grammar::{an, cap_the};
use nethacked_i18n::objnam::xname;
use nethacked_i18n::{BallLine, Messages, PulledOutOf};
use nethacked_types::Coord;

use crate::end::Killer;
use crate::events::GameEvent;
use crate::mtravel::is_pit;
use crate::sight::UTrapType;
use crate::throw::Shot;
use crate::trap::parts::Part;
use crate::trap::pits::is_hole;
use crate::travel::TEST_MOVE;
use crate::world::{maybe_half_phys, say, SimulationWorld};

impl SimulationWorld {
    /// C `drop_ball(x, y)`: the ball, already at `at`, takes her along,
    /// `dir` being `u.dx, u.dy`. Not to be called while she is swallowed.
    // not modelled: the glyphs she remembers under the ball and the chain (M8)
    // C: ball.c drop_ball
    pub(crate) fn drop_ball(
        &mut self,
        at: Coord,
        dir: (isize, isize),
        events: &mut Vec<GameEvent>,
    ) {
        if self.blind() {
            self.ball_chain.bc_order = self.bc_order(); // get the order
        }
        let old = self.hero_coord();
        if at == old {
            return;
        }
        let held = !matches!(
            self.plight.utraptype,
            UTrapType::InFloor | UTrapType::BuriedBall
        );
        if self.plight.utrap != 0 && held {
            self.ball_pulls_out(events);
            if self.ending.game.is_some() {
                return;
            }
            self.reset_utrap(true, events);
            self.fill_pit(old, events);
        }
        self.plight.set_u0(old);
        let trap = self.level.traps.get(&at).map(|t| t.trap_type);
        let falls_in = self.is_pool(at) || trap.is_some_and(|t| is_pit(t) || is_hole(t));
        let free = !self.levitation() && self.m_at(at).is_none() && self.plight.utrap == 0;
        let to = match free && falls_in {
            true => at,
            false => Coord::new_unchecked(
                (at.x as isize - dir.0) as usize,
                (at.y as isize - dir.1) as usize,
            ),
        };
        self.u_on_newpos(to);
        self.vision.full_recalc = true; // hero has moved, recalc vision later
        if self.blind() {
            self.ball_chain.bc_felt = 0; // feel nothing
        }
        if let Some(chain) = self.worn.uchain {
            self.movobj(chain, to, events);
        }
        if self.blind() {
            self.ball_chain.bc_order = self.bc_order();
        }
        if to != old {
            self.spoteffects_here(true, events);
        }
    }

    /// `bhit`'s limit of a thrown iron ball's flight at `shot.bhitpos`, so
    /// that a hero chained to it won't make an invalid move: the squares
    /// that are left of `range`.
    // C: zap.c bhit
    pub(crate) fn ball_range(
        &mut self,
        obj: ItemId,
        shot: &Shot,
        range: i32,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        if range <= 0 || shot.kicked || self.otyp(obj) != Some(K::HEAVY_IRON_BALL) {
            return range;
        }
        let at = shot.bhitpos;
        let seen = self.cansee(at);
        if let Some(bobj) = self.sobj_here(K::BOULDER, at) {
            if seen {
                let boulder = an(&self.xname_observe(bobj));
                let ball = self.distant_name(obj, |v, l| cap_the(&xname(v, l)));
                say(
                    events,
                    &Messages::ball_hits_boulder(&ball, &boulder, self.locale),
                );
            }
            return 0;
        }
        if self.worn.uball != Some(obj) {
            return range;
        }
        let (dx, dy) = (shot.dx as i32, shot.dy as i32);
        let from = Coord::new_unchecked((at.x as i32 - dx) as usize, (at.y as i32 - dy) as usize);
        if !self.test_move(from, (dx, dy), TEST_MOVE, events) {
            // nb: it didn't hit anything directly
            if seen {
                let ball = self.distant_name(obj, |v, l| cap_the(&xname(v, l)));
                say(events, &Messages::ball_jerks_to_halt(&ball, self.locale));
            }
            return 0;
        }
        let trap = self.level.traps.get(&at).map(|t| t.trap_type);
        // hero falls into the trap, so ball stops
        match self.sokoban_rules() && trap.is_some_and(|t| is_pit(t) || is_hole(t)) {
            true => 0,
            false => range,
        }
    }

    /// `drop_ball`'s hero in a trap, which the ball pulls her out of.
    // hliquid's liquids of a hallucinating hero (M8)
    // C: ball.c drop_ball
    fn ball_pulls_out(&mut self, events: &mut Vec<GameEvent>) {
        let out_of = match self.plight.utraptype {
            UTrapType::Pit => PulledOutOf::Pit,
            UTrapType::Web => PulledOutOf::Web,
            UTrapType::Lava => PulledOutOf::Lava,
            UTrapType::BearTrap => PulledOutOf::BearTrap,
            _ => return,
        };
        // C draws the side of the bear trap's leg before its line
        let left = out_of == PulledOutOf::BearTrap && self.rn2(3) != 0;
        self.say_ball(BallLine::PulledOut(out_of), events);
        match out_of {
            PulledOutOf::Web => {
                self.say_ball(BallLine::WebDestroyed, events);
                self.deltrap(self.hero_coord(), events);
            }
            PulledOutOf::BearTrap => {
                let side = match left {
                    true => WornMask::W_RINGL,
                    false => WornMask::W_RINGR,
                };
                let timex = self.rn1(1000, 500) as u32;
                self.set_wounded_legs(side, timex, events);
                if self.usteed().is_some() {
                    return; // the steed's legs are the ones hurt
                }
                let leg = self.body_part(self.player_id, Part::Leg);
                let line = Messages::leg_severely_damaged(left, leg, self.locale);
                say(events, &line);
                let dmg = maybe_half_phys(2, self.half_physical_damage());
                let killer = Killer::by("leg damage from being pulled out of a bear trap");
                self.losehp(dmg, killer, events);
            }
            _ => {}
        }
    }
}
