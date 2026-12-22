//! Door opening, closing, kicking, and manual melee attack actions.

use nethacked_arena::{ActorId, ItemId};
use nethacked_core::energy::NORMAL_SPEED;
use nethacked_data::symbols::MAP_SYMS;
use nethacked_data::ItemKindId as K;
use nethacked_dungeon::room::rtype::SHOPBASE;
use nethacked_dungeon::Posed;
use nethacked_i18n::{DoorLoss, Futile, Messages};
use nethacked_types::{Coord, DoorState, Tile};

use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::makemon::STRAT_WAITMASK;
use crate::mon_types::MMove;
use crate::props::accessible_at;
use crate::props::effects::dist2;
use crate::uhitm::Shown;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `doopen_indir` at an adjacent spot: a closed door is pulled open
    /// or resists; any other door or spot is named, without a turn unless
    /// the hero is confused or stunned.
    // C: lock.c doopen_indir
    pub(crate) fn handle_open_door(&mut self, target_coord: Coord) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let Some(player) = self.arena.actors.get(self.player_id) else {
            return events;
        };
        if !player.coord.is_adjacent(target_coord) {
            return events;
        }
        let text = match self.level.get_tile(target_coord).clone() {
            Tile::Door {
                state: DoorState::Closed,
                trapped,
            } => {
                self.pull_door(target_coord, trapped, &mut events);
                return events;
            }
            Tile::Door { state, .. } => Messages::this_door(state, self.locale),
            _ => Messages::no_door_there(self.blind(), self.locale),
        };
        let text = self.drawbridge_line(target_coord, true).unwrap_or(text);
        events.push(GameEvent::LogMessage { text: text.into() });
        // C: `if (Confusion || Stunned) res = ECMD_TIME`, returned here too.
        let t = &self.hero.afflictions.transient;
        if t.confused > 0 || t.stunned > 0 {
            self.scheduler.hero_act(NORMAL_SPEED);
        }
        events
    }

    /// What `doopen_indir` and `doclose` (`opening` false) say of a
    /// drawbridge's portcullis, or of the bridge at `at`.
    // C: part of lock.c doopen_indir and doclose
    fn drawbridge_line(&self, at: Coord, opening: bool) -> Option<&'static str> {
        let tile = self.level.get_tile(at);
        let raised = matches!(tile, Tile::Drawbridge { open: false }) || self.is_db_wall(at);
        let lowered = matches!(tile, Tile::Drawbridge { open: true });
        if !raised && !lowered && self.is_drawbridge_wall(at).is_none() {
            return None;
        }
        Some(Messages::drawbridge_by_hand(opening, raised, self.locale))
    }

    /// The closed-door arm of `doopen_indir`: `rnl(20)` against the mean of
    /// `ACURRSTR`, Dex and Con. The agent prints "The door opens." for the
    /// `DoorToggled` event (lock.c:906).
    // C: lock.c doopen_indir
    fn pull_door(&mut self, at: Coord, trapped: bool, events: &mut Vec<GameEvent>) {
        if (self.rnl(20) as i32) < self.door_pull_strength() {
            events.push(GameEvent::DoorToggled {
                coord: at,
                new_state: DoorState::Open,
            });
            if trapped {
                self.b_trapped("door", true, events);
            }
            let state = match trapped {
                true => DoorState::NoDoor,
                false => DoorState::Open,
            };
            let sprung = Tile::Door {
                state,
                trapped: false,
            };
            self.level.set_tile(at, sprung);
            self.unblock_point(at);
            if trapped && !self.in_rooms(at, SHOPBASE).is_empty() {
                self.add_damage(at, crate::shk::SHOP_DOOR_COST);
            }
        } else {
            self.exercise(Attr::Str, true, events);
            let text = Messages::door_resists(self.locale).into();
            events.push(GameEvent::LogMessage { text });
        }
        self.scheduler.hero_act(NORMAL_SPEED);
    }

    /// `(ACURRSTR + ACURR(A_DEX) + ACURR(A_CON)) / 3`.
    fn door_pull_strength(&self) -> i32 {
        (self.acurrstr() + self.acurr(Attr::Dex) + self.acurr(Attr::Con)) / 3
    }

    /// C `doclose` at an adjacent spot: an open door is pushed shut or
    /// resists; any other door or spot is named, without a turn unless the
    /// hero is confused or stunned.
    // not modelled: stumble_on_door_mimic, obstructed (L1);
    // a form without hands or too small, a steed (M7)
    // C: lock.c doclose
    pub(crate) fn handle_close_door(&mut self, target_coord: Coord) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let Some(player) = self.arena.actors.get(self.player_id) else {
            return events;
        };
        if !player.coord.is_adjacent(target_coord) {
            return events;
        }
        let text = match self.level.get_tile(target_coord).clone() {
            Tile::Door {
                state: DoorState::Open,
                trapped,
            } => {
                self.push_door(target_coord, trapped, &mut events);
                return events;
            }
            Tile::Door {
                state: DoorState::Closed | DoorState::Locked,
                ..
            } => Messages::door_already_closed(self.locale),
            Tile::Door { state, .. } => Messages::this_door(state, self.locale),
            _ => Messages::no_door_there(self.blind(), self.locale),
        };
        let learned = self.blind_feels_for_door(target_coord, &mut events);
        let text = self.drawbridge_line(target_coord, false).unwrap_or(text);
        say(&mut events, text);
        let t = &self.hero.afflictions.transient;
        if learned || t.confused > 0 || t.stunned > 0 {
            self.scheduler.hero_act(NORMAL_SPEED);
        }
        events
    }

    /// The open-door arm of `doclose`: `rn2(25)` against the mean of
    /// `ACURRSTR`, Dex and Con. The agent prints "The door closes." for the
    /// `DoorToggled` event.
    // C: lock.c doclose
    fn push_door(&mut self, at: Coord, trapped: bool, events: &mut Vec<GameEvent>) {
        if (self.rn2(25) as i32) < self.door_pull_strength() {
            let state = DoorState::Closed;
            self.level.set_tile(at, Tile::Door { state, trapped });
            self.block_point(at);
            events.push(GameEvent::DoorToggled {
                coord: at,
                new_state: state,
            });
        } else {
            self.exercise(Attr::Str, true, events);
            say(events, Messages::door_resists(self.locale));
        }
        self.scheduler.hero_act(NORMAL_SPEED);
    }

    // not modelled: kick_monster and kickdmg (M7), so no kick
    // practises martial arts (the use_skill at the end of kickdmg)
    // not modelled: add_damage and pay_for_damage for a door the hero kicks in (M7)
    pub(crate) fn handle_kick(&mut self, target_coord: Coord) -> Vec<GameEvent> {
        let mut events = Vec::new();
        // C dokick.c: gk.kickedloc, so that pets avoid the place
        (self.kickedloc, self.moveloop.kicked_now) = (Some(target_coord), true);
        let Some(player) = self.arena.actors.get(self.player_id).cloned() else {
            return events;
        };

        if player.coord.is_adjacent(target_coord) {
            let tile = self.level.get_tile(target_coord).clone();
            if let Tile::Door { state, .. } = tile {
                if state != DoorState::Broken {
                    self.level.set_tile(
                        target_coord,
                        Tile::Door {
                            state: DoorState::Broken,
                            trapped: false,
                        },
                    );
                    self.unblock_point(target_coord);
                    events.push(GameEvent::DoorToggled {
                        coord: target_coord,
                        new_state: DoorState::Broken,
                    });
                    events.push(GameEvent::LogMessage {
                        text: "As you kick the door, it shatters into splinters!".into(),
                    });
                    self.scheduler.hero_act(NORMAL_SPEED);
                }
            } else {
                events.push(GameEvent::LogMessage {
                    text: "WHAMMM!!! You kick the wall!".into(),
                });
                self.scheduler.hero_act(NORMAL_SPEED);
            }
        }
        events
    }

    /// C `do_attack(mtmp)` once the hero does not pass a safe monster: what
    /// she finds first ([`Self::attack_checks`]), then the blow. `forcefight`
    /// is the `F` command. The caller spends the time, which C's `do_attack`
    /// takes in each case modelled here; a question waits with it.
    /// False when the target dodged: the hero stumbles on (C's `FALSE`).
    // not modelled: a polymorphed hero without attacks (M7), the line of
    // bare-handed bashing (F53)
    // C: uhitm.c do_attack
    pub(crate) fn do_attack(
        &mut self,
        (target, at): (ActorId, Coord),
        forcefight: bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        // the square she attacks, <u.ux + u.dx, u.uy + u.dy>: a long worm's
        // tail there is not its head
        self.attack.bhitpos = Some(at);
        self.attack.notonhead = self.arena.actors[target].coord != at;
        self.attack_checks(target, forcefight, events)
            || self.attack_blow(target, forcefight, events)
    }

    /// The rest of `do_attack`: too loaded, or fainting from the exertion,
    /// she does not fight; else the hero's muscles are exercised, the
    /// engraving under her rubbed, then `hitum`. Then [`Self::atk_done`].
    // C: uhitm.c do_attack
    pub(crate) fn attack_blow(
        &mut self,
        target: ActorId,
        forcefight: bool,
        ev: &mut Vec<GameEvent>,
    ) -> bool {
        let loaded = Messages::cannot_fight_loaded(self.locale);
        // consume extra nutrition during combat; maybe pass out
        if self.check_capacity_saying(loaded, ev) || self.overexertion(ev) {
            self.atk_done(target, forcefight);
            return true;
        }
        self.exercise(Attr::Str, true, ev);
        ev.extend(self.u_wipe_engr(3));
        if self.leprechaun_dodges(target, ev) {
            say(ev, Messages::miss_wildly_and_stumble(self.locale));
            return false;
        }
        ev.extend(self.resolve_combat(self.player_id, target));
        if let Some(m) = self.arena.actors.get_mut(target) {
            m.mon.mstrategy &= !STRAT_WAITMASK;
            self.atk_done(target, forcefight);
        }
        true
    }

    /// C `do_attack`: a leprechaun able to dodge, one time in seven, steps
    /// (`m_move`) and is gone from the square, or died.
    // C: uhitm.c do_attack
    fn leprechaun_dodges(&mut self, target: ActorId, ev: &mut Vec<GameEvent>) -> bool {
        let at = self.arena.actors[target].coord;
        let m = &self.arena.actors[target].mon;
        let able = !self.mon_helpless(target) && m.mfrozen == 0 && !m.mconf && m.mcansee;
        let lep = self.mdat(target).is_some_and(|d| d.glyph == 'l');
        if !(lep && able) || self.rn2(7) != 0 {
            return false;
        }
        let died = self.m_move(target, false, ev) == MMove::Died;
        died || self
            .arena
            .actors
            .get(target)
            .is_none_or(|a| a.is_dead || a.coord != at)
    }

    /// C `atk_done` of `do_attack`: after `F` at a monster she does not spot
    /// and which lives, the map marks it with an 'I'.
    // C: uhitm.c do_attack
    fn atk_done(&mut self, target: ActorId, forcefight: bool) {
        let Some(m) = self.arena.actors.get(target) else {
            return;
        };
        let at = self.attack.bhitpos.unwrap_or(m.coord);
        let alive = !m.is_dead && m.hp > 0;
        let marked = self.level.remembered_unseen.contains(&at);
        if forcefight && alive && !self.canspotmon(m) && !marked && !self.engulfing_u(target) {
            self.map_invisible(at);
        }
    }

    /// The `F` command at a square next to the hero: she attacks the monster
    /// there, or the empty square ([`Self::domove_fight_empty`]).
    // C: hack.c domove_core
    pub(crate) fn handle_melee_attack(&mut self, target_coord: Coord) -> Vec<GameEvent> {
        let mut events = Vec::new();
        if !self.hero_coord().is_adjacent(target_coord) {
            return events;
        }
        self.plight.set_u0(self.hero_coord()); // C hack.c:2780, domove_core
        match self.m_at(target_coord) {
            Some(target) => _ = self.do_attack((target, target_coord), true, &mut events),
            None if self.domove_fight_ironbars(target_coord, &mut events) => {}
            None if self.domove_fight_web(target_coord, &mut events) => {}
            None => _ = self.domove_fight_empty(target_coord, true, &mut events),
        }
        self.scheduler.hero_act(NORMAL_SPEED);
        events
    }

    /// C `domove_fight_empty(x, y)`: with `F`, or onto an 'I' where no
    /// monster is, the hero attacks the square: thin air, a boulder or a
    /// statue, or solid terrain. The 'I' goes. Whether she did (and spends
    /// the time).
    // not modelled: a polymorphed hero who explodes, with `wake_nearto`,
    // `explum` and `rehumanize` (M7), Underwater (M6), the `m` prefix (no card)
    // C: hack.c domove_fight_empty
    pub(crate) fn domove_fight_empty(
        &mut self,
        at: Coord,
        forcefight: bool,
        ev: &mut Vec<GameEvent>,
    ) -> bool {
        let glyph = self.glyph_at(at);
        // `F`, or an 'I' remembered where no monster is
        let empty_mark = glyph == Shown::Invisible && self.m_at(at).is_none();
        if !(forcefight || empty_mark) {
            return false;
        }
        let tile = self.level.get_tile(at).clone();
        let solid = !accessible_at(&tile) || is_furniture(&tile);
        let statue = |id: &ItemId| self.otyp(*id) == Some(K::STATUE);
        let boulder = match glyph {
            Shown::Object(id) if statue(&id) => {
                self.arena.items_at_floor(at).into_iter().find(statue)
            }
            Shown::Posed(Posed::Object { otyp, .. })
                if otyp == u32::from(K::STATUE.obj_index().c_otyp()) =>
            {
                self.arena.items_at_floor(at).into_iter().find(statue)
            }
            Shown::Monster(_) if self.hallucination() => {
                self.arena.items_at_floor(at).into_iter().find(statue)
            }
            _ => self.floor_boulder_at(at),
        };
        // force fight at boulder/statue or wall/door while wielding pick:
        // start digging to break the boulder or wall
        if let Some(uwep) = self.uwep().filter(|_| forcefight && !self.plight.uinwater) {
            let hidden = matches!(glyph, Shown::Invisible | Shown::Monster(_));
            if self.dig_typ(uwep, at) != 0 && !hidden {
                let here = self.hero_coord();
                let dx = at.x as i32 - here.x as i32;
                let dy = at.y as i32 - here.y as i32;
                return self.use_pick_axe2(uwep, (dx, dy, 0), ev);
            }
        }
        // about to become known empty
        self.unmap_object(at);
        let label = boulder.map(|b| {
            self.map_object(at, b);
            self.ansimpleoname(b)
        });
        let seen = self.level.memory.contains_key(&at);
        let what = match (&label, solid) {
            (Some(label), _) => Futile::Object(label),
            (None, true) if seen || tile.is_obstructed() => {
                Futile::Terrain(MAP_SYMS[self.terrain_sym(at)].explain)
            }
            (None, true) => Futile::Unknown,
            (None, false) => Futile::ThinAir,
        };
        say(ev, &Messages::attack_empty(what, self.locale));
        self.nomul();
        true
    }
}

/// C `IS_FURNITURE(typ)` (rm.h).
// C: rm.h IS_FURNITURE
pub(crate) fn is_furniture(tile: &Tile) -> bool {
    tile.is_furniture()
}

impl SimulationWorld {
    /// C `doorlock(otmp, x, y)` for a wand of striking: the closed door at `at` is
    /// broken, a secret one found first. True when it did something. Not a
    /// door, or an open one: false.
    // not modelled: the wands of opening and locking with their spells, force
    // bolt; picking_at of a hero who picks the lock (M6)
    // C: lock.c doorlock
    pub fn doorlock(&mut self, otmp: ItemId, at: Coord, events: &mut Vec<GameEvent>) -> bool {
        if self.otyp(otmp) != Some(K::WAN_STRIKING) {
            return false;
        }
        // C's sawit and seeit: the view does not change until vision_recalc
        let seen = self.cansee(at);
        if let Tile::SecretDoor { trapped, .. } = *self.level.get_tile(at) {
            let state = DoorState::Closed; // whatever its lock was
            self.level.set_tile(at, Tile::Door { state, trapped });
            if seen {
                say(events, Messages::door_appears_in_wall(self.locale));
            }
        }
        let Tile::Door { state, trapped } = *self.level.get_tile(at) else {
            return false;
        };
        if !matches!(state, DoorState::Closed | DoorState::Locked) {
            return false;
        }
        let state = if trapped {
            DoorState::NoDoor
        } else {
            DoorState::Broken
        };
        let mtmp = self.m_at(at);
        let sawit = mtmp.map_or(seen, |m| self.canseemon(&self.arena.actors[m]));
        self.level.set_tile(
            at,
            Tile::Door {
                state,
                trapped: false,
            },
        );
        self.recalc_block_point(at);
        let loudness = match (trapped, mtmp) {
            (true, Some(m)) => {
                // mb_trapped() does its own wake_nearto()
                self.mb_trapped(m, sawit, events);
                return true;
            }
            (true, None) => {
                self.door_goes_off(at, seen, events);
                40
            }
            (false, _) => {
                self.door_crashes_open(seen, events);
                20
            }
        };
        self.wake_nearto(at, loudness, events);
        self.add_shop_damage(at, 0); // lock.c:1264
        true
    }

    /// `doorlock`'s booby-trapped door with nobody in it (lock.c:1211-1224).
    // C: lock.c doorlock
    fn door_goes_off(&self, at: Coord, seen: bool, events: &mut Vec<GameEvent>) {
        if seen && !self.unaware() {
            say(events, Messages::door_explodes(self.locale));
        } else if !self.deaf() {
            let distant = dist2(at, self.hero_coord()) > 7 * 7;
            if let Some(you) = self.you_hear() {
                let line = Messages::door_explosion_heard(you, distant, self.locale);
                say(events, &line);
            }
        }
    }

    /// `doorlock`'s broken door (lock.c:1234-1246).
    // C: lock.c doorlock
    fn door_crashes_open(&mut self, seen: bool, events: &mut Vec<GameEvent>) {
        let loss = DoorLoss::CrashesOpen;
        if seen && !self.unaware() {
            say(events, Messages::door_seen_to_break(loss, self.locale));
        } else if !self.deaf() {
            if let Some(you) = self.you_hear() {
                let line = Messages::door_heard_to_break(you, loss, self.locale);
                say(events, &line);
            }
        }
        // force vision recalc before printing more messages
        if self.vision.full_recalc {
            self.vision_recalc();
        }
    }
}
