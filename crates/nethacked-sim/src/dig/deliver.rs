//! The objects between levels arrive: on the hero's level, or in the hands of
//! an orc (dokick.c, do_name.c), card D2.

use nethacked_arena::{ActorId, ItemId};
use nethacked_data::mflags::{
    M2_DEMON, M2_DWARF, M2_ELF, M2_GIANT, M2_GNOME, M2_HUMAN, M2_ORC, M2_UNDEAD, M2_WERE,
};
use nethacked_i18n::capitalize_first;
use nethacked_types::{BranchId, Coord};

use crate::carry_over::migr;
use crate::events::GameEvent;
use crate::throw::flight::is_soft;
use crate::world::SimulationWorld;

/// C `DF_*` (dungeon.h): how many of the waiting objects a monster gets.
pub(crate) const DF_NONE: u32 = 0;
pub(crate) const DF_RANDOM: u32 = 1;
pub(crate) const DF_ALL: u32 = 4;

/// C `DELIVER_PM` (dokick.c): the kinds of monster that loot goes to.
const DELIVER_PM: u32 =
    M2_UNDEAD | M2_WERE | M2_HUMAN | M2_ELF | M2_DWARF | M2_GNOME | M2_ORC | M2_DEMON | M2_GIANT;

/// `rndorcname`'s syllables.
// C: do_name.c rndorcname
const V: [&str; 4] = ["a", "ai", "og", "u"];
const SND: [&str; 11] = [
    "gor", "gris", "un", "bane", "ruk", "oth", "ul", "z", "thos", "akh", "hai",
];

impl SimulationWorld {
    /// C `obj_delivery(near_hero)`: what fell to this level arrives. C asks
    /// `!near_hero ^ (where == MIGR_WITH_HERO)`: what falls with the hero comes
    /// by the call with `false`, the rest by the other.
    // C: dokick.c obj_delivery
    pub(crate) fn obj_delivery(&mut self, near_hero: bool, events: &mut Vec<GameEvent>) {
        let here = (self.current_branch as i16, self.depth as i16);
        // C keeps nx, ny from one object to the next
        let mut spot: Option<Coord> = None;
        for entry in self.carry.migrating_objs.clone() {
            if entry.dst != here || entry.flags & migr::TO_SPECIES != 0 {
                continue;
            }
            let nobreak = entry.flags & migr::NOBREAK != 0;
            // C's test of one bit of the code 9: true of the stairs' codes too
            let noscatter = entry.flags & migr::WITH_HERO != 0;
            let where_ = entry.flags & 0x7fff & !(migr::NOBREAK | migr::NOSCATTER);
            if !near_hero != (where_ == migr::WITH_HERO) {
                continue;
            }
            self.obj_extract_self(entry.item);
            match where_ {
                migr::LADDER_UP | migr::STAIRS_UP | migr::SSTAIRS => {
                    spot = self.stairway_from(where_ == migr::SSTAIRS).or(spot);
                }
                migr::WITH_HERO => spot = Some(self.hero_coord()),
                _ => spot = None, // MIGR_RANDOM
            }
            match spot {
                Some(at) => self.deliver_at(entry.item, at, (where_, nobreak, noscatter), events),
                // random location
                None => {
                    if self.rloco(entry.item, events) && !nobreak && self.breaktest(entry.item) {
                        // assume it broke before player arrived, no messages
                        self.delobj(entry.item, events);
                    }
                }
            }
        }
    }

    /// `obj_delivery`: `obj` lands on `at`; `how` is C's `where`, `nobreak`
    /// and `noscatter`.
    // C: dokick.c obj_delivery
    fn deliver_at(
        &mut self,
        obj: ItemId,
        at: Coord,
        how: (u32, bool, bool),
        events: &mut Vec<GameEvent>,
    ) {
        let (where_, nobreak, noscatter) = how;
        self.place_object_with(obj, at, events);
        if !nobreak && !is_soft(self.level.get_tile(at)) {
            if where_ == migr::WITH_HERO {
                if self.breaks(obj, at, events) {
                    return;
                }
            } else if self.breaktest(obj) {
                // assume it broke before player arrived, no messages
                self.delobj(obj, events);
                return;
            }
        }
        self.stackobj(obj, events);
        if !noscatter {
            let force = self.rnd(2) as i32;
            let _ = self.scatter(at, force, 0, Some(obj), events);
        }
    }

    /// C `stairway_find_from(&fromdlev, isladder)` for what fell from the
    /// level above: the up stairs of this level, those to another branch for
    /// `MIGR_SSTAIRS`. No object of the engine arrives otherwise.
    // C: stairs.c stairway_find_from
    fn stairway_from(&self, other_branch: bool) -> Option<Coord> {
        let from_above = |c: &Coord| {
            let stway = self.stairway_at(*c).filter(|s| s.up);
            let to = stway.and_then(|s| s.to);
            to.is_some_and(|(branch, _)| (branch != self.current_branch) == other_branch)
        };
        let map = (1..nethacked_types::COLNO)
            .flat_map(|x| (0..nethacked_types::ROWNO).map(move |y| Coord::new_unchecked(x, y)));
        map.into_iter().find(from_above)
    }

    /// C `deliver_obj_to_mon(mtmp, cnt, deliverflags)`: `mon` gets waiting
    /// objects meant for its kind.
    // C: dokick.c deliver_obj_to_mon
    pub(crate) fn deliver_obj_to_mon(&mut self, mon: ActorId, cnt: i32, deliverflags: u32) {
        let at_crime_scene = self.current_branch == BranchId::GnomishMines;
        let maxobj = if deliverflags & DF_RANDOM != 0 && cnt > 1 {
            self.rnd(cnt as u32)
        } else if deliverflags & DF_ALL != 0 {
            0
        } else {
            1
        };
        let Some(kind) = self.mdat(mon).map(|m| m.flags2 & DELIVER_PM) else {
            return;
        };
        let mut given = 0;
        for entry in self.carry.migrating_objs.clone() {
            let species = entry.species.map(|s| s as u32);
            if entry.flags & migr::TO_SPECIES == 0 || species != Some(kind) {
                continue;
            }
            let otmp = entry.item;
            self.obj_extract_self(otmp);
            // special treatment for orcs and their kind
            let oname = self.arena.items[otmp].obj.oname.clone();
            if let Some(oname) = oname.filter(|_| kind & M2_ORC != 0) {
                let named = self.arena.actors[mon].mon.mgivenname.is_some();
                if !named && (at_crime_scene || self.rn2(2) == 0) {
                    let gang = at_crime_scene.then_some(oname.as_str());
                    // bought the stolen goods
                    self.christen_orc(mon, gang, Some(" the Fence"));
                }
                self.arena.items[otmp].obj.free_oname();
            }
            let _ = self.add_to_minv(mon, otmp, &mut Vec::new());
            given += 1;
            if maxobj != 0 && given >= maxobj {
                break;
            }
            // getting here implies DF_ALL
        }
    }

    /// C `rndorcname(s)`: a random name for an orc.
    // C: do_name.c rndorcname
    fn rndorcname(&mut self) -> String {
        let iend = self.rn2(2) + 3; // rn1(2, 3)
        let mut vstart = self.rn2(2) != 0;
        let mut name = String::new();
        for i in 0..iend {
            vstart = !vstart;
            if i > 0 && self.rn2(30) == 0 {
                name.push('-');
            }
            let part: &[&str] = if vstart { &V } else { &SND };
            name.push_str(part[self.rn2(part.len() as u32) as usize]); // ROLL_FROM
        }
        name
    }

    /// C `christen_orc(mtmp, gang, other)`: "Ukthos of <gang>", or the name
    /// with what follows it.
    // C: do_name.c christen_orc
    pub(crate) fn christen_orc(&mut self, mon: ActorId, gang: Option<&str>, other: Option<&str>) {
        let orcname = capitalize_first(&self.rndorcname());
        let name = match (gang, other) {
            (Some(gang), _) => format!("{orcname} of {}", capitalize_first(gang)),
            (None, Some(other)) => format!("{orcname}{other}"),
            (None, None) => return,
        };
        self.christen_monst(mon, &name);
    }
}
