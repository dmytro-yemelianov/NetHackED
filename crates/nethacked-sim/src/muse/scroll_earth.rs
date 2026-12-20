//! `use_offensive`'s scroll of earth, expensive camera and thrown potions
//! (C muse.c).
#![allow(clippy::ptr_arg)] // a stub keeps C's `events` vector for the card that fills it

use nethacked_arena::{ActorId, ItemId};
use nethacked_data::ItemKindId as K;
use nethacked_i18n::{objnam, Messages};
use nethacked_types::{Buc, Coord, Tile};

use crate::events::GameEvent;
use crate::monmove::isok;
use crate::throw::closed_door;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// `use_offensive`'s scroll of earth (muse.c:1888-1934): boulders fall
    /// around `mon` and on the hero next to it; a blessed scroll spares its
    /// reader, a cursed one all but it.
    // not modelled: steeds (M7)
    // C: muse.c use_offensive
    pub(super) fn use_scr_earth(
        &mut self,
        mon: ActorId,
        otmp: ItemId,
        oseen: bool,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        // don't use monster fields after killing it
        let m = &self.arena.actors[mon];
        let (confused, mm) = (m.mon.mconf, m.coord);
        let buc = self.arena.items[otmp].buc;
        let (is_cursed, is_blessed) = (buc == Buc::Cursed, buc == Buc::Blessed);
        self.mreadmsg(mon, otmp, events);
        self.earth_identify(mon, is_blessed, oseen, events);
        // could be fatal to monster, so use up the scroll before there's a
        // chance that monster's inventory will be dropped
        self.m_useup(mon, otmp, events);
        // not modelled: the boulders themselves; drop_boulder_on_monster and
        // drop_boulder_on_player are stubs (M7)
        for c in self.earth_squares(mm, is_cursed, is_blessed) {
            self.drop_boulder_on_monster(c, confused, false, events);
        }
        // Attack the player
        if mm.chebyshev_distance(self.hero_coord()) == 1 && !is_cursed {
            self.drop_boulder_on_player(confused, !is_cursed, false, true, events);
        }
        if self.deadmonster(mon) {
            1
        } else {
            2
        }
    }

    /// The scroll of earth's rumble (muse.c:1899-1912), which identifies
    /// it when the hero saw `mon` read it.
    // C: muse.c use_offensive
    fn earth_identify(
        &mut self,
        mon: ActorId,
        blessed: bool,
        oseen: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let m = &self.arena.actors[mon];
        let (at, minvis) = (m.coord, m.mon.minvis);
        let ceiling = self.ceiling(at);
        if self.canspotmon(m) {
            let view = self.monster_view(mon);
            let line = Messages::ceiling_rumbles(ceiling, blessed, &view, self.locale);
            say(events, &line);
        } else if self.cansee(at) {
            say(
                events,
                &Messages::ceiling_rumbles_nowhere(ceiling, self.locale),
            );
            if minvis {
                self.map_invisible(at);
            }
        } else {
            return;
        }
        if oseen {
            self.makeknown(K::SCR_EARTH);
        }
    }

    /// The squares around `mm` where the scroll of earth drops a boulder
    /// (muse.c:1917-1928): not a closed door, rock, a wall or air, nor the
    /// hero's; the reader's own unless the scroll is blessed, the others
    /// unless it is cursed.
    // not modelled: air and clouds, which the engine has not (M6)
    // C: muse.c use_offensive
    fn earth_squares(&self, mm: Coord, is_cursed: bool, is_blessed: bool) -> Vec<Coord> {
        let (mmx, mmy) = (mm.x as i32, mm.y as i32);
        let u = self.hero_coord();
        let mut squares = Vec::new();
        // Loop through the surrounding squares
        for x in mmx - 1..=mmx + 1 {
            for y in mmy - 1..=mmy + 1 {
                // Is this a suitable spot?
                let Some(c) = isok(x, y) else {
                    continue;
                };
                let tile = self.level.get_tile(c);
                // IS_OBSTRUCTED; the loader gives iron bars and trees the
                // Tile of stone
                let obstructed = matches!(
                    tile,
                    Tile::Stone | Tile::Wall { .. } | Tile::SecretDoor { .. }
                );
                let own = c == mm;
                let falls = if own { !is_blessed } else { !is_cursed };
                if !closed_door(tile) && !obstructed && falls && c != u {
                    squares.push(c);
                }
            }
        }
        squares
    }

    /// C `drop_boulder_on_monster(x, y, confused, byu)` (read.c:2341). Stub
    /// (M7; the engine has no falling boulders): false.
    // C: read.c drop_boulder_on_monster
    pub fn drop_boulder_on_monster(
        &mut self,
        _c: Coord,
        _confused: bool,
        _byu: bool,
        _events: &mut Vec<GameEvent>,
    ) -> bool {
        self.entered_stub("drop_boulder_on_monster");
        false
    }

    /// C `drop_boulder_on_player(confused, helmet_protects, byu,
    /// skip_uswallow)` (read.c:2294). Stub (M7; the engine has no falling
    /// boulders): nothing.
    // C: read.c drop_boulder_on_player
    pub fn drop_boulder_on_player(
        &mut self,
        _confused: bool,
        _helmet_protects: bool,
        _byu: bool,
        _skip_uswallow: bool,
        _events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("drop_boulder_on_player");
    }

    /// `use_offensive`'s expensive camera (muse.c:1935-1953): the flash
    /// blinds a hero who sees it; 1, it cannot attack again.
    // C: muse.c use_offensive
    pub(super) fn use_camera(
        &mut self,
        mon: ActorId,
        otmp: ItemId,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        if self.hallucination() {
            // not modelled: SetVoice (M8)
            say(events, Messages::say_cheese(self.locale));
        } else if !self.blind() {
            let view = self.monster_view(mon);
            let camera = self.xname_observe(otmp);
            say(
                events,
                &Messages::takes_a_picture(&view, &camera, self.locale),
            );
        }
        self.attack.m_using = true;
        if !self.blind() && !self.resists_blnd_hero() {
            say(events, Messages::blinded_by_the_camera(self.locale));
            let xtime = self.hero.afflictions.transient.blinded + self.rnd(1 + 50);
            self.make_blinded(xtime, false, events);
        }
        // not modelled: `lightdamage`, the light that hurts a hero in gremlin
        // form (M7)
        self.attack.m_using = false;
        self.arena.items[otmp].enchantment -= 1;
        1
    }

    /// `use_offensive`'s potions (muse.c:2004-2021): offensive potions are
    /// not drunk, they're thrown at where `mon` takes the hero to be.
    // C: muse.c use_offensive
    pub(super) fn hurl_potion(
        &mut self,
        mon: ActorId,
        otmp: ItemId,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        let at = self.arena.actors[mon].coord;
        // Note: this setting of dknown doesn't suffice. A monster which is
        // out of sight might throw and it hits something _in_ sight, a
        // problem not existing with wands because wand rays are not objects.
        // Also set dknown in mthrowu.c.
        if self.cansee(at) {
            self.observe_object(otmp);
            let view = self.monster_view(mon);
            let potion = self.singular_observe(otmp, &objnam::doname);
            say(events, &Messages::mon_hurls(&view, &potion, self.locale));
        }
        let m = &self.arena.actors[mon].mon;
        let (tx, ty) = (
            i32::from(m.mux) - at.x as i32,
            i32::from(m.muy) - at.y as i32,
        );
        let (dx, dy) = (tx.signum(), ty.signum());
        // not modelled: the potion's effects on what it hits (M1's m_throw,
        // which has no potionhit, M7)
        let range = tx.abs().max(ty.abs()); // C distmin
        self.m_throw(mon, at, dx, dy, range, otmp, events);
        2
    }
}
