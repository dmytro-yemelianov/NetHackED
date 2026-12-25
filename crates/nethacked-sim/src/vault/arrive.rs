//! The vault's guard comes (C vault.c `invault`, `find_guard_dest`): after
//! `VAULT_GUARD_TIME` turns in the vault he breaks in by its wall and asks
//! the hero who she is; her answer decides what he does.

use nethacked_arena::{ActorId, MApType};
use nethacked_data::mondata::is_silent;
use nethacked_data::monsters::pmname;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as Pm};
use nethacked_dungeon::room::ROOMOFFSET;
use nethacked_i18n::{an, makeplural, GuardSays, Messages, VaultLine};
use nethacked_types::{Alignment, Coord, DoorState, Tile, COLNO, ROWNO};
use serde::{Deserialize, Serialize};

use super::typ::{self, is_wall, tile_of, CORR, DOOR, HWALL, ROOM, STONE, VWALL};
use super::VAULT_GUARD_TIME;
use crate::events::GameEvent;
use crate::mon_types::MmFlags;
use crate::monnam::mgender;
use crate::shk::cstr;
use crate::world::{say, SimulationWorld};

/// What the vault's guard asks the hero, and what `invault` keeps for her
/// answer (C's `guard`, `x`, `y`, `gdx`, `gdy` across its `getlin`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GuardAsk {
    pub guard: ActorId,
    /// "\"Hello stranger, who are you?\" -"
    pub prompt: String,
    /// The square of the wall he came in by (C `x`, `y`).
    door: Coord,
    /// The goal of his walk out (C `gdx`, `gdy`).
    goal: Coord,
}

impl SimulationWorld {
    /// C `invault()` up to the guard's question: a turn in the vault is
    /// counted and, once every `VAULT_GUARD_TIME / 2` from the
    /// `VAULT_GUARD_TIME`th, a guard comes. `None`: no question.
    // C: vault.c invault
    pub fn invault_asks(&mut self, events: &mut Vec<GameEvent>) -> Option<GuardAsk> {
        let vaultroom = self.vault_occupied(cstr(&self.hero_rooms.urooms));
        if vaultroom == 0 {
            self.hero_rooms.uinvault = 0;
            return None;
        }
        // after a couple of guards don't come back from their trips to the
        // vault, future guards become more reluctant to turn up (even if
        // summoned via whistle)
        let vgdeathcount = u32::from(self.ending.died.get(&Pm::GUARD).copied().unwrap_or(0));
        if vgdeathcount < 2 || (vgdeathcount < 50 && self.rn2(vgdeathcount * vgdeathcount) == 0) {
            self.hero_rooms.uinvault += 1;
        }
        let turns = self.hero_rooms.uinvault;
        if turns < VAULT_GUARD_TIME || turns % (VAULT_GUARD_TIME / 2) != 0 {
            return None;
        }
        if self.findgd().is_some() {
            return None;
        }
        // first find the goal for the guard
        let goal = self.find_guard_dest(None, events)?;
        // next find a good place for a door in the wall
        let door = self.guard_door(goal)?;
        let (guard, spotted) = self.guard_enters(door, vaultroom - ROOMOFFSET, events)?;
        if !self.guard_stays(guard, spotted, events) {
            return None;
        }
        self.stop_occupation(events); // if occupied, stop it *now*
        if self.moveloop.multi > 0 {
            self.nomul();
            let line = match self.moveloop.nomovemsg {
                Some(msg) => msg.text(self.locale),
                None => Messages::can_move_again(self.locale),
            };
            self.unmul(line, events);
        }
        let prompt = Messages::guard_name_prompt(self.deaf(), self.locale).to_string();
        Some(GuardAsk {
            guard,
            prompt,
            door,
            goal,
        })
    }

    /// C `find_guard_dest(guard, rx, ry)`: the nearest corridor square, two
    /// or more from the hero, that the guard can lead her to; with none, she
    /// is teleported.
    // C: vault.c find_guard_dest
    pub(super) fn find_guard_dest(
        &mut self,
        guard: Option<ActorId>,
        events: &mut Vec<GameEvent>,
    ) -> Option<Coord> {
        let mut dd = 2;
        while dd < ROWNO as i32 || dd < COLNO as i32 {
            if let Some(c) = self.guard_dest_ring(guard, dd) {
                return Some(c);
            }
            dd += 1;
        }
        // not modelled: impossible("Not a single corridor on this level?")
        // (the interface, M8)
        self.tele(events);
        None
    }

    /// `find_guard_dest` of the squares `dd` from the hero; `None` also
    /// when the first corridor found leads past something solid (C's
    /// `incr_radius`).
    // C: vault.c find_guard_dest
    fn guard_dest_ring(&self, guard: Option<ActorId>, dd: i32) -> Option<Coord> {
        let hero = self.hero_coord();
        let (ux, uy) = (hero.x as i32, hero.y as i32);
        for y in uy - dd..=uy + dd {
            if y < 0 || y > ROWNO as i32 - 1 {
                continue;
            }
            let mut x = ux - dd;
            while x <= ux + dd {
                if y != uy - dd && y != uy + dd && x != ux - dd {
                    x = ux + dd;
                }
                let on_map = (1..COLNO as i32).contains(&x);
                if on_map && !self.guard_dest_taken(guard, x, y) && self.typ_at(x, y) == CORR {
                    let (lx, ly) = (x + (ux - x).signum(), y + (uy - y).signum());
                    let typ = self.typ_at(lx, ly);
                    if typ != STONE && typ != CORR {
                        return None;
                    }
                    return Some(Coord::new_unchecked(x as usize, y as usize));
                }
                x += 1;
            }
        }
        None
    }

    /// `find_guard_dest`: the guard's own square or one of his corridor.
    fn guard_dest_taken(&self, guard: Option<ActorId>, x: i32, y: i32) -> bool {
        let Some(g) = guard else {
            return false;
        };
        let c = Coord::new_unchecked(x as usize, y as usize);
        self.arena.actors[g].coord == c
            || (self.arena.actors[g].mon.isgd && self.in_fcorridor(g, c))
    }

    /// `invault`'s place for a door in the wall: from the hero's square, or
    /// the vault's floor next to it if she dug into the wall, toward `goal`
    /// to the first square off the floor. `None`: she stands there and has
    /// no wall or door beside her.
    // C: vault.c invault
    fn guard_door(&self, goal: Coord) -> Option<Coord> {
        let hero = self.hero_coord();
        let (mut x, mut y) = (hero.x as i32, hero.y as i32);
        let room = |x: i32, y: i32| self.typ_at(x, y) == ROOM;
        if !room(x, y) {
            // player dug a door and is in it
            let around = [
                (1, 0),
                (0, 1),
                (-1, 0),
                (0, -1),
                (1, 1),
                (-1, -1),
                (1, -1),
                (-1, 1),
            ];
            if let Some((dx, dy)) = around.into_iter().find(|&(dx, dy)| room(x + dx, y + dy)) {
                (x, y) = (x + dx, y + dy);
            }
        }
        let (gdx, gdy) = (goal.x as i32, goal.y as i32);
        while room(x, y) {
            let (dx, dy) = ((gdx - x).signum(), (gdy - y).signum());
            if (gdx - x).abs() >= (gdy - y).abs() {
                x += dx;
            } else {
                y += dy;
            }
        }
        if (x, y) == (hero.x as i32, hero.y as i32) {
            let is = |x: i32, y: i32, t: i8| matches!(self.typ_at(x, y), d if d == t || d == DOOR);
            (x, y) = match () {
                _ if is(x + 1, y, HWALL) => (x + 1, y),
                _ if is(x - 1, y, HWALL) => (x - 1, y),
                _ if is(x, y + 1, VWALL) => (x, y + 1),
                _ if is(x, y - 1, VWALL) => (x, y - 1),
                _ => return None,
            };
        }
        Some(Coord::new_unchecked(x as usize, y as usize))
    }

    /// `invault`: the guard is made at `door`, breaks the boulders there and
    /// is seen to come in, or not. His id, and whether the hero spots him.
    // C: vault.c invault
    fn guard_enters(
        &mut self,
        door: Coord,
        vroom: u8,
        events: &mut Vec<GameEvent>,
    ) -> Option<(ActorId, bool)> {
        // make something interesting happen
        let pm = self.species_index(Pm::GUARD)?;
        let guard = self.makemon(Some(pm), Some(door), MmFlags::EGD | MmFlags::NOMSG, events)?;
        let m = &mut self.arena.actors[guard].mon;
        m.egd = Some(nethacked_arena::Egd::newegd(m.m_id)); // C: makemon.c makemon (MM_EGD)
        self.arena.actors[guard].mon.isgd = true;
        self.arena.actors[guard].is_peaceful = true;
        self.set_malign(guard);
        let uz = self.u_uz();
        if let Some(egd) = self.egd_mut(guard) {
            egd.gddone = false;
            (egd.ogx, egd.ogy) = (door.x as i16, door.y as i16);
            egd.gdlevel = uz;
            egd.vroom = i32::from(vroom);
            egd.warncnt = 0;
        }
        // ensure the guard doesn't respawn again next turn if killed
        // immediately
        self.hero_rooms.uinvault += 1;
        self.reset_faint(events); // if fainted - wake up
        self.guard_breaks_boulders(guard, events);
        let spotted = self.canspotmon(&self.arena.actors[guard]);
        if spotted {
            let name = pmname(Pm::GUARD, mgender(&self.arena.actors[guard]));
            let guards = makeplural(name);
            say(events, &Messages::vault_guard_enters(&guards, self.locale));
            // not modelled: newsym of his square (display, M8)
        } else {
            say(
                events,
                Messages::vault_line(VaultLine::SomeoneElseEntered, self.locale),
            );
            // make sure that hero who can't see the guard knows where the
            // wall is breeched, otherwise we couldn't follow the guard out
            let at = self.arena.actors[guard].coord;
            self.map_invisible(at);
        }
        Some((guard, spotted))
    }

    /// `invault`: the boulders in the guard's way shatter (perhaps he knows
    /// a touch equivalent of force bolt).
    // C: vault.c invault
    fn guard_breaks_boulders(&mut self, guard: ActorId, events: &mut Vec<GameEvent>) {
        let at = self.arena.actors[guard].coord;
        let Some(mut otmp) = self.sobj_here(K::BOULDER, at) else {
            return;
        };
        let bname = self.simpleonames(otmp);
        let mut bcnt = 0;
        loop {
            bcnt += 1;
            self.fracture_rock(otmp, events);
            match self.sobj_here(K::BOULDER, at) {
                Some(next) => otmp = next,
                None => break,
            }
        }
        // You_hear() will handle Deaf/!Deaf
        let you = if self.blind() {
            self.you_hear()
        } else {
            Some(self.you_see())
        };
        if let Some(you) = you {
            let what = if bcnt == 1 {
                an(&bname)
            } else {
                makeplural(&bname)
            };
            say(events, &Messages::boulders_shatter(you, &what, self.locale));
        }
    }

    /// `invault`: the guard leaves at once a hero who is engulfed, hidden,
    /// or cannot speak. Whether he stays to ask.
    // C: vault.c invault
    fn guard_stays(&mut self, guard: ActorId, spotted: bool, events: &mut Vec<GameEvent>) -> bool {
        let posing = self.u_ap_type() == MApType::Object;
        if self.plight.uswallow {
            // can't interrogate hero, don't interrogate engulfer
            self.gd_say_unless_deaf(GuardSays::WhatsGoingOn, events);
            if !spotted {
                say(
                    events,
                    Messages::vault_line(VaultLine::OtherPresenceVanishes, self.locale),
                );
            }
        } else if posing || self.plight.uundetected {
            let gold = self.hero_poses_as(Some(K::GOLD_PIECE));
            if posing && !gold && !self.deaf() {
                let what = self.hero_mimic_obj_name();
                say(events, &Messages::who_left_that(&what, self.locale));
            }
            // You're mimicking some object or you're hidden.
            let he = self.gd_mhe(guard);
            say(events, &Messages::puzzled_leaves(he, self.locale));
        } else {
            let silent = self.youmonst_data().is_some_and(is_silent);
            if !(self.strangled() || silent || self.hero_helpless()) {
                return true;
            }
            if self.deaf() {
                let who = self.gd_name(guard);
                say(events, &Messages::huffs_to_leave(&who, self.locale));
            } else {
                self.gd_say(GuardSays::BackWhenReady, events);
            }
        }
        self.mongone(guard, events);
        false
    }

    /// C `mhe(grd)`.
    fn gd_mhe(&mut self, grd: ActorId) -> &'static str {
        use nethacked_i18n::monnam::Sex;
        use nethacked_i18n::MonGender as G;
        let sex = match self.mon_gender(grd) {
            G::Male => Sex::Male,
            G::Female => Sex::Female,
            G::Neuter => Sex::Neuter,
            G::Group => Sex::Group,
        };
        sex.he(self.locale)
    }

    /// The rest of `invault` once the hero answers the guard's question
    /// with `buf`: a liar's alignment, Croesus, and the guard's demands;
    /// then his door and the first square of his corridor.
    // C: vault.c invault
    pub fn guard_answer(&mut self, ask: &GuardAsk, buf: &str, events: &mut Vec<GameEvent>) {
        let guard = ask.guard;
        let buf = String::from_utf8_lossy(&crate::wish::text::mungspaces(buf.bytes())).into_owned();
        let plname = self.arena.actors[self.player_id].name.clone();
        let n = plname.len();
        // ignore trailing text, in case player includes rank
        let named = buf.len() >= n && buf.as_bytes()[..n].eq_ignore_ascii_case(plname.as_bytes());
        if self.hero_alignment() == Alignment::Lawful && !named {
            self.adjalign_now(-1); // Liar!
        }
        // typed: vault.c:513-514, the names C compares
        let croesus = ["Croesus", "Kroisos", "Creosote"]; // Discworld
        if croesus.iter().any(|c| buf.eq_ignore_ascii_case(c)) {
            return self.guard_meets_croesus(guard, events);
        }
        self.guard_demands(guard, events);
        self.guard_fake_door(guard, ask.door, ask.goal);
    }

    /// `invault` of a hero who says she is Croesus: the guard leaves, or,
    /// Croesus being dead, attacks.
    // C: vault.c invault
    fn guard_meets_croesus(&mut self, guard: ActorId, events: &mut Vec<GameEvent>) {
        let (deaf, blind) = (self.deaf(), self.blind());
        let dead = self.ending.died.get(&Pm::CROESUS).copied().unwrap_or(0) != 0;
        if !dead {
            if deaf && !blind {
                let who = self.gd_name(guard);
                say(events, &Messages::guard_mimes(&who, false, self.locale));
            } else if !deaf {
                self.gd_say(GuardSays::SorryToDisturb, events);
            }
            self.mongone(guard, events);
            return;
        }
        self.setmangry(guard, false, events);
        if deaf && !blind {
            let who = self.gd_name(guard);
            say(events, &Messages::guard_mimes(&who, true, self.locale));
        } else if !deaf {
            self.gd_say(GuardSays::BackFromTheDead, events);
        }
        // don't want guard to waste next turn wielding a weapon
        if self.arena.actors[guard].mon.mw.is_none() {
            self.arena.actors[guard].mon.weapon_check = crate::mgear::NEED_HTH_WEAPON;
            let _ = self.mon_wield_item(guard, events);
        }
    }

    /// `invault`: "I don't know you." and the guard's demand of the gold
    /// she carries, or hides.
    // C: vault.c invault
    fn guard_demands(&mut self, guard: ActorId, events: &mut Vec<GameEvent>) {
        let (deaf, blind) = (self.deaf(), self.blind());
        let who = self.gd_name(guard);
        if deaf {
            say(
                events,
                &Messages::doesnt_recognize(&who, blind, self.locale),
            );
        } else {
            self.gd_say(GuardSays::DontKnowYou, events);
        }
        let umoney = self.money_cnt();
        if umoney == 0 && self.hidden_gold(true) == 0 {
            if deaf {
                say(events, &Messages::guard_stomps(&who, blind, self.locale));
            } else {
                self.gd_say(GuardSays::PleaseFollow, events);
            }
            return;
        }
        if umoney == 0 {
            if deaf && !blind {
                let stuff = !self.invent().is_empty();
                say(events, &Messages::glares_at_you(&who, stuff, self.locale));
            } else if !deaf {
                self.gd_say(GuardSays::HiddenGold, events);
            }
        }
        if deaf && !blind {
            let his = self.mhis(guard);
            say(events, &Messages::palm_and_beckons(&who, his, self.locale));
        } else if !deaf {
            self.gd_say(GuardSays::StolenFromVault, events);
            self.gd_say(GuardSays::DropAndFollow, events);
        }
        if let Some(egd) = self.egd_mut(guard) {
            egd.dropgoldcnt += 1;
        }
    }

    /// `invault`: the guard's door, an empty doorway in the wall at `door`,
    /// is the first square of his corridor; a doorway the hero dug is a
    /// wall again first.
    // C's spot_stop_timers(MELT_ICE_AWAY) has nothing to stop: a wall or a
    // doorway holds no ice
    // C: vault.c invault
    fn guard_fake_door(&mut self, guard: ActorId, door: Coord, goal: Coord) {
        let mut typ = typ::typ_of(self.level.get_tile(door)).0;
        let vroom = self.egd(guard).and_then(|e| usize::try_from(e.vroom).ok());
        if !is_wall(typ) {
            // guard arriving at non-wall implies a door; vault wall was dug
            // into an empty doorway (which could subsequently have been
            // plugged with an intact door by use of locking magic)
            if let Some(wall) = vroom.and_then(|v| self.vault_wall_typ(v, door)) {
                typ = wall;
            }
            self.level.set_tile(door, tile_of(typ, 0)); // wall; will be changed to door below
            self.level.set_wall_info(door, 0);
            self.xy_set_wall_state(door); // sets the wall's mode
        }
        let flags = self.rm_flags(door);
        // guard's entry point where confrontation with hero takes place
        self.level.set_tile(
            door,
            Tile::Door {
                state: DoorState::NoDoor,
                trapped: false,
            },
        );
        self.level.set_wall_info(door, 0); // the doormask took its place
        self.unblock_point(door); // empty doorway doesn't block light
        let Some(egd) = self.egd_mut(guard) else {
            return;
        };
        (egd.gdx, egd.gdy) = (goal.x as i16, goal.y as i16);
        egd.fcbeg = 0;
        if let Some(f) = egd.fakecorr.first_mut() {
            (f.fx, f.fy, f.ftyp, f.flags) = (door.x as i16, door.y as i16, typ, flags);
        }
        egd.fcend = 1;
        egd.warncnt = 1;
    }
}
