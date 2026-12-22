//! Teleportitis (C teleport.c `tele`, `scrolltele`, `safe_teleds`): the
//! hero lands on a random good spot, or, with teleport control, is asked
//! where and stays put (owner decision 3: the position question is M6's).

use nethacked_arena::ActorId;
use nethacked_data::mondata::{
    amorphous, amphibious, breathless, is_swimmer, likes_lava, passes_walls, throws_rocks,
};
use nethacked_data::{ItemKindId as K, MonsterDef};
use nethacked_dungeon::room::rtype::VAULT;
use nethacked_i18n::Messages;
use nethacked_types::{Coord, TrapType, COLNO, ROWNO};

use crate::events::GameEvent;
use crate::placement::Collect;
use crate::props::accessible_at;
use crate::shk::cstr;
use crate::throw::closed_door;
use crate::world::{say, SimulationWorld};

/// C `isok(x, y)`: column 0 is never on the map.
fn isok(x: i64, y: i64) -> Option<Coord> {
    (x >= 1 && y >= 0).then(|| Coord::new(x as usize, y as usize))?
}

impl SimulationWorld {
    /// C `tele()`: teleportitis, `scrolltele` without a scroll.
    // C: teleport.c tele
    pub(crate) fn tele(&mut self, events: &mut Vec<GameEvent>) {
        self.scrolltele(events);
    }

    /// C `scrolltele((struct obj *) 0)`. Not wizard mode.
    // C: teleport.c scrolltele
    fn scrolltele(&mut self, events: &mut Vec<GameEvent>) {
        // C noteleport_level(&gy.youmonst): not modelled are the demon court
        // in Gehennom (M7) and the wand of stasis (M7).
        if self.level.no_teleport {
            say(events, Messages::teleport_prevented(self.locale));
            return;
        }
        // not modelled: make_blinded(0L, FALSE) when !Blinded, which only
        // redraws (display)
        // not modelled: On_W_tower_level (the Wizard's Tower, M6)
        if self.hero_has_amulet() && self.rn2(3) == 0 {
            say(events, Messages::disoriented_moment(self.locale));
            return;
        }
        let stunned = self.hero.afflictions.transient.stunned > 0;
        if self.teleport_control() && !stunned {
            if self.unconscious() {
                say(events, Messages::cannot_control_teleport(self.locale));
            } else {
                // not modelled: u.usteed's " and %s" (riding, M7)
                say(events, Messages::where_teleported(self.locale));
                // not modelled: getpos (M6, owner decision 3): the question
                // is escaped, so C returns; teleok, teleds and "Sorry..."
                return;
            }
        }
        self.safe_teleds(events);
    }

    /// C `safe_teleds(TELEDS_TELEPORT)`: 40 random tries for a spot
    /// `teleok` takes, then the spots around the hero in shuffled rings,
    /// then the first one with a trap. Returns whether she moved.
    // C: teleport.c safe_teleds
    pub(crate) fn safe_teleds(&mut self, events: &mut Vec<GameEvent>) -> bool {
        for _ in 0..40 {
            let nux = self.rnd(COLNO as u32 - 1) as i64;
            let nuy = self.rn2(ROWNO as u32) as i64;
            if let Some(c) = isok(nux, nuy).filter(|c| self.teleok(*c, false)) {
                self.teleds(c, events);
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
            if self.teleok(c, false) {
                self.teleds(c, events);
                return true;
            }
            if backupspot.is_none() && self.level.traps.contains_key(&c) && self.teleok(c, true) {
                backupspot = Some(c);
            }
        }
        if let Some(c) = backupspot {
            self.teleds(c, events);
            return true;
        }
        false
    }

    /// C `teleok(x, y, trapok)`: no trap there unless `trapok` (a pit
    /// while levitating or flying is fine), and `goodpos` for the hero.
    // C: teleport.c teleok
    fn teleok(&mut self, c: Coord, trapok: bool) -> bool {
        if !trapok {
            if let Some(trap) = self.level.traps.get(&c) {
                // not modelled: holes and the vibrating square (M6)
                let pit = matches!(trap.trap_type, TrapType::Pit | TrapType::SpikedPit);
                if !(pit && (self.levitation() || self.flying())) {
                    return false;
                }
            }
        }
        // not modelled: tele_jump_ok (level teleport regions, M6) and
        // in_out_region (gas clouds, M6)
        self.goodpos_hero(c)
    }

    /// C `goodpos(x, y, &gy.youmonst, 0)`: on the map, no monster there,
    /// water only for a hero who levitates, flies or walks on water, lava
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
        // not modelled: the Plane of Water (M6c)
        if tile.is_pool() {
            let swims = is(is_swimmer) || is(amphibious) || is(breathless);
            let over = self.levitation() || self.flying() || self.wwalking();
            return swims || (!tile.is_waterwall() && over);
        }
        if is(|d| d.glyph == ';') && self.rn2(13) != 0 {
            return false; // S_EEL
        }
        if tile.is_lava() {
            // not modelled: fire resistance with fireproof water walking boots (M6)
            return self.levitation() || self.flying() || is(likes_lava);
        }
        if (is(passes_walls) && self.may_passwall(c)) || (is(amorphous) && closed_door(&tile)) {
            return true;
        }
        if !accessible_at(&tile) {
            return false;
        }
        is(throws_rocks) || !self.sobj_at(K::BOULDER, c)
    }

    /// C `teleds(nux, nuy, TELEDS_TELEPORT)`: the hero lands at `c` and,
    /// C's `flags.verbose` being on, "You materialize in a different
    /// location!".
    // C: teleport.c teleds
    pub fn teleds(&mut self, c: Coord, events: &mut Vec<GameEvent>) {
        self.teleds_how(c, true, events);
        // not modelled: switch_terrain and spoteffects, what is where she
        // lands (E1), and invocation_message (M7)
    }

    /// C `teleds(nux, nuy, TELEDS_ALLOW_DRAG)`: the hero crawls to `c`.
    // C: teleport.c teleds
    pub(crate) fn teleds_drag(&mut self, c: Coord, events: &mut Vec<GameEvent>) {
        self.teleds_how(c, false, events);
        self.spoteffects_here(true, events);
    }

    /// `teleds` until the hero meets what is at `c`.
    // C: teleport.c teleds
    fn teleds_how(&mut self, c: Coord, is_teleport: bool, events: &mut Vec<GameEvent>) {
        let in_vault = self.vault_occupied(cstr(&self.hero_rooms.urooms)) != 0;
        let vault_guard = if in_vault { self.findgd() } else { None };
        // not modelled: the buried ball, the ball and chain (M7)
        self.reset_utrap(false, events);
        self.set_ustuck(None); // clears uswallow
                               // not modelled: hideunder and mimics (M7); docrt (display)
        let old = self.hero_coord();
        self.plight.set_u0(old);
        self.u_on_newpos(c);
        self.place_steed_with_hero();
        // not modelled: fill_pit (M6); newsym, see_monsters and vision (the
        // frontends draw every step)
        self.nomul();
        let same = c == old;
        if is_teleport {
            say(events, Messages::materialize(same, self.locale));
        } else if self.level.get_tile(c) != self.level.get_tile(old) {
            self.switch_terrain(events);
        }
        if let Some(grd) = vault_guard {
            self.teleds_left_vault(grd, events);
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
