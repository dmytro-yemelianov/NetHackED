//! What a magical search shows round the hero (C `detect.c` `findit`,
//! `findone`, `foundone`, `detect_obj_traps`, `sense_trap`).

use nethacked_arena::{ItemId, ItemLocation, MApType};
use nethacked_data::mondata::{hides_under, is_hider};
use nethacked_data::objclass;
use nethacked_data::symbols::cmap::{S_trapped_chest, S_trapped_door};
use nethacked_data::{ItemKindId as K, MonsterSpeciesId, ObjIdx};
use nethacked_dungeon::Posed;
use nethacked_i18n::{Messages, Revealed};
use nethacked_types::{Coord, DoorState, Tile, TrapType, BOLT_LIM};

use super::is_box;
use crate::events::GameEvent;
use crate::walls::SVALL;
use crate::world::{say, SimulationWorld};

/// C `struct found_things`.
#[derive(Debug, Default)]
pub(crate) struct Found {
    pub(crate) revealed: Revealed,
    num_invis: u32,
    num_cleared_invis: u32,
    num_kept_invis: u32,
}

impl SimulationWorld {
    /// C `findit()`: how many secret doors and corridors, traps and hidden
    /// monsters she finds round her.
    // C: detect.c findit
    pub(crate) fn findit(&mut self, events: &mut Vec<GameEvent>) -> i32 {
        if self.plight.uswallow {
            return 0;
        }
        let mut found = Found::default();
        for at in self.do_clear_area_detecting(BOLT_LIM as usize) {
            self.findone(at, &mut found, events);
        }
        let r = found.revealed;
        let mut num = r.sdoors + r.scorrs + r.traps + r.mons;
        if let Some(line) = Messages::you_reveal(r, self.locale) {
            say(events, &line);
        }
        let kept = found.num_kept_invis != 0;
        if found.num_invis != 0 {
            let line = Messages::detect_unseen(found.num_invis, kept, self.locale);
            say(events, &line);
            num += found.num_invis;
        }
        if found.num_cleared_invis != 0 {
            if num == 0 {
                let line = Messages::less_paranoid(self.you_feel(), kept, self.locale);
                say(events, &line);
            }
            num += found.num_cleared_invis;
        }
        if num == 0 {
            say(events, Messages::dont_find_anything(self.locale));
        }
        num as i32
    }

    /// C `findone(zx, zy, whatfound)`: finds all that hides on a square.
    // not modelled: flash_glyph_at, what is found blinks (display, M8)
    // C: detect.c findone
    pub(crate) fn findone(&mut self, at: Coord, found: &mut Found, events: &mut Vec<GameEvent>) {
        match self.level.get_tile(at) {
            Tile::SecretDoor { .. } => {
                self.cvt_sdoor_to_door(at);
                self.recalc_block_point(at);
                self.remember_found(at);
                self.foundone(at);
                found.revealed.sdoors += 1;
            }
            Tile::SecretCorr => {
                self.level.set_tile(at, Tile::Corr);
                self.unblock_point(at);
                self.remember_found(at);
                self.foundone(at);
                found.revealed.scorrs += 1;
            }
            _ => {}
        }
        self.find_traps_at(at, found);
        self.find_monster_at(at, found, events);
    }

    /// What she found is on her map, be she blind or not.
    // C: display.c magic_map_background
    fn remember_found(&mut self, at: Coord) {
        self.magic_map_background(at);
        self.update_lastseentyp(at.x as i32, at.y as i32);
    }

    /// `findone`'s traps: on the ground, of a door, of the boxes there.
    // C: part of detect.c findone
    fn find_traps_at(&mut self, at: Coord, found: &mut Found) {
        let ttmp = self.level.traps.get_mut(&at);
        let unseen = ttmp.filter(|t| !t.tseen && t.trap_type != TrapType::Statue);
        if let Some(trap) = unseen {
            trap.tseen = true;
            self.sense_trap(at, None, false);
            self.foundone(at);
            found.revealed.traps += 1;
        }
        let closed = |s| matches!(s, DoorState::Closed | DoorState::Locked);
        if matches!(*self.level.get_tile(at), Tile::Door { state, trapped: true } if closed(state))
        {
            self.sense_trap(at, Some(S_trapped_door), false);
            self.foundone(at);
            found.revealed.traps += 1;
        }
        let buried = { self.arena.items.iter() }
            .filter(|(_, i)| i.location == ItemLocation::Buried(at))
            .map(|(id, _)| id)
            .collect::<Vec<_>>();
        let mut lists = vec![buried, self.arena.items_at_floor(at)];
        lists.extend(self.m_at(at).map(|m| self.minvent(m)));
        if at == self.hero_coord() {
            lists.push(self.invent());
        }
        for list in lists {
            found.revealed.traps += self.detect_obj_traps(&list, at, true, false, true);
        }
    }

    /// `findone`'s monster, and the 'I' where there is none.
    // C: part of detect.c findone
    fn find_monster_at(&mut self, at: Coord, found: &mut Found, events: &mut Vec<GameEvent>) {
        let hides = |w: &Self, m| {
            let mon = &w.arena.actors[m];
            !w.canspotmon(mon) || mon.mon.mundetected || mon.mon.m_ap_type != MApType::Nothing
        };
        let mtmp = self.m_at(at).filter(|m| !self.deadmonster(*m));
        let Some(mon) = mtmp.filter(|m| hides(self, *m)) else {
            if self.unmap_invisible(at) {
                found.num_cleared_invis += 1;
            }
            return;
        };
        let hider =
            { self.mdat(mon) }.is_some_and(|d| is_hider(d) || hides_under(d) || d.glyph == ';');
        if self.arena.actors[mon].mon.m_ap_type != MApType::Nothing {
            self.seemimic(mon, events);
            found.revealed.mons += 1;
        } else if self.arena.actors[mon].mon.mundetected && hider {
            self.arena.actors[mon].mon.mundetected = false;
            found.revealed.mons += 1;
        }
        if self.level.remembered_unseen.contains(&at) {
            found.num_kept_invis += 1;
        } else if !self.canspotmon(&self.arena.actors[mon]) {
            self.map_invisible(at);
            found.num_invis += 1;
        }
    }

    /// C `foundone(zx, zy, glyph)` of a door, a corridor or a trap: the map
    /// shows the square from all sides, as if a hero who is not blind saw it.
    // C: detect.c foundone
    fn foundone(&mut self, at: Coord) {
        self.level.set_seenv(at, SVALL);
        if !self.blind() {
            self.map_location(at);
        }
    }

    /// C `detect_obj_traps(objlist, show_them, how, ft)`: the trapped boxes
    /// of `objlist`, at `at`, and of what it holds; how many. `cursed` is
    /// C's `how`, a misleading map; `found` is C's `ft`, for `findone`.
    // C: detect.c detect_obj_traps
    pub(crate) fn detect_obj_traps(
        &mut self,
        objlist: &[ItemId],
        at: Coord,
        show_them: bool,
        cursed: bool,
        found: bool,
    ) -> u32 {
        let mut num = 0;
        for &otmp in objlist {
            if self.otyp(otmp).is_some_and(is_box) && self.arena.items[otmp].trapped {
                self.arena.items[otmp].trap_known = true;
                self.observe_object(otmp);
                if show_them {
                    self.sense_trap(at, Some(S_trapped_chest), cursed);
                }
                if found {
                    self.foundone(at);
                }
                num += 1;
            }
            let inside = self.arena.items_in_container(otmp);
            num += self.detect_obj_traps(&inside, at, show_them, cursed, found);
        }
        num
    }

    /// C `sense_trap(trap, x, y, src_cursed)`: the map shows the trap or,
    /// for a hallucinating hero and a cursed source, an object at random.
    /// `mark` is the symbol of a door's or a box's trap, which is in no list.
    // C: detect.c sense_trap
    pub(crate) fn sense_trap(&mut self, at: Coord, mark: Option<usize>, src_cursed: bool) {
        if !self.hallucination() && !src_cursed {
            match mark {
                Some(sym) => self.mark_trapped(at, sym),
                None => {
                    if let Some(trap) = self.level.traps.get_mut(&at) {
                        trap.tseen = true;
                    }
                    self.map_trap(at);
                }
            }
            return;
        }
        let gold = u32::from(K::GOLD_PIECE.obj_index().c_otyp());
        let otyp = match self.hallucination() {
            true => {
                const FIRST_OBJECT: u32 = 1; // C random_object
                self.rn2(ObjIdx::COUNT as u32 - FIRST_OBJECT) + FIRST_OBJECT
            }
            false => gold,
        };
        if otyp == gold {
            self.rnd(10);
        } else if objclass(ObjIdx(otyp as u16)).merge {
            self.rnd(2);
        }
        let corpsenm = self.rn2(MonsterSpeciesId::all().count() as u32); // random_monster
        self.remember_fake_object(at, otyp, Some(corpsenm as i32));
    }

    /// The map keeps the mark of a trapped door or box, a symbol that is
    /// neither the terrain there nor a trap of the level.
    // C: display.c map_trap
    fn mark_trapped(&mut self, at: Coord, sym: usize) {
        if !self.level.flags.hero_memory {
            return;
        }
        let glyph = self.cmap_glyph(sym);
        self.level.remembered_unseen.remove(&at);
        self.level
            .remember(at, glyph, Some(Posed::Furniture(sym as u32)));
        let saw = self.level.last_seen.entry(at).or_default();
        (saw.trap, saw.object) = (None, None);
    }
}
