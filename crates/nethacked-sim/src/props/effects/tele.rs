//! Teleportitis (C teleport.c `tele`, `scrolltele`, `safe_teleds`): the
//! hero lands on a random good spot, or, with teleport control, is asked
//! where and stays put (owner decision 3: the position question is M6's).

use nethacked_data::ItemKindId as K;
use nethacked_i18n::Messages;
use nethacked_types::{Coord, Tile, TrapType, COLNO, ROWNO};

use crate::events::GameEvent;
use crate::placement::Collect;
use crate::props::accessible_at;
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
    fn safe_teleds(&mut self, events: &mut Vec<GameEvent>) -> bool {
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
    fn teleok(&self, c: Coord, trapok: bool) -> bool {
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
    /// only for one who levitates or flies, accessible, no boulder.
    // C: teleport.c goodpos
    fn goodpos_hero(&self, c: Coord) -> bool {
        if self.actor_at(c).is_some_and(|id| id != self.player_id) {
            return false;
        }
        let tile = self.level.get_tile(c);
        // not modelled: Swimming and Amphibious (forms, M7), the Plane of
        // Water (M6); an eel form's rn2(13), passes_walls and amorphous
        // forms (M7)
        if matches!(tile, Tile::Moat | Tile::Pool { frozen: false }) {
            return self.levitation() || self.flying() || self.wwalking();
        }
        if matches!(tile, Tile::Lava) {
            // not modelled: fire resistance with fireproof water walking boots (M6)
            return self.levitation() || self.flying();
        }
        // not modelled: a form that throws rocks past the boulder (M7)
        if !accessible_at(tile) {
            return false;
        }
        !self.sobj_at(K::BOULDER, c)
    }

    /// C `teleds(nux, nuy, TELEDS_TELEPORT)`: the hero lands at `c` and,
    /// C's `flags.verbose` being on, "You materialize in a different
    /// location!".
    // C: teleport.c teleds
    fn teleds(&mut self, c: Coord, events: &mut Vec<GameEvent>) {
        self.uleftvault(None, events);
        // not modelled: the buried ball, the ball and chain (M7),
        // reset_utrap (traps, M6)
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
        say(events, Messages::materialize(same, self.locale));
        // not modelled: switch_terrain (M6), the vault guard (M5c),
        // spoteffects (traps, pools and pickup where she lands, M6) and
        // invocation_message (M7)
    }
}
