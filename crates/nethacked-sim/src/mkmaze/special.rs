//! C `mkmaze.c` `fixup_special`: what a level file cannot say about its level.

use nethacked_arena::ItemId;
use nethacked_data::{ItemKindId, MResist};
use nethacked_types::LevelRegionType::{self, *};

use super::Leads;
use crate::events::GameEvent;
use crate::mkobj::CorpstatFlags;
use crate::mon_types::MmFlags;
use crate::splev::{LevRegion, RegionArea};
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `fixup_special()`: the stairs, portals and branch of the file's regions, the regions
    /// where the hero arrives, and what is particular to some levels.
    // C: mkmaze.c fixup_special
    pub fn fixup_special(&mut self, events: &mut Vec<GameEvent>) {
        if self.is_waterlevel() || self.is_airlevel() {
            self.level.flags.hero_memory = false;
            // water level is an odd beast - it has to be set up before calling
            // place_lregions etc.
            self.setup_waterlevel();
        }
        let lregions = std::mem::take(&mut self.making_mut().lregions);
        let added_branch = lregions.iter().any(|r| r.rtype == Branch);
        for r in &lregions {
            self.place_file_region(r, events);
        }
        // place dungeon branch if not placed above
        if !added_branch && self.Is_branchlev(self.u_uz()).is_some() {
            let whole = RegionArea::default();
            self.place_lregion(whole, whole, Branch, None, events);
        }
        self.fixup_place(events);
        // Mine Town
        if self.Is_special(self.u_uz()).is_some_and(|sp| sp.flags.town) {
            self.level.flags.has_town = true;
        }
    }

    // C: mkmaze.c fixup_special
    fn place_file_region(&mut self, r: &LevRegion, events: &mut Vec<GameEvent>) {
        let lev = match r.rtype {
            Portal => self.portal_leads(r.rname.as_deref()),
            Tele | UpTele | DownTele => return self.keep_arrivals(r.rtype, r),
            MonGen => return,
            Branch | UpStair | DownStair => None,
        };
        self.place_lregion(r.inarea, r.delarea, r.rtype, lev, events);
    }

    /// The level that a portal's region names: a number is a level of this dungeon ("chutes
    /// and ladders").
    // C: mkmaze.c fixup_special
    fn portal_leads(&self, rname: Option<&str>) -> Leads {
        let rname = rname?;
        if !rname.starts_with(|c: char| c.is_ascii_digit()) {
            return Some(self.find_level(rname)?.dlevel);
        }
        let digits = rname.find(|c: char| !c.is_ascii_digit());
        let mut lev = self.u_uz();
        lev.dlevel = rname[..digits.unwrap_or(rname.len())].parse().ok()?;
        Some(lev)
    }

    /// Saves the region outlines for `goto_level`.
    // C: mkmaze.c fixup_special
    fn keep_arrivals(&mut self, rtype: LevelRegionType, r: &LevRegion) {
        let dest = Self::dest_area(&r.inarea, &r.delarea);
        if matches!(rtype, Tele | UpTele) {
            self.level.updest = dest;
        }
        if matches!(rtype, Tele | DownTele) {
            self.level.dndest = dest;
        }
    }

    /// Still need to add some stuff to level file.
    // C: mkmaze.c fixup_special
    fn fixup_place(&mut self, events: &mut Vec<GameEvent>) {
        let uz = self.u_uz();
        let on = |lev| self.made_dungeon().is_some_and(|d| d.is_level(uz, lev));
        let top = &self.dungeon.topology;
        if on(top.medusa_level) {
            self.medusa_statues();
        } else if (self.role_named("Priest") && self.In_quest(uz)) || self.Is_stronghold() {
            // less chance for undead corpses (lured from lower morgues)
            self.level.flags.graveyard = true;
        } else if on(top.baalzebub_level) {
            // custom wallify the "beetle" potion of the level
            self.baalz_fixup(events);
        } else if self.In_mines(uz) && self.making_mut().ransacked {
            self.stolen_booty(events);
        }
    }

    /// Those whom Medusa turned to stone, in the first room defined on her level.
    // C: mkmaze.c fixup_special
    fn medusa_statues(&mut self) {
        let croom = self.level.rooms.first().copied();
        for _ in 0..self.rnd(4) {
            let Some(croom) = croom else { continue };
            let at = self.somewhere_in(&croom);
            if self.goodpos(at, None, MmFlags::NONE) {
                let otmp = self.mk_tt_object(ItemKindId::STATUE, at);
                self.stone_what_can_be(otmp);
            }
        }
        let with_books = self.rn2(2) != 0;
        let Some(croom) = croom else { return };
        let at = self.somewhere_in(&croom);
        let otmp = if with_books {
            self.mk_tt_object(ItemKindId::STATUE, at)
        } else {
            // Medusa statues don't contain books
            let none = CorpstatFlags {
                init: false,
                spe: 0,
            };
            self.mkcorpstat(ItemKindId::STATUE, None, None, Some(at), none)
        };
        self.stone_what_can_be(otmp);
    }

    /// `somex(croom)`, then `somey(croom)`.
    fn somewhere_in(&mut self, croom: &nethacked_dungeon::Room) -> nethacked_types::Coord {
        let x = self.somex(croom) as usize;
        let y = self.somey(croom) as usize;
        nethacked_types::Coord::new_unchecked(x, y)
    }

    /// Another species for a statue of one that no gaze turns to stone, 99 tries.
    // C: mkmaze.c fixup_special
    fn stone_what_can_be(&mut self, otmp: ItemId) {
        for _ in 1..100 {
            let ptr = self.corpsenm(otmp).map(|m| &self.ruleset.monsters[m]);
            let resists = ptr.is_some_and(|d| d.resists.intersects(MResist::STONE));
            if !resists && !self.poly_when_stoned_ptr(ptr) {
                return;
            }
            // set_corpsenm() handles weight too
            let place = self.birthplace();
            let species = self.rndmonnum(place);
            self.set_corpsenm(otmp, Some(species), place);
        }
    }
}
