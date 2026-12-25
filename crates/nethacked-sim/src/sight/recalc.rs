//! The hero's view of the level (vision.c `vision_recalc`, light.c
//! `do_light_sources`).

use nethacked_arena::{ItemId, ItemLocation, ItemRecord};
use nethacked_dungeon::room::ROOMOFFSET;
use nethacked_dungeon::{circle_squares, clear_path, view_from, ClearGrid};
use nethacked_types::{Coord, Tile, COLNO, ROWNO};

use super::{HeroPlight, ViewKey, Vision};
use crate::actions::equipment::resolve_item_def;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// What a view computed now depends on.
    pub(super) fn view_key(&self) -> ViewKey {
        let items = self.arena.items.iter();
        ViewKey {
            level: (self.current_branch, self.depth),
            hero: self.hero_coord(),
            revision: self.level.revision,
            blind: self.blind(),
            things: self.blocking_things(),
            lamps: items
                .filter(|(_, item)| !self.carried_by_monster(item))
                .filter_map(|(id, _)| self.lamp_light(id))
                .chain(self.moveloop.glow.camera_flash.map(|at| (at, 0)))
                .collect(),
            // where she came from and the direction of her command change no view
            plight: HeroPlight {
                ux0: 0,
                uy0: 0,
                udx: 0,
                udy: 0,
                udz: 0,
                ..self.plight.clone()
            },
        }
    }

    /// C `vision_recalc(0)` (vision.c): compute what the hero sees into
    /// [`SimulationWorld::vision`].
    // C: vision.c vision_recalc
    pub fn vision_recalc(&mut self) {
        self.vision.full_recalc = false;
        if self.in_mklev {
            return;
        }
        self.vision = self.view_from_here();
        self.see_sides(&self.vision.cansee.clone());
        self.notice_all_mons(true, &mut Vec::new()); // vision.c:856
    }

    /// C `vision_recalc(2)`: she sees nothing, and nothing sees her, until the next
    /// recalculation or the next change of what a view depends on.
    // C: vision.c vision_recalc
    pub(crate) fn vision_blank(&mut self) {
        self.vision = Vision {
            computed_for: Some(self.view_key()),
            glowing: self.moving_lights(),
            ..Vision::default()
        };
    }

    /// C's `viz_array` as it is now, for [`Self::viz_array_stands`].
    pub(crate) fn viz_array(&self) -> Vision {
        (*self.view()).clone()
    }

    /// The terrain changed, or the hero moved, but C has not looked round:
    /// `view`, from before, stays what `cansee` and `canseemon` read.
    pub(crate) fn viz_array_stands(&mut self, view: Vision) {
        self.vision = view;
        self.vision.computed_for = Some(self.view_key());
    }

    /// A restored game's view: a full recalculation is due (restore.c
    /// `dorecover`), and until it comes the readers have the view as it is.
    // C: restore.c dorecover
    pub(crate) fn vision_recalc_due(&mut self) {
        self.vision = self.view_from_here();
        self.vision.full_recalc = true;
        self.notice_all_mons(true, &mut Vec::new());
    }

    /// C `newsym` of each square the hero's step brings into view
    /// (`vision_recalc(1)`, hack.c:2972): a monster drawn there as itself has
    /// been seen (`meverseen`), before the monsters move, and the 'I' where
    /// she sees it is gone.
    // C: vision.c vision_recalc; display.c display_monster
    pub(crate) fn newsym_monsters_in_view(&mut self) {
        let (hero, (seen, spotted)) = (self.player_id, self.compute_perception());
        for mon in spotted.into_iter().filter(|&m| m != hero) {
            self.shows_up(mon);
            let at = self.arena.actors[mon].coord;
            if seen.contains(&at) {
                self.level.remembered_unseen.remove(&at);
            }
        }
    }

    /// What the hero sees from where she is. C redraws each square that
    /// changes, or shows a new side of its wall (`levl[x][y].seenv`); here
    /// the frontends draw the map from the result.
    // C: part of `vision_recalc` (vision.c)
    pub fn view_from_here(&self) -> Vision {
        self.view_for(self.view_key())
    }

    /// [`Self::view_from_here`], of which `key` is the key. What else it reads
    /// is what `fresh` compares.
    pub(super) fn view_for(&self, key: ViewKey) -> Vision {
        let mut view = Vision::default();
        let (at, blind) = (key.hero, key.blind);
        let blocked = self.blocked(&key.things);
        view.opaque = blocked.opaque;
        let grid = &blocked.grid; // C `viz_clear` and its pointers
        view.glowing = self.moving_lights();
        if key.plight.uswallow {
            // she sees nothing, and nothing sees her
            view.computed_for = Some(key);
            return view;
        }
        if self.is_rogue_level() && !blind {
            self.rogue_vision(&mut view, at);
            view.computed_for = Some(key);
            return view;
        }
        let submerged = key.plight.uinwater && !self.is_waterlevel() && !blind;
        if submerged {
            // only the squares around her that are under water too
            let wet = next_to(at).filter(|&c| self.is_pool(c));
            view.couldsee = wet.collect();
            view.cansee = view.couldsee;
        } else if key.plight.in_pit() && !blind {
            let next = next_to(at);
            view.couldsee = next.collect();
            view.cansee = view.couldsee;
        } else {
            // also for a blind hero, so that monsters can see her
            view_from(grid, at, 0, &mut |c| view.couldsee.insert(c));
        }
        if !blind {
            let (xray, night) = (key.plight.xray_range, key.plight.nv_range);
            within(at, xray).for_each(|c| view.cansee.insert(c));
            // the water overrides night vision, not x-ray vision
            if xray < night && !submerged {
                let near = within(at, night).filter(|c| night == 0 || view.couldsee.contains(*c));
                near.for_each(|c| view.cansee.insert(c));
            }
            do_light_sources(&mut view, at, grid, &key.lamps);
            self.see_what_is_lit(&mut view, at, grid);
        }
        view.computed_for = Some(key);
        view
    }

    /// C `rogue_vision(next, rmin, rmax)`: on the Rogue level she sees the whole of the lit room
    /// she is in, walls and all, and what is next to her; no lamp and no night vision help.
    // not modelled: the walls of a lit room are seen from all sides, `seenv` (M8)
    // C: vision.c rogue_vision
    fn rogue_vision(&self, view: &mut Vision, at: Coord) {
        let rnum = self.level.roomno(at).checked_sub(ROOMOFFSET);
        if let Some(room) = rnum.and_then(|r| self.svr_room(usize::from(r))) {
            // `rect` holds the walls: C's ly - 1 to hy + 1
            for y in room.rect.y1..=room.rect.y2 {
                for x in room.rect.x1..=room.rect.x2 {
                    let c = Coord::new_unchecked(x, y);
                    view.couldsee.insert(c); // so that spells work in the dark
                    if room.rlit != 0 {
                        view.cansee.insert(c);
                    }
                }
            }
        }
        for c in next_to(at) {
            view.couldsee.insert(c);
            view.cansee.insert(c);
        }
    }

    /// The main loop of `vision_recalc`: a square the hero could see is in
    /// sight when it is lit. A door or a wall that blocks the view is lit on
    /// one side, perhaps not on hers: the square before it must be lit, or it
    /// would show at the end of a dark corridor.
    // C: part of `vision_recalc` (vision.c)
    fn see_what_is_lit(&self, view: &mut Vision, at: Coord, grid: &ClearGrid) {
        let templit = view.templit;
        let is_lit = |c: Coord| self.level.lit_at(c) || templit.contains(c);
        for c in view.couldsee.iter() {
            if view.cansee.contains(c) || !is_lit(c) {
                continue;
            }
            let door_or_wall = matches!(
                self.viewed_tile(c),
                Tile::Door { .. }
                    | Tile::SecretDoor { .. }
                    | Tile::Wall { .. }
                    | Tile::DrawbridgeWall
            );
            if !door_or_wall || grid.is_clear(c) || is_lit(towards(c, at)) {
                view.cansee.insert(c);
            }
        }
    }

    /// Where a lit object shines and how far (C's `LS_OBJECT` sources): on the
    /// floor or carried, not in a container.
    // C: part of `do_light_sources` (light.c); get_obj_location
    pub(crate) fn lamp_light(&self, id: ItemId) -> Option<(Coord, usize)> {
        let item = &self.arena.items[id];
        if !item.obj.lamplit {
            return None;
        }
        let at = match item.location {
            ItemLocation::Floor(at) => at,
            ItemLocation::CarriedBy(who) => self.arena.actors.get(who)?.coord,
            ItemLocation::InContainer(_)
            | ItemLocation::Limbo
            | ItemLocation::Buried(_)
            | ItemLocation::Migrating => return None,
        };
        let range = match self.arti_light_radius(id) {
            0 => resolve_item_def(item, &self.ruleset)?
                .light_radius(item.quantity, item.enchantment) as usize,
            artifact => artifact as usize,
        };
        (range > 0).then_some((at, range))
    }

    /// Whether a monster carries `item`: its light moves with the monster.
    fn carried_by_monster(&self, item: &ItemRecord) -> bool {
        matches!(item.location, ItemLocation::CarriedBy(who) if who != self.player_id)
    }

    /// The lights that move with the monsters: those that glow and the lit
    /// objects they carry. C places light sources only in `vision_recalc`
    /// (light.c:169 `do_light_sources`, vision.c:703), and `movemon` asks
    /// for one after the monsters' turn (mon.c:1332): a monster's move does
    /// not make the view stale.
    // C: part of `do_light_sources` (light.c)
    pub(super) fn moving_lights(&self) -> Vec<(Coord, usize)> {
        let items = self.arena.items.iter();
        let carried = items.filter(|(_, item)| self.carried_by_monster(item));
        let lamps = carried.filter_map(|(id, _)| self.lamp_light(id));
        self.glowing_monsters().into_iter().chain(lamps).collect()
    }

    /// The monsters that glow and how far (C's `LS_MONSTER` sources).
    // C: part of `do_light_sources` (light.c); mondata.h emits_light
    fn glowing_monsters(&self) -> Vec<(Coord, usize)> {
        let you = self.youmonst_data();
        // C: polyself.c polymon: a form's own light of 1 is too small to see by
        let glow = you.map_or(0, |d| match nethacked_data::mondata::emits_light(d) {
            1 => 2,
            range => range as usize,
        });
        let yours = (glow > 0).then(|| (self.hero_coord(), glow));
        let monsters = self.arena.actors.values();
        let others = monsters
            .filter(|mon| !mon.is_dead && !mon.is_player && !crate::mtravel::is_migrating(mon))
            .filter_map(|mon| {
                let def = self.ruleset.monster_for_actor(mon)?;
                let range = nethacked_data::mondata::emits_light(def) as usize;
                (range > 0).then_some((mon.coord, range))
            });
        others.chain(yours).collect()
    }

    /// C `any_light_source()` (light.c): a lamp burns or a monster glows.
    // C: light.c any_light_source
    pub(crate) fn any_light_source(&self) -> bool {
        let mut items = self.arena.items.values();
        items.any(|item| item.obj.lamplit) || !self.glowing_monsters().is_empty()
    }

    /// C `do_clear_area(scol, srow, range, func, arg)` (vision.c): the squares
    /// within C's circle of `range` (1 to 15) that can be seen from `center`,
    /// in the order C calls `func` for them; a square straight above or below
    /// may come twice. Around the hero it is what she could see.
    // C: vision.c do_clear_area
    pub fn do_clear_area(&mut self, center: Coord, range: usize) -> Vec<Coord> {
        if center != self.hero_coord() {
            let blocked = self.blocked(&self.blocking_things());
            let mut seen = Vec::new();
            view_from(&blocked.grid, center, range, &mut |c| seen.push(c));
            return seen;
        }
        if self.vision.full_recalc {
            self.vision_recalc();
        }
        let couldsee = self.view().couldsee;
        let circle = circle_squares(center, range);
        circle.filter(|c| couldsee.contains(*c)).collect()
    }

    /// `do_clear_area` round the hero for a `func` that C's `detecting` knows: vision doesn't
    /// pass through the water and the clouds of the planes, detection should.
    // C: vision.c do_clear_area; detect.c detecting
    pub(crate) fn do_clear_area_detecting(&mut self, range: usize) -> Vec<Coord> {
        let hero = self.hero_coord();
        let seen = self.do_clear_area(hero, range);
        match self.is_waterlevel() || self.is_airlevel() {
            true => circle_squares(hero, range).collect(),
            false => seen,
        }
    }
}

/// C `do_light_sources(cs_rows)` (light.c): marks the squares each light
/// reaches. A light at the hero's square reaches what she could see.
// C: light.c do_light_sources
fn do_light_sources(view: &mut Vision, hero: Coord, grid: &ClearGrid, lamps: &[(Coord, usize)]) {
    for &(at, range) in lamps.iter().chain(&view.glowing) {
        for c in within(at, range as i32) {
            let reached = match at == hero {
                true => view.couldsee.contains(c),
                false => c == at || clear_path(|c| grid.is_clear(c), at, c),
            };
            if reached {
                view.templit.insert(c);
            }
        }
    }
}

/// The square next to `c` on the way to `at`, by the sign of each distance.
fn towards(c: Coord, at: Coord) -> Coord {
    let step = |from: usize, to: usize| match from.cmp(&to) {
        std::cmp::Ordering::Less => from + 1,
        std::cmp::Ordering::Equal => from,
        std::cmp::Ordering::Greater => from - 1,
    };
    Coord::new_unchecked(step(c.x, at.x), step(c.y, at.y))
}

/// The squares of C's circle of radius `range` around `at`: `at` alone for 0,
/// none for less.
fn within(at: Coord, range: i32) -> impl Iterator<Item = Coord> {
    let range = usize::try_from(range).ok();
    let circle = range.filter(|r| *r > 0).map(|r| circle_squares(at, r));
    let middle = (range == Some(0)).then_some(at);
    circle.into_iter().flatten().chain(middle)
}

/// `at` and the squares around it.
fn next_to(at: Coord) -> impl Iterator<Item = Coord> {
    let rows = at.y.saturating_sub(1)..=(at.y + 1).min(ROWNO - 1);
    rows.flat_map(move |y| {
        let cols = at.x.saturating_sub(1).max(1)..=(at.x + 1).min(COLNO - 1);
        cols.map(move |x| Coord::new_unchecked(x, y))
    })
}
