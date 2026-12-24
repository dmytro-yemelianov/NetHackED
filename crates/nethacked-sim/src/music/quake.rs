//! The drum of earthquake (music.c `do_earthquake`, `do_pit`).

use nethacked_arena::{ActorId, MApType};
use nethacked_data::mondata::{ceiling_hider, humanoid, is_clinger, is_flyer, nolimbs, slithy};
use nethacked_data::RoleId;
use nethacked_dungeon::room::rtype::SHOPBASE;
use nethacked_i18n::{Messages, MonSelfTouch, SelfTouch, Topples};
use nethacked_types::{Coord, DoorState, Tile, TrapType, COLNO, ROWNO};

use crate::end::Killer;
use crate::events::GameEvent;
use crate::mdeath::XKILL_NOMSG;
use crate::mtravel::is_pit;
use crate::progress::A_DEX;
use crate::sight::UTrapType;
use crate::world::{maybe_half_phys, say, SimulationWorld};
use crate::Attr;

/// The hero's place in a quake, from before it began.
#[derive(Clone, Copy)]
struct Ground {
    at: Coord,
    /// C `tu_pit`: there was a pit under her.
    tu_pit: bool,
}

impl SimulationWorld {
    /// C `do_earthquake(force)`: chasms open at random around the hero.
    // C: music.c do_earthquake
    pub(super) fn do_earthquake(&mut self, force: i32, events: &mut Vec<GameEvent>) {
        let u = self.hero_coord();
        let tu_pit = self.trap_at(u).is_some_and(is_pit);
        let force = force.clamp(0, 13) as usize; // sanity precaution
        let reach = force * 2;
        let (left, top) = (u.x.saturating_sub(reach).max(1), u.y.saturating_sub(reach));
        for x in left..=(u.x + reach).min(COLNO - 1) {
            for y in top..=(u.y + reach).min(ROWNO - 1) {
                let at = Coord::new_unchecked(x, y);
                if let Some(mon) = self.mon_at(at) {
                    self.quake_wakes(mon, at, events);
                }
                if self.rn2(14 - force as u32) != 0 {
                    continue;
                }
                self.quake_square(Ground { at, tu_pit }, events);
                if self.ending.game.is_some() {
                    return;
                }
            }
        }
    }

    /// `do_earthquake`'s monster: it wakes, and hides no longer.
    // C: music.c do_earthquake
    fn quake_wakes(&mut self, mon: ActorId, at: Coord, events: &mut Vec<GameEvent>) {
        self.wakeup(mon, true, events); // peaceful monster will become hostile
        if self.arena.actors[mon].mon.mundetected {
            self.arena.actors[mon].mon.mundetected = false;
            self.shows_up(mon);
            let mdat = self.mdat(mon);
            let hung = mdat.is_some_and(ceiling_hider);
            let flies = mdat.is_some_and(is_flyer);
            if hung && self.cansee(at) {
                let view = self.monster_view(mon);
                say(events, &Messages::shaken_loose(&view, self.locale));
            } else if hung && !flies {
                if let Some(you) = self.you_hear() {
                    say(events, &Messages::a_thump(you, self.locale));
                }
            }
        }
        let look = self.arena.actors[mon].mon.m_ap_type;
        if !matches!(look, MApType::Nothing | MApType::Monster) {
            self.seemimic(mon, events);
        }
    }

    /// `do_earthquake`'s switch: what becomes of the square.
    // C: music.c do_earthquake
    fn quake_square(&mut self, ground: Ground, events: &mut Vec<GameEvent>) {
        let (at, loc) = (ground.at, self.locale);
        let falls = |what| Some(Messages::falls_into_a_chasm(what, loc).to_string());
        let altar = match self.level.get_tile(at) {
            Tile::Altar { align, .. } => Some(crate::priest::amask2align(*align) as i8),
            _ => None,
        };
        let line = match *self.level.get_tile(at) {
            Tile::Fountain { .. } => falls(Topples::Fountain),
            Tile::Sink { .. } => falls(Topples::Sink),
            Tile::Grave { .. } => falls(Topples::Headstone),
            Tile::Throne { .. } => falls(Topples::Throne),
            // always preserve the high altars
            Tile::Altar { sanctum: true, .. } => return,
            Tile::Altar { align, .. } => Some(Messages::altar_falls_into_a_chasm(align, loc)),
            Tile::SecretCorr => {
                self.level.set_tile(at, Tile::Corr);
                self.unblock_point(at);
                Some(Messages::secret_corridor_revealed(loc).to_string())
            }
            Tile::Corr | Tile::Room => None,
            Tile::SecretDoor { .. } | Tile::Door { .. } => {
                return self.quake_door(ground, events);
            }
            _ => return,
        };
        if let Some(line) = line.filter(|_| self.cansee(at)) {
            say(events, &line);
        }
        if let Some(algn) = altar {
            self.desecrate_altar(false, algn, events);
        }
        self.do_pit(ground, events);
    }

    /// `do_earthquake`'s door: it collapses; an empty doorway is as good as a
    /// corridor.
    // C: music.c do_earthquake
    fn quake_door(&mut self, ground: Ground, events: &mut Vec<GameEvent>) {
        let at = ground.at;
        if matches!(self.level.get_tile(at), Tile::SecretDoor { .. }) {
            self.cvt_sdoor_to_door(at);
            if self.cansee(at) {
                say(events, Messages::secret_door_revealed(self.locale));
            }
        }
        let doorway = Tile::Door {
            state: DoorState::NoDoor,
            trapped: false,
        };
        if *self.level.get_tile(at) == doorway {
            return self.do_pit(ground, events);
        }
        // wasn't doorless, now it will be
        self.level.set_tile(at, doorway);
        self.recalc_block_point(at);
        if self.cansee(at) {
            say(events, Messages::door_collapses(self.locale));
        }
        if !self.in_rooms(at, SHOPBASE).is_empty() {
            self.add_damage(at, 0);
        }
    }

    /// C `do_pit(x, y, tu_pit)`: tries to make a pit, and what is there falls
    /// in.
    // C: music.c do_pit
    fn do_pit(&mut self, ground: Ground, events: &mut Vec<GameEvent>) {
        let at = ground.at;
        if !self.maketrap(at, TrapType::Pit, events) {
            return; // no pit if portal at that location
        }
        if let Some(chasm) = self.level.traps.get_mut(&at) {
            chasm.tseen = true;
        }
        let mtmp = self.mon_at(at);
        let below_you = at == self.hero_coord();
        if let Some(boulder) = self.floor_boulder_at(at) {
            if self.cansee(at) {
                say(events, Messages::kadoom_chasm(below_you, self.locale));
            }
            if let Some(mon) = mtmp {
                self.arena.actors[mon].mon.mtrapped = false;
            }
            self.obj_extract_self(boulder);
            self.flooreffects(boulder, at, "", events);
            return;
        }
        // Let liquid flow into the newly created chasm.
        let filltype = self.fillholetyp(at, false);
        let mut liquids = [Tile::Pool, Tile::Moat, Tile::Lava].into_iter();
        if let Some(liquid) = liquids.find(|t| i32::from(t.typ()) == filltype) {
            self.set_levltyp(at, liquid);
            self.liquid_flow(at, filltype, Some(at), None, events);
            // liquid_flow() deletes trap, might kill mtmp
            if self.trap_at(at).is_none() {
                return;
            }
        }
        match mtmp {
            Some(mon) => self.chasm_under_mon(mon, at, events),
            None if below_you => self.chasm_under_hero(ground.tu_pit, events),
            None => {}
        }
    }

    /// `do_pit`'s monster: it falls in, unless it flies or clings.
    // C: music.c do_pit
    fn chasm_under_mon(&mut self, mon: ActorId, at: Coord, events: &mut Vec<GameEvent>) {
        let mdat = self.mdat(mon);
        if mdat.is_some_and(|d| is_flyer(d) || is_clinger(d)) {
            return;
        }
        let screams = mdat.is_some_and(humanoid);
        let trapped = &mut self.arena.actors[mon].mon.mtrapped;
        let already_trapped = std::mem::replace(trapped, true);
        if !already_trapped {
            // suppress messages
            if self.cansee(at) {
                let view = self.monster_view(mon);
                say(
                    events,
                    &Messages::mon_falls_into_a_chasm(&view, self.locale),
                );
            } else if screams {
                if let Some(you) = self.you_hear() {
                    say(events, &Messages::a_scream(you, self.locale));
                }
            }
        }
        // Falling is okay for falling down within a pit from jostling too
        self.mselftouch(mon, Some(MonSelfTouch::Falling), true, events);
        if self.deadmonster(mon) {
            return;
        }
        let dmg = self.rnd(if already_trapped { 4 } else { 6 });
        let hp = &mut self.arena.actors[mon].hp;
        *hp = hp.saturating_sub(dmg);
        if *hp == 0 {
            let view = self.cansee(at).then(|| self.monster_view(mon));
            say(
                events,
                &Messages::chasm_destroys(view.as_ref(), self.locale),
            );
            self.xkilled(mon, XKILL_NOMSG, events);
        }
    }

    /// `do_pit`'s hero: she falls in, or is thrown about in the pit she is in.
    // C: music.c do_pit
    fn chasm_under_hero(&mut self, tu_pit: bool, events: &mut Vec<GameEvent>) {
        if self.plight.utrap != 0 && self.plight.utraptype == UTrapType::BuriedBall {
            // the chain should break if a pit gets created at the buried
            // ball's location, which is not necessarily here
            say(events, Messages::your_chain_breaks(self.locale));
            self.reset_utrap(true, events);
        }
        let clings = self.youmonst_data().is_some_and(is_clinger);
        let in_pit = self.plight.utrap != 0 && self.plight.utraptype == UTrapType::Pit;
        if self.levitation() || self.flying() || clings {
            // no pit here previously
            if !tu_pit {
                say(events, Messages::a_chasm_opens_up(self.locale));
                say(events, Messages::you_dont_fall_in(self.locale));
            }
        } else if !tu_pit || !in_pit {
            // no pit here previously, or you were not in it even if there was
            say(events, Messages::you_fall_into_a_chasm(self.locale));
            if !self.hurt_in_chasm(6, "fell into a chasm", events) {
                self.selftouch(SelfTouch::Falling, events);
            }
        } else {
            self.jostled_in_pit(events);
        }
    }

    /// The quake shakes the hero in her pit.
    // C: music.c do_pit
    fn jostled_in_pit(&mut self, events: &mut Vec<GameEvent>) {
        let luck = if self.role_is(RoleId::Archaeologist) {
            3
        } else {
            9
        };
        let keepfooting = !(self.fumbling() && self.rn2(5) != 0)
            && (self.rnl(luck) == 0 || (self.hero_attr(A_DEX) > 7 && self.rn2(5) != 0));
        say(events, Messages::jostled_around(self.locale));
        let die = if keepfooting { 2 } else { 4 };
        if self.hurt_in_chasm(die, "hurt in a chasm", events) {
            return;
        }
        if keepfooting {
            self.exercise(Attr::Dex, true, events);
            return;
        }
        let limbless = |d: &_| slithy(d) || nolimbs(d);
        let polyd = self.hero.upolyd();
        let how = match polyd && self.youmonst_data().is_some_and(limbless) {
            true => SelfTouch::Shaken,
            false => SelfTouch::FallingDown,
        };
        self.selftouch(how, events);
    }

    /// The pit holds her and she loses `rnd(die)`; whether the game ended.
    // C: music.c do_pit
    fn hurt_in_chasm(&mut self, die: u32, why: &str, events: &mut Vec<GameEvent>) -> bool {
        let held = self.rn1(6, 2) as u32;
        self.set_utrap(held, UTrapType::Pit);
        let dmg = self.rnd(die) as i32;
        let dmg = maybe_half_phys(dmg, self.half_physical_damage());
        self.losehp(dmg, Killer::bare(why), events)
    }
}
