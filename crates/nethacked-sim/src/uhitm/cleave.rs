//! Cleaver's sweep (C uhitm.c `hitum_cleave`).

use nethacked_arena::ActorId;
use nethacked_types::{Attack, AttackType as At, Coord};

use crate::events::GameEvent;
use crate::monmove::isok;
use crate::trap::pits::{xytodir, DIRS};
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `u.dx`, `u.dy` of a blow: the way from the hero to where she aims.
    pub(crate) fn hero_aim(&self) -> (i32, i32) {
        let from = self.hero_coord();
        let to = self.attack.bhitpos.unwrap_or(from);
        let way = |a: usize, b: usize| (b as i32 - a as i32).signum();
        (way(from.x, to.x), way(from.y, to.y))
    }

    /// C `hitum_cleave`: hit the monster next to her and the monsters to the
    /// left and right of it. Whether the primary target lives.
    // C: uhitm.c hitum_cleave
    pub(super) fn hitum_cleave(
        &mut self,
        target: ActorId,
        uattk: &Attack,
        bloodthirsty: bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let id = self.arena.actors[target].mon.m_id;
        let (dx, dy) = self.hero_aim();
        // find the direction toward primary target
        let Some(aim) = xytodir(dx, dy) else {
            return true; // target hasn't been killed
        };
        // swings will be delivered in alternate directions; with consecutive
        // attacks it will simulate normal swing and backswing
        let turn = if self.marks.clockwise {
            1
        } else {
            DIRS.len() - 1
        };
        let here = self.hero_coord();
        let umort = self.ending.umortality;
        let saved = (self.attack.bhitpos, self.attack.notonhead);
        // Three attacks: adjacent to primary, primary, adjacent on other
        // side. The first attack might kill the primary target (gas spore
        // explosion, weak long worm occupying both spots).
        let mut i = (aim + 2 * (DIRS.len() - turn)) % DIRS.len();
        for _ in 0..3 {
            i = (i + turn) % DIRS.len();
            let (x, y) = (here.x as i32 + DIRS[i].0, here.y as i32 + DIRS[i].1);
            let Some(at) = isok(x, y) else {
                continue;
            };
            if !self.cleave_at(at, uattk, bloodthirsty, events)
                || self.ending.umortality > umort
                || self.ending.game.is_some()
            {
                break;
            }
        }
        self.marks.clockwise = !self.marks.clockwise; // alternate
        (self.attack.bhitpos, self.attack.notonhead) = saved;
        !self.deadmonster(target) || self.is_on_its_way(id)
    }

    /// One of the three blows, at `at`. Whether the hero can go on: her
    /// weapon is not gone and she is not paralyzed by a passive
    /// counter-attack.
    // C: part of uhitm.c hitum_cleave
    fn cleave_at(
        &mut self,
        at: Coord,
        uattk: &Attack,
        bloodthirsty: bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let Some(mon) = self.m_at(at) else {
            self.unmap_invisible(at);
            return true;
        };
        self.attack.bhitpos = Some(at); // normally set by do_attack()
        let uwep = self.uwep();
        let mut swing = self.swing(mon, (uattk, uwep), &mut 0, 0, events);
        swing.bloodthirsty = bloodthirsty;
        self.attack.notonhead = self.arena.actors[mon].coord != at;
        let mut mhit = swing.hits();
        self.known_hitum(mon, uwep, &mut mhit, swing, events);
        let malive = !self.deadmonster(mon);
        let uwep = self.uwep();
        self.passive(mon, uwep, mhit, malive, At::Weapon, uwep.is_none(), events);
        uwep.is_some() && !self.hero_helpless()
    }
}
