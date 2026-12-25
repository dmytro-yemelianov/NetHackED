//! Teleportitis (C teleport.c `tele`, `scrolltele`, `safe_teleds`): the
//! hero lands on a random good spot, or, with teleport control, where she
//! says.

use nethacked_arena::{ActorId, ItemRecord};
use nethacked_core::inventory::EncumbranceTier;
use nethacked_data::mondata::{amorphous, is_swimmer, likes_lava, passes_walls, throws_rocks};
use nethacked_data::{ItemKindId as K, MonsterDef};
use nethacked_dungeon::room::rtype::VAULT;
use nethacked_i18n::monnam::mon_nam;
use nethacked_i18n::Messages;
use nethacked_types::{Buc, Coord, TrapType, COLNO, ROWNO};

use crate::events::GameEvent;
use crate::mtravel::is_pit;
use crate::placement::Collect;
use crate::props::accessible_at;
use crate::question::{PendingQuestion, PositionPurpose, PositionQuestion};
use crate::shk::cstr;
use crate::sight::UTrapType;
use crate::throw::closed_door;
use crate::trap::pits::is_hole;
use crate::world::{say, SimulationWorld};

/// C `isok(x, y)`: column 0 is never on the map.
fn isok(x: i64, y: i64) -> Option<Coord> {
    (x >= 1 && y >= 0).then(|| Coord::new(x as usize, y as usize))?
}

impl SimulationWorld {
    /// C `tele()`: `scrolltele` without a scroll. Whether it asked for the
    /// place.
    // C: teleport.c tele
    pub(crate) fn tele(&mut self, events: &mut Vec<GameEvent>) -> bool {
        self.scrolltele(None, PositionPurpose::Teleport, events)
    }

    /// C `scrolltele(scroll)`, not in wizard mode. With teleport control or a
    /// blessed scroll it asks for the place (true), and
    /// [`Self::scrolltele_to`] goes on with the answer.
    // not modelled: make_blinded(0L, FALSE) when !Blinded, which only
    // redraws (interface)
    // C: teleport.c scrolltele, tele
    pub(crate) fn scrolltele(
        &mut self,
        scroll: Option<&ItemRecord>,
        purpose: PositionPurpose,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        if self.noteleport_level(self.player_id) {
            say(events, Messages::teleport_prevented(self.locale));
            if let Some(scroll) = scroll {
                self.learnscroll(scroll); // this is obviously a teleport scroll
            }
            return false;
        }
        let astray = self.hero_has_amulet() || self.On_W_tower_level(self.u_uz());
        if astray && self.rn2(3) == 0 {
            say(events, Messages::disoriented_moment(self.locale));
            return false;
        }
        let stunned = self.stunned();
        let blessed = scroll.is_some_and(|s| s.buc == Buc::Blessed);
        if (self.teleport_control() || blessed) && !stunned {
            if !self.unconscious() {
                return self.scrolltele_asks(scroll, purpose, events);
            }
            say(events, Messages::cannot_control_teleport(self.locale));
        }
        if let Some(scroll) = scroll {
            self.learnscroll(scroll);
        }
        self.safe_teleds(true, events);
        false
    }

    /// `scrolltele`'s question for the place, from the hero's square or the
    /// one she last travelled to. One asked while another question is open
    /// is taken as escaped.
    // C: teleport.c scrolltele
    fn scrolltele_asks(
        &mut self,
        scroll: Option<&ItemRecord>,
        purpose: PositionPurpose,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let steed = self
            .usteed()
            .map(|s| mon_nam(&self.monster_view(s), self.locale));
        let prompt = Messages::where_teleported(steed.as_deref(), self.locale);
        say(events, &prompt);
        if let Some(scroll) = scroll {
            self.learnscroll(scroll);
        }
        if self.pending.is_some() {
            return false;
        }
        let (x, y) = self.move_ctx.travelcc;
        let from = isok(i64::from(x), i64::from(y)).unwrap_or(self.hero_coord());
        self.pending = Some(PendingQuestion::Position(PositionQuestion {
            prompt,
            purpose,
            from,
            spent: 0,
        }));
        true
    }

    /// `scrolltele` with the place she chose: there, or anywhere if it is
    /// not good.
    // C: teleport.c scrolltele
    pub(crate) fn scrolltele_to(&mut self, c: Coord, events: &mut Vec<GameEvent>) {
        if self.teleok(c, false, events) {
            self.teleds(c, events);
            let at = self.hero_coord();
            if self.move_ctx.travelcc == (at.x as i16, at.y as i16) {
                self.move_ctx.travelcc = (0, 0);
            }
            return;
        }
        say(events, Messages::tele_sorry(self.locale));
        self.safe_teleds(true, events);
    }

    /// C `safe_teleds(teleds_flags)`, `is_teleport` for TELEDS_TELEPORT: 40 random tries for a spot
    /// `teleok` takes, then the spots around the hero in shuffled rings,
    /// then the first one with a trap. Returns whether she moved.
    // C: teleport.c safe_teleds
    pub(crate) fn safe_teleds(&mut self, is_teleport: bool, events: &mut Vec<GameEvent>) -> bool {
        for _ in 0..40 {
            let nux = self.rnd(COLNO as u32 - 1) as i64;
            let nuy = self.rn2(ROWNO as u32) as i64;
            if let Some(c) = isok(nux, nuy).filter(|c| self.teleok(*c, false, events)) {
                self.teleds_by(c, is_teleport, events);
                return true;
            }
        }
        let how = Collect {
            ring_pairs: true,
            skip_mons: true,
            skip_inaccs: !self.passes_walls(),
            ..Collect::default()
        };
        let candy = self.collect_coords(self.hero_coord(), 0, how);
        let mut backupspot = None;
        for c in candy {
            if self.teleok(c, false, events) {
                self.teleds_by(c, is_teleport, events);
                return true;
            }
            if backupspot.is_none()
                && self.level.traps.contains_key(&c)
                && self.teleok(c, true, events)
            {
                backupspot = Some(c);
            }
        }
        if let Some(c) = backupspot {
            self.teleds_by(c, is_teleport, events);
            return true;
        }
        false
    }

    /// C `teleok(x, y, trapok)`: no trap there unless `trapok` (the
    /// vibrating square is fine, and a pit or a hole while levitating or
    /// flying), `goodpos` for the hero, and no region that keeps her.
    // C: teleport.c teleok
    pub(crate) fn teleok(&mut self, c: Coord, trapok: bool, events: &mut Vec<GameEvent>) -> bool {
        if let Some(t) = self.level.traps.get(&c).filter(|_| !trapok) {
            let fall = is_pit(t.trap_type) || is_hole(t.trap_type);
            let over = fall && (self.levitation() || self.flying());
            if t.trap_type != TrapType::VibratingSquare && !over {
                return false;
            }
        }
        self.goodpos_hero(c)
            && self.tele_jump_ok(self.hero_coord(), c)
            && self.in_out_region(c, events)
    }

    /// C `goodpos(x, y, &gy.youmonst, 0)`: on the map, no monster there,
    /// water only for a hero who swims, breathes there, levitates, flies or
    /// walks on water (C asks nothing of one that does not breathe), lava
    /// only for one who levitates or flies, accessible, no boulder; and what
    /// the form she took bears, passes or throws.
    // C: teleport.c goodpos
    pub(crate) fn goodpos_hero(&mut self, c: Coord) -> bool {
        if isok(c.x as i64, c.y as i64).is_none() {
            return false;
        }
        if self.actor_at(c).is_some_and(|id| id != self.player_id) {
            return false;
        }
        let tile = self.level.get_tile(c).clone();
        let form = self.youmonst_data().cloned();
        let is = |test: fn(&MonsterDef) -> bool| form.as_ref().is_some_and(test);
        if tile.is_pool() {
            // C keeps Swimming up to date with the form (polyself.c PROPSET)
            let swims = self.swimming() || is(is_swimmer) || self.hero_amphibious();
            let over = self.levitation() || self.flying() || self.wwalking();
            // water on the Plane of Water has no surface to be on or above
            return swims || (!self.is_waterlevel() && !tile.is_waterwall() && over);
        }
        if is(|d| d.glyph == ';') && self.rn2(13) != 0 {
            return false; // S_EEL
        }
        if tile.is_lava() {
            let fireproof = |b| self.arena.items[b].proofed;
            let boots = self.worn.uarmf.is_some_and(fireproof);
            let walks = self.fire_resistance() && self.wwalking() && boots;
            return self.levitation() || self.flying() || walks || is(likes_lava);
        }
        if (is(passes_walls) && self.may_passwall(c)) || (is(amorphous) && closed_door(&tile)) {
            return true;
        }
        if !accessible_at(&tile) {
            return false;
        }
        is(throws_rocks) || !self.sobj_at(K::BOULDER, c)
    }

    /// C `teleds(nux, nuy, TELEDS_TELEPORT)`.
    // C: teleport.c teleds
    pub fn teleds(&mut self, c: Coord, events: &mut Vec<GameEvent>) {
        self.teleds_by(c, true, events);
    }

    /// C `teleds(nux, nuy, TELEDS_ALLOW_DRAG)`: the hero crawls to `c`.
    // C: teleport.c teleds
    pub(crate) fn teleds_drag(&mut self, c: Coord, events: &mut Vec<GameEvent>) {
        self.teleds_by(c, false, events);
    }

    /// C `teleds(nux, nuy, teleds_flags)`: the hero lands at `c`, with "You
    /// materialize in a different location!" for a teleport (C's
    /// `flags.verbose` being on).
    // C: teleport.c teleds
    pub(crate) fn teleds_by(&mut self, c: Coord, is_teleport: bool, events: &mut Vec<GameEvent>) {
        let in_vault = self.vault_occupied(cstr(&self.hero_rooms.urooms)) != 0;
        let vault_guard = if in_vault { self.findgd() } else { None };
        if self.plight.utraptype == UTrapType::BuriedBall {
            self.buried_ball_to_punishment(events); // unearth it
        }
        let bc_moves = self.teleds_ball(c, is_teleport, events);
        self.reset_utrap(false, events);
        let was_swallowed = self.plight.uswallow;
        self.set_ustuck(None); // clears uswallow
        let old = self.hero_coord();
        self.plight.set_u0(old);
        let mimic = self.youmonst_data().is_some_and(|d| d.glyph == 'm');
        if !self.hideunder(self.player_id, events) && mimic {
            self.hero_stops_posing(); // mimics stop being unnoticed
        }
        if let Some(allow_drag) = bc_moves.filter(|_| !was_swallowed) {
            self.teleds_drag_ball(c, allow_drag, events);
        }
        self.u_on_newpos(c);
        self.earth_sense(events);
        self.fill_pit(old, events);
        self.placebc(events); // if they were taken off the map
        self.update_player_regions();
        self.see_monsters(events);
        self.nomul();
        self.vision_recalc(); // vision before effects
        if is_teleport {
            say(events, Messages::materialize(c == old, self.locale));
        }
        // if terrain type changes, levitation or flying might become blocked
        // or unblocked
        if self.level.get_tile(c).typ() != self.level.get_tile(old).typ() {
            self.switch_terrain(events);
        }
        if let Some(grd) = vault_guard {
            self.teleds_left_vault(grd, events);
        }
        // the shop's greeting comes after the guard's shrill whistle
        self.spoteffects(old, c, events);
        if self.ending.game.is_none() {
            self.invocation_message(events);
            self.notice_all_mons(true, events);
        }
    }

    /// `teleds`' ball and chain before she goes: `drag_ball` moves them when
    /// the ball may stay where it is, or when she may drag it (the answer,
    /// `allow_drag`); else they leave the map.
    // C: teleport.c teleds
    fn teleds_ball(
        &mut self,
        c: Coord,
        is_teleport: bool,
        events: &mut Vec<GameEvent>,
    ) -> Option<bool> {
        if !self.punished() || self.ball_is_free() {
            return None;
        }
        let far = self.hero_coord().chebyshev_distance(c) > 1;
        let loaded = self.hero_encumbrance() > EncumbranceTier::Burdened;
        let allow_drag = !is_teleport && !loaded && !far;
        let ball = self.ball_on_floor();
        if allow_drag || ball.is_some_and(|b| b.chebyshev_distance(c) <= 2) {
            return Some(allow_drag);
        }
        self.unplacebc(events); // have to move the ball
        None
    }

    // C: teleport.c teleds
    fn teleds_drag_ball(&mut self, c: Coord, allow_drag: bool, events: &mut Vec<GameEvent>) {
        if let Some(dragged) = self.drag_ball(c, allow_drag, events) {
            self.put_bc_back(dragged, events);
        } else if self.punished() && !self.ball_is_free() {
            // a trap she was jerked into may have freed her
            self.unplacebc(events);
        }
    }

    /// teleport.c:553-565: the guard's alarm, if any, comes before the
    /// room's entry message, so the vault exit is checked before
    /// `spoteffects`, with `u.urooms` faked as the vault rooms of the new
    /// spot and put back after.
    // C: teleport.c teleds
    fn teleds_left_vault(&mut self, grd: ActorId, events: &mut Vec<GameEvent>) {
        let save_urooms = self.hero_rooms.urooms;
        let vaults = self.in_rooms(self.hero_coord(), VAULT);
        let mut urooms = [0; 5]; // Strcpy(u.urooms, in_rooms(..., VAULT))
        for (to, r) in urooms.iter_mut().zip(vaults.into_iter().take(4)) {
            *to = r;
        }
        self.hero_rooms.urooms = urooms;
        // if hero has left vault, make guard notice
        if self.vault_occupied(cstr(&self.hero_rooms.urooms)) == 0 {
            self.uleftvault(Some(grd), events);
        }
        self.hero_rooms.urooms = save_urooms; // reset prior to spoteffects()
    }
}
