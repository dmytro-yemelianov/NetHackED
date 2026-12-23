//! Robbing a grave, and the fruit of a felled tree (dig.c `dig_up_grave`,
//! mkobj.c), card D1.

use nethacked_arena::ItemId;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, RoleId};
use nethacked_i18n::{GraveFind, Messages};
use nethacked_types::{Coord, Tile};

use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::makemon::ClassPick;
use crate::mdeath::form::TT_ONAME_MAXRANK;
use crate::mkobj::species::TAINT_AGE;
use crate::mon_types::MmFlags;
use crate::peace::alignment_type;
use crate::world::{say, SimulationWorld};

/// C `treefruits[]` (mkobj.c:1977).
const TREEFRUITS: [K; 5] = [K::APPLE, K::ORANGE, K::PEAR, K::BANANA, K::EUCALYPTUS_LEAF];

impl SimulationWorld {
    /// C `rnd_treefruit_at(x, y)`: a fruit of a tree falls at `at`.
    // C: mkobj.c rnd_treefruit_at
    pub(crate) fn rnd_treefruit_at(&mut self, at: Coord) -> ItemId {
        let fruit = TREEFRUITS[self.rn2(TREEFRUITS.len() as u32) as usize];
        self.mksobj_at(fruit, at, true, false)
    }

    /// C `mk_tt_object(objtype, x, y)`: a corpse or a statue of a player.
    // not modelled: tt_oname, a name off the scoreboard, which is empty (M8)
    // C: mkobj.c mk_tt_object
    pub(crate) fn mk_tt_object(&mut self, objtype: K, at: Coord) -> ItemId {
        // player statues never contain books
        let otmp = self.mksobj_at(objtype, at, objtype != K::STATUE, false);
        // C: topten.c get_rnd_toptenentry, a rank of the record, which has no entry
        self.rnd(TT_ONAME_MAXRANK);
        // force the random corpsenm value to match a player
        let players = i32::from(M::WIZARD.0 - M::ARCHEOLOGIST.0) + 1;
        let pm = self.rn1(players as u32, i32::from(M::ARCHEOLOGIST.0));
        let pm = self.species_index(M(pm as u16));
        self.set_corpsenm(otmp, pm, self.birthplace());
        otmp
    }

    /// C `dig_up_grave(cc)`: the hero robs the grave at `at`.
    // C: dig.c dig_up_grave
    pub(super) fn dig_up_grave(&mut self, at: Coord, events: &mut Vec<GameEvent>) {
        let loc = self.locale;
        // Grave-robbing is frowned upon...
        self.exercise(Attr::Wis, false, events);
        let align = alignment_type(self.hero_alignment()).signum();
        if self.role_is(RoleId::Archaeologist) {
            self.adjalign_now(-align * 3);
            say(events, Messages::grave_find(GraveFind::Robber, loc));
        } else if self.role_named("Samurai") {
            self.adjalign_now(-align);
            say(events, Messages::grave_find(GraveFind::Honorable, loc));
        } else if align > 0 {
            if self.alignment_record > -10 {
                self.adjalign_now(-1);
            }
            say(events, Messages::grave_find(GraveFind::Sanctity, loc));
        }
        // the pit has cleared `emptygrave`, as C's maketrap does
        let empty = matches!(self.level.get_tile(at), Tile::Grave { empty: true, .. });
        let what_happens = if empty { None } else { Some(self.rn2(5)) };
        let hallu = self.hallucination();
        match what_happens {
            Some(0 | 1) => {
                say(events, Messages::grave_find(GraveFind::Corpse, loc));
                let otmp = self.mk_tt_object(K::CORPSE, at);
                // this is an *OLD* corpse
                let item = &mut self.arena.items[otmp];
                item.obj.age -= TAINT_AGE + 1;
                item.corpse_age += TAINT_AGE as u32 + 1;
            }
            Some(2) => self.grave_owner('Z', GraveFind::Zombie(hallu), at, events),
            Some(3) => self.grave_owner('M', GraveFind::Mummy(hallu), at, events),
            _ => say(events, Messages::grave_find(GraveFind::Empty, loc)),
        }
        self.level.set_tile(at, Tile::Room);
        self.level.remove_engraving(at);
    }

    /// `dig_up_grave`: a monster of `class` was buried here.
    // C: dig.c dig_up_grave
    fn grave_owner(
        &mut self,
        class: char,
        find: GraveFind,
        at: Coord,
        events: &mut Vec<GameEvent>,
    ) {
        if !self.blind() {
            say(events, Messages::grave_find(find, self.locale));
        }
        let owner = self.mkclass(class, ClassPick::default());
        self.makemon(owner, Some(at), MmFlags::NOMSG, events);
    }
}
