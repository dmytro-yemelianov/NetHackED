//! The hero comes onto another terrain (C hack.c `pooleffects`,
//! `switch_terrain`, `classify_terrain`, `u_simple_floortyp`,
//! `swim_move_danger`; pager.c `waterbody_name`), card W1.

use nethacked_data::mondata::{ceiling_hider, is_clinger, is_floater, is_flyer};
use nethacked_data::props::intrinsic::FROMOUTSIDE;
use nethacked_data::{ItemKindId, Prop};
use nethacked_i18n::{ing_suffix, LiquidLine, Messages, WaterPlace};
use nethacked_types::{Coord, Tile};

use crate::attack_state::PlnMsg;
use crate::events::GameEvent;
use crate::steed::Dismount;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// `Boots_off`'s water walking boots: over water or lava the hero falls
    /// in.
    // C: do_wear.c Boots_off
    pub(crate) fn water_walking_ends(&mut self, events: &mut Vec<GameEvent>) {
        let tile = self.level.get_tile(self.hero_coord());
        let clings = self.youmonst_data().is_some_and(is_clinger) && self.has_ceiling();
        if (tile.is_pool() || tile.is_lava()) && !self.levitation() && !self.flying() && !clings {
            // make boots known in case you survive the drowning
            self.makeknown(ItemKindId::WATER_WALKING_BOOTS);
            self.spoteffects_here(true, events);
        }
    }

    /// C `waterbody_name(x, y)`: what the liquid or the ice at `at` is
    /// called.
    // not modelled: hliquid's hallucinated liquids, "frozen" and "deep" (M8)
    // C: pager.c waterbody_name
    pub(crate) fn waterbody_name(&self, at: Coord) -> WaterPlace {
        let top = &self.dungeon.topology;
        match self.surface_at(at) {
            Tile::Lava => WaterPlace::MoltenLava,
            Tile::Ice { .. } => WaterPlace::Ice,
            Tile::Pool => WaterPlace::Pool,
            Tile::Moat if self.at_level(top.medusa_level) => WaterPlace::ShallowSea,
            Tile::Moat if self.at_level(top.juiblex_level) => WaterPlace::Swamp,
            Tile::Moat if self.role_is(nethacked_data::RoleId::Samurai) && self.is_qstart() => {
                WaterPlace::Pond
            }
            Tile::Moat => WaterPlace::Moat,
            Tile::Water if self.is_waterlevel() => WaterPlace::LimitlessWater,
            Tile::Water => WaterPlace::WallOfWater,
            Tile::LavaWall => WaterPlace::WallOfLava,
            _ => WaterPlace::Water,
        }
    }

    /// C `switch_terrain()`: rock, a closed door and a wall of liquid stop
    /// levitation and flight; out of them both come back.
    // C: hack.c switch_terrain
    pub(crate) fn switch_terrain(&mut self, events: &mut Vec<GameEvent>) {
        let tile = self.level.get_tile(self.hero_coord());
        let blocklev = tile.is_obstructed()
            || tile.is_closed_door()
            || tile.is_waterwall()
            || matches!(tile, Tile::LavaWall);
        if blocklev {
            // called from spoteffects(), stop levitating but skip float_down()
            if self.levitation() {
                self.liquid_line(LiquidLine::CannotLevitate, events);
            }
            self.hero_props.get_mut(Prop::Levitation).blocked |= FROMOUTSIDE;
        } else if self.uprop(Prop::Levitation).blocked != 0 {
            self.hero_props.get_mut(Prop::Levitation).blocked &= !FROMOUTSIDE;
            // probably levitating now; if not, chained to a buried ball, and
            // float_up() says so
            if self.levitation() || self.uprop(Prop::Levitation).blocked != 0 {
                self.float_up(events);
            }
        }
        // the same terrain that blocks levitation also blocks flight
        if blocklev {
            if self.flying() {
                self.liquid_line(LiquidLine::CannotFly, events);
            }
            self.hero_props.get_mut(Prop::Flying).blocked |= FROMOUTSIDE;
        } else if self.uprop(Prop::Flying).blocked != 0 {
            self.hero_props.get_mut(Prop::Flying).blocked &= !FROMOUTSIDE;
            self.float_vs_flight();
            if self.flying() {
                self.liquid_line(LiquidLine::StartFlying, events);
            }
        }
        // not modelled: classify_terrain, the status line's terrain of the
        // option `terrainstatus`, off by default (M8)
    }

    /// C `pooleffects(newspot)`: the hero leaves the water, or enters water
    /// or lava. `newspot` when she just came there. True to skip the rest of
    /// `spoteffects`.
    // not modelled: docrt, the frontends draw each step (M8)
    // C: hack.c pooleffects
    pub(crate) fn pooleffects(&mut self, newspot: bool, events: &mut Vec<GameEvent>) -> bool {
        let here = self.hero_coord();
        if self.plight.uinwater {
            self.leaves_water(here, events);
        }
        let tile = self.level.get_tile(here).clone();
        let aloft = self.levitation() || self.flying();
        if self.plight.ustuck.is_some() || aloft || !(tile.is_pool() || tile.is_lava()) {
            return false;
        }
        if let Some(steed) = self.usteed() {
            // a floating or clinging steed keeps hero safe
            return self.mdat(steed).is_some_and(|d| self.grounded(d))
                && self.steed_enters_pool(newspot, events);
        }
        // if hiding on the ceiling then don't automatically enter the pool
        let hides = self.plight.uundetected && self.hero.upolyd();
        if hides && self.youmonst_data().is_some_and(ceiling_hider) {
            return false;
        }
        // drown() and lava_effects() return true if the hero changes location
        // while surviving the problem
        if tile.is_lava() {
            return self.lava_effects(events);
        }
        (!self.wwalking() || tile.is_waterwall())
            && (newspot || !self.plight.uinwater || !self.safe_in_water())
            && self.drown(events)
    }

    /// `pooleffects`: the steed goes in, and she off it.
    // C: part of hack.c pooleffects
    fn steed_enters_pool(&mut self, newspot: bool, events: &mut Vec<GameEvent>) -> bool {
        let reason = match self.plight.uinwater {
            true => Dismount::Fell,
            false => Dismount::Generic,
        };
        self.dismount_steed(reason, events);
        // float_down doesn't do autopickup on Air or Water
        if self.is_airlevel() || self.is_waterlevel() {
            return false;
        }
        // even if we actually end up at same location, float_down() has
        // already done trap and pickup actions of spoteffects()
        if newspot && self.ending.game.is_none() {
            let here = self.hero_coord();
            let lines = self.check_special_room(false, here, here);
            events.extend(lines);
        }
        true
    }

    /// `pooleffects`: whether, and how, the hero gets out of the water.
    // C: hack.c pooleffects
    fn leaves_water(&mut self, here: Coord, events: &mut Vec<GameEvent>) {
        if !self.is_pool(here) && self.is_waterlevel() {
            let line = Messages::pop_into_a_bubble(self.locale);
            self.say_flagged(events, line, PlnMsg::BackOnGround);
        } else if !self.is_pool(here) {
            match self.level.get_tile(here).is_lava() {
                true => self.liquid_line(LiquidLine::LeaveWater, events), // oops!
                false => self.back_on_ground(false, events),
            }
        } else if self.is_waterlevel() {
            return; // still in the water
        } else if self.levitation() {
            self.liquid_line(LiquidLine::PopOut, events);
        } else if self.flying() {
            self.liquid_line(LiquidLine::FlyOut, events);
        } else if self.wwalking() {
            self.liquid_line(LiquidLine::RiseAbove, events);
        } else {
            return; // still in the water
        }
        self.set_uinwater(false, events); // leave the water
        if !self.is_waterlevel() {
            self.vision.full_recalc = true; // restore vision
        }
    }

    /// C `u_simple_floortyp(x, y)`: the liquid the hero would meet at `at`,
    /// else a room's floor.
    // C: hack.c u_simple_floortyp
    fn u_simple_floortyp(&self, at: Coord) -> Tile {
        // C grounded(gy.youmonst.data)
        let off_ground = self
            .youmonst_data()
            .is_some_and(|d| is_flyer(d) || is_floater(d) || (is_clinger(d) && self.has_ceiling()));
        let u_in_air = self.levitation() || self.flying() || off_ground;
        let tile = self.level.get_tile(at);
        // a wall of water or of lava: flight and levitation do not matter
        if matches!(tile, Tile::Water | Tile::LavaWall) {
            return tile.clone();
        }
        match tile {
            t if !u_in_air && t.is_pool() => Tile::Pool,
            t if !u_in_air && t.is_lava() => Tile::Lava,
            _ => Tile::Room,
        }
    }

    /// C `swim_move_danger(x, y)`: the hero sees the water or the lava at
    /// `at` and does not walk into it, unless the `m` prefix says so.
    // not modelled: TIP_SWIM's bit of `svc.context.tips`, so that the tip
    // comes each time (M8); ParanoidSwim off, an option (M8)
    // C: hack.c swim_move_danger
    pub(crate) fn swim_move_danger(&mut self, at: Coord, events: &mut Vec<GameEvent>) -> bool {
        let newtyp = self.u_simple_floortyp(at);
        let liquid_wall = matches!(newtyp, Tile::Water | Tile::LavaWall);
        let tile = self.level.get_tile(at);
        let (pool, lava) = (tile.is_pool(), tile.is_lava());
        if self.plight.uinwater && pool {
            return false;
        }
        let here = self.hero_coord();
        let clear_head = !self.stunned() && !self.confusion();
        let seen = self.level.memory.contains_key(&at); // C `seenv`
        if newtyp == self.u_simple_floortyp(here) || !clear_head || !seen || !(pool || lava) {
            return false;
        }
        let danger = (pool && !self.known_wwalking())
            // don't move onto lava with known lava-walking because it isn't
            // completely safe, but do continue over it
            || (lava && !self.known_lwalking() && !self.level.get_tile(here).is_lava())
            || liquid_wall;
        if !danger || self.move_ctx.nopick {
            return false;
        }
        let stepping = ing_suffix(&self.u_locomotion("step"));
        let what = self.waterbody_name(at);
        say(
            events,
            &Messages::you_avoid_into(&stepping, what, self.locale),
        );
        self.liquid_line(LiquidLine::SwimTip, events);
        true
    }
}
