//! The look after the hero arrives on a square (C pickup.c `pickup(1)`,
//! `check_here`; engrave.c `read_engr_at`). Autopickup is an option the
//! engine does not have (C's `flags.pickup` off, as the oracle plays): the
//! hero only looks (F108).

use nethacked_core::engraving::EngravingMedium;
use nethacked_data::mondata::notake;
use nethacked_i18n::Messages;
use nethacked_types::{Coord, Tile};

use crate::engrave::place::engr_can_be_felt;
use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `pickup(1)` with `flags.pickup` off: the hero who arrives looks at
    /// what lies here. The lines of a pile's window are returned.
    // not modelled: describe_decor of a hero who cannot reach the floor,
    // which reads `iflags.prev_decor`, `uteetering_at_seen_pit` and
    // `uescaped_shaft`, asked only with `flags.pickup` on, and autopick inside an engulfer (M8)
    // C: pickup.c pickup
    pub(crate) fn autopickup(&mut self, events: &mut Vec<GameEvent>) -> Vec<String> {
        if self.hero_helpless() && self.unconscious() {
            return Vec::new(); // C iflags.prev_decor = STONE
        }
        self.pickup_encumbrance = 0; // used by pickup_object()
        if self.plight.uswallow {
            return Vec::new();
        }
        let here = self.hero_coord();
        let tile = self.level.get_tile(here);
        let sunk = tile.is_lava() || (tile.is_pool() && !self.plight.uinwater);
        let pile = self.arena.items_at_floor(here);
        // no auto-pick if no-pick move, nothing there, or in a pool
        if self.move_ctx.nopick || pile.is_empty() || sunk || !self.can_reach_floor_here() {
            self.read_engr_at(here, events);
            return Vec::new();
        }
        let lines = self.check_here(false, events);
        if self.youmonst_data().is_some_and(notake) {
            say(events, Messages::incapable_of_picking_up(self.locale));
        }
        lines
    }

    /// C `pickup(-count)` of a form that cannot pick up (`notake`): she only
    /// looks at what lies here. Whether she did.
    // C: pickup.c pickup
    pub(super) fn only_looks(&mut self, events: &mut Vec<GameEvent>) -> bool {
        let looks = self.youmonst_data().is_some_and(notake);
        if looks {
            self.pickup_encumbrance = 0;
            self.check_here(false, events);
        }
        looks
    }

    /// C `check_here(picked_some)`: a look at the objects here, or at the
    /// engraving when there are none. The lines of a pile's window are
    /// returned.
    // C: pickup.c check_here
    pub(crate) fn check_here(
        &mut self,
        picked_some: bool,
        events: &mut Vec<GameEvent>,
    ) -> Vec<String> {
        // not modelled: flags.mention_decor's describe_decor, an option (M8)
        let here = self.hero_coord();
        // count the objects here
        let pile = self.arena.items_at_floor(here).into_iter();
        let ct = pile.filter(|o| self.worn.uchain != Some(*o)).count();
        // If there are objects here, take a look.
        if ct == 0 {
            self.read_engr_at(here, events);
            return Vec::new();
        }
        if self.move_ctx.run != 0 {
            self.nomul();
        }
        self.look_here(ct, picked_some, events)
    }

    /// C `read_engr_at(x, y)`: what is written at `c`. Blind, the hero feels
    /// only what is engraved or burned, and only on a floor in reach.
    // C: engrave.c read_engr_at
    pub fn read_engr_at(&mut self, c: Coord, events: &mut Vec<GameEvent>) {
        let Some(e) = self.engr_at(c).filter(|e| !e.text.is_empty()).cloned() else {
            return;
        };
        let felt = engr_can_be_felt(&e);
        let kind = match e.medium {
            EngravingMedium::Dust => "dust",
            EngravingMedium::Carved => "engrave",
            EngravingMedium::Burned => "burn",
            EngravingMedium::Marked => "mark",
            EngravingMedium::Blood => "blood",
            EngravingMedium::Headstone => "engrave",
        };
        let blind = self.blind();
        if blind && !(felt && self.can_reach_floor(true)) {
            return;
        }
        let ice = matches!(self.level.get_tile(c), Tile::Ice { .. });
        let loc = self.locale;
        say(
            events,
            &Messages::engraving_here(kind, self.surface(c), ice, loc),
        );
        say(
            events,
            &match blind {
                true => Messages::you_feel_the_words(&e.text, loc),
                false => Messages::you_read(&e.text, loc),
            },
        );
        if let Some(ep) = self.level.engravings.get_mut(&c) {
            (ep.eread, ep.erevealed) = (true, true);
        }
    }
}
