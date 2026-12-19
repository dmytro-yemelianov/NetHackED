//! A monster's polymorph: by a trap it jumps onto, a wand or a potion (C
//! muse.c `find_misc` and `use_misc`, `muse_newcham_mon`).

use nethacked_arena::{ActorId, ItemId};
use nethacked_data::mondata::{passes_walls, throws_rocks, verysmall};
use nethacked_data::{ItemKindId as K, Material, MonsterSpeciesId as M, WornMask};
use nethacked_i18n::Messages;
use nethacked_types::{Coord, TrapState, TrapType};

use super::MUSE_POLY_TRAP;
use crate::events::GameEvent;
use crate::mdeath::{NC_SHOW_MSG, NC_VIA_WAND_OR_SPELL};
use crate::memory::trapname;
use crate::mkobj::species::Mndx;
use crate::monmove::flags::nodiag;
use crate::monmove::gait::gait;
use crate::monmove::isok;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// `find_misc`'s polymorph trap on or next to `mon`, for one that can
    /// move and would change by it.
    // C: muse.c find_misc
    pub(super) fn find_poly_trap(&mut self, mon: ActorId, stuck: bool) -> bool {
        let m = &self.arena.actors[mon];
        let Some(mdat) = self.mdat(mon) else {
            return false;
        };
        let immobile = mdat.speed == 0;
        if stuck || immobile || m.mon.mtrapped || m.mon.cham.is_some() || mdat.difficulty >= 6 {
            return false;
        }
        let ignore_boulders = verysmall(mdat) || throws_rocks(mdat) || passes_walls(mdat);
        let diag_ok = !nodiag(mdat);
        let iron_shoes = self.wearing_iron_shoes(mon);
        let (here, hero) = (m.coord, self.hero_coord());
        let (x, y) = (here.x as i32, here.y as i32);
        for xx in x - 1..=x + 1 {
            for yy in y - 1..=y + 1 {
                let Some(c) = isok(xx, yy) else { continue };
                let open = c == here || self.m_at(c).is_none();
                if c == hero || !(diag_ok || xx == x || yy == y) || !open {
                    continue;
                }
                let Some(ttyp) = self.trap_at(c) else {
                    continue;
                };
                if (!ignore_boulders && self.sobj_at(K::BOULDER, c)) || self.onscary(c, mon) {
                    continue;
                }
                // the right type, and it would polymorph the monster
                if ttyp == TrapType::Polymorph && !iron_shoes {
                    (self.attack.trapx, self.attack.trapy) = (xx as i16, yy as i16);
                    self.attack.muse.has_misc = MUSE_POLY_TRAP;
                    return true;
                }
            }
        }
        false
    }

    /// C `wearing_iron_shoes(mon)`: its boots are made of iron.
    // C: trap.c wearing_iron_shoes
    fn wearing_iron_shoes(&self, mon: ActorId) -> bool {
        let armf = self.which_armor(mon, WornMask::W_ARMF);
        let material = armf.and_then(|o| self.otyp(o)).map(|k| self.oc_material(k));
        material == Some(Material::Iron)
    }

    /// `use_misc`'s wand and potion of polymorph: `mon` becomes the form
    /// `muse_newcham_mon` picks. `seen` is C's `vismon` and `oseen`.
    // C: muse.c use_misc
    pub(super) fn misc_polymorph(
        &mut self,
        mon: ActorId,
        obj: ItemId,
        wand: bool,
        seen: (bool, bool),
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        let (vismon, oseen) = seen;
        let flags = if wand {
            self.mzapwand(mon, obj, true, events);
            NC_VIA_WAND_OR_SPELL | NC_SHOW_MSG
        } else {
            self.mquaffmsg(mon, obj, events);
            self.m_useup(mon, obj, events);
            if vismon {
                let view = self.monster_view(mon);
                say(events, &Messages::mon_suddenly_mutates(&view, self.locale));
            }
            NC_SHOW_MSG
        };
        let to = self.muse_newcham_mon(mon);
        self.newcham(mon, to, flags, self.attack.mon_moving, events);
        if oseen {
            self.makeknown(if wand {
                K::WAN_POLYMORPH
            } else {
                K::POT_POLYMORPH
            });
        }
        2
    }

    /// C `muse_newcham_mon(mon)`: the dragon of the scales or the scale mail
    /// `mon` wears, else a form for the level (`rndmonst`).
    // C: muse.c muse_newcham_mon
    fn muse_newcham_mon(&mut self, mon: ActorId) -> Option<Mndx> {
        let armor = self.which_armor(mon, WornMask::W_ARM);
        if let Some(k) = armor.and_then(|o| self.otyp(o)) {
            let k = k.obj_index().index();
            let kinds = [
                (K::GRAY_DRAGON_SCALES, K::YELLOW_DRAGON_SCALES),
                (K::GRAY_DRAGON_SCALE_MAIL, K::YELLOW_DRAGON_SCALE_MAIL),
            ];
            for (first, last) in kinds {
                let (f, l) = (first.obj_index().index(), last.obj_index().index());
                if (f..=l).contains(&k) {
                    return self.species_index(M(M::GRAY_DRAGON.0 + (k - f) as u16));
                }
            }
        }
        self.rndmonst()
    }

    /// `use_misc`'s polymorph trap: `mon` jumps onto it, without `rloc` for
    /// a worm's sake, and polymorphs.
    // C: muse.c use_misc
    // not modelled: newsym of the two squares (display)
    pub(super) fn misc_poly_trap(
        &mut self,
        mon: ActorId,
        vis: bool,
        vismon: bool,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        let (x, y) = (self.attack.trapx as usize, self.attack.trapy as usize);
        let tc = Coord::new_unchecked(x, y);
        let Some(ttyp) = self.trap_at(tc) else {
            return 0;
        };
        let vistrapspot = self.cansee(tc);
        let trap = self.level.traps.get_mut(&tc);
        if let Some(t) = trap.filter(|_| vis || vistrapspot) {
            t.state = TrapState::Revealed; // seetrap
        }
        if vismon || vistrapspot {
            let tseen = self.level.traps.get(&tc);
            let tseen = tseen.is_some_and(|t| t.state == TrapState::Revealed);
            let ptr = self.mdat(mon).map_or(nethacked_i18n::Gait::Walks, gait);
            let verb = Messages::locomotion(ptr, Messages::jump_verb(self.locale), self.locale);
            let name = tseen.then(|| trapname(ttyp));
            let view = self.monster_view(mon);
            say(
                events,
                &Messages::jumps_onto_trap(&view, &verb, name, self.locale),
            );
        }
        let from = self.arena.actors[mon].coord;
        self.arena.actors[mon].coord = tc; // remove_monster, place_monster
        events.push(GameEvent::ActorMoved {
            actor: mon,
            from,
            to: tc,
        });
        self.maybe_unhide_at(tc, events);
        if self.arena.actors[mon].mon.wormno != 0 {
            self.worm_move(mon);
        }
        self.newcham(mon, None, NC_SHOW_MSG, self.attack.mon_moving, events);
        2
    }
}
