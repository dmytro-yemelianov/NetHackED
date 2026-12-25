//! What lies under the hero (C invent.c `look_here`, `dfeature_at`), as `:`
//! and the check after a step or an arrival call it (F108). Its lines are
//! messages; the window C shows of a pile is returned, for the interface.

use nethacked_arena::{ActorId, ItemId};
use nethacked_data::get_patron_deity;
use nethacked_data::mondata::digests;
use nethacked_data::symbols::{cmap::S_lava, MAP_SYMS};
use nethacked_i18n::{an, t_explain, Messages};
use nethacked_types::{Alignment, BranchId, Coord, DbUnder, DoorState, Locale, Tile};

use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};
use nethacked_arena::DLevel;
use nethacked_dungeon::Stairway;
use nethacked_i18n::stairs::StairsTo;

/// C `flags.pile_limit` default: from this many objects on, a step names none.
pub const PILE_LIMIT: usize = 5;

impl SimulationWorld {
    /// C `look_here(obj_cnt, flags)`: `obj_cnt` is 0 for `:`, else the
    /// objects the hero stepped onto. Its lines are messages in `events`; the
    /// lines of C's window (a pile, or the engulfer's stomach) are returned.
    // C: invent.c look_here
    pub fn look_here(
        &mut self,
        obj_cnt: usize,
        picked_some: bool,
        events: &mut Vec<GameEvent>,
    ) -> Vec<String> {
        if let Some(mon) = self.engulfer() {
            return self.look_inside(mon, events);
        }
        let (here, loc, blind) = (self.hero_coord(), self.locale, self.blind());
        let skip_objects = obj_cnt >= PILE_LIMIT;
        let trap = self.trap_lookat(here);
        let cloud = self.visible_region_at(here).filter(|_| !skip_objects);
        if let Some(reg) = cloud {
            let poison = self.reg_damg(reg) != 0;
            say(events, &Messages::cloud_is_here(poison, &trap, loc));
        } else if !skip_objects && !trap.is_empty() {
            say(events, &Messages::there_is_here(&trap, loc));
        }
        let mut feature = self.dfeature_at(here);
        let had_feature = feature.is_some();
        if blind && !self.feel_floor(here, &mut feature, events) {
            return Vec::new();
        }
        let fbuf = feature.map(|f| Messages::there_is_here(&f, loc));
        let tile = self.level.get_tile(here);
        let sunk = tile.is_lava() || tile.is_pool();
        let pile = self.arena.items_at_floor(here);
        if pile.is_empty() || sunk {
            events.extend(fbuf.map(|text| GameEvent::LogMessage { text }));
            self.read_engr_at(here, events); // Eric Backus
            if !skip_objects && (blind || !had_feature) {
                say(events, no_objects_here(blind, loc));
            }
        } else if skip_objects {
            events.extend(fbuf.map(|text| GameEvent::LogMessage { text }));
            self.read_engr_at(here, events); // Eric Backus
            self.skipped_pile(here, obj_cnt, picked_some, events);
        } else if pile.len() == 1 {
            events.extend(fbuf.map(|text| GameEvent::LogMessage { text }));
            self.read_engr_at(here, events); // Eric Backus
            let name = self.priced_name(pile[0]);
            say(
                events,
                &match blind {
                    true => Messages::you_feel_here(&name, loc),
                    false => Messages::you_see_here(&name, loc),
                },
            );
            self.feel_cockatrice(pile[0], false, events);
        } else {
            let (window, felt) = self.pile_window(here, fbuf);
            if let Some(felt) = felt {
                self.feel_cockatrice(felt, false, events);
            }
            self.read_engr_at(here, events); // Eric Backus
            return window;
        }
        Vec::new()
    }

    /// The window of the pile `look_here(obj_cnt, ...)` shows at the
    /// hero's feet, or nothing when it shows none: the step's look, whose
    /// lines are the step's messages, leaves its window to the interface.
    pub fn here_window(&mut self, obj_cnt: usize) -> Vec<String> {
        let here = self.hero_coord();
        let n = self.arena.items_at_floor(here).len();
        let tile = self.level.get_tile(here);
        let sunk = tile.is_lava() || tile.is_pool();
        let reach = !self.blind() || self.can_reach_floor_here();
        if self.engulfer().is_some() || obj_cnt >= PILE_LIMIT || n < 2 || sunk || !reach {
            return Vec::new();
        }
        let mut feature = self.dfeature_at(here);
        let blind = self.blind();
        let ice = matches!(self.level.get_tile(here), Tile::Ice { .. });
        let doorway = matches!(
            self.level.get_tile(here),
            Tile::Door {
                state: DoorState::NoDoor,
                ..
            }
        );
        if blind && (ice || doorway) {
            feature = None; // feel_floor named it
        }
        let fbuf = feature.map(|f| Messages::there_is_here(&f, self.locale));
        self.pile_window(here, fbuf).0
    }

    /// `look_here`'s window of a pile: the feature, the title, the names up
    /// to the cockatrice corpse the hero feels; that corpse.
    fn pile_window(&mut self, here: Coord, fbuf: Option<String>) -> (Vec<String>, Option<ItemId>) {
        let mut window = Vec::new();
        if let Some(f) = fbuf {
            window.extend([f, String::new()]);
        }
        window.push(things_here(self.blind(), self.locale).into());
        let felt = self.list_pile(here, &mut window);
        (window, felt)
    }

    /// `look_here`'s name of an object: C `doname_with_price`, whose `xname` observes it.
    fn priced_name(&mut self, obj: ItemId) -> String {
        self.observe_for_name(obj);
        self.doname_with_price(obj)
    }

    /// `look_here` of a pile too big to name: how many, and the cockatrice
    /// corpse the hero feels in it.
    fn skipped_pile(
        &mut self,
        here: Coord,
        obj_cnt: usize,
        picked_some: bool,
        events: &mut Vec<GameEvent>,
    ) {
        // not modelled: "another" and "more" of a pile the hero picked from:
        // check_here(TRUE) comes from autopickup, an option off (M8)
        let _ = picked_some;
        say(events, Messages::objects_here(obj_cnt, self.locale));
        if let Some((_, id)) = self.felt_corpse(here) {
            let article = nethacked_i18n::objnam::Cxn {
                article: true,
                ..Default::default()
            };
            let corpse = self.corpse_xname(id, "", article);
            let stack = self.arena.items[id].quantity > 1;
            let golem = self.u_poly_when_stoned();
            let line =
                Messages::felt_cockatrice_in_pile(obj_cnt, stack, &corpse, golem, self.locale);
            say(events, &line);
            self.feel_cockatrice(id, false, events);
        }
    }

    /// The first object of the pile at `here` that the hero feels to be a
    /// cockatrice corpse (C `otmp->otyp == CORPSE && will_feel_cockatrice`).
    fn felt_corpse(&self, here: Coord) -> Option<(usize, ItemId)> {
        let pile = self.arena.items_at_floor(here);
        (pile.into_iter().enumerate()).find(|&(_, id)| self.will_feel_cockatrice(id, false))
    }

    /// `look_here`'s window of a pile: the names, up to the corpse the hero
    /// feels, which ends in "..."; that corpse.
    fn list_pile(&mut self, here: Coord, window: &mut Vec<String>) -> Option<ItemId> {
        let felt = self.felt_corpse(here);
        let ids = self.arena.items_at_floor(here);
        let n = felt.map_or(ids.len(), |(at, _)| at + 1);
        for &id in &ids[..n] {
            window.push(match felt {
                Some((_, f)) if f == id => format!("{}...", self.doname_observe(id)),
                _ => self.priced_name(id),
            });
        }
        felt.map(|(_, id)| id)
    }

    /// `look_here` of a hero inside an engulfer: what is lying in it, and
    /// the hero among its swallowed creatures (`display_minventory` with
    /// `INCLUDE_HERO`, a window).
    // C: invent.c look_here
    fn look_inside(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) -> Vec<String> {
        let (loc, blind) = (self.locale, self.blind());
        let into = self.engulfer_stomach_name(mon);
        say(events, &Messages::look_around_inside(blind, &into, loc));
        let minvent = self.minvent(mon);
        if minvent.is_empty() {
            say(events, no_objects_here(blind, loc));
            return Vec::new();
        }
        for &id in &minvent {
            self.feel_cockatrice(id, false, events);
            if self.ending.game.is_some() {
                return Vec::new();
            }
        }
        // not modelled: the class headings of display_minventory's menu (M8)
        let mut window = vec![Messages::engulfer_contents(&into, blind, loc)];
        window.extend(minvent.iter().map(|&id| self.doname_observe(id)));
        let ptr = self.ruleset.monster_for_actor(&self.arena.actors[mon]);
        window.push(Messages::swallowed_creatures(ptr.is_some_and(digests), loc).into());
        window.push(an(&self.self_lookat()));
        window
    }

    /// `look_here`, blind: the hero feels for the floor. `feature` is
    /// cleared when the line already names it; false when the floor is out
    /// of reach. The engine has no air or water level (C "floating here").
    fn feel_floor(
        &self,
        here: Coord,
        feature: &mut Option<String>,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let loc = self.locale;
        match self.level.get_tile(here) {
            // C: dfeature starts "altar "; a high altar's does not
            Tile::Altar { .. } => say(events, Messages::try_to_feel_here(loc)),
            // C `force_decor` names the ice first
            Tile::Ice { .. } => {
                if let Some(f) = feature.take() {
                    say(events, &Messages::there_is_here(&f, loc));
                }
                say(events, Messages::try_to_feel_on_it(loc));
            }
            tile => {
                let on = (self.can_reach_floor(true)).then(|| self.surface(here));
                say(events, &Messages::try_to_feel(on, loc));
                // C: a dfeature equal to `surface`, the doorway, is not repeated
                let doorway = DoorState::NoDoor;
                if matches!(tile, Tile::Door { state, .. } if *state == doorway) {
                    *feature = None;
                }
            }
        }
        let reach = self.can_reach_floor_here();
        if !reach {
            say(events, Messages::cant_reach_it(loc));
        }
        reach
    }

    /// C `dfeature_at(x, y, buf)`: the dungeon feature worth naming at `c`.
    // C: invent.c dfeature_at
    pub fn dfeature_at(&self, c: Coord) -> Option<String> {
        match self.level.get_tile(c) {
            Tile::Altar {
                align,
                sanctum: false,
                ..
            } => Some(self.altar_to(c, *align, false)),
            Tile::Altar {
                align,
                sanctum: true,
                ..
            } => Some(self.altar_to(c, *align, true)),
            Tile::Stairs { .. } | Tile::BranchStairs { .. } | Tile::Ladder { .. } => {
                let sway = self.stairway_at(c)?;
                Some(self.stairs_description(&sway))
            }
            // C `is_pool` names a moat "pool of water" too
            tile if tile.is_pool() => Some(t_explain("pool of water", self.locale)),
            Tile::LavaWall => Some(t_explain(MAP_SYMS[S_lava].explain, self.locale)),
            Tile::IronBars => Some(t_explain("set of iron bars", self.locale)),
            // override the door's description for an open drawbridge
            Tile::Door { .. } if self.is_drawbridge_wall(c).is_some() => {
                Some(Messages::portcullis(self.locale).into())
            }
            // C has no word for the floor under a raised drawbridge
            Tile::Drawbridge {
                open: false,
                under: DbUnder::Floor,
                ..
            } => None,
            Tile::Door { .. }
            | Tile::Drawbridge { .. }
            | Tile::Lava
            | Tile::Ice { .. }
            | Tile::Fountain { .. }
            | Tile::Throne { .. }
            | Tile::Sink { .. }
            | Tile::Grave { .. }
            | Tile::Tree { .. } => Some(self.terrain_lookat(c)),
            _ => None,
        }
    }

    /// `dfeature_at` of an altar, with `a_gname`.
    fn altar_to(&self, c: Coord, align: Alignment, high: bool) -> String {
        let god = match (align, self.pantheon_role()) {
            (Alignment::Unaligned, _) => "Moloch".to_string(),
            (_, Some(role)) => get_patron_deity(role, align).name,
            // a save that lost its role: the farlook name
            (_, None) => return self.terrain_lookat(c),
        };
        Messages::altar_to(&god, align, high, self.locale)
    }

    /// C `stairs_description(sway, outbuf, TRUE)`: what the hero knows of a stairway: the level,
    /// or the branch, it leads to when she has used it.
    // C: stairs.c stairs_description
    pub fn stairs_description(&self, sway: &Stairway) -> String {
        let top = &self.dungeon.topology;
        let (dnum, dlevel) = sway.tolev;
        let tolev = DLevel { dnum, dlevel };
        let to = if !sway.u_traversed {
            StairsTo::Unknown
        } else if dnum == self.u_uz().dnum {
            StairsTo::Level(
                match dnum == top.quest_dnum || self.single_level_branch(tolev) {
                    true => i32::from(dlevel),
                    false => self.depth(tolev),
                },
            )
        } else if self.on_first_level() && sway.up {
            let planes = [
                top.earth_level,
                top.air_level,
                top.fire_level,
                top.water_level,
            ];
            match self.hero_has_amulet() {
                false => StairsTo::OutOfDungeon,
                true if planes.contains(&tolev) => StairsTo::Planes,
                true => StairsTo::EndGame,
            }
        } else {
            StairsTo::Branch(BranchId::ALL[dnum as usize])
        };
        Messages::stairs_description(sway.isladder, sway.up, to, self.locale)
    }
}

/// C `look_here` "You %s no objects here." with "see" or "feel".
fn no_objects_here(blind: bool, loc: Locale) -> &'static str {
    match blind {
        true => Messages::feel_no_objects_here(loc),
        false => Messages::no_objects_here(loc),
    }
}

/// C `look_here` window title: "Things that %s here:" with "are" or "you feel".
fn things_here(blind: bool, loc: Locale) -> &'static str {
    match blind {
        true => Messages::things_you_feel_here(loc),
        false => Messages::things_that_are_here(loc),
    }
}
